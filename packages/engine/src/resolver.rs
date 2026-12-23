//! Rule resolver for cross-law lookups
//!
//! Provides indexing and lookup functionality for laws, including:
//! - Law registry by ID with multi-version support
//! - Output index for fast article lookup by output name
//! - Implements index for IoC open term resolution
//! - Version selection based on reference_date
//!
//! # Multi-version Support
//!
//! Laws can have multiple versions with different `valid_from` dates. When looking up
//! a law, you can optionally provide a `reference_date` to select the appropriate version:
//! - Versions where `valid_from <= reference_date` are considered valid
//! - The version with the most recent `valid_from` among valid versions is selected
//! - If no `reference_date` is provided, the most recent version is used
//!
//! # Security
//!
//! The resolver enforces a maximum number of loaded laws (see [`crate::config::MAX_LOADED_LAWS`])
//! to prevent memory exhaustion attacks.

use crate::article::{
    Article, ArticleBasedLaw, HookFilter, HookPoint, LawLoad, OpenTerm, ProcedureDefinition,
};
use crate::config;
use crate::diagnostic::Place;
use crate::error::{EngineError, Result};
use crate::hook_act;
use crate::priority::{self, Candidate};
use crate::types::{RegulatoryLayer, Value};
use chrono::NaiveDate;
use std::collections::HashMap;

/// Why a law version could not be selected for a reference date.
///
/// Used for honest diagnostics (RFC-019 §3): the engine states the *data fact*,
/// never a legal verdict like "geen grondslag" — eerbiedigende werking, a
/// statische verwijzing, or an alternative grondslag may keep the law alive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectionReason {
    /// No law with this id is loaded.
    NotFound,
    /// The law exists, but no version is in force yet on the reference date
    /// (every version has `valid_from` after it).
    NotYetInForce,
    /// The most recent applicable version ended before the reference date.
    /// Carries the `valid_to` date that was last in force.
    EndedOn(NaiveDate),
    /// A version's `valid_from` is an internal reference (RFC-001) instead of a
    /// date, so whether it was in force on the reference date cannot be
    /// determined from the file. Carries the reference as written.
    ///
    /// A document state and not a defect: the law says its commencement is
    /// fixed elsewhere, and this engine does not resolve that. It is the known
    /// gap of RFC-026, and someone can close it by harvesting what does fix it.
    UndeterminedStart(String),
    /// A version's `valid_from` is neither a date nor an internal reference.
    ///
    /// Loading refuses this, so reaching it means the value arrived another
    /// way. Kept apart from `UndeterminedStart` because the two are not the
    /// same thing: one is a law that says its start lies elsewhere, the other
    /// is a file that says nothing at all. Answering both with "we cannot
    /// determine it" reads as a known gap and hides the corruption.
    UnreadableStart(String),
}

impl SelectionReason {
    /// The data fact behind the failure, as one clause that reads after a law
    /// name: "…: no version of it is in force yet on this date".
    ///
    /// Deliberately never a legal verdict, for the reason on the enum itself.
    /// [`crate::LawExecutionService`] renders the same facts as errors where a
    /// failed selection aborts the execution; this renders them where the
    /// execution goes on without what could not be selected.
    #[must_use]
    pub fn describe(&self) -> String {
        match self {
            Self::NotFound => "no law with this id is loaded".to_string(),
            Self::NotYetInForce => "no version of it is in force yet on this date".to_string(),
            Self::EndedOn(valid_to) => format!(
                "its last applicable version ended on {}",
                valid_to.format("%Y-%m-%d")
            ),
            Self::UndeterminedStart(reference) => format!(
                "its valid_from is the internal reference '{reference}', so whether it was in \
                 force on this date cannot be determined from the regulation"
            ),
            Self::UnreadableStart(raw) => format!(
                "its valid_from is '{raw}', which is neither a date nor an internal reference, \
                 so this version cannot be placed in time at all"
            ),
        }
    }
}

/// What kind of declaration an index offered.
///
/// The three share a shape: the indexes hold what every version of each law
/// declares, while execution selects the version in force on the reference
/// date. What the index offers can therefore be a law that has no version to
/// select for this date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeclarationKind {
    /// A hook article that would have fired at a hook point.
    Hook,
    /// A lex specialis that would have replaced or voided an output.
    Override,
    /// A regulation that would have filled an open term.
    Implementation,
}

impl DeclarationKind {
    /// The word this kind is called by in the trace and on the receipt.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hook => "hook",
            Self::Override => "override",
            Self::Implementation => "implementation",
        }
    }
}

/// A hook, override or implementation the indexes offered, that did not apply
/// on the reference date because its law has no version the engine could
/// select for that date. The indexes span the versions, so a declaration the
/// version in force does not make (its article lapsed, was renumbered or is
/// inserted later, or the article no longer declares it) does not exist on
/// that date and is not recorded: that is the calendar, and the version in
/// force says what applies.
///
/// Where the regulation is not in force, skipping it is right: it does not
/// apply. But the skip is invisible in the outcome — the general rule computes a value,
/// the hook does not fire, the open term falls through to its default — and
/// then "no lex specialis" reads as a finding while it is an answer about a
/// date. Recorded so an absence with a ground stays distinguishable from an
/// absence nobody asked about, the same reason [`DelegationRefusal`] is
/// recorded rather than dropped.
///
/// Deliberately not a [`DelegationRefusal`]: that one is a defect in the
/// corpus, where someone wrote a regulation that arrogates what the law does
/// not delegate. This one is usually no defect at all but the calendar doing
/// its work, so it must not read as an accusation.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DeclarationNotInForce {
    /// What the declaration would have done.
    pub kind: DeclarationKind,
    /// The law that declares it.
    pub law_id: String,
    /// The article of that law that carries the declaration.
    pub article: String,
    /// What it would have applied to, in the terms of this execution: the open
    /// term it fills, the output it overrides, the hook point it fires on.
    pub subject: String,
    /// Why it does not apply, as a data fact: why no version could be selected
    /// ([`SelectionReason::describe`]).
    pub reason: String,
}

impl DeclarationNotInForce {
    /// One sentence naming the declaration, what it would have applied to, and
    /// why it did not. Used verbatim in the trace, so the receipt reads as prose.
    #[must_use]
    pub fn message(&self) -> String {
        format!(
            "Not applied: {} {} article {} would have applied to {}, but {}",
            self.kind.as_str(),
            self.law_id,
            self.article,
            self.subject,
            self.reason,
        )
    }
}

/// A regulation that declared it fills an open term, but was refused because
/// its regulatory layer is not the layer the declaring article delegates to.
///
/// A refusal is a defect in the corpus, not a property of the case: someone
/// wrote a regulation that arrogates what the law does not delegate to it. It
/// is therefore recorded rather than dropped, so a citizen contesting the
/// decision can read that a filling was offered and why it did not count.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DelegationRefusal {
    /// The law whose article declares the open term.
    pub declaring_law: String,
    /// The article number that declares the open term.
    pub declaring_article: String,
    /// The open term that was to be filled.
    pub open_term: String,
    /// The regulatory layer that article reserves the term for.
    pub required_layer: String,
    /// The regulation that offered to fill it.
    pub refused_law: String,
    /// The article of that regulation that declared the `implements`.
    pub refused_article: String,
    /// That regulation's own regulatory layer.
    pub refused_layer: String,
}

impl DelegationRefusal {
    /// One sentence naming both regulations, the layer required and the layer
    /// offered. Used verbatim in the trace, so the receipt reads as prose.
    #[must_use]
    pub fn message(&self) -> String {
        format!(
            "Refused: {} article {} is a {} and may not fill open term '{}', \
             which {} article {} reserves for a {}",
            self.refused_law,
            self.refused_article,
            self.refused_layer,
            self.open_term,
            self.declaring_law,
            self.declaring_article,
            self.required_layer,
        )
    }
}

/// The outcome of an implements-index lookup for one open term.
#[derive(Debug, Default)]
pub struct ImplementationLookup<'a> {
    /// Competent implementations, winner first. Under a hook those that name
    /// the article the hook fires on come first, with their own winner first,
    /// then those that name no host ([`Self::names_the_host`]).
    pub implementations: Vec<(&'a ArticleBasedLaw, &'a Article)>,
    /// Candidates refused by the delegation gate, in index order.
    pub refusals: Vec<DelegationRefusal>,
    /// Candidates whose law has no version in force on the reference date, in
    /// index order. Not competent for this date, and not silent about it.
    pub not_in_force: Vec<DeclarationNotInForce>,
    /// How many of the first `implementations` name the article the hook
    /// fires on.
    naming_the_host: usize,
}

impl ImplementationLookup<'_> {
    /// Whether the implementation at `position` names the article the hook
    /// fires on (RFC-058). Such a filling reads the scope of that article;
    /// every other filling reads the scope of the article whose term it fills.
    #[must_use]
    pub fn names_the_host(&self, position: usize) -> bool {
        position < self.naming_the_host
    }
}

/// Why no procedure definition was found (RFC-008).
///
/// Only the first variant means "this article has no lifecycle"; the other two
/// mean the corpus asked for one the engine could not find on the date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProcedureMiss {
    /// No procedure is defined for this legal character in any loaded law.
    /// An ordinary fact: the article is executed in one go.
    NoneForCharacter,
    /// The article names a procedure that no loaded law defines, or that the
    /// version of each law defining it in force on the date does not.
    NamedNotFound(String),
    /// The laws that define the procedure asked for have no version in
    /// force on the date, so whether it applies is not established: the
    /// first such law, and why no version of it is selected.
    NotInForce { law_id: String, reason: String },
}

/// A reference to a law article, used in implements and overrides indexes.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LawArticleRef {
    pub(crate) law_id: String,
    pub(crate) article_number: String,
}

/// An open term as a lookup of its implementations asks for it: the
/// declaring law and article, the term as that article declares it, and the
/// date.
#[derive(Clone, Copy)]
struct TermRef<'t> {
    law_id: &'t str,
    article: &'t str,
    open_term: &'t OpenTerm,
    reference_date: Option<NaiveDate>,
}

/// Which group of an implementation lookup a filling falls in under a hook
/// (RFC-058): those that name the article the hook fires on go first.
#[derive(Clone, Copy)]
enum Group {
    NamesTheHost,
    NamesNone,
}

/// One implementing article offered to a lookup, with what decides its
/// group: every index entry of the term, the scope of the article whose term
/// it fills and, under a hook, the firing.
struct Offer<'o> {
    implementer: &'o LawArticleRef,
    entries: &'o [ImplementsEntry],
    scope: &'o HashMap<String, Value>,
    firing: Option<HookFiring<'o>>,
}

/// An entry of the implements index: the article that fills an open term,
/// and the article a hook fires on that the filling names (`host`, schema
/// v0.8.24, RFC-058), if it names one.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ImplementsEntry {
    pub(crate) implementer: LawArticleRef,
    pub(crate) host: Option<LawArticleRef>,
}

/// The article a hook fires on, while the hook runs (RFC-058): the law and
/// number of the article that establishes the application or gives the
/// decision, and the scope it hands its hooks. A filling that names this
/// article reads that scope.
#[derive(Debug, Clone, Copy)]
pub struct HookFiring<'s> {
    pub law: &'s str,
    pub article: &'s str,
    pub scope: &'s HashMap<String, Value>,
}

/// A hook index entry linking a hook declaration to the law and article that defined it.
#[derive(PartialEq)]
pub struct HookEntry {
    pub(crate) law_id: String,
    pub(crate) article_number: String,
    filter: HookFilter,
}

impl HookEntry {
    /// The law that declares the hook.
    pub fn law_id(&self) -> &str {
        &self.law_id
    }

    /// The article that fires as the hook.
    pub fn article_number(&self) -> &str {
        &self.article_number
    }

    /// What the hook applies to.
    pub fn filter(&self) -> &HookFilter {
        &self.filter
    }
}

/// What a hook is filed under in the hooks index: the kind of act it fires
/// on (RFC-062), for a filter written before schema v0.10.0 the act its stage
/// or submission comes to ([`hook_act::act_of_filter`]).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct HookTarget(String);

/// Resolves cross-law references and provides law registry functionality.
///
/// The resolver maintains several indexes for efficient lookups:
/// - **Law registry**: All loaded laws by ID, supporting multiple versions per ID
/// - **Output index**: Maps (law_id, output_name) to article number
/// - **Implements index**: Maps (law_id, article, open_term_id) to implementing regulations
///
/// # Multi-version Support
///
/// Multiple versions of the same law (same `$id`) can be loaded. Each version
/// has a `valid_from` date. When querying, provide a `reference_date` to get
/// the appropriate version:
///
/// ```ignore
/// // Load two versions of the same law
/// resolver.load_from_yaml(law_v1_yaml)?; // valid_from: 2024-01-01
/// resolver.load_from_yaml(law_v2_yaml)?; // valid_from: 2025-01-01
///
/// // Get version for a specific date
/// let law = resolver.get_law_for_date("my_law", Some(date!(2024, 6, 1)));
/// // Returns v1 (valid_from 2024-01-01)
/// ```
///
/// # Example
///
/// ```ignore
/// use regelrecht_engine::RuleResolver;
///
/// let mut resolver = RuleResolver::new();
/// resolver.load_from_yaml(yaml_str)?;
///
/// // Find article by output
/// let article = resolver.get_article_by_output("wet_op_de_zorgtoeslag", "standaardpremie", None);
/// ```
pub struct RuleResolver {
    /// Registry of loaded laws by ID, supporting multiple versions per law ID.
    /// Each law ID maps to a list of versions, sorted by valid_from date (newest first).
    law_versions: HashMap<String, Vec<ArticleBasedLaw>>,
    /// Index: "law_id\0output_name" -> article_number
    /// Note: This index uses the most recent version of each law.
    /// Uses a flat string key (null-separated) to avoid two allocations per lookup.
    output_index: HashMap<String, String>,
    /// IoC index: (law_id, article, open_term_id) -> list of implementing articles
    implements_index: HashMap<(String, String, String), Vec<ImplementsEntry>>,
    /// Hook index: (hook_point, kind of act) -> list of (law_id,
    /// article_number, filter). Enables O(1) lookup of the hooks that may
    /// fire on an act.
    hooks_index: HashMap<(HookPoint, HookTarget), Vec<HookEntry>>,
    /// Override index: (target_law, target_article, output) -> the articles
    /// that override it in any version of their law. Whether the version in
    /// force on a date declares the override is for the caller to check.
    overrides_index: HashMap<(String, String, String), Vec<LawArticleRef>>,
    /// Procedure index: (legal_character, procedure_id) -> the laws of which
    /// a version defines that procedure (typically the Awb). The definition
    /// itself is read from the version in force on the date.
    procedure_index: HashMap<(String, String), Vec<String>>,
    /// legal_character -> the laws of which a version declares the default
    /// procedure for that character.
    procedure_defaults: HashMap<String, Vec<String>>,
    /// Kind of act -> the laws of which a version declares it under
    /// `act_kinds` (schema v0.10.0, RFC-062).
    act_kind_index: HashMap<String, Vec<String>>,
    /// Variant of a kind of act, as `(short kind, variant)` -> the laws of
    /// which a version declares it under `act_kinds[].variants` (schema
    /// v0.10.0).
    act_variant_index: HashMap<(String, String), Vec<String>>,
    /// Kind of act, by its short name -> the laws of which a version
    /// declares a fact of that kind (an act of a declared kind, schema v0.10.0).
    fact_kind_index: HashMap<String, Vec<String>>,
    /// Kind of act, by its short name -> the laws of which a version lists
    /// an act of that kind that is no fact: a decision or a submission the
    /// engine computes (schema v0.10.0, RFC-062).
    computed_kind_index: HashMap<String, Vec<String>>,
    /// Procedure -> the articles `(law, number)` of which a version below
    /// schema v0.10.0 has an item that belongs to it while it is not in the
    /// article's own procedure: a labelled item, and a submission that names
    /// another article with `requests` (RFC-062, `procedure_group`).
    group_index: HashMap<crate::procedure_group::GroupKey, Vec<(String, String)>>,
    /// Article `(law, number)` -> the articles `(law, number)` of which a
    /// version declares a transition that names it in its `from` or `to`,
    /// with an article on the other side too: the transitions that may join
    /// its items to those of another article in one procedure (schema
    /// v0.10.0, RFC-062, `procedure_group`).
    transition_index: HashMap<(String, String), Vec<(String, String)>>,
    /// The laws of which a version grounds transitions between acts
    /// (`procedure_transitions`, schema v0.10.0, RFC-062).
    transition_laws: Vec<String>,
}

impl Default for RuleResolver {
    fn default() -> Self {
        Self::new()
    }
}

/// Whether `law` reads `law_id`: an input that takes one of its outputs or
/// calls one of its articles by a fixed reference (RFC-045 §6), or an article
/// that implements one of its open terms. These are the places where the
/// type check consults another law (RFC-037, N5, T5).
fn references_law(law: &ArticleBasedLaw, law_id: &str) -> bool {
    law.articles.iter().any(|article| {
        article.get_inputs().iter().any(|input| {
            input.source.as_ref().is_some_and(|source| {
                source.regulation.as_deref() == Some(law_id)
                    || source
                        .article
                        .as_deref()
                        .and_then(|target| target.split_once('#'))
                        .is_some_and(|(regulation, _)| regulation == law_id)
            })
        }) || article
            .get_implements()
            .is_some_and(|implements| implements.iter().any(|i| i.law == law_id))
    })
}

impl RuleResolver {
    /// Create a new empty resolver.
    pub fn new() -> Self {
        Self {
            law_versions: HashMap::new(),
            output_index: HashMap::new(),
            implements_index: HashMap::new(),
            hooks_index: HashMap::new(),
            overrides_index: HashMap::new(),
            procedure_index: HashMap::new(),
            procedure_defaults: HashMap::new(),
            act_kind_index: HashMap::new(),
            act_variant_index: HashMap::new(),
            fact_kind_index: HashMap::new(),
            computed_kind_index: HashMap::new(),
            group_index: HashMap::new(),
            transition_index: HashMap::new(),
            transition_laws: Vec::new(),
        }
    }

    /// Load a law into the resolver.
    ///
    /// If a law with the same ID and valid_from already exists, it will be replaced.
    /// Otherwise, the new version is added to the version list.
    ///
    /// # Arguments
    /// * `law` - The law to load
    ///
    /// # Returns
    /// `Ok(())` on success, `Err` if the maximum number of laws would be exceeded.
    ///
    /// # Security
    ///
    /// Enforces [`config::MAX_LOADED_LAWS`] to prevent memory exhaustion.
    pub fn load_law(&mut self, law: ArticleBasedLaw) -> Result<()> {
        self.load_law_with_warnings(law).map(drop)
    }

    /// Load a law as [`Self::load_law`] does, and give what the type check
    /// warns about in it: the findings that do not refuse it (RFC-055, rules
    /// U2 and P2), held against the loaded set with the law standing in for
    /// its own id. Loading logs them; an editor shows them where the author
    /// can act on them, without checking the law a second time.
    ///
    /// # Errors
    ///
    /// As [`Self::load_law`]: a load check or the type check refuses the
    /// law, or the maximum number of laws would be exceeded.
    pub fn load_law_with_warnings(
        &mut self,
        law: ArticleBasedLaw,
    ) -> Result<Vec<crate::typecheck::Finding>> {
        if let Some(refusal) = crate::load_check::load_refusals(&law).into_iter().next() {
            return Err(refusal);
        }
        // Its message names full names from the regelwerken loaded so far,
        // so it runs here and not in `load_refusals`.
        self.reject_short_names_not_declared(&law)?;

        // RFC-036/RFC-037: hold the law to its own declarations before it can
        // run, so the editor sees the same findings as `just validate`. The
        // cross-law rule (N5) is checked against the laws already loaded, with
        // this law standing in for its own id.
        let lookup = |id: &str| {
            if id == law.id {
                Some(&law)
            } else {
                self.get_law(id)
            }
        };
        // RFC-062: a full name of another regelwerk resolves in the version
        // of that regelwerk in force on the day this one takes effect, as far
        // as it is loaded.
        let in_force_from = law.valid_from.as_deref().and_then(|d| parse_date(d).ok());
        let named = |id: &str| {
            if id == law.id {
                Some(&law)
            } else {
                self.get_law_for_date(id, in_force_from)
            }
        };
        self.reject_full_names_not_declared(&law, &named)?;
        // A warning (RFC-055, rules U2 and P2) does not refuse the law. It
        // is logged below, once the law is in.
        let (findings, reported): (Vec<_>, Vec<_>) = crate::typecheck::check_law(&law, &lookup)
            .into_iter()
            .partition(crate::typecheck::Finding::refuses);
        if !findings.is_empty() {
            return Err(EngineError::TypeCheck {
                law_id: law.id.clone(),
                findings,
            });
        }

        // Schema v0.8.16: the steps of a reduction on v0.8.16 or later fit
        // the laws they name, as far as those are loaded; a reduction on
        // v0.8.15 or earlier is checked only when it plays. Only a reduction
        // is refused for this:
        // a law that arrives later always loads, whatever a reduction loaded
        // before it expects of it, and the play holds that reduction to the
        // law in force on the calculation date.
        crate::load_check::check_projection_wiring(&law, &lookup)
            .map_err(|why| EngineError::LoadError(format!("law '{}' {why}", law.id)))?;
        // Schema v0.8.27: a fact required by reference is declared where it
        // points, as far as that regulation is loaded (RFC-061).
        let parts: Vec<_> = crate::load_check::sections(&law).collect();
        crate::load_check::check_required_fact_references(&law, &parts, &lookup)?;

        // RFC-037: the loaded set is well-typed whatever the order the laws
        // arrived in. A law already loaded that reads this one (an input with
        // `source.regulation`, or an `implements` of one of its terms) could
        // not be held against it before; it is checked again now, and a
        // finding refuses this law and names the consumer. What the checker
        // only reports about a consumer is logged below when this law is
        // what brought it out, so a set of laws gets the same warnings in
        // whatever order it loads. A regelwerk already loaded that names a
        // kind, a variant or an article of this one in full is held to it
        // now as well (RFC-062).
        let (consumer_findings, consumer_reports) = self.recheck_consumers(&law)?;
        if !consumer_findings.is_empty() {
            return Err(EngineError::TypeCheck {
                law_id: law.id.clone(),
                findings: consumer_findings,
            });
        }

        // RFC-007, RFC-058: a coupling between a hook and its host that
        // cannot work as written is no refusal (a caller may still pass the
        // value, a host may load later), so it is logged here and listed by
        // [`Self::hook_coupling_warnings`].
        let law_id = law.id.clone();
        self.insert_law(law)?;
        for finding in &reported {
            tracing::warn!(law_id = %law_id, "type check: {finding}");
        }
        for finding in consumer_reports {
            tracing::warn!(law_id = %finding.law_id, "type check: {finding}");
        }
        for warning in self.hook_coupling_warnings_touching(Some(&law_id)) {
            tracing::warn!(law_id = %law_id, "{warning}");
        }
        Ok(reported)
    }

    /// The type check of every loaded law that reads `law`, held against
    /// the loaded set with `law` in it: the findings that refuse, and the
    /// ones only reported that the consumer did not have before `law`
    /// arrived. Those it had already were logged when it loaded.
    ///
    /// # Errors
    ///
    /// When a loaded regelwerk names a kind, a variant or an article of
    /// `law` in full that `law` does not have, in the version of `law` in
    /// force on that regelwerk's `valid_from` (RFC-062): the error names
    /// the regelwerk and the name, so whether a typo is found does not
    /// depend on the order the two load in.
    fn recheck_consumers(
        &self,
        law: &ArticleBasedLaw,
    ) -> Result<(
        Vec<crate::typecheck::Finding>,
        Vec<crate::typecheck::Finding>,
    )> {
        for consumer in self.all_law_versions().filter(|c| c.id != law.id) {
            let on = consumer
                .valid_from
                .as_deref()
                .and_then(|d| parse_date(d).ok());
            let in_force = self.in_force_with(law, on);
            let named = |id: &str| (id == law.id).then_some(in_force).flatten();
            self.reject_full_names_not_declared(consumer, &named)
                .map_err(|e| {
                    EngineError::LoadError(format!("law '{}' cannot load: {e}", law.id))
                })?;
        }
        let with = |id: &str| {
            if id == law.id {
                Some(law)
            } else {
                self.get_law(id)
            }
        };
        let without = |id: &str| self.get_law(id);
        let mut refusing = Vec::new();
        let mut reported = Vec::new();
        for consumer in self
            .all_law_versions()
            .filter(|consumer| consumer.id != law.id && references_law(consumer, &law.id))
        {
            let (refuses, reports): (Vec<_>, Vec<_>) = crate::typecheck::check_law(consumer, &with)
                .into_iter()
                .partition(crate::typecheck::Finding::refuses);
            refusing.extend(refuses);
            if !reports.is_empty() {
                let before = crate::typecheck::check_law(consumer, &without);
                reported.extend(
                    reports
                        .into_iter()
                        .filter(|report| !before.contains(report)),
                );
            }
        }
        Ok((refusing, reported))
    }

    /// The version of the regelwerk of `law` in force on `on` once `law` is
    /// loaded beside the versions loaded already: `law` itself when it
    /// starts later than the loaded version in force then, or replaces it,
    /// or no date is given. `None` when no version is in force on `on`.
    fn in_force_with<'l>(
        &'l self,
        law: &'l ArticleBasedLaw,
        on: Option<NaiveDate>,
    ) -> Option<&'l ArticleBasedLaw> {
        let start = |l: &ArticleBasedLaw| l.valid_from.as_deref().and_then(|d| parse_date(d).ok());
        let loaded = self.get_law_for_date(&law.id, on);
        let law_applies = match (on, start(law)) {
            (None, _) => true,
            (Some(on), Some(from)) => from <= on,
            (Some(_), None) => false,
        };
        match loaded {
            Some(loaded) if !law_applies || start(loaded) > start(law) => Some(loaded),
            _ if law_applies => Some(law),
            other => other,
        }
    }

    /// The couplings between the hooks and their hosts in the loaded set
    /// that cannot work as written: a `pre_actions` hook that reads an
    /// output of its host, an input of a hook that reads an output its own
    /// law lacks, and a filling of an open term of a hook for a host
    /// (`implements.host`) the hook never reaches, or that asks for a
    /// required parameter the host does not hand the hook. The newest
    /// version of each law counts, as for the hooks index. A warning does not
    /// stop a law from loading.
    pub fn hook_coupling_warnings(&self) -> Vec<crate::HookCouplingWarning> {
        self.hook_coupling_warnings_touching(None)
    }

    fn hook_coupling_warnings_touching(
        &self,
        touching: Option<&str>,
    ) -> Vec<crate::HookCouplingWarning> {
        let mut laws: Vec<&ArticleBasedLaw> = self
            .law_versions
            .values()
            .filter_map(|versions| versions.first())
            .collect();
        // The order matters only for the listing; a load logs what it finds.
        if touching.is_none() {
            laws.sort_by(|a, b| a.id.cmp(&b.id));
        }
        crate::load_check::hook_coupling_warnings_touching(&laws, touching)
    }

    /// [`Self::load_law`] without the type check: the run-time boundary checks
    /// of RFC-036 stay in place as defence in depth for what a well-typed set
    /// can no longer reach, and their tests need a set the loader would
    /// refuse.
    #[cfg(test)]
    pub(crate) fn load_law_unchecked(&mut self, yaml: &str) -> Result<String> {
        let law = ArticleBasedLaw::from_yaml_str(yaml)?;
        let law_id = law.id.clone();
        self.insert_law(law)?;
        Ok(law_id)
    }

    /// Put a checked law into the version list and the indexes.
    fn insert_law(&mut self, law: ArticleBasedLaw) -> Result<()> {
        let law_id = law.id.clone();
        let valid_from = law.valid_from.clone();

        // Count total laws across all versions
        let total_laws: usize = self.law_versions.values().map(|v| v.len()).sum();

        // Check if we're replacing an existing version (which doesn't increase count)
        let is_replacement = self
            .law_versions
            .get(&law_id)
            .is_some_and(|versions| versions.iter().any(|v| v.valid_from == valid_from));

        // Enforce law count limit (applies to all new versions, not just new law IDs)
        if !is_replacement && total_laws >= config::MAX_LOADED_LAWS {
            tracing::warn!(
                current = total_laws,
                max = config::MAX_LOADED_LAWS,
                law_id = %law_id,
                "Maximum law count exceeded"
            );
            return Err(EngineError::LoadError(format!(
                "Maximum number of laws exceeded ({} laws)",
                config::MAX_LOADED_LAWS
            )));
        }

        // Get or create the version list for this law ID
        let versions = self.law_versions.entry(law_id.clone()).or_default();

        // Check if we're replacing an existing version (same valid_from)
        let existing_idx = versions.iter().position(|v| v.valid_from == valid_from);
        if let Some(idx) = existing_idx {
            tracing::debug!(law_id = %law_id, valid_from = ?valid_from, "Replacing existing version");
            versions[idx] = law;
        } else {
            tracing::debug!(law_id = %law_id, valid_from = ?valid_from, "Adding new version");
            versions.push(law);
        }

        // Sort versions by valid_from date (newest first)
        // Use sort_by_cached_key to parse dates once instead of per-comparison
        versions.sort_by_cached_key(|v| {
            std::cmp::Reverse(v.valid_from.as_ref().and_then(|s| parse_date(s).ok()))
        });

        // Rebuild indexes using the most recent version
        self.rebuild_indexes_for_law(&law_id);

        let total_laws: usize = self.law_versions.values().map(|v| v.len()).sum();
        tracing::debug!(law_id = %law_id, total = total_laws, "Law loaded");
        Ok(())
    }

    /// Refuse a law whose `valid_from` or `valid_to` cannot be read.
    pub(crate) fn check_valid_dates(law: &ArticleBasedLaw) -> Result<()> {
        let law_id = &law.id;
        // RFC-019: valid_to is static version-selection metadata. An unparseable
        // value (e.g. the format-valid but calendar-invalid '2023-02-30') would
        // silently skip the expiry check in select_in and keep an ended law in
        // force forever - reject it at load time instead. valid_from keeps its
        // lenient behaviour (it may be a '#'-reference per RFC-001).
        if let Some(valid_to) = &law.valid_to {
            parse_date(valid_to).map_err(|_| {
                EngineError::LoadError(format!(
                    "law '{law_id}': valid_to '{valid_to}' is not a valid date (expected YYYY-MM-DD)"
                ))
            })?;
        }

        // Same reasoning for the lower bound, with the one form the schema
        // allows besides a date: a `#`-reference (RFC-001). Anything else is a
        // typo, and a typo here reads in `select_in` as "this version has no
        // start date", which puts it in force on every date there is.
        if let Some(valid_from) = &law.valid_from
            && !is_internal_reference(valid_from)
            && parse_date(valid_from).is_err()
        {
            return Err(EngineError::LoadError(format!(
                "law '{law_id}': valid_from '{valid_from}' is neither a valid date \
                     (YYYY-MM-DD) nor an internal reference (#...)"
            )));
        }
        Ok(())
    }

    /// Refuse a hook that does not say which legal character or which kind of
    /// submission it applies to, that says both, or that narrows itself with
    /// a field of the other kind (RFC-045).
    ///
    /// The hooks index is keyed by (hook_point, legal_character) or, for a
    /// hook on a submission, by (hook_point, kind), so a hook without either
    /// has no key. Dropping it while loading the rest of the law is
    /// the worst of the three options: the article declares that it fires on an
    /// event, the engine keeps that article, and the hook never fires — a
    /// motiveringsplicht or a bezwaartermijn that quietly does not happen.
    ///
    /// Reading it as "applies to every legal character" is the other tempting
    /// option, and it is guesswork: since schema v0.7.0 `applies_to` requires
    /// `legal_character` (or, since v0.8.0, `submission`), so nothing in the
    /// corpus says what an absent one would mean. The model is more
    /// permissive than the schema, which is exactly why this check exists
    /// here. Like the unknown `delegation_type`
    /// in [`Self::matches_delegation`], it is a safety net a schema-conformant
    /// corpus never trips.
    pub(crate) fn check_hook_filters(law: &ArticleBasedLaw, articles: &[Article]) -> Result<()> {
        // From schema v0.10.0 every hook names its act (RFC-062). A regelwerk
        // that declares no version is read as one written before it: until
        // the corpus moves, that is how most of it and the fixtures load.
        let act_required = law.derives_roles();
        for article in articles {
            let Some(hooks) = article.get_hooks() else {
                continue;
            };
            for decl in hooks {
                if let Some(problem) = hook_act::filter_problem(&decl.applies_to, act_required) {
                    return Err(EngineError::refused_at(
                        &article.number,
                        Place::Article,
                        format!("law '{}' article {}: {problem}", law.id, article.number),
                    ));
                }
            }
        }
        Ok(())
    }

    /// Load a law from YAML string.
    ///
    /// # Arguments
    /// * `yaml` - YAML content of the law
    ///
    /// # Returns
    /// The law ID on success.
    ///
    /// # Errors
    ///
    /// Returns error if:
    /// - YAML parsing fails
    /// - Maximum number of laws would be exceeded
    pub fn load_from_yaml(&mut self, yaml: &str) -> Result<String> {
        let law = ArticleBasedLaw::from_yaml_str(yaml)?;
        let law_id = law.id.clone();
        self.load_law(law)?;
        Ok(law_id)
    }

    /// Get a law by ID (returns the most recent version).
    ///
    /// This is a convenience method that returns the most recent version.
    /// For version-aware lookups, use [`Self::get_law_for_date`].
    pub fn get_law(&self, law_id: &str) -> Option<&ArticleBasedLaw> {
        self.law_versions
            .get(law_id)
            .and_then(|versions| versions.first())
    }

    /// Get a law by ID for a specific reference date.
    ///
    /// Selects the appropriate version based on the reference date:
    /// - Versions where `valid_from <= reference_date` are considered valid
    /// - The version with the most recent `valid_from` among valid versions is returned
    /// - If `reference_date` is None, returns the most recent version
    ///
    /// # Arguments
    /// * `law_id` - The law identifier
    /// * `reference_date` - Optional date to select the appropriate version
    ///
    /// # Returns
    /// Reference to the selected version, or None if no valid version exists.
    pub fn get_law_for_date(
        &self,
        law_id: &str,
        reference_date: Option<NaiveDate>,
    ) -> Option<&ArticleBasedLaw> {
        let versions = self.law_versions.get(law_id)?;

        match reference_date {
            None => versions.first(), // Return most recent
            Some(ref_date) => self.select_version_for_date(versions, ref_date),
        }
    }

    /// Like [`Self::get_law_for_date`], but reports *why* selection failed.
    ///
    /// On failure returns a [`SelectionReason`] so callers can produce an honest
    /// diagnostic (RFC-019 §3) without inventing a legal verdict. A required
    /// `reference_date` is taken: the "no date → latest version" shortcut of
    /// [`Self::get_law_for_date`] does not apply here.
    pub fn get_law_for_date_result(
        &self,
        law_id: &str,
        reference_date: NaiveDate,
    ) -> std::result::Result<&ArticleBasedLaw, SelectionReason> {
        let versions = self
            .law_versions
            .get(law_id)
            .ok_or(SelectionReason::NotFound)?;
        Self::select_in(versions, reference_date)
    }

    /// Version-aware lookup reporting *why* selection failed, tolerating an
    /// absent reference date.
    ///
    /// With `Some(date)` this is [`Self::get_law_for_date_result`]; with `None`
    /// it keeps the "no date → latest version" behaviour of
    /// [`Self::get_law_for_date`], failing only when the law id is unknown.
    ///
    /// NOTE: `None` deliberately means "latest version regardless of validity
    /// window" - the `valid_to` upper bound is NOT applied, so an ended law's
    /// final version is returned. Execution paths always pass `Some(date)`
    /// (malformed calculation dates are rejected up front); only pass `None`
    /// for display/listing-style lookups. Revisit when RFC-020 threads
    /// `as_of` dates through every resolution.
    pub fn get_law_for_date_reported(
        &self,
        law_id: &str,
        reference_date: Option<NaiveDate>,
    ) -> std::result::Result<&ArticleBasedLaw, SelectionReason> {
        match reference_date {
            Some(date) => self.get_law_for_date_result(law_id, date),
            None => self
                .law_versions
                .get(law_id)
                .and_then(|versions| versions.first())
                .ok_or(SelectionReason::NotFound),
        }
    }

    /// Select the appropriate version for a reference date.
    ///
    /// # Selection Logic
    /// 1. Among versions with `valid_from <= reference_date`, take the most recent
    ///    (`valid_from`-less versions match any date). Versions are sorted newest-first.
    /// 2. If that version has a `valid_to` and `reference_date > valid_to`, the law is
    ///    no longer in force → return `None`. Do **not** fall through to an older
    ///    version: a repealed law does not resurrect a prior version (RFC-019 §2).
    fn select_version_for_date<'a>(
        &self,
        versions: &'a [ArticleBasedLaw],
        reference_date: NaiveDate,
    ) -> Option<&'a ArticleBasedLaw> {
        Self::select_in(versions, reference_date).ok()
    }

    /// Shared selection core over a version slice (sorted newest-first), reporting
    /// the reason on failure. See [`Self::select_version_for_date`] for the rule.
    fn select_in(
        versions: &[ArticleBasedLaw],
        reference_date: NaiveDate,
    ) -> std::result::Result<&ArticleBasedLaw, SelectionReason> {
        // Walk newest-first and take the first version that can be the answer.
        //
        // A version whose commencement date the engine cannot read is not a
        // version without a lower bound. `load_law` has already refused a
        // malformed date, so what reaches this point is a `#`-reference
        // (RFC-001): the law says its commencement is fixed elsewhere, and the
        // engine does not resolve that. Treating it as "no start date" put such
        // a version in force on every date there is, including dates before it
        // existed. Reaching one here means no younger version applied and this
        // one cannot be ruled in or out, so the honest answer is that we do not
        // know. Versions sort with the unparseable ones last, so a `#`-reference
        // on some old version never blocks a date a real version covers.
        let mut candidate = None;
        for version in versions {
            match version.valid_from.as_deref() {
                Some(raw) if is_internal_reference(raw) => {
                    return Err(SelectionReason::UndeterminedStart(raw.to_string()));
                }
                Some(raw) => {
                    // Unparseable dates are refused at load; treat a stray one
                    // as unreadable rather than as no lower bound.
                    let Ok(valid_from) = parse_date(raw) else {
                        return Err(SelectionReason::UnreadableStart(raw.to_string()));
                    };
                    if valid_from <= reference_date {
                        candidate = Some(version);
                        break;
                    }
                }
                None => {
                    candidate = Some(version);
                    break;
                }
            }
        }
        let candidate = candidate.ok_or(SelectionReason::NotYetInForce)?;

        // Upper bound (inclusive): in force iff reference_date <= valid_to.
        if let Some(valid_to) = candidate.valid_to.as_ref().and_then(|s| parse_date(s).ok())
            && reference_date > valid_to
        {
            return Err(SelectionReason::EndedOn(valid_to));
        }
        Ok(candidate)
    }

    /// Get an article by law ID and output name.
    ///
    /// # Arguments
    /// * `law_id` - The law identifier
    /// * `output` - The output name to find
    /// * `reference_date` - Optional date to select the appropriate law version
    ///
    /// # Returns
    /// Reference to the article if found.
    pub fn get_article_by_output(
        &self,
        law_id: &str,
        output: &str,
        reference_date: Option<NaiveDate>,
    ) -> Option<&Article> {
        let law = self.get_law_for_date(law_id, reference_date)?;
        // Try indexed lookup first (O(1)), fall back to linear scan
        let index_key = format!("{}\0{}", law_id, output);
        if let Some(article_number) = self.output_index.get(&index_key)
            && let Some(article) = law.find_article_by_number(article_number)
        {
            // Verify the article in this version actually has the output
            if article.has_output(output) {
                return Some(article);
            }
        }
        // Fallback: linear scan (handles version-specific differences)
        law.find_article_by_output(output)
    }

    /// Whether two scoped laws hold for the same territory: both carry scope
    /// fields, and the same ones with the same values. Two national laws do
    /// not count; for them `matches_scope` already holds.
    fn shares_territory(a: &ArticleBasedLaw, b: &ArticleBasedLaw) -> bool {
        let fields = |law: &ArticleBasedLaw| {
            (
                law.gemeente_code.clone(),
                law.provincie_code.clone(),
                law.waterschap_code.clone(),
            )
        };
        let territory = fields(a);
        territory != (None, None, None) && territory == fields(b)
    }

    /// Find all implementations of an open term, resolved by priority.
    ///
    /// Check if a law's scope fields match the execution scope.
    ///
    /// Scope fields are law-level metadata that limit territorial applicability
    /// (e.g., `gemeente_code`, `waterschap_code`). A law with no scope fields
    /// is considered national and always matches. A law with scope fields only
    /// matches if every scope field has a matching value in the execution scope.
    fn matches_scope(law: &ArticleBasedLaw, scope: &HashMap<String, Value>) -> bool {
        if let Some(ref law_gemeente) = law.gemeente_code {
            let scope_value = scope.get("gemeente_code").and_then(|v| match v {
                Value::String(s) => Some(s.as_str()),
                _ => None,
            });
            match scope_value {
                Some(sg) if sg == law_gemeente => {}
                _ => return false,
            }
        }
        if let Some(ref law_provincie) = law.provincie_code {
            let scope_value = scope.get("provincie_code").and_then(|v| match v {
                Value::String(s) => Some(s.as_str()),
                _ => None,
            });
            match scope_value {
                Some(sp) if sp == law_provincie => {}
                _ => return false,
            }
        }
        if let Some(ref law_waterschap) = law.waterschap_code {
            let scope_value = scope.get("waterschap_code").and_then(|v| match v {
                Value::String(s) => Some(s.as_str()),
                _ => None,
            });
            match scope_value {
                Some(sw) if sw == law_waterschap => {}
                _ => return false,
            }
        }
        true
    }

    /// Whether `law` may fill an open term that requires `delegation_type`.
    ///
    /// Delegation is a question of competence, not of precedence: an article
    /// that reserves a term for a ministeriële regeling has not authorised a
    /// beleidsregel to fill it, and a beleidsregel that does so anyway is not a
    /// weaker implementation but no implementation at all. So the gate sits
    /// *before* [`priority::resolve_candidate`], which ranks implementations
    /// that are all competent.
    ///
    /// A mismatching layer is skipped rather than fatal, so that a competent
    /// candidate lower in the ranking can still win and so that "no
    /// implementation found" — which the caller handles via the open term's
    /// `default` or its `required` flag — stays reachable. Skipping is not the
    /// same as staying silent: unlike [`Self::matches_scope`], which rejects a
    /// regulation from another municipality because it simply does not apply to
    /// this case, a wrong layer is a defect in the corpus. Someone wrote a
    /// regulation that arrogates what the law does not delegate. The refusal is
    /// therefore reported back to the caller as a [`DelegationRefusal`], which
    /// records it in the trace and on the receipt.
    ///
    /// A `delegation_type` that names no known regulatory layer is a different
    /// matter and is an error. Comparing an unknown string against every layer
    /// would silently reject every candidate, so the engine would answer "no
    /// implementation" to a question it did not understand. That is the same
    /// reason `compare_law_priority` errors on an unresolvable collision rather
    /// than guessing.
    ///
    /// Since v0.7.0 the schema declares `delegation_type` as an enum of the
    /// thirteen layers, so a typo is caught when the file is written. That does
    /// not make this check dead: the schema binds only v0.7.0 files, older
    /// versions arrive unvalidated, and the engine loads YAML without running
    /// the schema over it. The error stays as a safety net that a
    /// schema-conformant corpus never trips.
    fn matches_delegation(
        law: &ArticleBasedLaw,
        declaring_law_id: &str,
        open_term_id: &str,
        delegation_type: &str,
    ) -> Result<bool> {
        if RegulatoryLayer::from_yaml_str(delegation_type).is_none() {
            return Err(EngineError::ResolutionError(format!(
                "Open term '{open_term_id}' on {declaring_law_id} declares delegation_type \
                 '{delegation_type}', which is not a known regulatory layer"
            )));
        }
        Ok(law.regulatory_layer.as_str() == delegation_type)
    }

    /// Looks up the implements index for regulations that declare they fill
    /// the given open term. Optionally filters by temporal validity.
    ///
    /// Returns the competent candidates sorted by priority (winner first),
    /// together with every candidate refused by the delegation gate and every
    /// candidate that has no version in force on the reference date. A
    /// filling that names the article a hook fires on (`host`) is no
    /// candidate here: it applies only under that hook
    /// ([`Self::find_hook_implementations`]).
    ///
    /// The open term is passed in by the caller rather than looked up again
    /// here. A second, independent lookup of the declaring law, article and
    /// term would fail open: for an older version of the declaring law the
    /// article may carry another number, or the term may not exist yet, and
    /// every one of those misses would read as "this law demands no particular
    /// layer" — opening the gate for the very case the gate exists for.
    ///
    /// # Arguments
    /// * `law_id` - The law that declares the open term
    /// * `article` - The article number that declares the open term
    /// * `open_term` - The open term as declared by that article
    /// * `reference_date` - Optional date to filter by temporal validity
    ///
    /// # Errors
    ///
    /// When the open term declares a `delegation_type` that is no known
    /// regulatory layer, or priority resolution cannot rank the candidates.
    pub fn find_implementations(
        &self,
        law_id: &str,
        article: &str,
        open_term: &OpenTerm,
        reference_date: Option<NaiveDate>,
        scope: &HashMap<String, Value>,
    ) -> Result<ImplementationLookup<'_>> {
        let term = TermRef {
            law_id,
            article,
            open_term,
            reference_date,
        };
        self.lookup_implementations(&term, scope, None)
    }

    /// The implementations of an open term of an article that fires as a hook
    /// on the article `firing` names (RFC-058).
    ///
    /// Those that name that article as their host come first: they apply to
    /// this firing alone, may come from any regulation, and are checked
    /// against the scope of that article. The law of the host needs no scope
    /// check, as the declaring law needs none, and neither does a regulation
    /// of the host's territory. Then come those that name no host, as
    /// [`Self::find_implementations`] finds them with `scope`, the parameters
    /// of the article whose term they fill. A filling that names another
    /// article is no candidate and leaves no record: it was never offered for
    /// this firing. The delegation gate and the version filter apply to
    /// both. [`ImplementationLookup::names_the_host`] tells the two apart.
    ///
    /// # Errors
    ///
    /// As [`Self::find_implementations`].
    pub fn find_hook_implementations(
        &self,
        law_id: &str,
        article: &str,
        open_term: &OpenTerm,
        reference_date: Option<NaiveDate>,
        scope: &HashMap<String, Value>,
        firing: HookFiring<'_>,
    ) -> Result<ImplementationLookup<'_>> {
        let term = TermRef {
            law_id,
            article,
            open_term,
            reference_date,
        };
        self.lookup_implementations(&term, scope, Some(firing))
    }

    /// [`Self::find_implementations`], or under a hook
    /// [`Self::find_hook_implementations`]: the fillings that name the host,
    /// ranked among themselves, before those that name none.
    ///
    /// Each implementing article is offered once. Which group it falls in is
    /// read from the version in force on the date, not from the index, which
    /// spans the versions: a host added or dropped in another version does
    /// not move a filling that is in force today, and a filling only another
    /// version declares does not apply today.
    fn lookup_implementations(
        &self,
        term: &TermRef<'_>,
        scope: &HashMap<String, Value>,
        firing: Option<HookFiring<'_>>,
    ) -> Result<ImplementationLookup<'_>> {
        let key = (
            term.law_id.to_string(),
            term.article.to_string(),
            term.open_term.id.clone(),
        );
        let Some(entries) = self.implements_index.get(&key) else {
            return Ok(ImplementationLookup::default());
        };

        tracing::debug!(
            law_id = %term.law_id,
            article = %term.article,
            open_term_id = %term.open_term.id,
            candidates = entries.len(),
            "Finding implementations for open term"
        );

        let mut lookup = ImplementationLookup::default();
        let mut for_the_host = Vec::new();
        let mut in_general = Vec::new();
        let mut seen: Vec<&LawArticleRef> = Vec::new();
        for entry in entries {
            let implementer = &entry.implementer;
            if seen.contains(&implementer) {
                continue;
            }
            seen.push(implementer);
            let offer = Offer {
                implementer,
                entries,
                scope,
                firing,
            };
            match self.offered_candidate(term, &offer, &mut lookup)? {
                Some((Group::NamesTheHost, filling)) => for_the_host.push(filling),
                Some((Group::NamesNone, filling)) => in_general.push(filling),
                None => {}
            }
        }
        let for_the_host = Self::ranked(for_the_host)?;
        let in_general = Self::ranked(in_general)?;
        lookup.naming_the_host = for_the_host.len();
        lookup.implementations = for_the_host.into_iter().chain(in_general).collect();
        Ok(lookup)
    }

    /// The fillings in the order of priority resolution, winner first.
    fn ranked<'s>(
        mut fillings: Vec<(&'s ArticleBasedLaw, &'s Article)>,
    ) -> Result<Vec<(&'s ArticleBasedLaw, &'s Article)>> {
        let candidates: Vec<Candidate> = fillings
            .iter()
            .map(|(law, article)| Candidate {
                law,
                article_number: article.number.clone(),
            })
            .collect();
        if let Some((winner_law, reason)) = priority::resolve_candidate(&candidates)? {
            tracing::debug!(
                winner = %winner_law.id,
                reason = %reason,
                "Open term implementation resolved"
            );
            // Put winner first, then the rest
            let winner_idx = fillings.iter().position(|(law, _)| law.id == winner_law.id);
            if let Some(idx) = winner_idx
                && idx != 0
            {
                fillings.swap(0, idx);
            }
        }
        Ok(fillings)
    }

    /// The implementing article of `offer`, in the version in force on the
    /// date, with the group it falls in for this lookup; `None` when it does
    /// not fill the term here. A candidate the delegation gate refuses goes
    /// into `lookup` as a [`DelegationRefusal`], and one whose law has no
    /// version on the date as a [`DeclarationNotInForce`]. A filling the
    /// version in force does not declare (its article lapsed or was
    /// renumbered, or the article fills the term not at all or only for
    /// another host) does not exist on this date and is dropped without a
    /// record, as a hook its version drops does not fire. A candidate whose
    /// scope does not match is dropped without a record too, unless it is
    /// the declaring law, the law of the host (for a filling that names the
    /// host) or a regulation of the territory of either.
    fn offered_candidate<'s>(
        &'s self,
        term: &TermRef<'_>,
        offer: &Offer<'_>,
        lookup: &mut ImplementationLookup<'s>,
    ) -> Result<Option<(Group, (&'s ArticleBasedLaw, &'s Article))>> {
        let TermRef {
            law_id,
            article,
            open_term,
            reference_date,
        } = *term;
        let open_term_id = open_term.id.as_str();
        let entry = offer.implementer;
        let names_the_firing = |host: &LawArticleRef| {
            offer.firing.is_some_and(|firing| {
                host.law_id == firing.law && host.article_number == firing.article
            })
        };
        // Whether the index offers this article here at all. Only then is a
        // law without a version on the date worth a record.
        let indexed_here = offer
            .entries
            .iter()
            .filter(|e| e.implementer == *entry)
            .any(|e| e.host.as_ref().is_none_or(&names_the_firing));

        // Version filter. A regulation that is not in force on this date
        // cannot fill the term, but its disappearance would be silent: the
        // caller sees zero candidates and reports "no implementation, using
        // the default" — the same sentence it prints when nobody ever wrote
        // one. Whether the filling applies is then not established, so the
        // record goes through the lookup to trace and receipt, not to the
        // log alone.
        let law = match self.get_law_for_date_reported(&entry.law_id, reference_date) {
            Ok(law) => law,
            Err(reason) => {
                tracing::debug!(
                    candidate = %entry.law_id,
                    reason = %reason.describe(),
                    "Skipping: no version of this candidate is in force on the reference date"
                );
                if indexed_here {
                    lookup.not_in_force.push(DeclarationNotInForce {
                        kind: DeclarationKind::Implementation,
                        law_id: entry.law_id.clone(),
                        article: entry.article_number.clone(),
                        subject: format!(
                            "open term '{open_term_id}' of {law_id} article {article}"
                        ),
                        reason: reason.describe(),
                    });
                }
                return Ok(None);
            }
        };

        // The index spans the versions, so it also offers what another
        // version declares. What the version in force does not declare, under
        // this number and for this host, does not exist on this date: no
        // record, as `still_declared` drops a hook in the service.
        let Some(art) = law
            .articles
            .iter()
            .find(|a| a.number == entry.article_number)
        else {
            return Ok(None);
        };
        let declarations = Self::declared_hosts(term, art);
        let names_the_host = declarations.iter().flatten().any(names_the_firing);
        let names_none = declarations.iter().any(Option::is_none);
        if !names_the_host && !names_none {
            return Ok(None);
        }

        let group = self.group_in_scope(term, offer, law, names_the_host, names_none);
        let Some(group) = group else {
            tracing::debug!(
                candidate = %entry.law_id,
                "Skipping: scope fields do not match execution parameters"
            );
            return Ok(None);
        };

        // Delegation gate: a layer the declaring article did not authorise
        // is not a weaker candidate but no candidate at all.
        if let Some(expected) = open_term.delegation_type.as_deref()
            && !Self::matches_delegation(law, law_id, open_term_id, expected)?
        {
            tracing::debug!(
                candidate = %entry.law_id,
                candidate_layer = %law.regulatory_layer.as_str(),
                delegation_type = %expected,
                "Skipping: regulatory_layer is not the layer the open term delegates to"
            );
            lookup.refusals.push(DelegationRefusal {
                declaring_law: law_id.to_string(),
                declaring_article: article.to_string(),
                open_term: open_term_id.to_string(),
                required_layer: expected.to_string(),
                refused_law: law.id.clone(),
                refused_article: entry.article_number.clone(),
                refused_layer: law.regulatory_layer.as_str().to_string(),
            });
            return Ok(None);
        }

        Ok(Some((group, (law, art))))
    }

    /// The hosts the version in force of `art` declares for the term, `None`
    /// for a filling without a host. Empty when that version fills the term
    /// not at all: then another version does, and on this date it is no
    /// candidate, as a hook a later version drops no longer fires.
    fn declared_hosts(term: &TermRef<'_>, art: &Article) -> Vec<Option<LawArticleRef>> {
        art.get_implements()
            .into_iter()
            .flatten()
            .filter(|d| {
                d.law == term.law_id
                    && d.article == term.article
                    && d.open_term == term.open_term.id
            })
            .map(|d| {
                d.host.as_ref().map(|host| LawArticleRef {
                    law_id: host.law.clone(),
                    article_number: host.article.clone(),
                })
            })
            .collect()
    }

    /// The group `law` falls in for this lookup, given whether it fills the
    /// term for this host and whether it fills it without a host; `None`
    /// when its scope admits neither.
    ///
    /// Scope filtering: check all scope fields on the candidate law against
    /// the execution parameters. A scoped regulation (e.g., with gemeente_code
    /// or provincie_code) only matches when the execution scope contains the
    /// same value. Unscoped regulations (national) always match. The
    /// regulation that declares the term matches too: the scope picks which
    /// regulation applies to a case, and that one already does. So does a
    /// regulation scoped to the same territory as the one that declares the
    /// term, such as the college's nadere regels under a verordening of the
    /// same municipality. A filling that names the host is checked against
    /// the host's scope, and a regulation of the host's territory matches too
    /// (RFC-058). An article that fills the term both for this host and
    /// without one falls back to the latter when the host's scope does not
    /// admit it.
    fn group_in_scope(
        &self,
        term: &TermRef<'_>,
        offer: &Offer<'_>,
        law: &ArticleBasedLaw,
        names_the_host: bool,
        names_none: bool,
    ) -> Option<Group> {
        let declarer = self.get_law_for_date(term.law_id, term.reference_date);
        let of_the_declarer = law.id == term.law_id
            || declarer.is_some_and(|declarer| Self::shares_territory(declarer, law));
        let host_group = offer.firing.filter(|_| names_the_host).and_then(|firing| {
            let host = self.get_law_for_date(firing.law, term.reference_date);
            // A scoped host law shares its own territory; an unscoped one
            // matches every scope.
            let of_the_host = host.is_some_and(|host| Self::shares_territory(host, law));
            (of_the_declarer || of_the_host || Self::matches_scope(law, firing.scope))
                .then_some(Group::NamesTheHost)
        });
        host_group.or_else(|| {
            (names_none && (of_the_declarer || Self::matches_scope(law, offer.scope)))
                .then_some(Group::NamesNone)
        })
    }

    /// Get the number of entries in the implements index.
    #[cfg(test)]
    pub fn implements_count(&self) -> usize {
        self.implements_index.values().map(|v| v.len()).sum()
    }

    /// Get the number of entries in the output index.
    ///
    /// This counts the total number of (law_id, output_name) pairs across all laws.
    pub fn output_count(&self) -> usize {
        self.output_index.len()
    }

    /// List all (law_id, output_name) pairs from the output index.
    pub fn list_all_outputs(&self) -> Vec<(&str, &str)> {
        let mut outputs: Vec<(&str, &str)> = self
            .output_index
            .keys()
            .filter_map(|key| key.split_once('\0'))
            .collect();
        outputs.sort();
        outputs
    }

    /// Load all YAML law files from a directory (recursively).
    ///
    /// Scans the given directory for `.yaml` files and loads each one.
    /// Files that fail to parse are logged as warnings and skipped.
    ///
    /// # Arguments
    /// * `dir` - Path to the directory to scan
    ///
    /// # Returns
    /// Number of successfully loaded law files.
    ///
    /// # Errors
    /// Returns error if the directory cannot be read.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn load_from_directory(&mut self, dir: &std::path::Path) -> Result<usize> {
        let mut count = 0;
        self.load_from_directory_recursive(dir, &mut count)?;
        Ok(count)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn load_from_directory_recursive(
        &mut self,
        dir: &std::path::Path,
        count: &mut usize,
    ) -> Result<()> {
        use std::fs;

        let entries = fs::read_dir(dir).map_err(|e| {
            EngineError::LoadError(format!(
                "Failed to read directory '{}': {}",
                dir.display(),
                e
            ))
        })?;

        for entry in entries {
            let entry = entry.map_err(|e| {
                EngineError::LoadError(format!("Failed to read directory entry: {}", e))
            })?;
            let path = entry.path();

            if path.is_dir() {
                self.load_from_directory_recursive(&path, count)?;
            } else if path.extension().and_then(|e| e.to_str()) == Some("yaml") {
                match ArticleBasedLaw::from_yaml_file(&path) {
                    Ok(law) => match self.load_law(law) {
                        Ok(()) => {
                            *count += 1;
                        }
                        Err(e) => {
                            tracing::warn!(
                                path = %path.display(),
                                error = %e,
                                "Failed to register law from file"
                            );
                        }
                    },
                    Err(e) => {
                        tracing::warn!(
                            path = %path.display(),
                            error = %e,
                            "Failed to parse YAML law file"
                        );
                    }
                }
            }
        }

        Ok(())
    }

    /// List all loaded law IDs (unique, not including versions).
    pub fn list_laws(&self) -> Vec<&str> {
        let mut ids: Vec<&str> = self.law_versions.keys().map(|s| s.as_str()).collect();
        ids.sort();
        ids
    }

    /// Get the number of unique law IDs (not counting versions).
    pub fn law_count(&self) -> usize {
        self.law_versions.len()
    }

    /// Get the total number of loaded law versions.
    pub fn version_count(&self) -> usize {
        self.law_versions.values().map(|v| v.len()).sum()
    }

    /// Get the number of versions for a specific law.
    pub fn version_count_for_law(&self, law_id: &str) -> usize {
        self.law_versions.get(law_id).map(|v| v.len()).unwrap_or(0)
    }

    /// Check if a law is loaded (any version).
    pub fn has_law(&self, law_id: &str) -> bool {
        self.law_versions.contains_key(law_id)
    }

    /// Iterate over all loaded law versions (all IDs, all versions).
    pub fn all_law_versions(&self) -> impl Iterator<Item = &ArticleBasedLaw> {
        self.law_versions.values().flat_map(|v| v.iter())
    }

    /// Unload all versions of a law from the resolver.
    ///
    /// Removes all versions of the law and all its indexes.
    ///
    /// # Returns
    /// `true` if the law was removed, `false` if it didn't exist.
    pub fn unload_law(&mut self, law_id: &str) -> bool {
        if self.law_versions.remove(law_id).is_some() {
            self.remove_indexes_for_law(law_id);
            true
        } else {
            false
        }
    }

    /// Unload a specific version of a law.
    ///
    /// # Arguments
    /// * `law_id` - The law identifier
    /// * `valid_from` - The valid_from date of the version to remove
    ///
    /// # Returns
    /// `true` if the version was removed, `false` if it didn't exist.
    pub fn unload_law_version(&mut self, law_id: &str, valid_from: Option<&str>) -> bool {
        let Some(versions) = self.law_versions.get_mut(law_id) else {
            return false;
        };

        let original_len = versions.len();
        versions.retain(|v| v.valid_from.as_deref() != valid_from);

        if versions.len() < original_len {
            if versions.is_empty() {
                self.law_versions.remove(law_id);
                self.remove_indexes_for_law(law_id);
            } else {
                // Rebuild indexes with the new most recent version
                self.rebuild_indexes_for_law(law_id);
            }
            true
        } else {
            false
        }
    }

    /// Rebuild output, implements, hook, override, and procedure indexes for a specific law.
    fn rebuild_indexes_for_law(&mut self, law_id: &str) {
        self.remove_indexes_for_law(law_id);

        // The output index comes from the most recent version.
        // Access law_versions directly to avoid borrowing self through get_law().
        if let Some(versions) = self.law_versions.get(law_id)
            && let Some(law) = versions.first()
        {
            for article in &law.articles {
                // Output index
                if let Some(exec) = article.get_execution_spec()
                    && let Some(outputs) = &exec.output
                {
                    for output in outputs {
                        self.output_index.insert(
                            format!("{}\0{}", law_id, output.name),
                            article.number.clone(),
                        );
                    }
                }
            }
        }
        self.index_declarations_of_every_version(law_id);
    }

    /// File the hooks, overrides, fillings of open terms (`implements`) and
    /// procedures every version of `law_id` declares. Unlike the output index
    /// these span the versions: a declaration that a later version no longer
    /// makes still applies on a date its own version is in force on, and one
    /// a later version adds does not apply before it. Whether the version in
    /// force on the date makes the declaration is checked where it is used:
    /// `fireable_hooks` and `select_override` in the service,
    /// [`Self::find_procedure_reported`] and `offered_candidate` here.
    fn index_declarations_of_every_version(&mut self, law_id: &str) {
        let Some(versions) = self.law_versions.get(law_id) else {
            return;
        };
        for law in versions {
            Self::index_groups_of(&mut self.group_index, law_id, law);
            Self::index_transitions_of(&mut self.transition_index, law_id, law);
            if law.transitions().next().is_some() {
                push_once(&mut self.transition_laws, law_id.to_string());
            }
            for proc_def in law.templates() {
                let character = &proc_def.applies_to.legal_character;
                let declarers = self
                    .procedure_index
                    .entry((character.clone(), proc_def.id.clone()))
                    .or_default();
                push_once(declarers, law_id.to_string());
                if proc_def.default.unwrap_or(false) {
                    let declarers = self
                        .procedure_defaults
                        .entry(character.clone())
                        .or_default();
                    push_once(declarers, law_id.to_string());
                }
            }
            for kind in law
                .articles
                .iter()
                .filter_map(|a| a.machine_readable.as_ref())
                .flat_map(regelrecht_law_model::MachineReadable::declared_kinds)
            {
                push_once(
                    self.act_kind_index
                        .entry(kind.name().to_string())
                        .or_default(),
                    law_id.to_string(),
                );
            }
            for (kind, variant) in law
                .articles
                .iter()
                .filter_map(|a| a.machine_readable.as_ref())
                .flat_map(regelrecht_law_model::MachineReadable::declared_variants)
            {
                let key = (short_kind(kind).to_string(), variant.to_string());
                push_once(
                    self.act_variant_index.entry(key).or_default(),
                    law_id.to_string(),
                );
            }
            for kind in law
                .articles
                .iter()
                .flat_map(|a| a.get_facts())
                .filter(|f| recorded_apart(f))
                .filter_map(|f| f.kind.as_deref())
            {
                push_once(
                    self.fact_kind_index
                        .entry(short_kind(kind).to_string())
                        .or_default(),
                    law_id.to_string(),
                );
            }
            for kind in law.articles.iter().flat_map(computed_kinds) {
                push_once(
                    self.computed_kind_index
                        .entry(short_kind(kind).to_string())
                        .or_default(),
                    law_id.to_string(),
                );
            }
            for article in &law.articles {
                for decl in article.get_overrides().into_iter().flatten() {
                    let key = (decl.law.clone(), decl.article.clone(), decl.output.clone());
                    push_once(
                        self.overrides_index.entry(key).or_default(),
                        LawArticleRef {
                            law_id: law_id.to_string(),
                            article_number: article.number.clone(),
                        },
                    );
                }
                Self::index_hooks_of(&mut self.hooks_index, law_id, article);
                if law.regulatory_layer != RegulatoryLayer::Reductie {
                    Self::index_implements_of(&mut self.implements_index, law_id, article);
                }
            }
        }
    }

    /// File the open terms `article` of a version of `law_id` fills. A
    /// reduction fills no term: its cell gives it as a named answer
    /// (RFC-048), and the loader refuses `implements` on one
    /// (`reject_removed_constructs`), so the caller leaves reductions out.
    fn index_implements_of(
        implements_index: &mut HashMap<(String, String, String), Vec<ImplementsEntry>>,
        law_id: &str,
        article: &Article,
    ) {
        for decl in article.get_implements().into_iter().flatten() {
            let key = (
                decl.law.clone(),
                decl.article.clone(),
                decl.open_term.clone(),
            );
            let entry = ImplementsEntry {
                implementer: LawArticleRef {
                    law_id: law_id.to_string(),
                    article_number: article.number.clone(),
                },
                host: decl.host.as_ref().map(|host| LawArticleRef {
                    law_id: host.law.clone(),
                    article_number: host.article.clone(),
                }),
            };
            push_once(implements_index.entry(key).or_default(), entry);
        }
    }

    /// File the hooks `article` of a version of `law_id` declares, under the
    /// kind of act each fires on. A hook without one never gets here:
    /// `load_law` refuses the law, because there is no honest key to file it
    /// under (see `check_hook_filters`).
    fn index_hooks_of(
        hooks_index: &mut HashMap<(HookPoint, HookTarget), Vec<HookEntry>>,
        law_id: &str,
        article: &Article,
    ) {
        for decl in article.get_hooks().into_iter().flatten() {
            let f = &decl.applies_to;
            let Some(act) = hook_act::act_of_filter(f) else {
                continue;
            };
            let target = HookTarget(short_kind(act).to_string());
            push_once(
                hooks_index.entry((decl.hook_point, target)).or_default(),
                HookEntry {
                    law_id: law_id.to_string(),
                    article_number: article.number.clone(),
                    filter: f.clone(),
                },
            );
        }
    }

    /// Remove all indexes for a law.
    fn remove_indexes_for_law(&mut self, law_id: &str) {
        // Remove output index entries
        self.output_index
            .retain(|key, _| key.split_once('\0').is_none_or(|(id, _)| id != law_id));

        // Remove from implements index (this law as implementor)
        for candidates in self.implements_index.values_mut() {
            candidates.retain(|r| r.implementer.law_id != law_id);
        }
        self.implements_index.retain(|_, v| !v.is_empty());

        // Remove hook index entries for this law
        for entries in self.hooks_index.values_mut() {
            entries.retain(|entry| entry.law_id != law_id);
        }
        self.hooks_index.retain(|_, v| !v.is_empty());

        // Remove override index entries for this law
        for entries in self.overrides_index.values_mut() {
            entries.retain(|r| r.law_id != law_id);
        }
        self.overrides_index.retain(|_, v| !v.is_empty());

        // Remove this law as a declarer of procedures and defaults
        for declarers in self
            .procedure_index
            .values_mut()
            .chain(self.procedure_defaults.values_mut())
            .chain(self.act_kind_index.values_mut())
            .chain(self.act_variant_index.values_mut())
            .chain(self.fact_kind_index.values_mut())
            .chain(self.computed_kind_index.values_mut())
        {
            declarers.retain(|declarer| declarer != law_id);
        }
        self.procedure_index.retain(|_, v| !v.is_empty());
        self.procedure_defaults.retain(|_, v| !v.is_empty());
        self.act_kind_index.retain(|_, v| !v.is_empty());
        self.act_variant_index.retain(|_, v| !v.is_empty());
        self.fact_kind_index.retain(|_, v| !v.is_empty());
        self.computed_kind_index.retain(|_, v| !v.is_empty());

        // Remove this law's items from the procedures they belong to
        for articles in self.group_index.values_mut() {
            articles.retain(|(l, _)| l != law_id);
        }
        self.group_index.retain(|_, v| !v.is_empty());
        for declarers in self.transition_index.values_mut() {
            declarers.retain(|(l, _)| l != law_id);
        }
        self.transition_index.retain(|_, v| !v.is_empty());
        self.transition_laws.retain(|l| l != law_id);
    }

    /// The articles `(law, number)` of which a version has an item in the
    /// procedure `key` that is not the procedure of its own article
    /// (`procedure_group`).
    pub(crate) fn group_index_entries(
        &self,
        key: &crate::procedure_group::GroupKey,
    ) -> impl Iterator<Item = &(String, String)> {
        self.group_index.get(key).into_iter().flatten()
    }

    /// The articles `(law, number)` of which a version declares a transition
    /// that names `number` of `law_id` and an article on its other side
    /// (`procedure_group`).
    pub(crate) fn transition_index_entries(
        &self,
        law_id: &str,
        number: &str,
    ) -> impl Iterator<Item = &(String, String)> {
        self.transition_index
            .get(&(law_id.to_string(), number.to_string()))
            .into_iter()
            .flatten()
    }

    /// The laws of which a version grounds transitions between acts.
    pub(crate) fn transition_laws(&self) -> impl Iterator<Item = &String> {
        self.transition_laws.iter()
    }

    /// The hooks at `hook_point` that fire on `performed`, an act in the run
    /// of an article (RFC-062), by [`hook_act::hook_admits`]. Index entries
    /// only; whether a hook is in force on the date is for the caller.
    ///
    /// # Errors
    ///
    /// When a hook narrows to the decision a submission requests and that
    /// decision cannot be found.
    pub(crate) fn hooks_on_act(
        &self,
        hook_point: HookPoint,
        performed: &hook_act::ActPerformed<'_>,
        reference_date: Option<NaiveDate>,
    ) -> Result<Vec<&HookEntry>> {
        let key = (
            hook_point,
            HookTarget(short_kind(performed.act).to_string()),
        );
        let mut hooks = Vec::new();
        let mut performed_kind = None;
        for entry in self.hooks_index.get(&key).into_iter().flatten() {
            // A hook fires on the kind of its owner only: two regelwerken
            // that declare a kind of one short name declare two kinds.
            let Some(act) = hook_act::act_of_filter(&entry.filter) else {
                continue;
            };
            let performed_kind = match &performed_kind {
                Some(kind) => kind,
                None => performed_kind.insert(self.qualify_kind(
                    performed.act,
                    Some(performed.named_in),
                    reference_date,
                )?),
            };
            if self.qualify_kind(act, Some(&entry.law_id), reference_date)? != *performed_kind {
                continue;
            }
            if hook_point == HookPoint::PreActions {
                let hook = format!("{}#{}", entry.law_id, entry.article_number);
                hook_act::refuse_unknown_variant(&entry.filter, &hook, performed)?;
            }
            if hook_act::hook_admits(&entry.filter, &entry.law_id, performed)? {
                hooks.push(entry);
            }
        }
        Ok(hooks)
    }

    /// Refuse a regelwerk on schema v0.10.0 that writes a short name of a
    /// kind or variant it does not declare itself (RFC-062): a name of
    /// another regelwerk is written in full, `<law>#<NAME>`. The message
    /// names the full names that would do, from the regelwerken loaded so
    /// far.
    fn reject_short_names_not_declared(&self, law: &ArticleBasedLaw) -> Result<()> {
        let Some(first) = crate::act_names::short_names_not_declared(law)
            .into_iter()
            .next()
        else {
            return Ok(());
        };
        let (what, name, of) = match first.variant.as_deref() {
            None => ("kind of act", first.kind, None),
            Some(variant) => ("variant", variant, Some(first.kind)),
        };
        let owners = self.declarers(name, of);
        let why = crate::act_names::undeclared(what, name, of, &law.id, &law.id, &owners);
        Err(EngineError::LoadError(format!(
            "law '{}' article {}: {why} (RFC-062)",
            law.id, first.article
        )))
    }

    /// The loaded regelwerken that declare the kind of act `name`, or with
    /// `of` the variant `name` of that kind, both compared by short name:
    /// the full names a message can offer instead of a name that does not
    /// resolve.
    fn declarers(&self, name: &str, of: Option<&str>) -> Vec<&str> {
        let short = short_kind(name);
        let mut owners: Vec<&str> = match of {
            None => self
                .act_kind_index
                .get(short)
                .into_iter()
                .flatten()
                .map(String::as_str)
                .collect(),
            Some(kind) => self
                .act_variant_index
                .iter()
                .filter(|((k, v), _)| v == short && k == short_kind(kind))
                .flat_map(|(_, laws)| laws.iter().map(String::as_str))
                .collect(),
        };
        owners.sort_unstable();
        owners.dedup();
        owners
    }

    /// Refuse a regelwerk on schema v0.10.0 that writes a full name
    /// `<law>#<NAME>` the regelwerk it names does not declare, when that
    /// regelwerk is loaded (RFC-062): a kind of act, a variant of a kind, or
    /// an article in an address. `lookup` gives the version of the named
    /// regelwerk to hold the name to. A name of a regelwerk that is not
    /// loaded is not checked here; [`Self::recheck_consumers`] checks it
    /// when that regelwerk loads.
    fn reject_full_names_not_declared<'l>(
        &self,
        law: &'l ArticleBasedLaw,
        lookup: &dyn Fn(&str) -> Option<&'l ArticleBasedLaw>,
    ) -> Result<()> {
        let Some(first) = crate::act_names::full_names_not_declared(law, lookup)
            .into_iter()
            .next()
        else {
            return Ok(());
        };
        let why = if first.what == "article" {
            format!(
                "names the article {}, which {} does not have",
                first.name, first.named
            )
        } else {
            let owners = self.declarers(&first.name, first.of);
            crate::act_names::undeclared(
                first.what,
                &first.name,
                first.of,
                &first.named,
                &law.id,
                &owners,
            )
        };
        Err(EngineError::LoadError(format!(
            "law '{}' article {}: {why} (RFC-062)",
            law.id, first.article
        )))
    }

    /// The regelwerk that declares the kind of act `kind` under `act_kinds`
    /// in the version in force on `reference_date` (RFC-062), as the
    /// regelwerk `from` names it: the owner a full name `<law>#<KIND>`
    /// gives, when that regelwerk is in force and declares the kind; for a
    /// short name `from` itself when it declares the kind. A regelwerk on
    /// schema v0.10.0 writes a kind of another regelwerk in full, which the
    /// loader holds it to, so a short name it does not declare comes from an
    /// address or a caller on its behalf: it is the kind `from` names in
    /// full under that name, else the one regelwerk that declares it.
    /// `None` when no regelwerk in force declares it.
    ///
    /// # Errors
    ///
    /// When `from` does not declare or name in full the short name and two
    /// other regelwerken declare it: it is then ambiguous.
    pub fn kind_owner(
        &self,
        kind: &str,
        from: Option<&str>,
        reference_date: Option<NaiveDate>,
    ) -> Result<Option<String>> {
        let declares = |law_id: &str, short: &str| {
            self.get_law_for_date(law_id, reference_date)
                .is_some_and(|law| {
                    law.articles
                        .iter()
                        .filter_map(|a| a.machine_readable.as_ref()?.act_kinds.as_ref())
                        .flatten()
                        .any(|k| k.declared() == Some(short))
                })
        };
        // A full name gives its owner, which must be in force and declare
        // the kind: a misspelt full name is no kind of act either.
        if let Some((owner, short)) = kind.split_once('#') {
            return Ok(declares(owner, short).then(|| owner.to_string()));
        }
        if let Some(from) = from.filter(|from| declares(from, kind)) {
            return Ok(Some(from.to_string()));
        }
        let owners: Vec<&String> = self
            .act_kind_index
            .get(kind)
            .into_iter()
            .flatten()
            .filter(|law_id| declares(law_id, kind))
            .collect();
        // A regelwerk on schema v0.10.0 writes a kind of another regelwerk
        // in full; the loader refuses a short name it does not declare, so
        // its own text never reaches here. A short name on its behalf does:
        // the kind in the address of a record (`<law>#<article>#<KIND>`),
        // which names the kind by its short name, or a stage a caller names.
        // It means the kind the regelwerk names in full under that short
        // name, and failing that the one regelwerk that declares it.
        if let Some(from_law) = from
            .and_then(|from| self.get_law_for_date(from, reference_date))
            .filter(|law| law.derives_roles())
            && let [owner] = crate::act_names::owners_named_in_full(from_law, kind).as_slice()
            && declares(owner, kind)
        {
            return Ok(Some((*owner).to_string()));
        }
        match owners.as_slice() {
            [] => Ok(None),
            [owner] => Ok(Some((*owner).clone())),
            [first, second, ..] => Err(EngineError::InvalidOperation(format!(
                "the kind of act {kind} is declared by both {first} and {second}; name it in \
                 full, as {first}#{kind} or {second}#{kind}"
            ))),
        }
    }

    /// The article that declares the kind of act `kind` under `act_kinds`,
    /// as `<law>#<article>`, in the version in force on `reference_date` of
    /// its owner as `from` names it ([`Self::kind_owner`]): the ground of an
    /// act of that kind (RFC-062). `None` when no regelwerk in force
    /// declares it.
    ///
    /// # Errors
    ///
    /// As [`Self::kind_owner`].
    pub fn kind_article(
        &self,
        kind: &str,
        from: Option<&str>,
        reference_date: Option<NaiveDate>,
    ) -> Result<Option<String>> {
        let Some(owner) = self.kind_owner(kind, from, reference_date)? else {
            return Ok(None);
        };
        let short = short_kind(kind);
        Ok(self
            .get_law_for_date(&owner, reference_date)
            .and_then(|law| {
                law.articles.iter().find(|a| {
                    a.machine_readable
                        .as_ref()
                        .and_then(|mr| mr.act_kinds.as_ref())
                        .is_some_and(|kinds| kinds.iter().any(|k| k.declared() == Some(short)))
                })
            })
            .map(|article| format!("{owner}#{}", article.number)))
    }

    /// The articles that declare `variant` of the kind of act `kind` under
    /// `act_kinds[].variants`, as `<law>#<article>`, in the versions in force on
    /// `reference_date`: the ground of an act of that variant (RFC-062).
    /// A full name `<law>#<VARIANT>` points to the declaration of that
    /// regelwerk. A short name is the variant of `from` when it declares
    /// it; otherwise, as for a variant an output gives that its own
    /// regelwerk does not declare, every declaring article is the ground.
    /// Empty when none does, such as for a variant a regelwerk below schema
    /// v0.10.0 names.
    pub fn variant_articles(
        &self,
        kind: &str,
        variant: &str,
        from: Option<&str>,
        reference_date: Option<NaiveDate>,
    ) -> Vec<String> {
        let short = short_kind(kind);
        let (named, variant) = match variant.rsplit_once('#') {
            Some((law, short)) => (Some(law), short),
            None => (None, variant),
        };
        let key = (short.to_string(), variant.to_string());
        // The kind in full, as `from` names it ([`Self::kind_owner`]): a
        // variant declared under another regelwerk's kind of the same short
        // name is no ground. Where the owner is not known, or ambiguous,
        // the short name decides, as before.
        let of = self.kind_owner(kind, from, reference_date).ok().flatten();
        let declared: Vec<(&str, String)> = self
            .act_variant_index
            .get(&key)
            .into_iter()
            .flatten()
            .filter_map(|law_id| self.get_law_for_date(law_id, reference_date))
            .flat_map(|law| {
                law.articles
                    .iter()
                    .filter(|a| {
                        a.machine_readable.as_ref().is_some_and(|mr| {
                            mr.declared_variants().any(|(k, v)| {
                                short_kind(k) == short
                                    && v == variant
                                    && of.as_deref().is_none_or(|of| law.kind_owner(k) == of)
                            })
                        })
                    })
                    .map(move |a| (law.id.as_str(), format!("{}#{}", law.id, a.number)))
            })
            .collect();
        let own = named.or(from.filter(|from| declared.iter().any(|(id, _)| id == from)));
        declared
            .into_iter()
            .filter(|(id, _)| own.is_none_or(|own| own == *id))
            .map(|(_, article)| article)
            .collect()
    }

    /// Whether a regelwerk in force on `reference_date` declares a fact of
    /// the kind of act `kind` (an act of a declared kind, RFC-062): such an act is
    /// recorded apart, by the article of the fact, and not performed in the
    /// run of the act it follows.
    pub(crate) fn kind_recorded_apart(
        &self,
        kind: &str,
        reference_date: Option<NaiveDate>,
    ) -> bool {
        let short = short_kind(kind);
        self.fact_kind_index
            .get(short)
            .into_iter()
            .flatten()
            .filter_map(|law_id| self.get_law_for_date(law_id, reference_date))
            .flat_map(|law| law.articles.iter().flat_map(|a| a.get_facts()))
            .filter(|f| recorded_apart(f))
            .filter_map(|f| f.kind.as_deref())
            .any(|k| short_kind(k) == short)
    }

    /// Whether a regelwerk in force on `reference_date` lists an act of the
    /// kind `kind` that is no fact, such as a decision or a submission
    /// (schema v0.10.0, RFC-062). An act of such a kind takes the path of
    /// its decision or submission, with its outputs and variant, and is not
    /// recorded as a fact on its kind alone.
    pub fn kind_computed(&self, kind: &str, reference_date: Option<NaiveDate>) -> bool {
        let short = short_kind(kind);
        self.computed_kind_index
            .get(short)
            .into_iter()
            .flatten()
            .filter_map(|law_id| self.get_law_for_date(law_id, reference_date))
            .flat_map(|law| law.articles.iter().map(move |a| (law, a)))
            .any(|(law, article)| self.article_computes_kind(law, article, short, reference_date))
    }

    /// Whether an item of `article` of the kind `short` is no fact: it lists
    /// `outputs`, or it is a submission or stands on its own (RFC-062).
    /// Below schema v0.10.0 every item is.
    fn article_computes_kind(
        &self,
        law: &ArticleBasedLaw,
        article: &Article,
        short: &str,
        reference_date: Option<NaiveDate>,
    ) -> bool {
        let items: Vec<&regelrecht_law_model::ProducedItem> = article
            .get_produced()
            .into_iter()
            .filter_map(|p| match p {
                regelrecht_law_model::Produced::Item(i) => Some(i),
                regelrecht_law_model::Produced::Object(_) => None,
            })
            .filter(|i| short_kind(&i.item_type) == short)
            .collect();
        if items.is_empty() {
            return false;
        }
        if !article.get_execution_spec().is_some_and(|e| e.acts_form)
            || items.iter().any(|i| i.outputs.is_some())
        {
            return true;
        }
        // An item that lists no outputs is a fact only where it fills a node;
        // roles that cannot be established leave it a fact, as before.
        self.article_roles(law, article, reference_date)
            .is_ok_and(|roles| {
                items.iter().any(|i| {
                    let item = regelrecht_law_model::Produced::Item(i);
                    roles.submission_kind(item).is_some()
                        || roles.role(item) == Some(regelrecht_law_model::Role::Alone)
                })
            })
    }

    /// The full name `<law>#<KIND>` of the kind of act `kind`
    /// ([`Self::kind_owner`]), or `kind` itself when no regelwerk declares
    /// it.
    ///
    /// # Errors
    ///
    /// As [`Self::kind_owner`].
    pub fn qualify_kind(
        &self,
        kind: &str,
        from: Option<&str>,
        reference_date: Option<NaiveDate>,
    ) -> Result<String> {
        let short = short_kind(kind);
        Ok(match self.kind_owner(kind, from, reference_date)? {
            Some(owner) => format!("{owner}#{short}"),
            // A full name keeps its owner, also when that owner is not in
            // force: it then names no kind a short name could match.
            None if kind.contains('#') => kind.to_string(),
            None => short.to_string(),
        })
    }

    /// Find overrides for a specific article output, as any version of the
    /// overriding law declares them: the caller checks the version in force.
    ///
    /// Returns matching (overriding_law_id, overriding_article_number) entries.
    pub(crate) fn find_overrides(
        &self,
        target_law: &str,
        target_article: &str,
        output: &str,
    ) -> &[LawArticleRef] {
        let key = (
            target_law.to_string(),
            target_article.to_string(),
            output.to_string(),
        );
        self.overrides_index
            .get(&key)
            .map(|v| v.as_slice())
            .unwrap_or(&[])
    }

    /// Find a procedure definition for a given legal character and optional
    /// procedure ID, as the version in force on `reference_date` defines it.
    ///
    /// If procedure_id is None, returns the default procedure for the legal character.
    ///
    /// Prefer [`Self::find_procedure_reported`] on execution paths: this method
    /// answers `None` to very different questions, and a caller that cannot
    /// tell them apart executes an article without its procedure.
    pub fn find_procedure(
        &self,
        legal_character: &str,
        procedure_id: Option<&str>,
        reference_date: Option<NaiveDate>,
    ) -> Option<&ProcedureDefinition> {
        self.find_procedure_reported(legal_character, procedure_id, reference_date)
            .ok()
    }

    /// The fields of the kind of act `kind` that get the date of the act
    /// (`act_date: true`, schema v0.10.0, RFC-062), as the laws in force on
    /// `reference_date` that declare the kind give them, such as
    /// `bekendmaking_datum` for BEKENDMAKING. Empty for a kind no loaded law
    /// in force declares.
    ///
    /// # Errors
    ///
    /// When the short name `kind` is declared by two regelwerken in force,
    /// so it does not say which kind is meant.
    pub fn act_date_fields(
        &self,
        kind: &str,
        from: Option<&str>,
        reference_date: Option<NaiveDate>,
    ) -> Result<Vec<String>> {
        self.kind_fields(kind, from, reference_date, true)
    }

    /// The fields the kind of act `kind` declares (`act_kinds[].fields`,
    /// schema v0.10.0, RFC-062), as the law in force on `reference_date` that
    /// declares the kind gives them; only those marked `act_date` when
    /// `act_date_only`. Empty for a kind no loaded law in force declares.
    ///
    /// # Errors
    ///
    /// As [`Self::act_date_fields`].
    pub fn kind_fields(
        &self,
        kind: &str,
        from: Option<&str>,
        reference_date: Option<NaiveDate>,
        act_date_only: bool,
    ) -> Result<Vec<String>> {
        Ok(self
            .kind_field_declarations(kind, from, reference_date)?
            .into_iter()
            .filter(|(_, f)| f.act_date || !act_date_only)
            .map(|(_, f)| f.name.clone())
            .collect())
    }

    /// The fields every record of the kind of act `kind` carries, as the
    /// rulework in force on `reference_date` that owns the kind declares
    /// them, each with the article that declares it (`<law>#<article>`).
    /// Empty when no rulework declares the kind.
    ///
    /// # Errors
    ///
    /// As [`Self::kind_owner`].
    pub fn kind_field_declarations(
        &self,
        kind: &str,
        from: Option<&str>,
        reference_date: Option<NaiveDate>,
    ) -> Result<Vec<(String, &regelrecht_law_model::ActField)>> {
        let mut fields: Vec<(String, &regelrecht_law_model::ActField)> = Vec::new();
        let Some(owner) = self.kind_owner(kind, from, reference_date)? else {
            return Ok(fields);
        };
        let kind = short_kind(kind);
        let Some(law) = self.get_law_for_date(&owner, reference_date) else {
            return Ok(fields);
        };
        for article in &law.articles {
            let declared = article
                .machine_readable
                .as_ref()
                .and_then(|mr| mr.act_kinds.as_ref())
                .into_iter()
                .flatten()
                .filter(|k| k.declared() == Some(kind))
                .flat_map(|k| k.fields.iter().flatten());
            for field in declared {
                if !fields.iter().any(|(_, f)| f.name == field.name) {
                    fields.push((format!("{owner}#{}", article.number), field));
                }
            }
        }
        Ok(fields)
    }

    /// Who performs an act of the kind `kind`, as the regelwerk that
    /// declares it says with `competent_authority` on its `act_kinds` entry
    /// (RFC-062).
    /// `None` when no regelwerk declares the kind or the kind names no one.
    ///
    /// # Errors
    ///
    /// As [`Self::kind_owner`].
    pub fn kind_performer(
        &self,
        kind: &str,
        from: Option<&str>,
        reference_date: Option<NaiveDate>,
    ) -> Result<Option<&regelrecht_law_model::CompetentAuthority>> {
        let Some(owner) = self.kind_owner(kind, from, reference_date)? else {
            return Ok(None);
        };
        let short = short_kind(kind);
        Ok(self
            .get_law_for_date(&owner, reference_date)
            .into_iter()
            .flat_map(|law| &law.articles)
            .filter_map(|a| a.machine_readable.as_ref()?.act_kinds.as_ref())
            .flatten()
            .filter(|k| k.declared() == Some(short))
            .find_map(|k| k.competent_authority.as_ref()))
    }

    /// Like [`Self::find_procedure`], but says *why* no procedure was found.
    ///
    /// The distinction is the whole point. "This legal character has no
    /// procedure on this date" is an ordinary fact: a law executed without
    /// the AWB loaded produces a BESCHIKKING and simply has no lifecycle, so
    /// the caller runs the article once and is right to do so. "This article
    /// asks for procedure X and no loaded law defines X" is a defect, and
    /// answering it with the same `None` drops the stages the procedure would
    /// have imposed — the hearing, the notification, the objection period.
    /// Those are the rights of the person the decision is about, and they
    /// must not fall away because a lookup missed. Nor because the law that
    /// defines them has no version in force on the date: whether it applies
    /// is then not established, and that is reported too.
    ///
    /// The index spans the versions; the definition is read from the version
    /// in force on `reference_date` (with `None`, the newest), so a decision
    /// of 2025 follows the procedure as the Awb of 2025 defines it.
    ///
    /// # Errors
    ///
    /// A [`ProcedureMiss`] saying why no definition applies on the date.
    pub fn find_procedure_reported(
        &self,
        legal_character: &str,
        procedure_id: Option<&str>,
        reference_date: Option<NaiveDate>,
    ) -> std::result::Result<&ProcedureDefinition, ProcedureMiss> {
        // A template belongs to the regelwerk that defines it: `<$id>#<id>`
        // names it in full (RFC-062).
        let owner = procedure_id
            .and_then(|id| id.rsplit_once('#'))
            .map(|(law, _)| law);
        let procedure_id = procedure_id.map(short_kind);
        let declarers = match procedure_id {
            Some(id) => self
                .procedure_index
                .get(&(legal_character.to_string(), id.to_string())),
            None => self.procedure_defaults.get(legal_character),
        };
        let asked_for = |def: &&ProcedureDefinition| {
            def.applies_to.legal_character == legal_character
                && match procedure_id {
                    Some(id) => def.id == id,
                    None => def.default.unwrap_or(false),
                }
        };
        let mut not_in_force = None;
        let mut answered = false;
        // The law loaded last speaks first, as it did when the index kept
        // one definition per key.
        for law_id in declarers
            .into_iter()
            .flatten()
            .rev()
            .filter(|l| owner.is_none_or(|o| o == l.as_str()))
        {
            match self.get_law_for_date_reported(law_id, reference_date) {
                Ok(law) => {
                    if let Some(def) = law.templates().find(asked_for) {
                        return Ok(def);
                    }
                    answered = true;
                }
                Err(reason) => {
                    not_in_force.get_or_insert_with(|| ProcedureMiss::NotInForce {
                        law_id: law_id.clone(),
                        reason: reason.describe(),
                    });
                }
            }
        }
        // A declaring law in force that no longer (or not yet) defines it has
        // answered; only when none is in force is the answer unknown.
        Err(match (not_in_force.filter(|_| !answered), procedure_id) {
            (Some(miss), _) => miss,
            (None, Some(id)) => ProcedureMiss::NamedNotFound(id.to_string()),
            (None, None) => ProcedureMiss::NoneForCharacter,
        })
    }

    /// Validate that all override targets exist in loaded laws.
    ///
    /// Returns a list of validation errors for overrides that reference
    /// non-existent laws, articles, or outputs. Nothing calls this during
    /// loading or execution; it is a check a caller runs on a loaded set.
    /// Like the indexes, this follows
    /// the versions: each version of the overriding law that declares an
    /// override is checked against every version of the target law that is in
    /// force while it is, so a target article that only an older or a newer
    /// version carries does not count, and one that is dropped while the
    /// override is in force does.
    pub fn validate_override_targets(&self) -> Vec<String> {
        let mut errors = Vec::new();
        for ((target_law, target_article, target_output), overriders) in &self.overrides_index {
            let Some(target_versions) = self.law_versions.get(target_law) else {
                for ovr in overriders {
                    errors.push(format!(
                        "Override {}:{} targets non-existent law '{target_law}'",
                        ovr.law_id, ovr.article_number
                    ));
                }
                continue;
            };
            let target_windows = version_windows(target_versions);
            for ovr in overriders {
                let Some(versions) = self.law_versions.get(&ovr.law_id) else {
                    continue;
                };
                for window in version_windows(versions) {
                    let version = window.version;
                    let declares = version
                        .find_article_by_number(&ovr.article_number)
                        .and_then(Article::get_overrides)
                        .is_some_and(|decls| {
                            decls.iter().any(|d| {
                                d.law == *target_law
                                    && d.article == *target_article
                                    && d.output == *target_output
                            })
                        });
                    if !declares {
                        continue;
                    }
                    let in_force: Vec<&ArticleBasedLaw> = target_windows
                        .iter()
                        .filter(|target| target.overlaps(&window))
                        .map(|target| target.version)
                        .collect();
                    let since = version_label(version);
                    if in_force.is_empty() {
                        errors.push(format!(
                            "Override {}:{} ({since}) targets '{target_law}', \
                             of which no version is in force while it is",
                            ovr.law_id, ovr.article_number
                        ));
                    }
                    for target in in_force {
                        let of = version_label(target);
                        match target.find_article_by_number(target_article) {
                            None => errors.push(format!(
                                "Override {}:{} targets non-existent article '{target_article}' \
                                 in '{target_law}' ({of})",
                                ovr.law_id, ovr.article_number
                            )),
                            Some(article) if !article.has_output(target_output) => {
                                errors.push(format!(
                                    "Override {}:{} targets non-existent output '{target_output}' \
                                     on '{target_law}:{target_article}' ({of})",
                                    ovr.law_id, ovr.article_number
                                ));
                            }
                            Some(_) => {}
                        }
                    }
                }
            }
        }
        // Overlapping versions of the overrider report the same target once.
        errors.sort();
        errors.dedup();
        errors
    }
}

/// Whether `reference` (`<regulation>#<article>`) is absent or names article
/// `article_number` of `law_id`: how `applies_to.basis` and
/// `applies_to.established_by` narrow a hook. Public so that a runtime that
/// reads hook filters itself narrows them by the same rule.
#[must_use]
pub fn names_or_absent(reference: Option<&str>, law_id: &str, article_number: &str) -> bool {
    reference.is_none_or(|r| {
        r.split_once('#')
            .is_some_and(|(law, article)| law == law_id && article == article_number)
    })
}

/// Whether a hook filter on a submission written before schema v0.10.0
/// admits the submission that article `article_number` of `law_id`
/// establishes, apart from its kind (which the hooks index is keyed on):
/// without `established_by` every submission of the kind, with it only the
/// submission of that article (RFC-045). A filter that names its act
/// (schema v0.10.0) is matched by [`crate::hook_act::hook_admits`], and an
/// old filter on a decision fires on no submission.
pub(crate) fn submission_filter_admits(
    filter: &HookFilter,
    law_id: &str,
    article_number: &str,
) -> bool {
    match (&filter.kind, &filter.submission) {
        (None, Some(_)) => {
            names_or_absent(filter.established_by.as_deref(), law_id, article_number)
        }
        _ => false,
    }
}

/// Whether a `valid_from` is an internal reference rather than a date.
///
/// RFC-001 allows `valid_from` to point at an article instead of naming a date,
/// for a law whose commencement is fixed elsewhere ("treedt in werking op een
/// bij koninklijk besluit te bepalen tijdstip"). The schema pins the two forms:
/// `^([0-9]{4}-[0-9]{2}-[0-9]{2}|#.+)$`.
fn is_internal_reference(valid_from: &str) -> bool {
    valid_from.starts_with('#') && valid_from.len() > 1
}

/// How an error names a version: by its `valid_from`, or as having none.
fn version_label(version: &ArticleBasedLaw) -> String {
    match version.valid_from.as_deref() {
        Some(valid_from) => format!("version of {valid_from}"),
        None => "version without valid_from".to_string(),
    }
}

/// A version of a law with the dates it is in force from and until, both
/// inclusive; `None` is unbounded.
struct VersionWindow<'a> {
    version: &'a ArticleBasedLaw,
    from: Option<NaiveDate>,
    until: Option<NaiveDate>,
}

impl VersionWindow<'_> {
    /// Whether the two windows share a day. A window that ends before it
    /// starts (a `valid_to` before the `valid_from`) holds no day, so it
    /// shares none.
    fn overlaps(&self, other: &VersionWindow<'_>) -> bool {
        let on_or_before = |from: Option<NaiveDate>, until: Option<NaiveDate>| match (from, until) {
            (Some(f), Some(u)) => f <= u,
            _ => true,
        };
        on_or_before(self.from, self.until)
            && on_or_before(other.from, other.until)
            && on_or_before(self.from, other.until)
            && on_or_before(other.from, self.until)
    }
}

/// The window of each version of `versions` (sorted newest-first). A version
/// ends the day before the next one starts, or on its `valid_to` when that
/// comes first. A version whose start is a `#`-reference (RFC-001) is left
/// out: the engine never selects it for a date (`select_in`), so it is in
/// force on none.
fn version_windows(versions: &[ArticleBasedLaw]) -> Vec<VersionWindow<'_>> {
    let mut windows = Vec::new();
    let mut next_start: Option<NaiveDate> = None;
    for version in versions {
        if version
            .valid_from
            .as_deref()
            .is_some_and(is_internal_reference)
        {
            continue;
        }
        let from = version
            .valid_from
            .as_deref()
            .and_then(|d| parse_date(d).ok());
        let by_next = next_start.and_then(|d| d.pred_opt());
        let by_valid_to = version.valid_to.as_deref().and_then(|d| parse_date(d).ok());
        let until = match (by_next, by_valid_to) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        windows.push(VersionWindow {
            version,
            from,
            until,
        });
        next_start = from;
    }
    windows
}

/// Push `item` unless `items` already holds it: an index entry that two
/// versions declare alike is filed once.
fn push_once<T: PartialEq>(items: &mut Vec<T>, item: T) {
    if !items.contains(&item) {
        items.push(item);
    }
}

/// Parse a date string in ISO 8601 format (YYYY-MM-DD).
fn parse_date(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|e| EngineError::InvalidOperation(format!("Failed to parse date '{}': {}", s, e)))
}

/// Whether a fact of a kind is recorded apart from the procedure its kind
/// follows: a fact written under `requires` (before schema v0.10.0), or an act of schema
/// v0.10.0 that is a duty (`required_when`) or names who performs it
/// (`competent_authority`), such as the order and the issue of a parking card. An act of
/// a kind that a run through a procedure performs, such as an announcement,
/// is a fact only in that the cell can also record it by its kind.
fn recorded_apart(fact: &regelrecht_law_model::ArticleFact) -> bool {
    !fact.from_act
        || fact.when.is_some()
        || fact.after.is_some()
        || fact.competent_authority.is_some()
}

/// The kinds of the acts `article` lists that may be no fact: every item
/// of the list form. Which of them are decisions or submissions follows from
/// their outputs and the transitions ([`RuleResolver::kind_computed`]).
fn computed_kinds(article: &Article) -> impl Iterator<Item = &str> {
    article.get_produced().into_iter().filter_map(|p| match p {
        regelrecht_law_model::Produced::Item(i) => Some(i.item_type.as_str()),
        regelrecht_law_model::Produced::Object(_) => None,
    })
}

/// The short name of the kind of act `kind`: `AFGIFTE` for
/// `besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#AFGIFTE`
/// and for `AFGIFTE` itself (RFC-062).
pub fn short_kind(kind: &str) -> &str {
    regelrecht_law_model::short_kind(kind)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn make_test_law() -> &'static str {
        r#"
$id: test_law
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Test article
    machine_readable:
      execution:
        output:
          - name: test_output
            type: number
        actions:
          - output: test_output
            value: 42
"#
    }

    /// A law of one article with this `execution` section.
    fn law_with_execution(id: &str, execution: &str) -> ArticleBasedLaw {
        let indented: String = execution
            .lines()
            .map(|line| format!("        {line}\n"))
            .collect();
        ArticleBasedLaw::from_yaml_str(&format!(
            "$id: {id}\nregulatory_layer: WET\npublication_date: '2025-01-01'\narticles:\n  - \
             number: '1'\n    text: t\n    machine_readable:\n      execution:\n{indented}"
        ))
        .unwrap()
    }

    /// A consumer that reads the output `uitkomst` of `bron` into a number,
    /// and the source that declares that output an amount: a mismatch (T4)
    /// that shows only once both are there.
    fn number_reader_and_amount_source() -> (ArticleBasedLaw, ArticleBasedLaw) {
        let consumer = law_with_execution(
            "afnemer",
            "input:\n  - name: gelezen\n    type: number\n    source:\n      regulation: bron\n      output: uitkomst\noutput:\n  - name: x\n    type: number\nactions:\n  - output: x\n    value: $gelezen\n",
        );
        let source = law_with_execution(
            "bron",
            "output:\n  - name: uitkomst\n    type: amount\nactions:\n  - output: uitkomst\n    value: 1\n",
        );
        (consumer, source)
    }

    #[test]
    fn a_source_that_leaves_a_consumer_loaded_first_ill_typed_is_refused() {
        // RFC-037's load order holds for what RFC-055 finds between two
        // laws: the consumer loads while its source is not there, and the
        // source is refused for the finding it brings out in the consumer.
        let (consumer, source) = number_reader_and_amount_source();
        let mut resolver = RuleResolver::new();
        resolver.load_law(consumer).unwrap();

        let (refusing, reported) = resolver.recheck_consumers(&source).unwrap();
        assert!(reported.is_empty(), "{reported:#?}");
        let said: Vec<String> = refusing.iter().map(ToString::to_string).collect();
        assert_eq!(said.len(), 1, "{said:#?}");
        assert!(said[0].contains("afnemer"), "{said:#?}");
        assert!(said[0].contains("input 'gelezen': [T4]"), "{said:#?}");

        let err = resolver.load_law(source).unwrap_err().to_string();
        assert!(
            err.contains("loading law 'bron' makes 'afnemer' ill-typed (1 finding):"),
            "{err}"
        );
        assert!(!resolver.has_law("bron"));
        assert!(resolver.has_law("afnemer"));
    }

    #[test]
    fn a_consumer_that_is_ill_typed_against_a_source_loaded_first_is_refused() {
        // The other order: the same finding refuses the consumer itself, so
        // either way the set that stays loaded is well-typed.
        let (consumer, source) = number_reader_and_amount_source();
        let mut resolver = RuleResolver::new();
        resolver.load_law(source).unwrap();
        let err = resolver.load_law(consumer).unwrap_err().to_string();
        assert!(err.contains("law 'afnemer' fails the type check"), "{err}");
        assert!(err.contains("input 'gelezen': [T4]"), "{err}");
        assert!(resolver.has_law("bron"));
        assert!(!resolver.has_law("afnemer"));
    }

    fn make_test_law_with_valid_from(valid_from: &str, value: i32) -> String {
        format!(
            r#"
$id: test_law
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '{valid_from}'
articles:
  - number: '1'
    text: Test article version {valid_from}
    machine_readable:
      execution:
        output:
          - name: test_output
            type: number
        actions:
          - output: test_output
            value: {value}
"#
        )
    }

    fn make_test_law_with_validity(valid_from: &str, valid_to: &str, value: i32) -> String {
        format!(
            r#"
$id: test_law
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '{valid_from}'
valid_to: '{valid_to}'
articles:
  - number: '1'
    text: Test article {valid_from} t/m {valid_to}
    machine_readable:
      execution:
        output:
          - name: test_output
            type: number
        actions:
          - output: test_output
            value: {value}
"#
        )
    }

    #[test]
    fn test_resolver_basic() {
        let mut resolver = RuleResolver::new();

        let law_id = resolver.load_from_yaml(make_test_law()).unwrap();
        assert_eq!(law_id, "test_law");

        assert!(resolver.has_law("test_law"));
        assert!(!resolver.has_law("nonexistent"));
        assert_eq!(resolver.law_count(), 1);
    }

    #[test]
    fn test_resolver_get_law() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_test_law()).unwrap();

        let law = resolver.get_law("test_law").unwrap();
        assert_eq!(law.id, "test_law");
        assert_eq!(law.articles.len(), 1);
    }

    #[test]
    fn test_resolver_output_index() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_test_law()).unwrap();

        let article = resolver
            .get_article_by_output("test_law", "test_output", None)
            .unwrap();
        assert_eq!(article.number, "1");

        // Non-existent output
        assert!(
            resolver
                .get_article_by_output("test_law", "nonexistent", None)
                .is_none()
        );

        // Non-existent law
        assert!(
            resolver
                .get_article_by_output("nonexistent", "test_output", None)
                .is_none()
        );
    }

    #[test]
    fn test_resolver_list_laws() {
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_test_law()).unwrap();

        let laws = resolver.list_laws();
        assert_eq!(laws.len(), 1);
        assert_eq!(laws, vec!["test_law"]);
    }

    #[test]
    fn test_resolver_unload() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_test_law()).unwrap();

        assert!(resolver.has_law("test_law"));
        assert!(resolver.unload_law("test_law"));
        assert!(!resolver.has_law("test_law"));
        assert!(!resolver.unload_law("test_law")); // Already removed

        // Output index should also be removed
        assert!(
            resolver
                .get_article_by_output("test_law", "test_output", None)
                .is_none()
        );
    }

    #[test]
    fn test_resolver_replace_law() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_test_law()).unwrap();

        // Load a different version of the same law (same valid_from = None)
        let updated_yaml = r#"
$id: test_law
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '2'
    text: Updated article
    machine_readable:
      execution:
        output:
          - name: new_output
            type: number
        actions:
          - output: new_output
            value: 100
"#;
        resolver.load_from_yaml(updated_yaml).unwrap();

        // Should have the new article (replacement since same valid_from)
        let law = resolver.get_law("test_law").unwrap();
        assert_eq!(law.articles[0].number, "2");

        // Old output should be gone
        assert!(
            resolver
                .get_article_by_output("test_law", "test_output", None)
                .is_none()
        );

        // New output should exist
        assert!(
            resolver
                .get_article_by_output("test_law", "new_output", None)
                .is_some()
        );
    }

    #[test]
    fn test_resolver_load_law_returns_result() {
        // Test that load_law now returns a Result
        let mut resolver = RuleResolver::new();
        let law = ArticleBasedLaw::from_yaml_str(make_test_law()).unwrap();

        // First load should succeed
        assert!(resolver.load_law(law.clone()).is_ok());
        assert_eq!(resolver.law_count(), 1);

        // Replacement should also succeed
        assert!(resolver.load_law(law).is_ok());
        assert_eq!(resolver.law_count(), 1); // Still 1 - replacement
    }

    // -------------------------------------------------------------------------
    // Multi-version Support Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_resolver_multi_version_basic() {
        let mut resolver = RuleResolver::new();

        // Load two versions of the same law
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2024-01-01", 100))
            .unwrap();
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2025-01-01", 200))
            .unwrap();

        // Should have 1 law with 2 versions
        assert_eq!(resolver.law_count(), 1);
        assert_eq!(resolver.version_count(), 2);
        assert_eq!(resolver.version_count_for_law("test_law"), 2);

        // get_law returns the most recent version
        let law = resolver.get_law("test_law").unwrap();
        assert_eq!(law.valid_from, Some("2025-01-01".to_string()));
    }

    #[test]
    fn test_resolver_get_law_for_date() {
        let mut resolver = RuleResolver::new();

        // Load three versions
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2023-01-01", 100))
            .unwrap();
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2024-06-01", 200))
            .unwrap();
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2025-01-01", 300))
            .unwrap();

        // Query for different dates
        let date_2023 = NaiveDate::from_ymd_opt(2023, 6, 1).unwrap();
        let date_2024 = NaiveDate::from_ymd_opt(2024, 12, 1).unwrap();
        let date_2025 = NaiveDate::from_ymd_opt(2025, 6, 1).unwrap();

        // 2023-06-01: Should get 2023-01-01 version
        let law = resolver
            .get_law_for_date("test_law", Some(date_2023))
            .unwrap();
        assert_eq!(law.valid_from, Some("2023-01-01".to_string()));

        // 2024-12-01: Should get 2024-06-01 version (most recent valid)
        let law = resolver
            .get_law_for_date("test_law", Some(date_2024))
            .unwrap();
        assert_eq!(law.valid_from, Some("2024-06-01".to_string()));

        // 2025-06-01: Should get 2025-01-01 version
        let law = resolver
            .get_law_for_date("test_law", Some(date_2025))
            .unwrap();
        assert_eq!(law.valid_from, Some("2025-01-01".to_string()));

        // None: Should get most recent version
        let law = resolver.get_law_for_date("test_law", None).unwrap();
        assert_eq!(law.valid_from, Some("2025-01-01".to_string()));
    }

    #[test]
    fn test_resolver_get_law_for_date_no_valid_version() {
        let mut resolver = RuleResolver::new();

        // Load a version valid from 2025
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2025-01-01", 100))
            .unwrap();

        // Query for a date before any version is valid
        let date_2024 = NaiveDate::from_ymd_opt(2024, 6, 1).unwrap();
        let law = resolver.get_law_for_date("test_law", Some(date_2024));
        assert!(law.is_none());
    }

    #[test]
    fn test_resolver_valid_to_upper_bound() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&make_test_law_with_validity(
                "2023-01-01",
                "2023-12-31",
                100,
            ))
            .unwrap();

        // In force before and on the (inclusive) end date.
        assert!(
            resolver
                .get_law_for_date(
                    "test_law",
                    Some(NaiveDate::from_ymd_opt(2023, 6, 1).unwrap())
                )
                .is_some()
        );
        assert!(
            resolver
                .get_law_for_date(
                    "test_law",
                    Some(NaiveDate::from_ymd_opt(2023, 12, 31).unwrap())
                )
                .is_some()
        );

        // No longer in force the day after valid_to.
        assert!(
            resolver
                .get_law_for_date(
                    "test_law",
                    Some(NaiveDate::from_ymd_opt(2024, 1, 1).unwrap())
                )
                .is_none()
        );
    }

    #[test]
    fn test_resolver_valid_to_no_fall_through() {
        // An older open-ended version (100) and a newer version (200) that ends 2024-12-31.
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2023-01-01", 100))
            .unwrap();
        resolver
            .load_from_yaml(&make_test_law_with_validity(
                "2024-01-01",
                "2024-12-31",
                200,
            ))
            .unwrap();

        // Before the newer version: the older one applies.
        let law = resolver
            .get_law_for_date(
                "test_law",
                Some(NaiveDate::from_ymd_opt(2023, 6, 1).unwrap()),
            )
            .unwrap();
        assert_eq!(law.valid_from, Some("2023-01-01".to_string()));

        // After the newer version has ended: the law is no longer in force.
        // It must NOT resurrect the older open-ended version (RFC-019 §2).
        assert!(
            resolver
                .get_law_for_date(
                    "test_law",
                    Some(NaiveDate::from_ymd_opt(2025, 6, 1).unwrap())
                )
                .is_none()
        );
    }

    #[test]
    fn test_resolver_selection_reason() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&make_test_law_with_validity(
                "2023-01-01",
                "2023-12-31",
                100,
            ))
            .unwrap();

        // Unknown law id.
        assert_eq!(
            resolver.get_law_for_date_result("nope", NaiveDate::from_ymd_opt(2023, 6, 1).unwrap()),
            Err(SelectionReason::NotFound)
        );
        // Before it is in force.
        assert_eq!(
            resolver
                .get_law_for_date_result("test_law", NaiveDate::from_ymd_opt(2022, 1, 1).unwrap()),
            Err(SelectionReason::NotYetInForce)
        );
        // After it has ended — states the data fact, not a verdict.
        assert_eq!(
            resolver
                .get_law_for_date_result("test_law", NaiveDate::from_ymd_opt(2024, 1, 1).unwrap()),
            Err(SelectionReason::EndedOn(
                NaiveDate::from_ymd_opt(2023, 12, 31).unwrap()
            ))
        );
        // In force.
        assert!(
            resolver
                .get_law_for_date_result("test_law", NaiveDate::from_ymd_opt(2023, 6, 1).unwrap())
                .is_ok()
        );
    }

    #[test]
    fn test_resolver_rejects_calendar_invalid_valid_to() {
        // Format-valid but calendar-invalid (passes the schema regex): without
        // the load-time check this would silently skip the expiry check and
        // keep the law in force forever (RFC-019).
        let mut resolver = RuleResolver::new();
        let result = resolver.load_from_yaml(&make_test_law_with_validity(
            "2023-01-01",
            "2023-02-30",
            100,
        ));
        assert!(matches!(result, Err(EngineError::LoadError(_))));
    }

    #[test]
    fn test_resolver_rejects_a_law_that_fails_the_type_check() {
        // The loader runs the static type check (RFC-036/RFC-037), so a law
        // the validator refuses cannot be loaded into the editor either. The
        // error lists every finding.
        let mut resolver = RuleResolver::new();
        let law = r#"
$id: getypeerd
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        input:
          - name: huur
            type: amount
            source: {}
        output:
          - name: geen_huur
            type: boolean
          - name: klasse
            type: string
        actions:
          - output: geen_huur
            value:
              operation: EQUALS
              subject: $huur
              value: null
          - output: klasse
            value:
              operation: IF
              cases:
                - when: true
                  then: 5
"#;
        let err = resolver.load_from_yaml(law).unwrap_err();
        let message = err.to_string();
        assert!(matches!(err, EngineError::TypeCheck { .. }), "{err:?}");
        // The same findings apart, each with its article, place and rule.
        let diagnostics = err.diagnostics();
        assert_eq!(diagnostics.len(), 2, "{diagnostics:?}");
        for diagnostic in &diagnostics {
            assert_eq!(
                diagnostic.kind,
                crate::diagnostic::DiagnosticKind::TypeCheck
            );
            assert!(diagnostic.article.is_some(), "{diagnostic:?}");
            assert!(diagnostic.place.is_some(), "{diagnostic:?}");
        }
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.rule.as_deref() == Some("N1")),
            "{diagnostics:?}"
        );
        assert!(
            message.contains("fails the type check (2 findings)"),
            "{message}"
        );
        assert!(message.contains("[N1]"), "{message}");
        assert!(message.contains("[T4]"), "{message}");
        assert!(!resolver.has_law("getypeerd"));

        // Declared as the law behaves, it loads.
        let fixed = law
            .replace(
                "type: amount\n",
                "type: amount\n            nullable: true\n",
            )
            .replace("then: 5", "then: vijf");
        resolver.load_from_yaml(&fixed).unwrap();
        assert!(resolver.has_law("getypeerd"));
        // One finding is one finding.
        let mut resolver = RuleResolver::new();
        let one = law.replace("then: 5", "then: vijf");
        let message = resolver.load_from_yaml(&one).unwrap_err().to_string();
        assert!(message.contains("(1 finding):"), "{message}");
    }

    /// A law whose input `k` takes `klasse` from `doel`, declared with the
    /// given attribute lines, and `doel` with a nullable `klasse`.
    fn consumer_and_target(input_attributes: &str) -> (String, &'static str) {
        let consumer = format!(
            r#"
$id: afnemer
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        parameters:
          - name: bsn
            type: string
            required: true
        input:
          - name: k
            type: string
            {input_attributes}
            source:
              regulation: doel
              output: klasse
              parameters:
                bsn: $bsn
        output:
          - name: y
            type: boolean
        actions:
          - output: y
            value:
              operation: EQUALS
              subject: $k
              value: a
"#
        );
        let target = r#"
$id: doel
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        parameters:
          - name: bsn
            type: string
            required: true
        output:
          - name: klasse
            type: string
            nullable: true
        actions:
          - output: klasse
            value: null
"#;
        (consumer, target)
    }

    #[test]
    fn test_the_loaded_set_is_well_typed_whatever_the_load_order() {
        // Target first: the consumer is refused for taking a nullable output
        // into a non-nullable input (N5). Consumer first: the target is
        // refused for making the consumer ill-typed, and the error names the
        // consumer. Either way the set that stays loaded is well-typed.
        let (consumer, target) = consumer_and_target("");
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(target).unwrap();
        let err = resolver.load_from_yaml(&consumer).unwrap_err().to_string();
        assert!(err.contains("law 'afnemer' fails the type check"), "{err}");
        assert!(!resolver.has_law("afnemer"));

        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(&consumer).unwrap();
        let err = resolver.load_from_yaml(target).unwrap_err().to_string();
        assert!(
            err.contains("loading law 'doel' makes 'afnemer' ill-typed (1 finding):"),
            "{err}"
        );
        assert!(
            err.contains(
                "afnemer article 1 input 'k': [N5] 'k' takes 'klasse' from doel, which may be null"
            ),
            "{err}"
        );
        assert!(!resolver.has_law("doel"));
        assert!(resolver.has_law("afnemer"));

        // With the input declared nullable both orders load.
        let (consumer, target) = consumer_and_target("nullable: true");
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(&consumer).unwrap();
        resolver.load_from_yaml(target).unwrap();
        assert!(resolver.has_law("doel") && resolver.has_law("afnemer"));

        // A consumer that does not reference the new law is not the new law's
        // concern: an unrelated ill-typed law never gets loaded, and a
        // well-typed one is not re-checked into a finding.
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(&consumer).unwrap();
        resolver
            .load_from_yaml(
                &consumer
                    .replace("$id: afnemer", "$id: ander")
                    .replace("regulation: doel", "regulation: elders"),
            )
            .unwrap();
        resolver.load_from_yaml(target).unwrap();
    }

    /// A law that references nothing and fails its own type check (N1: an
    /// absence test on a non-nullable field). Only the unchecked loader takes
    /// it, which is the point: it is a law the checked loader would never have
    /// let in.
    const ILL_TYPED_STRANGER: &str = r#"
$id: vreemde
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        input:
          - name: huur
            type: amount
            source: {}
        output:
          - name: geen_huur
            type: boolean
        actions:
          - output: geen_huur
            value:
              operation: EQUALS
              subject: $huur
              value: null
"#;

    #[test]
    fn test_a_law_that_does_not_reference_the_new_one_is_not_re_checked() {
        // The re-check on load is scoped to the laws that actually read the
        // arriving law. Scoping it is not only about work: a law already in the
        // resolver that the new one has nothing to do with must not be dragged
        // into the new law's load. Here `vreemde` is ill-typed and references
        // nothing, so re-checking it would produce findings and refuse `doel`
        // for a defect `doel` neither caused nor could fix — with the error
        // saying that loading 'doel' makes 'vreemde' ill-typed, which is false.
        let (_, target) = consumer_and_target("");
        let mut resolver = RuleResolver::new();
        assert!(resolver.load_from_yaml(ILL_TYPED_STRANGER).is_err());
        resolver.load_law_unchecked(ILL_TYPED_STRANGER).unwrap();
        resolver.load_from_yaml(target).unwrap();
        assert!(resolver.has_law("doel"));
    }

    #[test]
    fn test_an_earlier_version_of_the_arriving_law_itself_is_not_a_consumer() {
        // A law that reads its own id is a consumer of every law but itself.
        // The arriving version already stands in for its own id in `check_law`
        // above, so its own older versions stay out of the consumer sweep: an
        // ill-typed v1 is superseded by v2, not something to hold v2 against.
        // Sweeping it in would make a law that repairs its own defect
        // unloadable, leaving only the broken version in the resolver.
        //
        // The self-reference is what makes this a test and not a tautology: it
        // makes v1 look like a consumer of `zelf` to everything except the
        // check on the id.
        let self_reader = r#"
$id: zelf
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        parameters:
          - name: bsn
            type: string
            required: true
        output:
          - name: klasse
            type: string
            nullable: true
        actions:
          - output: klasse
            value: null
  - number: '2'
    text: t
    machine_readable:
      execution:
        parameters:
          - name: bsn
            type: string
            required: true
        input:
          - name: k
            type: string
            source:
              regulation: zelf
              output: klasse
              parameters:
                bsn: $bsn
        output:
          - name: y
            type: boolean
        actions:
          - output: y
            value:
              operation: EQUALS
              subject: $k
              value: a
"#;
        // v1 takes its own nullable output into a non-nullable input (N5), so
        // only the unchecked loader seats it.
        let mut resolver = RuleResolver::new();
        assert!(resolver.load_from_yaml(self_reader).is_err());
        resolver.load_law_unchecked(self_reader).unwrap();
        // v2 declares that input nullable and is well-typed. It carries the
        // same id, so the broken v1 is not one of its consumers.
        let v2 = self_reader
            .replace(
                "publication_date: '2025-01-01'\nvalid_from: '2025-01-01'",
                "publication_date: '2026-01-01'\nvalid_from: '2026-01-01'",
            )
            .replace(
                "          - name: k\n            type: string\n",
                "          - name: k\n            type: string\n            nullable: true\n",
            );
        assert_ne!(v2, self_reader);
        resolver.load_from_yaml(&v2).unwrap();
        assert_eq!(resolver.version_count(), 2);
    }

    #[test]
    fn test_a_new_version_of_a_law_is_held_against_its_consumers() {
        // The consumer was fine against version 1 (non-nullable output). A
        // version 2 that makes the output nullable would make the consumer
        // ill-typed, and is refused.
        let (consumer, target) = consumer_and_target("");
        let v1 = target
            .replace("            nullable: true\n", "")
            .replace("value: null", "value: a")
            .replace(
                "publication_date: '2025-01-01'",
                "publication_date: '2025-01-01'\nvalid_from: '2025-01-01'",
            );
        let v2 = target.replace(
            "publication_date: '2025-01-01'",
            "publication_date: '2026-01-01'\nvalid_from: '2026-01-01'",
        );
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(&v1).unwrap();
        resolver.load_from_yaml(&consumer).unwrap();
        let refusal = resolver.load_from_yaml(&v2).unwrap_err();
        let err = refusal.to_string();
        assert!(err.contains("makes 'afnemer' ill-typed"), "{err}");
        // The records say the findings are in the consumer, not in the law
        // that was loaded.
        let diagnostics = refusal.diagnostics();
        assert!(!diagnostics.is_empty());
        for diagnostic in &diagnostics {
            assert_eq!(diagnostic.kind, crate::diagnostic::DiagnosticKind::CrossLaw);
            assert_eq!(diagnostic.law_id.as_deref(), Some("afnemer"));
        }
        assert_eq!(resolver.version_count(), 2);
    }

    #[test]
    fn test_a_delegating_law_is_held_against_its_implementations() {
        // The implementation, loaded first, declares its output nullable. The
        // delegating law then arrives with the term required and without a
        // default: loading it would leave an implementation that can hand the
        // term a null, so it is refused and the implementation is named.
        let implementing = r#"
$id: regeling
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      implements:
        - law: wet
          article: '4'
          open_term: premie
      execution:
        output:
          - name: premie
            type: number
            nullable: true
        actions:
          - output: premie
            value: null
"#;
        let delegating = r#"
$id: wet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '4'
    text: t
    machine_readable:
      open_terms:
        - id: premie
          type: number
          required: true
      execution:
        output:
          - name: premie
            type: number
        actions:
          - output: premie
            value: $premie
"#;
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(implementing).unwrap();
        let err = resolver.load_from_yaml(delegating).unwrap_err().to_string();
        assert!(
            err.contains("loading law 'wet' makes 'regeling' ill-typed"),
            "{err}"
        );
        assert!(
            err.contains("[N5] 'premie' implements the required term 'premie' of wet article 4"),
            "{err}"
        );
        // The other way round the implementation is refused itself.
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(delegating).unwrap();
        let err = resolver
            .load_from_yaml(implementing)
            .unwrap_err()
            .to_string();
        assert!(err.contains("law 'regeling' fails the type check"), "{err}");
    }

    #[test]
    fn test_load_law_unchecked_skips_the_type_check() {
        // The test-only loader exists for the run-time boundary tests; it must
        // load what the checked loader refuses.
        let (consumer, target) = consumer_and_target("");
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(target).unwrap();
        assert!(resolver.load_from_yaml(&consumer).is_err());
        assert_eq!(resolver.load_law_unchecked(&consumer).unwrap(), "afnemer");
        assert!(resolver.has_law("afnemer"));
    }

    #[test]
    fn test_resolver_version_replacement() {
        let mut resolver = RuleResolver::new();

        // Load a version
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2024-01-01", 100))
            .unwrap();
        assert_eq!(resolver.version_count(), 1);

        // Load the same version again (same valid_from) - should replace
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2024-01-01", 200))
            .unwrap();
        assert_eq!(resolver.version_count(), 1); // Still 1, replaced

        // Load a different version - should add
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2025-01-01", 300))
            .unwrap();
        assert_eq!(resolver.version_count(), 2);
    }

    #[test]
    fn test_resolver_unload_version() {
        let mut resolver = RuleResolver::new();

        // Load two versions
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2024-01-01", 100))
            .unwrap();
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2025-01-01", 200))
            .unwrap();
        assert_eq!(resolver.version_count(), 2);

        // Unload one version
        assert!(resolver.unload_law_version("test_law", Some("2024-01-01")));
        assert_eq!(resolver.version_count(), 1);
        assert!(resolver.has_law("test_law"));

        // Unload remaining version
        assert!(resolver.unload_law_version("test_law", Some("2025-01-01")));
        assert_eq!(resolver.version_count(), 0);
        assert!(!resolver.has_law("test_law"));
    }

    #[test]
    fn test_resolver_article_by_output_with_date() {
        let mut resolver = RuleResolver::new();

        // Load two versions with different article numbers
        let v1 = r#"
$id: test_law
regulatory_layer: WET
publication_date: '2024-01-01'
valid_from: '2024-01-01'
articles:
  - number: '1'
    text: Article v1
    machine_readable:
      execution:
        output:
          - name: test_output
            type: number
        actions:
          - output: test_output
            value: 100
"#;
        let v2 = r#"
$id: test_law
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '2'
    text: Article v2
    machine_readable:
      execution:
        output:
          - name: test_output
            type: number
        actions:
          - output: test_output
            value: 200
"#;
        resolver.load_from_yaml(v1).unwrap();
        resolver.load_from_yaml(v2).unwrap();

        let date_2024 = NaiveDate::from_ymd_opt(2024, 6, 1).unwrap();
        let date_2025 = NaiveDate::from_ymd_opt(2025, 6, 1).unwrap();

        // Get article for 2024 - should get v1 article
        let article = resolver
            .get_article_by_output("test_law", "test_output", Some(date_2024))
            .unwrap();
        assert_eq!(article.number, "1");

        // Get article for 2025 - should get v2 article
        let article = resolver
            .get_article_by_output("test_law", "test_output", Some(date_2025))
            .unwrap();
        assert_eq!(article.number, "2");
    }

    #[test]
    fn test_resolver_mixed_valid_from() {
        // Test mixing laws with and without valid_from
        let mut resolver = RuleResolver::new();

        // Load version without valid_from
        resolver.load_from_yaml(make_test_law()).unwrap();

        // Load version with valid_from
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2025-01-01", 200))
            .unwrap();

        assert_eq!(resolver.version_count(), 2);

        // The version with valid_from should be sorted first (has a date)
        // Version without valid_from should match any date
        let date_2024 = NaiveDate::from_ymd_opt(2024, 6, 1).unwrap();
        let law = resolver.get_law_for_date("test_law", Some(date_2024));
        assert!(law.is_some()); // The None valid_from version should match
    }

    // -------------------------------------------------------------------------
    // New Method Tests
    // -------------------------------------------------------------------------

    #[test]
    fn test_resolver_output_count() {
        let mut resolver = RuleResolver::new();
        assert_eq!(resolver.output_count(), 0);

        resolver.load_from_yaml(make_test_law()).unwrap();
        assert_eq!(resolver.output_count(), 1);
    }

    #[test]
    fn test_resolver_list_all_outputs() {
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_test_law()).unwrap();

        let outputs = resolver.list_all_outputs();
        assert_eq!(outputs.len(), 1);
        assert!(outputs.contains(&("test_law", "test_output")));
    }

    // -------------------------------------------------------------------------
    // Implements Index (IoC) Tests
    // -------------------------------------------------------------------------

    fn make_law_with_open_term() -> &'static str {
        r#"
$id: wet_op_de_zorgtoeslag
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '4'
    text: De standaardpremie wordt vastgesteld bij ministeriele regeling
    machine_readable:
      open_terms:
        - id: standaardpremie
          type: amount
          required: true
          delegated_to: minister
          delegation_type: MINISTERIELE_REGELING
      execution:
        output:
          - name: standaardpremie
            type: number
        actions:
          - output: standaardpremie
            value: 0
"#
    }

    fn make_implementing_regulation() -> &'static str {
        r#"
$id: regeling_standaardpremie
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: De standaardpremie bedraagt 1928
    machine_readable:
      implements:
        - law: wet_op_de_zorgtoeslag
          article: '4'
          open_term: standaardpremie
          gelet_op: "Gelet op artikel 4 van de Wet op de zorgtoeslag"
      execution:
        output:
          - name: standaardpremie
            type: number
        actions:
          - output: standaardpremie
            value: 1928
"#
    }

    fn make_implementing_regulation_older() -> &'static str {
        r#"
$id: regeling_standaardpremie_2024
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2024-01-01'
valid_from: '2024-01-01'
articles:
  - number: '1'
    text: De standaardpremie bedraagt 1889
    machine_readable:
      implements:
        - law: wet_op_de_zorgtoeslag
          article: '4'
          open_term: standaardpremie
          gelet_op: "Gelet op artikel 4 van de Wet op de zorgtoeslag"
      execution:
        output:
          - name: standaardpremie
            type: number
        actions:
          - output: standaardpremie
            value: 1889
"#
    }

    /// The open term as the declaring article declares it — the same value the
    /// service hands to `find_implementations`, rather than one built in the
    /// test, so the tests cannot drift from what the corpus actually says.
    fn open_term<'a>(
        resolver: &'a RuleResolver,
        law_id: &str,
        article: &str,
        term_id: &str,
    ) -> &'a OpenTerm {
        resolver
            .get_law(law_id)
            .and_then(|law| law.find_article_by_number(article))
            .and_then(|a| a.get_open_terms())
            .and_then(|terms| terms.iter().find(|t| t.id == term_id))
            .unwrap_or_else(|| {
                panic!("{law_id} article {article} should declare open term '{term_id}'")
            })
    }

    #[test]
    fn test_implements_index_populated() {
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_law_with_open_term()).unwrap();
        resolver
            .load_from_yaml(make_implementing_regulation())
            .unwrap();

        // Index should be populated
        assert_eq!(resolver.implements_count(), 1);

        // Look up
        let results = resolver
            .find_implementations(
                "wet_op_de_zorgtoeslag",
                "4",
                open_term(&resolver, "wet_op_de_zorgtoeslag", "4", "standaardpremie"),
                None,
                &HashMap::new(),
            )
            .unwrap()
            .implementations;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0.id, "regeling_standaardpremie");
        assert_eq!(results[0].1.number, "1");
    }

    #[test]
    fn test_implements_index_no_match() {
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_law_with_open_term()).unwrap();
        // No implementing regulation loaded

        let results = resolver
            .find_implementations(
                "wet_op_de_zorgtoeslag",
                "4",
                open_term(&resolver, "wet_op_de_zorgtoeslag", "4", "standaardpremie"),
                None,
                &HashMap::new(),
            )
            .unwrap()
            .implementations;
        assert!(results.is_empty());
    }

    #[test]
    fn test_implements_index_priority_lex_posterior() {
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_law_with_open_term()).unwrap();
        resolver
            .load_from_yaml(make_implementing_regulation_older())
            .unwrap();
        resolver
            .load_from_yaml(make_implementing_regulation())
            .unwrap();

        assert_eq!(resolver.implements_count(), 2);

        let results = resolver
            .find_implementations(
                "wet_op_de_zorgtoeslag",
                "4",
                open_term(&resolver, "wet_op_de_zorgtoeslag", "4", "standaardpremie"),
                None,
                &HashMap::new(),
            )
            .unwrap()
            .implementations;
        assert_eq!(results.len(), 2);
        // Winner (newest) should be first
        assert_eq!(results[0].0.id, "regeling_standaardpremie");
        assert_eq!(results[1].0.id, "regeling_standaardpremie_2024");
    }

    // -------------------------------------------------------------------------
    // Delegation gate: who the law authorises to fill an open term
    // -------------------------------------------------------------------------

    /// A beleidsregel claiming an open term that the law reserves for a
    /// ministeriële regeling. Uitvoeringsbeleid is not an algemeen verbindend
    /// voorschrift, so it cannot fill a delegated term however recent it is.
    fn make_beleidsregel_claiming_standaardpremie() -> &'static str {
        r#"
$id: beleidsregel_standaardpremie
regulatory_layer: BELEIDSREGEL
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: De standaardpremie bedraagt 2500
    machine_readable:
      implements:
        - law: wet_op_de_zorgtoeslag
          article: '4'
          open_term: standaardpremie
      execution:
        output:
          - name: standaardpremie
            type: number
        actions:
          - output: standaardpremie
            value: 2500
"#
    }

    #[test]
    fn test_find_implementations_rejects_wrong_delegation_layer() {
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_law_with_open_term()).unwrap();
        resolver
            .load_from_yaml(make_beleidsregel_claiming_standaardpremie())
            .unwrap();

        // The declaration is indexed — the gate is about competence, not indexing.
        assert_eq!(resolver.implements_count(), 1);

        let results = resolver
            .find_implementations(
                "wet_op_de_zorgtoeslag",
                "4",
                open_term(&resolver, "wet_op_de_zorgtoeslag", "4", "standaardpremie"),
                None,
                &HashMap::new(),
            )
            .unwrap()
            .implementations;
        assert!(
            results.is_empty(),
            "a BELEIDSREGEL may not fill a term delegated to a MINISTERIELE_REGELING"
        );
    }

    /// An unauthorised candidate on a higher layer must not shadow the
    /// authorised one. When the gate ran after priority, a WET claiming a term
    /// reserved for a ministeriële regeling won on lex superior and was then
    /// refused, which left the valid regeling unreachable (RFC-036 draft, §7).
    /// The gate filters first, so the regeling wins and the WET is on record.
    #[test]
    fn test_find_implementations_refused_higher_layer_does_not_shadow_the_authorised_one() {
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_law_with_open_term()).unwrap();
        resolver
            .load_from_yaml(make_implementing_regulation())
            .unwrap();
        resolver
            .load_from_yaml(
                r#"
$id: wet_die_de_premie_claimt
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: De standaardpremie bedraagt 9999
    machine_readable:
      implements:
        - law: wet_op_de_zorgtoeslag
          article: '4'
          open_term: standaardpremie
      execution:
        output:
          - name: standaardpremie
            type: number
        actions:
          - output: standaardpremie
            value: 9999
"#,
            )
            .unwrap();

        let lookup = resolver
            .find_implementations(
                "wet_op_de_zorgtoeslag",
                "4",
                open_term(&resolver, "wet_op_de_zorgtoeslag", "4", "standaardpremie"),
                None,
                &HashMap::new(),
            )
            .unwrap();

        let ids: Vec<&str> = lookup
            .implementations
            .iter()
            .map(|(law, _)| law.id.as_str())
            .collect();
        assert_eq!(
            ids,
            vec!["regeling_standaardpremie"],
            "only the authorised regeling is a candidate"
        );
        assert_eq!(lookup.refusals.len(), 1);
        assert_eq!(lookup.refusals[0].refused_law, "wet_die_de_premie_claimt");
        assert_eq!(lookup.refusals[0].refused_layer, "WET");
    }

    /// A refused candidate is skipped, but not without a word: the lookup
    /// hands the caller what was offered, by whom, and which layer the law
    /// reserves the term for.
    #[test]
    fn test_find_implementations_reports_the_refused_candidate() {
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_law_with_open_term()).unwrap();
        resolver
            .load_from_yaml(make_beleidsregel_claiming_standaardpremie())
            .unwrap();

        let lookup = resolver
            .find_implementations(
                "wet_op_de_zorgtoeslag",
                "4",
                open_term(&resolver, "wet_op_de_zorgtoeslag", "4", "standaardpremie"),
                None,
                &HashMap::new(),
            )
            .unwrap();

        assert_eq!(
            lookup.refusals,
            vec![DelegationRefusal {
                declaring_law: "wet_op_de_zorgtoeslag".to_string(),
                declaring_article: "4".to_string(),
                open_term: "standaardpremie".to_string(),
                required_layer: "MINISTERIELE_REGELING".to_string(),
                refused_law: "beleidsregel_standaardpremie".to_string(),
                refused_article: "1".to_string(),
                refused_layer: "BELEIDSREGEL".to_string(),
            }],
            "a refused implementation must be reported, not dropped"
        );

        let message = lookup.refusals[0].message();
        for part in [
            "beleidsregel_standaardpremie",
            "BELEIDSREGEL",
            "standaardpremie",
            "wet_op_de_zorgtoeslag",
            "MINISTERIELE_REGELING",
        ] {
            assert!(
                message.contains(part),
                "the refusal message must name {part}: {message}"
            );
        }
    }

    /// A candidate rejected for scope is not a refusal: a verordening from
    /// another municipality does not apply to this case, which is a property of
    /// the case and not a defect in the corpus.
    #[test]
    fn test_find_implementations_scope_mismatch_is_not_a_refusal() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(make_law_with_open_term_scoped())
            .unwrap();
        resolver
            .load_from_yaml(&make_scoped_implementation(
                "verordening_g0363",
                "gemeente_code: 'GM0363'",
                7,
            ))
            .unwrap();

        let lookup = resolver
            .find_implementations(
                "kaderwet",
                "1",
                open_term(&resolver, "kaderwet", "1", "tarief"),
                None,
                &scope_of("gemeente_code", "GM0599"),
            )
            .unwrap();

        assert!(lookup.implementations.is_empty());
        assert!(
            lookup.refusals.is_empty(),
            "another municipality's verordening is silently inapplicable, not refused"
        );
    }

    /// The gate must not merely demote an unauthorised candidate: the
    /// ministeriële regeling wins even though the beleidsregel is newer, and
    /// the beleidsregel does not appear among the results at all.
    #[test]
    fn test_find_implementations_wrong_layer_does_not_shadow_authorised_one() {
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_law_with_open_term()).unwrap();
        resolver
            .load_from_yaml(make_beleidsregel_claiming_standaardpremie())
            .unwrap();
        resolver
            .load_from_yaml(make_implementing_regulation())
            .unwrap();

        let results = resolver
            .find_implementations(
                "wet_op_de_zorgtoeslag",
                "4",
                open_term(&resolver, "wet_op_de_zorgtoeslag", "4", "standaardpremie"),
                None,
                &HashMap::new(),
            )
            .unwrap()
            .implementations;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0.id, "regeling_standaardpremie");
    }

    /// The gate must not depend on finding the declaring term a second time.
    ///
    /// Here the term is declared on article '4' of the version in force in
    /// 2026, while the version in force in 2025 numbers the same provision '3'.
    /// A gate that re-derived `delegation_type` from the law selected for the
    /// reference date would look for article '4' in the 2025 version, find
    /// nothing, and read that miss as "this law demands no particular layer" —
    /// letting a beleidsregel fill a term reserved for a ministeriële regeling.
    /// Passing the term in makes that whole class impossible; this test holds
    /// the door shut.
    #[test]
    fn test_find_implementations_gate_holds_when_the_older_version_renumbered() {
        let mut resolver = RuleResolver::new();

        // The version in force in 2025: same provision, article '3'.
        resolver
            .load_from_yaml(
                r#"
$id: wet_hernummerd
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '3'
    text: De standaardpremie wordt vastgesteld bij ministeriele regeling
    machine_readable:
      open_terms:
        - id: standaardpremie
          type: amount
          required: true
          delegation_type: MINISTERIELE_REGELING
"#,
            )
            .unwrap();
        // The version in force in 2026: the provision is renumbered to '4'.
        resolver
            .load_from_yaml(
                r#"
$id: wet_hernummerd
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '4'
    text: De standaardpremie wordt vastgesteld bij ministeriele regeling
    machine_readable:
      open_terms:
        - id: standaardpremie
          type: amount
          required: true
          delegation_type: MINISTERIELE_REGELING
"#,
            )
            .unwrap();
        resolver
            .load_from_yaml(
                r#"
$id: beleidsregel_hernummerd
regulatory_layer: BELEIDSREGEL
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: De standaardpremie bedraagt 2500
    machine_readable:
      implements:
        - law: wet_hernummerd
          article: '4'
          open_term: standaardpremie
      execution:
        output:
          - name: standaardpremie
            type: number
        actions:
          - output: standaardpremie
            value: 2500
"#,
            )
            .unwrap();

        // Article '4' as the 2026 version declares it, evaluated against a
        // reference date on which the 2025 version is in force.
        let term = open_term(&resolver, "wet_hernummerd", "4", "standaardpremie");
        let lookup = resolver
            .find_implementations(
                "wet_hernummerd",
                "4",
                term,
                Some(NaiveDate::from_ymd_opt(2025, 6, 1).unwrap()),
                &HashMap::new(),
            )
            .unwrap();

        assert!(
            lookup.implementations.is_empty(),
            "a BELEIDSREGEL may not fill this term, whichever version of the \
             declaring law the reference date selects"
        );
        assert_eq!(
            lookup.refusals.len(),
            1,
            "and the refusal is reported: {:?}",
            lookup.refusals
        );
    }

    /// An open term without a `delegation_type` demands nothing of the layer,
    /// so uitvoeringsbeleid may fill it.
    #[test]
    fn test_find_implementations_without_delegation_type_accepts_any_layer() {
        let mut resolver = RuleResolver::new();

        resolver
            .load_from_yaml(
                r#"
$id: wet_zonder_delegatie
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Het bestuursorgaan handelt redelijkerwijs
    machine_readable:
      open_terms:
        - id: redelijke_termijn_dagen
          type: number
          required: true
"#,
            )
            .unwrap();
        resolver
            .load_from_yaml(
                r#"
$id: beleid_redelijke_termijn
regulatory_layer: UITVOERINGSBELEID
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Een redelijke termijn is acht weken
    machine_readable:
      implements:
        - law: wet_zonder_delegatie
          article: '1'
          open_term: redelijke_termijn_dagen
      execution:
        output:
          - name: redelijke_termijn_dagen
            type: number
        actions:
          - output: redelijke_termijn_dagen
            value: 56
"#,
            )
            .unwrap();

        let results = resolver
            .find_implementations(
                "wet_zonder_delegatie",
                "1",
                open_term(
                    &resolver,
                    "wet_zonder_delegatie",
                    "1",
                    "redelijke_termijn_dagen",
                ),
                None,
                &HashMap::new(),
            )
            .unwrap()
            .implementations;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0.id, "beleid_redelijke_termijn");
    }

    /// A `delegation_type` naming no known layer is an error, not a silent
    /// rejection of everything: the engine must not answer "no implementation"
    /// to a question it did not understand.
    #[test]
    fn test_find_implementations_unknown_delegation_type_is_error() {
        let mut resolver = RuleResolver::new();

        resolver
            .load_from_yaml(
                r#"
$id: wet_met_typo
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Bij ministeriele regeling wordt het bedrag vastgesteld
    machine_readable:
      open_terms:
        - id: bedrag
          type: amount
          required: true
          delegation_type: MINISTERIELE_REGELIN
"#,
            )
            .unwrap();
        resolver
            .load_from_yaml(
                r#"
$id: regeling_bedrag
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het bedrag bedraagt 100
    machine_readable:
      implements:
        - law: wet_met_typo
          article: '1'
          open_term: bedrag
      execution:
        output:
          - name: bedrag
            type: number
        actions:
          - output: bedrag
            value: 100
"#,
            )
            .unwrap();

        let err = resolver
            .find_implementations(
                "wet_met_typo",
                "1",
                open_term(&resolver, "wet_met_typo", "1", "bedrag"),
                None,
                &HashMap::new(),
            )
            .unwrap_err();
        assert!(
            matches!(err, EngineError::ResolutionError(ref m)
                if m.contains("MINISTERIELE_REGELIN") && m.contains("not a known regulatory layer")),
            "unexpected error: {err:?}"
        );
    }

    #[test]
    fn test_implements_index_unload() {
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_law_with_open_term()).unwrap();
        resolver
            .load_from_yaml(make_implementing_regulation())
            .unwrap();

        assert_eq!(resolver.implements_count(), 1);

        resolver.unload_law("regeling_standaardpremie");
        assert_eq!(resolver.implements_count(), 0);

        let results = resolver
            .find_implementations(
                "wet_op_de_zorgtoeslag",
                "4",
                open_term(&resolver, "wet_op_de_zorgtoeslag", "4", "standaardpremie"),
                None,
                &HashMap::new(),
            )
            .unwrap()
            .implementations;
        assert!(results.is_empty());
    }

    #[test]
    fn test_implements_index_backward_compat() {
        // Laws without implements should still load fine
        let mut resolver = RuleResolver::new();

        resolver.load_from_yaml(make_test_law()).unwrap();

        assert_eq!(resolver.implements_count(), 0);
        assert_eq!(resolver.law_count(), 1);
    }

    #[test]
    fn test_resolver_load_from_directory() {
        // The fictional chain the trace tests read, in the layout of the
        // corpus.
        let regulation_path =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/trace/nl");

        let mut resolver = RuleResolver::new();
        let count = resolver.load_from_directory(&regulation_path).unwrap();

        assert_eq!(
            count, 4,
            "Expected the 4 laws of the fictional chain, got {count}"
        );
        assert!(resolver.has_law("test_allowance_act"));
        assert!(resolver.has_law("test_premium_regulation"));
        assert!(resolver.has_law("test_general_administrative_act"));
    }

    // -------------------------------------------------------------------------
    // Law count limit (memory-exhaustion guard)
    // -------------------------------------------------------------------------

    /// A minimal law with its own `$id`, so the registry can be filled to the limit.
    fn make_numbered_law(n: usize, valid_from: Option<&str>) -> String {
        let valid_from_line = match valid_from {
            Some(d) => format!("valid_from: '{d}'\n"),
            None => String::new(),
        };
        format!(
            r#"
$id: filler_law_{n}
regulatory_layer: WET
publication_date: '2025-01-01'
{valid_from_line}articles:
  - number: '1'
    text: Filler article {n}
    machine_readable:
      execution:
        output:
          - name: filler_output
            type: number
        actions:
          - output: filler_output
            value: {n}
"#
        )
    }

    fn resolver_at_law_limit() -> RuleResolver {
        let mut resolver = RuleResolver::new();
        for n in 0..config::MAX_LOADED_LAWS {
            resolver
                .load_from_yaml(&make_numbered_law(n, None))
                .unwrap();
        }
        assert_eq!(resolver.version_count(), config::MAX_LOADED_LAWS);
        resolver
    }

    #[test]
    fn test_resolver_limit_rejects_a_new_law() {
        let mut resolver = resolver_at_law_limit();

        let result = resolver.load_from_yaml(&make_numbered_law(config::MAX_LOADED_LAWS, None));

        assert!(
            matches!(result, Err(EngineError::LoadError(_))),
            "a new law at the limit must be rejected, got {result:?}"
        );
        assert_eq!(resolver.version_count(), config::MAX_LOADED_LAWS);
        assert!(!resolver.has_law(&format!("filler_law_{}", config::MAX_LOADED_LAWS)));
    }

    #[test]
    fn test_resolver_limit_rejects_new_version_of_existing_law() {
        // A second version of an already-loaded law is a *new* law in the
        // registry: it adds memory, so it must hit the limit like any other.
        let mut resolver = resolver_at_law_limit();

        let result = resolver.load_from_yaml(&make_numbered_law(0, Some("2030-01-01")));

        assert!(
            matches!(result, Err(EngineError::LoadError(_))),
            "adding a new version at the limit must be rejected, got {result:?}"
        );
        assert_eq!(resolver.version_count(), config::MAX_LOADED_LAWS);
        assert_eq!(resolver.version_count_for_law("filler_law_0"), 1);
    }

    #[test]
    fn test_resolver_limit_allows_replacing_existing_version() {
        // Replacing a version (same law id, same valid_from) does not grow the
        // registry, so the limit must not block it — otherwise a full resolver
        // could never be corrected.
        let mut resolver = resolver_at_law_limit();

        resolver
            .load_from_yaml(&make_numbered_law(0, None))
            .expect("replacing an existing version at the limit must be allowed");

        assert_eq!(resolver.version_count(), config::MAX_LOADED_LAWS);
    }

    #[test]
    fn test_resolver_law_count_counts_unique_ids() {
        let mut resolver = RuleResolver::new();
        assert_eq!(resolver.law_count(), 0);

        resolver
            .load_from_yaml(&make_numbered_law(1, None))
            .unwrap();
        resolver
            .load_from_yaml(&make_numbered_law(2, None))
            .unwrap();
        assert_eq!(resolver.law_count(), 2);

        // A second version of law 1 adds a version, not a law id.
        resolver
            .load_from_yaml(&make_numbered_law(1, Some("2030-01-01")))
            .unwrap();
        assert_eq!(resolver.law_count(), 2);
        assert_eq!(resolver.version_count(), 3);
    }

    #[test]
    fn test_resolver_all_law_versions_yields_every_version() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2024-01-01", 100))
            .unwrap();
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2025-01-01", 200))
            .unwrap();
        resolver
            .load_from_yaml(&make_numbered_law(7, None))
            .unwrap();

        let mut seen: Vec<(&str, Option<&str>)> = resolver
            .all_law_versions()
            .map(|law| (law.id.as_str(), law.valid_from.as_deref()))
            .collect();
        seen.sort();

        assert_eq!(
            seen,
            vec![
                ("filler_law_7", None),
                ("test_law", Some("2024-01-01")),
                ("test_law", Some("2025-01-01")),
            ]
        );
    }

    // -------------------------------------------------------------------------
    // Version unloading
    // -------------------------------------------------------------------------

    #[test]
    fn test_resolver_unload_version_removes_only_the_named_version() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2024-01-01", 100))
            .unwrap();
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2025-01-01", 200))
            .unwrap();

        assert!(resolver.unload_law_version("test_law", Some("2024-01-01")));

        // The version that was *not* named must survive.
        assert_eq!(resolver.version_count(), 1);
        let remaining = resolver.get_law("test_law").unwrap();
        assert_eq!(remaining.valid_from, Some("2025-01-01".to_string()));
    }

    #[test]
    fn test_resolver_unload_unknown_version_is_a_no_op() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&make_test_law_with_valid_from("2024-01-01", 100))
            .unwrap();

        // Nothing matches, so nothing was removed — the caller must be told so.
        assert!(!resolver.unload_law_version("test_law", Some("1999-01-01")));
        assert!(!resolver.unload_law_version("test_law", None));
        assert_eq!(resolver.version_count(), 1);
        assert!(resolver.has_law("test_law"));

        // Unknown law id likewise.
        assert!(!resolver.unload_law_version("nonexistent", Some("2024-01-01")));
    }

    // -------------------------------------------------------------------------
    // Scope filtering (gemeentelijke / waterschaps-verordeningen)
    // -------------------------------------------------------------------------

    fn make_law_with_open_term_scoped() -> &'static str {
        r#"
$id: kaderwet
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het tarief wordt vastgesteld bij verordening
    machine_readable:
      open_terms:
        - id: tarief
          type: amount
          required: true
          delegated_to: waterschap
          delegation_type: WATERSCHAPS_VERORDENING
      execution:
        output:
          - name: tarief
            type: number
        actions:
          - output: tarief
            value: 0
"#
    }

    fn make_scoped_implementation(id: &str, scope_line: &str, value: i32) -> String {
        format!(
            r#"
$id: {id}
regulatory_layer: WATERSCHAPS_VERORDENING
publication_date: '2025-01-01'
valid_from: '2025-01-01'
{scope_line}
articles:
  - number: '1'
    text: Het tarief bedraagt {value}
    machine_readable:
      implements:
        - law: kaderwet
          article: '1'
          open_term: tarief
          gelet_op: "Gelet op artikel 1 van de Kaderwet"
      execution:
        output:
          - name: tarief
            type: number
        actions:
          - output: tarief
            value: {value}
"#
        )
    }

    fn scope_of(field: &str, code: &str) -> HashMap<String, Value> {
        let mut scope = HashMap::new();
        scope.insert(field.to_string(), Value::String(code.to_string()));
        scope
    }

    /// A scoped regulation fills an open term of its own whatever the scope:
    /// the scope picks which municipality's regulation applies to a case,
    /// and a regulation whose article declares the term already applies. A
    /// hardship clause in a verordening that sets aside one of its own
    /// articles is such a case.
    #[test]
    fn test_find_implementations_a_scoped_law_fills_its_own_term() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(
                r#"
$id: verordening_met_hardheidsclausule
regulatory_layer: GEMEENTELIJKE_VERORDENING
publication_date: '2025-01-01'
valid_from: '2025-01-01'
gemeente_code: 'GM0363'
articles:
  - number: '1'
    text: Het college weigert, tenzij artikel 2 anders bepaalt.
    machine_readable:
      open_terms:
        - id: buiten_toepassing
          type: boolean
          required: true
      execution:
        output:
          - name: geweigerd
            type: boolean
        actions:
          - output: geweigerd
            value:
              operation: NOT
              value: $buiten_toepassing
  - number: '2'
    text: Het college kan artikel 1 buiten toepassing laten.
    machine_readable:
      implements:
        - law: verordening_met_hardheidsclausule
          article: '1'
          open_term: buiten_toepassing
      execution:
        output:
          - name: buiten_toepassing
            type: boolean
        actions:
          - output: buiten_toepassing
            value: true
"#,
            )
            .unwrap();
        for scope in [HashMap::new(), scope_of("gemeente_code", "GM0599")] {
            let found = resolver
                .find_implementations(
                    "verordening_met_hardheidsclausule",
                    "1",
                    open_term(
                        &resolver,
                        "verordening_met_hardheidsclausule",
                        "1",
                        "buiten_toepassing",
                    ),
                    None,
                    &scope,
                )
                .unwrap()
                .implementations;
            assert_eq!(found.len(), 1, "scope {scope:?}");
            assert_eq!(found[0].1.number, "2");
        }
    }

    /// A regulation of the same municipality fills a term that its
    /// verordening declares, also without a scope, like the verordening
    /// itself (the college's nadere regels); one of another municipality does
    /// not.
    #[test]
    fn test_find_implementations_a_law_of_the_same_territory_fills_the_term() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(
                r#"
$id: verordening_gm0363
regulatory_layer: GEMEENTELIJKE_VERORDENING
publication_date: '2025-01-01'
valid_from: '2025-01-01'
gemeente_code: 'GM0363'
articles:
  - number: '1'
    text: Het college stelt het tarief vast.
    machine_readable:
      open_terms:
        - id: tarief
          type: number
          required: true
      execution:
        output:
          - name: bedrag
            type: number
        actions:
          - output: bedrag
            value: $tarief
"#,
            )
            .unwrap();
        for (id, code) in [
            ("nadere_regels_gm0363", "GM0363"),
            ("nadere_regels_gm0599", "GM0599"),
        ] {
            resolver
                .load_from_yaml(&format!(
                    r#"
$id: {id}
regulatory_layer: GEMEENTELIJKE_VERORDENING
publication_date: '2025-01-01'
valid_from: '2025-01-01'
gemeente_code: '{code}'
articles:
  - number: '1'
    text: Het tarief is 7.
    machine_readable:
      implements:
        - law: verordening_gm0363
          article: '1'
          open_term: tarief
      execution:
        output:
          - name: tarief
            type: number
        actions:
          - output: tarief
            value: 7
"#
                ))
                .unwrap();
        }
        // A run without a gemeente_code, as a cell makes one.
        let found = resolver
            .find_implementations(
                "verordening_gm0363",
                "1",
                open_term(&resolver, "verordening_gm0363", "1", "tarief"),
                None,
                &HashMap::new(),
            )
            .unwrap()
            .implementations;
        let ids: Vec<&str> = found.iter().map(|(law, _)| law.id.as_str()).collect();
        assert_eq!(ids, ["nadere_regels_gm0363"]);
    }

    /// Two laws share a territory only when both carry scope fields and those
    /// fields are equal; two national laws do not.
    #[test]
    fn test_shares_territory() {
        let law = |id: &str, scope: &str| {
            ArticleBasedLaw::from_yaml_str(&format!(
                r#"
$id: {id}
regulatory_layer: GEMEENTELIJKE_VERORDENING
publication_date: '2025-01-01'
valid_from: '2025-01-01'
{scope}
articles:
  - number: '1'
    text: Tekst.
"#
            ))
            .unwrap()
        };
        let national = law("a", "");
        let gm = law("b", "gemeente_code: 'GM0363'");
        let gm_other = law("c", "gemeente_code: 'GM0599'");
        let pv = law("d", "provincie_code: 'PV27'");
        let ws = law("e", "waterschap_code: 'WS0653'");
        let ws_other = law("f", "waterschap_code: 'WS0155'");
        let shares = RuleResolver::shares_territory;
        assert!(!shares(&national, &national));
        assert!(!shares(&national, &gm));
        assert!(!shares(&gm, &national));
        assert!(shares(&gm, &gm));
        assert!(!shares(&gm, &gm_other));
        assert!(shares(&pv, &pv));
        assert!(!shares(&pv, &gm));
        assert!(shares(&ws, &ws));
        assert!(!shares(&ws, &ws_other));
    }

    /// A waterschapsverordening only implements an open term for its own
    /// waterschap; another waterschap (or a national run) must not inherit it.
    #[test]
    fn test_find_implementations_filters_on_waterschap_code() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(make_law_with_open_term_scoped())
            .unwrap();
        resolver
            .load_from_yaml(&make_scoped_implementation(
                "keur_ws0653",
                "waterschap_code: 'WS0653'",
                42,
            ))
            .unwrap();

        let find = |scope: &HashMap<String, Value>| {
            resolver
                .find_implementations(
                    "kaderwet",
                    "1",
                    open_term(&resolver, "kaderwet", "1", "tarief"),
                    None,
                    scope,
                )
                .unwrap()
                .implementations
        };

        // Own waterschap: applies.
        let matching = find(&scope_of("waterschap_code", "WS0653"));
        assert_eq!(matching.len(), 1);
        assert_eq!(matching[0].0.id, "keur_ws0653");

        // Different waterschap: does not apply.
        assert!(find(&scope_of("waterschap_code", "WS0999")).is_empty());

        // No waterschap in scope at all: does not apply.
        assert!(find(&HashMap::new()).is_empty());

        // A gemeente in scope does not satisfy a waterschap requirement.
        assert!(find(&scope_of("gemeente_code", "WS0653")).is_empty());
    }

    /// The gemeente branch of the same rule, so both scope fields are pinned.
    #[test]
    fn test_find_implementations_filters_on_gemeente_code() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(make_law_with_open_term_scoped())
            .unwrap();
        resolver
            .load_from_yaml(&make_scoped_implementation(
                "verordening_g0363",
                "gemeente_code: 'GM0363'",
                7,
            ))
            .unwrap();

        let find = |scope: &HashMap<String, Value>| {
            resolver
                .find_implementations(
                    "kaderwet",
                    "1",
                    open_term(&resolver, "kaderwet", "1", "tarief"),
                    None,
                    scope,
                )
                .unwrap()
                .implementations
        };

        assert_eq!(find(&scope_of("gemeente_code", "GM0363")).len(), 1);
        assert!(find(&scope_of("gemeente_code", "GM0599")).is_empty());
        assert!(find(&HashMap::new()).is_empty());
    }

    /// The provincie branch, which the comment on `matches_scope` already
    /// promised while the code did not have it: a provinciale verordening was
    /// national as far as the resolver was concerned.
    #[test]
    fn test_find_implementations_filters_on_provincie_code() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(
                r#"
$id: kaderwet_provinciaal
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het tarief wordt vastgesteld bij provinciale verordening
    machine_readable:
      open_terms:
        - id: tarief
          type: amount
          required: true
          delegated_to: provinciale staten
          delegation_type: PROVINCIALE_VERORDENING
"#,
            )
            .unwrap();
        resolver
            .load_from_yaml(
                r#"
$id: verordening_pv27
regulatory_layer: PROVINCIALE_VERORDENING
publication_date: '2025-01-01'
valid_from: '2025-01-01'
provincie_code: PV27
articles:
  - number: '1'
    text: Het tarief bedraagt 12
    machine_readable:
      implements:
        - law: kaderwet_provinciaal
          article: '1'
          open_term: tarief
      execution:
        output:
          - name: tarief
            type: number
        actions:
          - output: tarief
            value: 12
"#,
            )
            .unwrap();

        let find = |scope: &HashMap<String, Value>| {
            resolver
                .find_implementations(
                    "kaderwet_provinciaal",
                    "1",
                    open_term(&resolver, "kaderwet_provinciaal", "1", "tarief"),
                    None,
                    scope,
                )
                .unwrap()
                .implementations
        };

        assert_eq!(find(&scope_of("provincie_code", "PV27")).len(), 1);
        assert!(find(&scope_of("provincie_code", "PV26")).is_empty());
        assert!(find(&HashMap::new()).is_empty());
        // A gemeente in scope does not satisfy a provincie requirement.
        assert!(find(&scope_of("gemeente_code", "PV27")).is_empty());
    }

    // -------------------------------------------------------------------------
    // Index bookkeeping: hooks, overrides, procedures
    // -------------------------------------------------------------------------

    fn make_law_with_hook(id: &str, article: &str, decision_type: Option<&str>) -> String {
        let decision_type_line = match decision_type {
            Some(dt) => format!("            decision_type: {dt}\n"),
            None => String::new(),
        };
        format!(
            r#"
$id: {id}
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '{article}'
    text: Hook article
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            legal_character: BESCHIKKING
            stage: BESLUIT
{decision_type_line}      execution:
        output:
          - name: hook_output_{id}
            type: number
        actions:
          - output: hook_output_{id}
            value: 1
"#
        )
    }

    fn make_law_with_override(id: &str, output: &str) -> String {
        format!(
            r#"
$id: {id}
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '69'
    text: In afwijking van artikel 1 van de doelwet
    machine_readable:
      overrides:
        - law: doelwet
          article: '1'
          output: {output}
      execution:
        output:
          - name: {output}
            type: number
        actions:
          - output: {output}
            value: 4
"#
        )
    }

    fn make_override_target() -> &'static str {
        r#"
$id: doelwet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: De termijn bedraagt zes weken
    machine_readable:
      execution:
        output:
          - name: bezwaartermijn_weken
            type: number
        actions:
          - output: bezwaartermijn_weken
            value: 6
"#
    }

    fn make_law_with_procedure(id: &str, legal_character: &str, proc_id: &str) -> String {
        format!(
            r#"
$id: {id}
regulatory_layer: WET
publication_date: '2025-01-01'
procedure:
  - id: {proc_id}
    default: true
    applies_to:
      legal_character: {legal_character}
    stages:
      - name: AANVRAAG
        description: Belanghebbende dient aanvraag in
      - name: BESLUIT
        description: Bestuursorgaan neemt besluit
articles:
  - number: '1'
    text: Procedure-artikel
    machine_readable:
      execution:
        output:
          - name: proc_output_{proc_id}
            type: number
        actions:
          - output: proc_output_{proc_id}
            value: 1
"#
        )
    }

    /// Loading an unrelated law rebuilds only *its own* index entries. It must
    /// not evict the hooks, overrides and procedures other laws registered.
    #[test]
    fn test_loading_a_law_keeps_other_laws_indexes() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_override_target()).unwrap();
        resolver
            .load_from_yaml(&make_law_with_override(
                "afwijkingswet",
                "bezwaartermijn_weken",
            ))
            .unwrap();
        resolver
            .load_from_yaml(&make_law_with_hook("hookwet", "3:46", None))
            .unwrap();
        resolver
            .load_from_yaml(&make_law_with_procedure(
                "procedurewet",
                "BESCHIKKING",
                "beschikking",
            ))
            .unwrap();

        // Now load something entirely unrelated.
        resolver.load_from_yaml(make_test_law()).unwrap();

        let overrides = resolver.find_overrides("doelwet", "1", "bezwaartermijn_weken");
        assert_eq!(overrides.len(), 1);
        assert_eq!(overrides[0].law_id, "afwijkingswet");

        let hooks = resolver.find_hooks(
            HookPoint::PostActions,
            "BESCHIKKING",
            None,
            "BESLUIT",
            ("x", "1"),
        );
        assert_eq!(hooks.len(), 1);
        assert_eq!(hooks[0].law_id, "hookwet");

        assert!(resolver.find_procedure("BESCHIKKING", None, None).is_some());
        assert!(
            resolver
                .find_procedure("BESCHIKKING", Some("beschikking"), None)
                .is_some()
        );
    }

    /// Unloading one law must remove exactly that law's index entries and leave
    /// every other law's entries intact.
    #[test]
    fn test_unloading_a_law_leaves_other_laws_indexes_intact() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_override_target()).unwrap();
        resolver
            .load_from_yaml(&make_law_with_override(
                "afwijkingswet_a",
                "bezwaartermijn_weken",
            ))
            .unwrap();
        resolver
            .load_from_yaml(&make_law_with_override(
                "afwijkingswet_b",
                "bezwaartermijn_weken",
            ))
            .unwrap();
        resolver
            .load_from_yaml(&make_law_with_hook("hookwet_a", "3:46", None))
            .unwrap();
        resolver
            .load_from_yaml(&make_law_with_hook("hookwet_b", "3:47", None))
            .unwrap();
        resolver
            .load_from_yaml(&make_law_with_procedure(
                "procedurewet_a",
                "BESCHIKKING",
                "beschikking",
            ))
            .unwrap();
        resolver
            .load_from_yaml(&make_law_with_procedure(
                "procedurewet_b",
                "ALGEMEEN_VERBINDEND_VOORSCHRIFT",
                "avv",
            ))
            .unwrap();

        assert!(resolver.unload_law("afwijkingswet_a"));
        assert!(resolver.unload_law("hookwet_a"));
        assert!(resolver.unload_law("procedurewet_a"));

        // Overrides: only b survives, and it is really b.
        let overrides = resolver.find_overrides("doelwet", "1", "bezwaartermijn_weken");
        assert_eq!(overrides.len(), 1);
        assert_eq!(overrides[0].law_id, "afwijkingswet_b");

        // Hooks: only b survives, and it is really b.
        let hooks = resolver.find_hooks(
            HookPoint::PostActions,
            "BESCHIKKING",
            None,
            "BESLUIT",
            ("x", "1"),
        );
        assert_eq!(hooks.len(), 1);
        assert_eq!(hooks[0].law_id, "hookwet_b");

        // Procedures: the unloaded law's procedure is gone, the other remains.
        assert!(resolver.find_procedure("BESCHIKKING", None, None).is_none());
        assert!(
            resolver
                .find_procedure("ALGEMEEN_VERBINDEND_VOORSCHRIFT", None, None)
                .is_some()
        );
    }

    // -------------------------------------------------------------------------
    // Fail-open: what cannot be determined must not read as "no requirement"
    // -------------------------------------------------------------------------

    /// A `valid_from` that is neither a date nor an internal reference is a
    /// typo, and a typo used to read as "this version has no start date", which
    /// put it in force on every date there is. Refused at load, like `valid_to`.
    #[test]
    fn test_a_malformed_valid_from_is_refused_at_load() {
        let mut resolver = RuleResolver::new();
        let err = resolver
            .load_from_yaml(
                r#"
$id: wet_met_kapotte_datum
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2023-02-30'
articles: []
"#,
            )
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("valid_from") && err.contains("2023-02-30"),
            "the error must name the field and the value: {err}"
        );
        assert_eq!(resolver.law_count(), 0, "the law must not be half-loaded");
    }

    /// A `#`-reference is the one non-date form the schema allows: the law says
    /// its commencement is fixed elsewhere. It loads, but selection refuses to
    /// pretend it knows the answer.
    #[test]
    fn test_an_internal_reference_valid_from_loads_but_does_not_select() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(
                r#"
$id: wet_bij_kb
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '#artikel_12'
articles:
  - number: '1'
    text: Deze wet treedt in werking op een bij koninklijk besluit te bepalen tijdstip
    machine_readable:
      execution:
        output:
          - name: bedrag
            type: number
        actions:
          - output: bedrag
            value: 1
"#,
            )
            .unwrap();

        let reason = resolver
            .get_law_for_date_result("wet_bij_kb", NaiveDate::from_ymd_opt(2025, 6, 1).unwrap())
            .unwrap_err();
        assert_eq!(
            reason,
            SelectionReason::UndeterminedStart("#artikel_12".to_string()),
            "an undetermined commencement must be reported, not read as 'always in force'"
        );
    }

    /// A `#` with nothing behind it references nothing.
    ///
    /// The schema pins the two forms a `valid_from` may take, and the reference
    /// form is `#.+`: a bare `#` names no article, so it is a typo and not a
    /// commencement fixed elsewhere. Admitting it as a reference would carry a
    /// typo past the load-time refusal, which is the whole point of that check,
    /// and leave it to be re-read later as a start date the law does not give.
    #[test]
    fn test_a_bare_hash_valid_from_is_refused_at_load() {
        let mut resolver = RuleResolver::new();
        let err = resolver
            .load_from_yaml(
                r#"
$id: wet_met_kaal_hekje
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '#'
articles: []
"#,
            )
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("valid_from") && err.contains("internal reference"),
            "a bare '#' is neither a date nor a reference, and the error must say so: {err}"
        );
        assert_eq!(resolver.law_count(), 0);
    }

    /// The refusal is about this date, not about the law: a version with a real
    /// date that covers the reference date still answers, even when an older
    /// version leaves its commencement to a koninklijk besluit.
    #[test]
    fn test_an_undetermined_older_version_does_not_block_a_dated_one() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(
                r#"
$id: wet_gemengd
regulatory_layer: WET
publication_date: '2020-01-01'
valid_from: '#artikel_12'
articles: []
"#,
            )
            .unwrap();
        resolver
            .load_from_yaml(
                r#"
$id: wet_gemengd
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles: []
"#,
            )
            .unwrap();

        let selected = resolver
            .get_law_for_date_result("wet_gemengd", NaiveDate::from_ymd_opt(2025, 6, 1).unwrap())
            .expect("the dated version covers this date");
        assert_eq!(selected.valid_from.as_deref(), Some("2025-01-01"));

        // Before that version commenced, the only candidate left is the one
        // whose start date the file does not give.
        let reason = resolver
            .get_law_for_date_result("wet_gemengd", NaiveDate::from_ymd_opt(2021, 6, 1).unwrap())
            .unwrap_err();
        assert_eq!(
            reason,
            SelectionReason::UndeterminedStart("#artikel_12".to_string())
        );
    }

    /// A hook with no `legal_character` has no key to be filed under, so it
    /// would be dropped and never fire while the article claiming it stays.
    /// The law is refused instead.
    #[test]
    fn test_a_hook_without_legal_character_is_refused_at_load() {
        let mut resolver = RuleResolver::new();
        let err = resolver
            .load_from_yaml(
                r#"
$id: wet_met_stille_hook
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '3:46'
    text: Een besluit dient te berusten op een deugdelijke motivering
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            stage: BESLUIT
      execution:
        output:
          - name: motivering_vereist
            type: boolean
        actions:
          - output: motivering_vereist
            value: true
"#,
            )
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("3:46") && err.contains("legal_character"),
            "the error must name the article and what it lacks: {err}"
        );
        assert_eq!(resolver.law_count(), 0);
    }

    /// A procedure asked for by name and not found is a defect, and must be
    /// distinguishable from "this legal character has no procedure at all".
    #[test]
    fn test_procedure_lookup_distinguishes_absent_from_missing() {
        let mut resolver = RuleResolver::new();

        // Nothing loaded: no procedure exists for this character.
        assert_eq!(
            resolver.find_procedure_reported("BESCHIKKING", None, None),
            Err(ProcedureMiss::NoneForCharacter)
        );

        resolver
            .load_from_yaml(&make_law_with_procedure(
                "awb_test",
                "BESCHIKKING",
                "beschikking",
            ))
            .unwrap();

        // The default is found by character, and by its own name.
        assert!(
            resolver
                .find_procedure_reported("BESCHIKKING", None, None)
                .is_ok()
        );
        assert!(
            resolver
                .find_procedure_reported("BESCHIKKING", Some("beschikking"), None)
                .is_ok()
        );

        // A named procedure that no law defines is a different answer.
        assert_eq!(
            resolver.find_procedure_reported("BESCHIKKING", Some("beschikking_uov"), None),
            Err(ProcedureMiss::NamedNotFound("beschikking_uov".to_string())),
            "asking for a procedure by name and missing it must not read as 'no procedure'"
        );

        // And another character still has none at all.
        assert_eq!(
            resolver.find_procedure_reported("TOETS", None, None),
            Err(ProcedureMiss::NoneForCharacter)
        );
    }

    /// A version of a procedural law, valid from `valid_from`, that defines
    /// the procedure `beschikking` for a BESCHIKKING with `stages`, as the
    /// default when `default` holds. No stages means it defines none.
    fn procedural_law_version(valid_from: &str, stages: &[&str], default: bool) -> String {
        let procedure = if stages.is_empty() {
            String::new()
        } else {
            let stages: String = stages
                .iter()
                .map(|s| format!("      - name: {s}\n"))
                .collect();
            format!(
                "procedure:\n  - id: beschikking\n    default: {default}\n    applies_to:\n      \
                 legal_character: BESCHIKKING\n    stages:\n{stages}"
            )
        };
        format!(
            r#"
$id: procedurewet
regulatory_layer: WET
publication_date: '{valid_from}'
valid_from: '{valid_from}'
{procedure}articles:
  - number: '1'
    text: Procedure-artikel
    machine_readable:
      execution:
        output:
          - name: procedure_artikel
            type: number
        actions:
          - output: procedure_artikel
            value: 1
"#
        )
    }

    fn date(y: i32, m: u32, d: u32) -> Option<NaiveDate> {
        NaiveDate::from_ymd_opt(y, m, d)
    }

    /// The stage names of the procedure found for a BESCHIKKING on `on`.
    fn stages_on(
        resolver: &RuleResolver,
        procedure_id: Option<&str>,
        on: Option<NaiveDate>,
    ) -> std::result::Result<Vec<String>, ProcedureMiss> {
        resolver
            .find_procedure_reported("BESCHIKKING", procedure_id, on)
            .map(|def| def.stages.iter().map(|s| s.name.clone()).collect())
    }

    /// The procedure index spans the versions, and the definition comes from
    /// the version in force on the date: a decision of 2025 follows the
    /// procedure as the law of 2025 defines it, not the newest.
    #[test]
    fn a_procedure_is_read_from_the_version_in_force() {
        let mut resolver = RuleResolver::new();
        for (valid_from, stages) in [
            ("2024-01-01", &["BESLUIT"][..]),
            ("2026-01-01", &["BESLUIT", "BEKENDMAKING"][..]),
        ] {
            resolver
                .load_from_yaml(&procedural_law_version(valid_from, stages, true))
                .unwrap();
        }

        assert_eq!(
            stages_on(&resolver, None, date(2025, 6, 1)),
            Ok(vec!["BESLUIT".to_string()])
        );
        assert_eq!(
            stages_on(&resolver, Some("beschikking"), date(2026, 6, 1)),
            Ok(vec!["BESLUIT".to_string(), "BEKENDMAKING".to_string()])
        );
        // Without a date, the newest version answers.
        assert_eq!(
            stages_on(&resolver, None, None),
            Ok(vec!["BESLUIT".to_string(), "BEKENDMAKING".to_string()])
        );
    }

    /// A procedure a later version adds does not apply before it, and one a
    /// later version drops still applies on the dates of the version that
    /// defined it.
    #[test]
    fn a_procedure_applies_only_while_a_version_in_force_defines_it() {
        let mut added = RuleResolver::new();
        added
            .load_from_yaml(&procedural_law_version("2024-01-01", &[], true))
            .unwrap();
        added
            .load_from_yaml(&procedural_law_version("2026-01-01", &["BESLUIT"], true))
            .unwrap();
        assert_eq!(
            stages_on(&added, None, date(2025, 6, 1)),
            Err(ProcedureMiss::NoneForCharacter),
            "the version in force defines no procedure: an ordinary fact"
        );
        assert_eq!(
            stages_on(&added, Some("beschikking"), date(2025, 6, 1)),
            Err(ProcedureMiss::NamedNotFound("beschikking".to_string())),
        );
        assert!(stages_on(&added, None, date(2026, 6, 1)).is_ok());

        let mut dropped = RuleResolver::new();
        dropped
            .load_from_yaml(&procedural_law_version("2024-01-01", &["BESLUIT"], true))
            .unwrap();
        dropped
            .load_from_yaml(&procedural_law_version("2026-01-01", &[], true))
            .unwrap();
        assert!(stages_on(&dropped, None, date(2025, 6, 1)).is_ok());
        assert_eq!(
            stages_on(&dropped, None, date(2026, 6, 1)),
            Err(ProcedureMiss::NoneForCharacter)
        );
    }

    /// A version that still defines the procedure, but no longer as the
    /// default, gives no default on its dates.
    #[test]
    fn a_default_is_read_from_the_version_in_force() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&procedural_law_version("2024-01-01", &["BESLUIT"], true))
            .unwrap();
        resolver
            .load_from_yaml(&procedural_law_version("2026-01-01", &["BESLUIT"], false))
            .unwrap();
        assert!(stages_on(&resolver, None, date(2025, 6, 1)).is_ok());
        assert_eq!(
            stages_on(&resolver, None, date(2026, 6, 1)),
            Err(ProcedureMiss::NoneForCharacter)
        );
        assert!(stages_on(&resolver, Some("beschikking"), date(2026, 6, 1)).is_ok());
    }

    /// A procedure whose law has no version in force on the date is not
    /// reported as absent: whether its stages apply is not established.
    #[test]
    fn a_procedure_of_a_law_not_yet_in_force_is_not_reported_as_absent() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&procedural_law_version("2026-01-01", &["BESLUIT"], true))
            .unwrap();
        for asked in [None, Some("beschikking")] {
            match stages_on(&resolver, asked, date(2025, 6, 1)) {
                Err(ProcedureMiss::NotInForce { law_id, reason }) => {
                    assert_eq!(law_id, "procedurewet");
                    assert_eq!(reason, SelectionReason::NotYetInForce.describe());
                }
                other => panic!("expected NotInForce for {asked:?}, got {other:?}"),
            }
        }
    }

    /// Of two laws that declare the default, one in force that no longer
    /// defines it has answered: the other not being in force yet does not
    /// make the answer unknown.
    #[test]
    fn a_declarer_in_force_answers_before_one_not_in_force() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&procedural_law_version("2024-01-01", &[], true))
            .unwrap();
        resolver
            .load_from_yaml(&procedural_law_version("2026-01-01", &["BESLUIT"], true))
            .unwrap();
        resolver
            .load_from_yaml(
                &procedural_law_version("2027-01-01", &["BESLUIT"], true)
                    .replace("$id: procedurewet", "$id: latere_procedurewet"),
            )
            .unwrap();
        assert_eq!(
            stages_on(&resolver, None, date(2025, 6, 1)),
            Err(ProcedureMiss::NoneForCharacter)
        );
        assert!(stages_on(&resolver, None, date(2027, 6, 1)).is_ok());
    }

    /// The overrides index spans the versions: an override only an older
    /// version declares is offered, and unloading that version takes it out.
    #[test]
    fn an_override_is_indexed_from_every_version() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_override_target()).unwrap();
        let older = make_law_with_override("lex_specialis", "bezwaartermijn_weken").replace(
            "publication_date: '2025-01-01'",
            "publication_date: '2024-01-01'\nvalid_from: '2024-01-01'",
        );
        resolver.load_from_yaml(&older).unwrap();
        resolver
            .load_from_yaml(
                &procedural_law_version("2026-01-01", &[], true)
                    .replace("$id: procedurewet", "$id: lex_specialis"),
            )
            .unwrap();

        let offered = resolver.find_overrides("doelwet", "1", "bezwaartermijn_weken");
        assert_eq!(
            offered,
            [LawArticleRef {
                law_id: "lex_specialis".to_string(),
                article_number: "69".to_string(),
            }]
        );

        assert!(resolver.unload_law_version("lex_specialis", Some("2024-01-01")));
        assert!(
            resolver
                .find_overrides("doelwet", "1", "bezwaartermijn_weken")
                .is_empty()
        );
    }

    /// The output index must lose exactly the unloaded law's outputs.
    #[test]
    fn test_unloading_a_law_leaves_other_laws_outputs_indexed() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_test_law()).unwrap();
        resolver
            .load_from_yaml(&make_numbered_law(3, None))
            .unwrap();

        assert!(resolver.unload_law("test_law"));

        assert_eq!(
            resolver.list_all_outputs(),
            vec![("filler_law_3", "filler_output")]
        );
        assert_eq!(resolver.output_count(), 1);
    }

    /// Unloading one implementing regulation must not take its siblings with it.
    #[test]
    fn test_unloading_one_implementor_keeps_the_others() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_law_with_open_term()).unwrap();
        resolver
            .load_from_yaml(make_implementing_regulation_older())
            .unwrap();
        resolver
            .load_from_yaml(make_implementing_regulation())
            .unwrap();
        assert_eq!(resolver.implements_count(), 2);

        resolver.unload_law("regeling_standaardpremie_2024");

        assert_eq!(resolver.implements_count(), 1);
        let results = resolver
            .find_implementations(
                "wet_op_de_zorgtoeslag",
                "4",
                open_term(&resolver, "wet_op_de_zorgtoeslag", "4", "standaardpremie"),
                None,
                &HashMap::new(),
            )
            .unwrap()
            .implementations;
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0.id, "regeling_standaardpremie");
    }

    // -------------------------------------------------------------------------
    // Hook filtering
    // -------------------------------------------------------------------------

    /// The hooks index spans the versions, and files a hook that two versions
    /// declare alike once.
    #[test]
    fn a_hook_two_versions_declare_alike_is_indexed_once() {
        let mut resolver = RuleResolver::new();
        for from in ["2024-01-01", "2025-01-01"] {
            let law = make_law_with_hook("hookwet", "3:46", None).replace(
                "publication_date: '2025-01-01'",
                &format!("publication_date: '{from}'\nvalid_from: '{from}'"),
            );
            resolver.load_from_yaml(&law).unwrap();
        }
        let found = resolver.find_hooks(
            HookPoint::PostActions,
            "BESCHIKKING",
            None,
            "BESLUIT",
            ("x", "1"),
        );
        assert_eq!(found.len(), 1);
    }

    /// A hook narrowed to one decision type fires for that type only — never for
    /// another type, and never for a decision without a type.
    #[test]
    fn test_find_hooks_filters_on_decision_type() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&make_law_with_hook("hookwet", "3:46", Some("TOEKENNING")))
            .unwrap();

        let find = |dt: Option<&str>| {
            resolver
                .find_hooks(
                    HookPoint::PostActions,
                    "BESCHIKKING",
                    dt,
                    "BESLUIT",
                    ("x", "1"),
                )
                .len()
        };

        assert_eq!(find(Some("TOEKENNING")), 1);
        assert_eq!(find(Some("AFWIJZING")), 0);
        assert_eq!(find(None), 0);
    }

    /// A hook without a decision-type filter fires regardless of decision type.
    #[test]
    fn test_find_hooks_without_decision_type_filter_matches_all() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&make_law_with_hook("hookwet", "3:46", None))
            .unwrap();

        for dt in [Some("TOEKENNING"), Some("AFWIJZING"), None] {
            assert_eq!(
                resolver
                    .find_hooks(
                        HookPoint::PostActions,
                        "BESCHIKKING",
                        dt,
                        "BESLUIT",
                        ("x", "1")
                    )
                    .len(),
                1,
                "unfiltered hook should fire for decision_type {dt:?}"
            );
        }

        // Stage still filters.
        assert_eq!(
            resolver
                .find_hooks(
                    HookPoint::PostActions,
                    "BESCHIKKING",
                    None,
                    "BEKENDMAKING",
                    ("x", "1")
                )
                .len(),
            0
        );
    }

    // -------------------------------------------------------------------------
    // Procedure lookup
    // -------------------------------------------------------------------------

    #[test]
    fn test_find_procedure_by_default_and_by_id() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&make_law_with_procedure(
                "procedurewet",
                "BESCHIKKING",
                "beschikking",
            ))
            .unwrap();

        let by_default = resolver.find_procedure("BESCHIKKING", None, None).unwrap();
        assert_eq!(by_default.id, "beschikking");
        assert_eq!(by_default.stages.len(), 2);

        let by_id = resolver
            .find_procedure("BESCHIKKING", Some("beschikking"), None)
            .unwrap();
        assert_eq!(by_id.id, "beschikking");

        // Unknown procedure id, and unknown legal character.
        assert!(
            resolver
                .find_procedure("BESCHIKKING", Some("nope"), None)
                .is_none()
        );
        assert!(resolver.find_procedure("ONBEKEND", None, None).is_none());
    }

    // -------------------------------------------------------------------------
    // Override target validation
    // -------------------------------------------------------------------------

    #[test]
    fn test_validate_override_targets_accepts_a_resolvable_override() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_override_target()).unwrap();
        resolver
            .load_from_yaml(&make_law_with_override(
                "afwijkingswet",
                "bezwaartermijn_weken",
            ))
            .unwrap();

        assert_eq!(resolver.validate_override_targets(), Vec::<String>::new());
    }

    #[test]
    fn test_validate_override_targets_reports_missing_law() {
        let mut resolver = RuleResolver::new();
        // The target law 'doelwet' is never loaded.
        resolver
            .load_from_yaml(&make_law_with_override(
                "afwijkingswet",
                "bezwaartermijn_weken",
            ))
            .unwrap();

        let errors = resolver.validate_override_targets();
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0].contains("non-existent law 'doelwet'"),
            "unexpected error: {}",
            errors[0]
        );
        assert!(errors[0].contains("afwijkingswet:69"));
    }

    #[test]
    fn test_validate_override_targets_reports_missing_article() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_override_target()).unwrap();
        // Overrides article '99', which 'doelwet' does not have.
        let yaml = r#"
$id: afwijkingswet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '69'
    text: In afwijking van artikel 99 van de doelwet
    machine_readable:
      overrides:
        - law: doelwet
          article: '99'
          output: bezwaartermijn_weken
      execution:
        output:
          - name: bezwaartermijn_weken
            type: number
        actions:
          - output: bezwaartermijn_weken
            value: 4
"#;
        resolver.load_from_yaml(yaml).unwrap();

        let errors = resolver.validate_override_targets();
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0].contains("non-existent article '99'"),
            "unexpected error: {}",
            errors[0]
        );
    }

    #[test]
    fn test_validate_override_targets_reports_missing_output() {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(make_override_target()).unwrap();
        // The article exists, but does not produce 'beroepstermijn_weken'.
        resolver
            .load_from_yaml(&make_law_with_override(
                "afwijkingswet",
                "beroepstermijn_weken",
            ))
            .unwrap();

        let errors = resolver.validate_override_targets();
        assert_eq!(errors.len(), 1);
        assert!(
            errors[0].contains("non-existent output 'beroepstermijn_weken'"),
            "unexpected error: {}",
            errors[0]
        );
        assert!(errors[0].contains("doelwet:1"));
    }

    /// `doelwet` in force from `valid_from`, with article 1 carrying
    /// `bezwaartermijn_weken` when `with_output`, and otherwise another output.
    fn override_target_version(valid_from: &str, with_output: bool) -> String {
        let output = if with_output {
            "bezwaartermijn_weken"
        } else {
            "beslistermijn_weken"
        };
        make_override_target()
            .replace(
                "publication_date: '2025-01-01'",
                &format!("publication_date: '{valid_from}'\nvalid_from: '{valid_from}'"),
            )
            .replace("bezwaartermijn_weken", output)
    }

    /// The overriding law, in force from `valid_from` until `valid_to`.
    fn overrider_version(valid_from: &str, valid_to: Option<&str>) -> String {
        let until = valid_to.map_or(String::new(), |d| format!("\nvalid_to: '{d}'"));
        make_law_with_override("afwijkingswet", "bezwaartermijn_weken").replace(
            "publication_date: '2025-01-01'",
            &format!("publication_date: '{valid_from}'\nvalid_from: '{valid_from}'{until}"),
        )
    }

    #[test]
    fn an_override_target_only_an_older_version_carries_is_reported_on_later_versions() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&override_target_version("2020-01-01", true))
            .unwrap();
        resolver
            .load_from_yaml(&override_target_version("2026-01-01", false))
            .unwrap();
        resolver
            .load_from_yaml(&overrider_version("2025-01-01", None))
            .unwrap();
        let errors = resolver.validate_override_targets();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("non-existent output 'bezwaartermijn_weken'")
                && errors[0].contains("(version of 2026-01-01)"),
            "{errors:?}"
        );
    }

    #[test]
    fn an_override_target_only_a_newer_version_carries_is_reported_while_the_override_ends_before()
    {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&override_target_version("2020-01-01", false))
            .unwrap();
        resolver
            .load_from_yaml(&override_target_version("2026-01-01", true))
            .unwrap();
        resolver
            .load_from_yaml(&overrider_version("2021-01-01", Some("2025-12-31")))
            .unwrap();
        let errors = resolver.validate_override_targets();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("(version of 2020-01-01)"), "{errors:?}");
    }

    #[test]
    fn an_override_whose_target_versions_in_force_all_carry_it_is_accepted() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&override_target_version("2020-01-01", false))
            .unwrap();
        resolver
            .load_from_yaml(&override_target_version("2026-01-01", true))
            .unwrap();
        resolver
            .load_from_yaml(&overrider_version("2026-06-01", None))
            .unwrap();
        assert_eq!(resolver.validate_override_targets(), Vec::<String>::new());
    }

    #[test]
    fn an_override_is_checked_only_for_the_versions_that_declare_it() {
        // The target's version of 2020 carries only the objection term, the
        // one of 2026 both. The overriding law overrides the objection term
        // until 2025 and the decision term from 2026: each is checked against
        // the target versions in force while the version declaring it is.
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&override_target_version("2020-01-01", true))
            .unwrap();
        let both = override_target_version("2026-01-01", true).replace(
            "          - name: bezwaartermijn_weken\n            type: number\n",
            "          - name: bezwaartermijn_weken\n            type: number\n          \
             - name: beslistermijn_weken\n            type: number\n",
        );
        assert!(both.contains("beslistermijn_weken"));
        resolver.load_from_yaml(&both).unwrap();
        resolver
            .load_from_yaml(&overrider_version("2020-01-01", None))
            .unwrap();
        resolver
            .load_from_yaml(
                &overrider_version("2026-01-01", None)
                    .replace("bezwaartermijn_weken", "beslistermijn_weken"),
            )
            .unwrap();
        assert_eq!(resolver.validate_override_targets(), Vec::<String>::new());
    }

    #[test]
    fn an_override_with_no_target_version_in_force_while_it_is_is_reported() {
        let mut resolver = RuleResolver::new();
        resolver
            .load_from_yaml(&override_target_version("2026-01-01", true))
            .unwrap();
        resolver
            .load_from_yaml(&overrider_version("2021-01-01", Some("2025-12-31")))
            .unwrap();
        let errors = resolver.validate_override_targets();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("no version is in force while it is"),
            "{errors:?}"
        );
    }

    /// `regeling_afstand` in force from `valid_from`, with one article
    /// `number`; it fills the open term of `wet_met_open_term` article 2 when
    /// `fills`.
    fn filling_version(valid_from: &str, number: &str, fills: bool) -> String {
        let implements = if fills {
            "      implements:\n        - law: wet_met_open_term\n          article: '2'\n          open_term: afwijkende_afstand\n"
        } else {
            ""
        };
        format!(
            r#"
$id: regeling_afstand
regulatory_layer: MINISTERIELE_REGELING
publication_date: '{valid_from}'
valid_from: '{valid_from}'
articles:
  - number: '{number}'
    text: De afwijkende afstand bedraagt 50
    machine_readable:
{implements}      execution:
        output:
          - name: afwijkende_afstand
            type: number
        actions:
          - output: afwijkende_afstand
            value: 50
"#
        )
    }

    /// A `(law, article)` pair as the filling tests compare them.
    type ArticleRef = (String, String);

    /// The lookup for the open term of `wet_met_open_term` article 2 on `date`.
    fn filling_lookup<'r>(resolver: &'r RuleResolver, date: &str) -> ImplementationLookup<'r> {
        let wet = resolver.get_law("wet_met_open_term").unwrap();
        let article = wet.find_article_by_number("2").unwrap();
        let term = article.get_open_terms().unwrap()[0].clone();
        resolver
            .find_implementations(
                "wet_met_open_term",
                "2",
                &term,
                Some(NaiveDate::parse_from_str(date, "%Y-%m-%d").unwrap()),
                &HashMap::new(),
            )
            .unwrap()
    }

    /// The candidates for the open term of `wet_met_open_term` article 2 on
    /// `date`, as `(law, article)`, and the `(law, article)` of every filling
    /// recorded as not in force.
    fn fillings_on(resolver: &RuleResolver, date: &str) -> (Vec<ArticleRef>, Vec<ArticleRef>) {
        let lookup = filling_lookup(resolver, date);
        let filled = lookup
            .implementations
            .iter()
            .map(|(law, art)| (law.id.clone(), art.number.clone()))
            .collect();
        let recorded = lookup
            .not_in_force
            .iter()
            .map(|d| (d.law_id.clone(), d.article.clone()))
            .collect();
        (filled, recorded)
    }

    /// `wet_met_open_term` and the versions of `regeling_afstand` given as
    /// `(valid_from, article number, fills)`.
    fn resolver_with_fillings(versions: &[(&str, &str, bool)]) -> RuleResolver {
        let mut resolver = RuleResolver::new();
        resolver.load_from_yaml(OPEN_TERM_LAW).unwrap();
        for (valid_from, number, fills) in versions {
            resolver
                .load_from_yaml(&filling_version(valid_from, number, *fills))
                .unwrap();
        }
        resolver
    }

    fn regeling(article: &str) -> (String, String) {
        ("regeling_afstand".to_string(), article.to_string())
    }

    const OPEN_TERM_LAW: &str = r#"
$id: wet_met_open_term
regulatory_layer: WET
publication_date: '2020-01-01'
valid_from: '2020-01-01'
articles:
  - number: '2'
    text: Bij ministeriele regeling kan een afwijkende afstand worden vastgesteld
    machine_readable:
      open_terms:
        - id: afwijkende_afstand
          type: number
          required: false
          delegated_to: minister
          delegation_type: MINISTERIELE_REGELING
      execution:
        output:
          - name: afstand
            type: number
            nullable: true
        actions:
          - output: afstand
            value: $afwijkende_afstand
"#;

    /// The later version keeps article 4 but no longer fills the term with
    /// it: on its dates the filling does not exist, and leaves no note.
    #[test]
    fn a_filling_a_later_version_drops_still_fills_on_the_dates_of_its_own_version() {
        let resolver =
            resolver_with_fillings(&[("2025-01-01", "4", true), ("2027-01-01", "4", false)]);
        assert_eq!(
            fillings_on(&resolver, "2025-06-01"),
            (vec![regeling("4")], vec![])
        );
        assert_eq!(fillings_on(&resolver, "2027-06-01"), (vec![], vec![]));
    }

    #[test]
    fn a_filling_a_later_version_adds_does_not_fill_before_it() {
        let resolver =
            resolver_with_fillings(&[("2025-01-01", "4", false), ("2027-01-01", "4", true)]);
        assert_eq!(fillings_on(&resolver, "2025-06-01"), (vec![], vec![]));
        assert_eq!(
            fillings_on(&resolver, "2027-06-01"),
            (vec![regeling("4")], vec![])
        );
    }

    /// Article 4 lapses: the later version has only an article 9, which fills
    /// nothing.
    #[test]
    fn a_lapsed_filling_article_leaves_no_note() {
        let resolver =
            resolver_with_fillings(&[("2025-01-01", "4", true), ("2027-01-01", "9", false)]);
        assert_eq!(
            fillings_on(&resolver, "2025-06-01"),
            (vec![regeling("4")], vec![])
        );
        assert_eq!(fillings_on(&resolver, "2027-06-01"), (vec![], vec![]));
    }

    /// The filling moves from article 4 to article 1. On each date the
    /// number of the version in force fills, and the other number, which
    /// that version lacks, leaves no note.
    #[test]
    fn a_renumbered_filling_leaves_no_note() {
        let resolver =
            resolver_with_fillings(&[("2025-01-01", "4", true), ("2027-01-01", "1", true)]);
        assert_eq!(
            fillings_on(&resolver, "2025-06-01"),
            (vec![regeling("4")], vec![])
        );
        assert_eq!(
            fillings_on(&resolver, "2027-06-01"),
            (vec![regeling("1")], vec![])
        );
    }

    /// Unloading one version takes out the fillings only that version
    /// declares, and keeps those of the version that remains.
    #[test]
    fn unloading_a_version_drops_the_fillings_only_it_declares() {
        let mut resolver =
            resolver_with_fillings(&[("2025-01-01", "4", true), ("2027-01-01", "1", true)]);
        assert_eq!(resolver.implements_count(), 2);
        assert!(resolver.unload_law_version("regeling_afstand", Some("2027-01-01")));
        assert_eq!(resolver.implements_count(), 1);
        assert_eq!(
            fillings_on(&resolver, "2027-06-01"),
            (vec![regeling("4")], vec![])
        );
    }

    /// Before its first version the regeling has no version to select: then
    /// whether it fills the term is not established, and that is recorded.
    #[test]
    fn a_filling_whose_rulework_has_no_version_on_the_date_is_recorded() {
        let resolver = resolver_with_fillings(&[("2025-01-01", "4", true)]);
        assert_eq!(
            fillings_on(&resolver, "2024-06-01"),
            (vec![], vec![regeling("4")])
        );
        let lookup = filling_lookup(&resolver, "2024-06-01");
        let note = &lookup.not_in_force[0];
        assert_eq!(note.kind, DeclarationKind::Implementation);
        assert_eq!(
            note.subject,
            "open term 'afwijkende_afstand' of wet_met_open_term article 2"
        );
    }

    /// The word is the whole point of the sentence. Blank it out and the
    /// receipt reads "Not applied:  regeling_x article 1 would have applied
    /// to ...", which no longer says whether a hook, a lex specialis or an
    /// implementation was passed over — the distinction the note exists to
    /// carry. Asserting on the enum alone leaves the word unpinned.
    #[test]
    fn every_declaration_kind_names_itself_in_the_sentence() {
        for (kind, word) in [
            (DeclarationKind::Hook, "hook"),
            (DeclarationKind::Override, "override"),
            (DeclarationKind::Implementation, "implementation"),
        ] {
            assert_eq!(kind.as_str(), word);
            let note = DeclarationNotInForce {
                kind,
                law_id: "regeling_x".to_string(),
                article: "1".to_string(),
                subject: "output 'bedrag' of wet_y".to_string(),
                reason: "no version of it is in force yet on this date".to_string(),
            };
            assert_eq!(
                note.message(),
                format!(
                    "Not applied: {word} regeling_x article 1 would have applied to \
                     output 'bedrag' of wet_y, but no version of it is in force yet on \
                     this date"
                )
            );
        }
    }

    /// The coupling warnings the loader logs, law by law as each loads, add
    /// up to those of the whole set, whatever the order. The fixture rulework
    /// of `tests/hook_host_checks.rs`, with 4:13 firing before the actions
    /// and one more filling that reads an output of its host: that one is a
    /// warning only once the hook article is known.
    #[test]
    fn the_coupling_warnings_on_load_add_up_to_those_of_the_set() {
        let general = include_str!("../tests/fixtures/hook_host/algemene_wet_voorbeeld.yaml")
            .replace("post_actions", "pre_actions");
        let reads_output =
            include_str!("../tests/fixtures/hook_coupling/invulling_uitvoer_voorbeeld.yaml");
        // A law whose hook looks for its host's output in its own law, with a
        // filling that asks for a parameter nothing hands the hook, and a law
        // with a pre_actions hook that reads an output of a decision of its
        // own law and whose output a filling reads.
        let by_input = include_str!("../tests/fixtures/hook_coupling/meldwet_voorbeeld.yaml");
        let pre_hook =
            include_str!("../tests/fixtures/hook_coupling/voorbereidingswet_voorbeeld.yaml");
        let laws = [
            general.as_str(),
            include_str!("../tests/fixtures/hook_host/subsidiewet_voorbeeld.yaml"),
            include_str!("../tests/fixtures/hook_host/beleidsregel_subsidie_voorbeeld.yaml"),
            include_str!("../tests/fixtures/hook_host/host_fouten_voorbeeld.yaml"),
            include_str!("../tests/fixtures/hook_host/vergunningwet_voorbeeld.yaml"),
            reads_output,
            by_input,
            pre_hook,
        ];
        let mut whole = None;
        for order in [
            [0, 1, 2, 3, 4, 5, 6, 7],
            [7, 6, 5, 4, 3, 2, 1, 0],
            [1, 5, 3, 0, 2, 4, 6, 7],
            [0, 2, 3, 4, 5, 6, 7, 1],
            [0, 1, 7, 3, 4, 5, 6, 2],
        ] {
            let mut resolver = RuleResolver::new();
            let mut on_load = BTreeSet::new();
            for i in order {
                let id = resolver.load_from_yaml(laws[i]).unwrap();
                let warnings = resolver.hook_coupling_warnings_touching(Some(&id));
                // Only a law with a pre_actions hook is checked against the
                // whole set; any other gives only the warnings it takes part
                // in, as the hook, the host or the filling.
                for w in warnings.iter().filter(|_| {
                    id != "voorbereidingswet_voorbeeld" && id != "algemene_wet_voorbeeld"
                }) {
                    let takes_part = w.hook_law == id
                        || w.host.as_ref().is_some_and(|(law, _)| *law == id)
                        || w.message.contains(&format!("law '{id}'"));
                    assert!(takes_part, "loading {id} gives {w:?}");
                }
                on_load.extend(warnings);
            }
            let set: BTreeSet<_> = resolver.hook_coupling_warnings().into_iter().collect();
            assert_eq!(on_load, set, "order {order:?}");
            assert_eq!(whole.get_or_insert_with(|| set.clone()), &set);
        }
        // Per warning, the hook and the host it is about: the fillings of
        // the fixtures, the input that looks for its host in its own law and
        // the host that offers it, and the pre_actions hook that reads an
        // output of a decision of its own law.
        let about: Vec<String> = whole
            .iter()
            .flatten()
            .map(|w| match &w.host {
                Some((law, article)) => format!("{} {law}:{article}", w.hook_law),
                None => w.hook_law.clone(),
            })
            .collect();
        let general = |host: &str| format!("algemene_wet_voorbeeld subsidiewet_voorbeeld:{host}");
        let expected = [
            general("1"),
            general("11"),
            general("2"),
            general("3"),
            general("3"),
            general("3"),
            "meldwet_voorbeeld".to_string(),
            "meldwet_voorbeeld subsidiewet_voorbeeld:1".to_string(),
            "voorbereidingswet_voorbeeld voorbereidingswet_voorbeeld:3".to_string(),
        ];
        assert_eq!(about, expected, "{whole:#?}");
    }

    impl RuleResolver {
        /// The hooks at `hook_point` on the decision of `legal_character` and
        /// `decision_type` that article `article_number` of `law_id` takes at
        /// stage `stage` of a procedure whose stages name no act: what the
        /// engine fired before RFC-062, through [`Self::hooks_on_act`].
        fn find_hooks(
            &self,
            hook_point: HookPoint,
            legal_character: &str,
            decision_type: Option<&str>,
            stage: &str,
            (law_id, article_number): (&str, &str),
        ) -> Vec<&HookEntry> {
            let article = decision_article(legal_character, decision_type, article_number);
            let Some(act) = hook_act::named_stage_act(stage, Some(legal_character)) else {
                return Vec::new();
            };
            let performed = hook_act::ActPerformed {
                act,
                by: hook_act::PerformedBy::NamedStage(stage),
                law_id,
                named_in: law_id,
                article: &article,
                roles: regelrecht_law_model::ArticleRoles::new(&article, true, |_| {
                    regelrecht_law_model::Place {
                        role: regelrecht_law_model::Role::Alone,
                        leads_on: false,
                        leads_to_own_kind: false,
                    }
                }),
                submission: false,
                concerns: hook_act::Concerns::Nothing,
                relation: hook_act::Relation::Own,
                referred: hook_act::Concerns::Nothing,
                act_article: format!("{law_id}#{article_number}"),
            };
            self.hooks_on_act(hook_point, &performed, None)
                .unwrap_or_else(|e| panic!("{e}"))
        }
    }

    /// An article that takes a decision of `legal_character` and
    /// `decision_type`.
    fn decision_article(
        legal_character: &str,
        decision_type: Option<&str>,
        article_number: &str,
    ) -> Article {
        let produces = match decision_type {
            Some(dt) => format!("{{legal_character: {legal_character}, decision_type: {dt}}}"),
            None => format!("{{legal_character: {legal_character}}}"),
        };
        let yaml = format!(
            "number: '{article_number}'\ntext: Het besluit.\nmachine_readable:\n  execution:\n    produces: {produces}\n"
        );
        serde_yaml_ng::from_str(&yaml).unwrap_or_else(|e| panic!("{e}"))
    }

    /// Whether `filter` admits the decision of article `article_number` of
    /// `law_id`, a BESCHIKKING of `decision_type`, at stage `stage` of a
    /// procedure whose stages name no act: the rule a hook filter written
    /// before schema v0.10.0 keeps (RFC-062).
    fn hook_filter_admits(
        filter: &HookFilter,
        decision_type: Option<&str>,
        stage: &str,
        law_id: &str,
        article_number: &str,
    ) -> bool {
        let article = decision_article("BESCHIKKING", decision_type, article_number);
        let performed = hook_act::ActPerformed {
            act: hook_act::named_stage_act(stage, Some("BESCHIKKING")).unwrap_or(stage),
            by: hook_act::PerformedBy::NamedStage(stage),
            law_id,
            named_in: law_id,
            article: &article,
            roles: regelrecht_law_model::ArticleRoles::new(&article, true, |_| {
                regelrecht_law_model::Place {
                    role: regelrecht_law_model::Role::Alone,
                    leads_on: false,
                    leads_to_own_kind: false,
                }
            }),
            submission: false,
            concerns: hook_act::Concerns::Nothing,
            relation: hook_act::Relation::Own,
            referred: hook_act::Concerns::Nothing,
            act_article: format!("{law_id}#{article_number}"),
        };
        hook_act::act_of_filter(filter) == Some(performed.act)
            && hook_act::hook_admits(filter, law_id, &performed).unwrap_or_else(|e| panic!("{e}"))
    }

    fn filter(decision_type: Option<&str>, basis: Option<&str>) -> HookFilter {
        HookFilter {
            kind: None,
            legal_character: Some("BESCHIKKING".to_string()),
            decision_type: decision_type.map(str::to_string),
            variant: None,
            stage: None,
            submission: None,
            established_by: None,
            basis: basis.map(str::to_string),
            ..HookFilter::default()
        }
    }

    /// A hook with a `decision_type` fires only on a decision of that type;
    /// one without fires on a decision of every type, and on one without.
    #[test]
    fn a_hook_filter_on_decision_type_admits_only_that_type() {
        let on =
            |f: &HookFilter, dt: Option<&str>| hook_filter_admits(f, dt, "BESLUIT", "wet", "1");
        let toekenning = filter(Some("TOEKENNING"), None);
        assert!(on(&toekenning, Some("TOEKENNING")));
        assert!(!on(&toekenning, Some("AFWIJZING")));
        assert!(
            !on(&toekenning, None),
            "a decision of no type is not a TOEKENNING"
        );

        let any = filter(None, None);
        assert!(on(&any, Some("AFWIJZING")));
        assert!(on(&any, None));
    }

    /// A hook with a `basis` fires only on the decision of that one article;
    /// one without fires on the decision of every article.
    #[test]
    fn a_hook_filter_on_basis_admits_only_the_decision_of_that_article() {
        let on = |f: &HookFilter, law: &str, article: &str| {
            hook_filter_admits(f, None, "BESLUIT", law, article)
        };
        let on_7_11 = filter(None, Some("bezwaarwet#7:11"));
        assert!(on(&on_7_11, "bezwaarwet", "7:11"));
        assert!(
            !on(&on_7_11, "bezwaarwet", "7:12"),
            "another article of the same law"
        );
        assert!(
            !on(&on_7_11, "andere_wet", "7:11"),
            "the same number in another law"
        );

        let any = filter(None, None);
        assert!(on(&any, "bezwaarwet", "7:12"));
        assert!(on(&any, "andere_wet", "1"));
    }

    /// Both narrowings must hold, and the stage still decides first: a hook
    /// without a stage fires at BESLUIT only.
    #[test]
    fn a_hook_filter_admits_when_type_basis_and_stage_all_hold() {
        let both = filter(Some("TOEKENNING"), Some("wet#1"));
        assert!(hook_filter_admits(
            &both,
            Some("TOEKENNING"),
            "BESLUIT",
            "wet",
            "1"
        ));
        assert!(!hook_filter_admits(
            &both,
            Some("AFWIJZING"),
            "BESLUIT",
            "wet",
            "1"
        ));
        assert!(!hook_filter_admits(
            &both,
            Some("TOEKENNING"),
            "BESLUIT",
            "wet",
            "2"
        ));
        assert!(!hook_filter_admits(
            &both,
            Some("TOEKENNING"),
            "BEKENDMAKING",
            "wet",
            "1"
        ));
    }

    /// A version ends on its `valid_to` when that comes before the next
    /// version starts, and the day before the next version starts otherwise.
    #[test]
    fn a_version_ends_on_its_valid_to_or_before_the_next_start() {
        let law = |valid_from: &str, valid_to: Option<&str>| {
            let yaml = make_test_law_with_valid_from(valid_from, 1);
            let yaml = match valid_to {
                Some(to) => yaml.replace(
                    &format!("valid_from: '{valid_from}'"),
                    &format!("valid_from: '{valid_from}'\nvalid_to: '{to}'"),
                ),
                None => yaml,
            };
            ArticleBasedLaw::from_yaml_str(&yaml).unwrap()
        };
        // Newest first, as the windows are built.
        let versions = vec![
            law("2025-01-01", None),
            law("2023-01-01", Some("2023-06-30")),
            law("2021-01-01", Some("2024-06-30")),
        ];
        let windows: Vec<_> = version_windows(&versions)
            .iter()
            .map(|w| (w.from, w.until))
            .collect();
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d);
        assert_eq!(
            windows,
            [
                (day(2025, 1, 1), None),
                (day(2023, 1, 1), day(2023, 6, 30)),
                (day(2021, 1, 1), day(2022, 12, 31)),
            ]
        );
    }

    #[test]
    fn a_window_that_ends_before_it_starts_overlaps_nothing() {
        let law = ArticleBasedLaw::from_yaml_str(&make_test_law_with_valid_from("2020-01-01", 1))
            .unwrap();
        let day = |y, m, d| NaiveDate::from_ymd_opt(y, m, d);
        let window = |from, until| VersionWindow {
            version: &law,
            from,
            until,
        };
        let empty = window(day(2025, 1, 1), day(2024, 1, 1));
        let unbounded = window(None, None);
        assert!(!empty.overlaps(&unbounded));
        assert!(!unbounded.overlaps(&empty));
        assert!(unbounded.overlaps(&window(day(2024, 1, 1), day(2024, 1, 1))));
        assert!(
            !window(day(2024, 1, 1), day(2024, 12, 31)).overlaps(&window(day(2025, 1, 1), None))
        );
        assert!(window(day(2024, 1, 1), day(2025, 1, 1)).overlaps(&window(day(2025, 1, 1), None)));
    }

    /// The warnings a load gives are found against the loaded set: an output
    /// that divides what it reads from another law ends in unbounded decimals
    /// (P2) only because the output it reads does. Without that law there is
    /// nothing to warn about, and the law that does not warn loads too.
    #[test]
    fn the_warnings_of_a_load_read_the_other_laws_from_the_loaded_set() {
        let source = || {
            law_with_execution(
                "bron",
                "parameters:\n  - name: jaar\n    type: number\noutput:\n  - name: twaalfde\n    type: number\nactions:\n  - output: twaalfde\n    value:\n      operation: DIVIDE\n      values:\n        - $jaar\n        - 12\n",
            )
        };
        let reader = || {
            law_with_execution(
                "afnemer",
                "input:\n  - name: gelezen\n    type: number\n    source:\n      regulation: bron\n      output: twaalfde\noutput:\n  - name: kwart\n    type: number\nactions:\n  - output: kwart\n    value:\n      operation: DIVIDE\n      values:\n        - $gelezen\n        - 4\n",
            )
        };
        let mut alone = RuleResolver::new();
        assert!(alone.load_law_with_warnings(reader()).unwrap().is_empty());
        assert!(alone.has_law("afnemer"));

        let mut resolver = RuleResolver::new();
        let of_source = resolver.load_law_with_warnings(source()).unwrap();
        assert_eq!(of_source.len(), 1, "{of_source:?}");
        assert_eq!(of_source[0].law_id, "bron");
        let warnings = resolver.load_law_with_warnings(reader()).unwrap();

        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert_eq!(warnings[0].rule, crate::typecheck::Rule::P2);
        assert_eq!(warnings[0].law_id, "afnemer");
        assert!(resolver.has_law("afnemer"));
    }
}
