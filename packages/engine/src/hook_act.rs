//! Hooks fire on acts (RFC-062).
//!
//! When a stage performs an act of kind K, every hook whose `applies_to.kind`
//! is K fires, if its narrowings match: `article` names the article the act
//! is performed under (the article of its item, or for an act without one
//! the article that declares its kind), `legal_character` and `variant` match
//! the act's own record, `refers_to` the record it is about and `leads_to`
//! an item it leads to through the transitions.
//!
//! A hook written before schema v0.10.0 names no act. It names a legal
//! character and a stage (BESLUIT when absent), or a kind of submission. This
//! module reads such a filter as the act it comes to, so the hooks index files
//! every hook under one kind of act, and it keeps the rule by which the old
//! filter fired: a hook on a decision at the stage of that name, a hook on a
//! submission on the submission the running article establishes. The
//! translation stays here, in hook matching; the regelwerk is not rewritten.

use crate::article::{Article, HookFilter, ProcedureDefinition, Stage};
use crate::error::{EngineError, Result};
use crate::procedure_group::{Composed, GroupKey, Member, group_of};
use crate::resolver::names_or_absent;
use crate::service::LawExecutionService;
use crate::types::Value;
use chrono::NaiveDate;
use regelrecht_law_model::{ArticleBasedLaw, ArticleRoles, Produced, legacy_kind, short_kind};
use regelrecht_law_model::{NamedAct, full_article};
use std::collections::BTreeMap;

/// The stage a hook on a decision fires at when its filter names none, before
/// schema v0.10.0 (RFC-008), and the stage a run outside a procedure stands
/// at.
pub(crate) const DEFAULT_STAGE: &str = "BESLUIT";

/// The act a stage named `name` performs in a stage list written before
/// schema v0.10.0 (RFC-062, Migration): BESLUIT and
/// UITSPRAAK perform the decision, of kind `decision`, and any other stage
/// the act its name says, such as AANVRAAG or BEKENDMAKING. `None` for
/// BESLUIT or UITSPRAAK when there is no decision.
pub(crate) fn named_stage_act<'a>(name: &'a str, decision: Option<&'a str>) -> Option<&'a str> {
    match name {
        "BESLUIT" | "UITSPRAAK" => decision.map(regelrecht_law_model::legacy_kind),
        other => Some(other),
    }
}

/// Where a run of an article stands, which decides the acts it performs and
/// so the hooks that fire on it (RFC-062).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RunAt<'a> {
    /// At the stage of this name of the article's procedure, as a cell
    /// records it or a run through the procedure simulates it.
    Stage(&'a str),
    /// Not through a procedure: a bare evaluation, a cross-law call, a hook,
    /// an override, an open term. A rulework on schema v0.10.0 or later
    /// performs no act there. One written before stands at the stage
    /// BESLUIT, as it did (RFC-045, RFC-062 Migration).
    Unstaged,
    /// Outside the procedure even for a rulework written before schema
    /// v0.10.0: a cross-law call into an article whose procedure names its
    /// acts. No act is performed.
    Outside,
    /// The recording of a required fact as an act of this kind
    /// (an act of a declared kind, schema v0.10.0), concerning the record it
    /// refers to, if any.
    FactAct(&'a str, Option<Concerning<'a>>),
}

/// A required fact recorded as an act of a kind (an act of a declared kind, schema
/// v0.10.0): the name of the fact, and the record it refers to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FactAct<'a> {
    /// The name of the fact, as the article requires it.
    pub fact: &'a str,
    /// The record the act refers to, such as the beschikking an issue
    /// hands out.
    pub refers_to: Option<Concerning<'a>>,
}

/// The record an act refers to, such as the beschikking an issue hands out
/// (RFC-062): the article it was taken under and what it gave. An act
/// concerns the decision of that article, of the variant its outputs give.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Concerning<'a> {
    /// The article the record was taken under, `<law>#<article>`.
    pub basis: &'a str,
    /// What the record gave.
    pub outputs: &'a BTreeMap<String, Value>,
    /// Everything the record holds by name, as a hook reads it under
    /// `$act.refers_to`: its fields and its outputs, merged with those of
    /// its announcement where it has one (Awb 3:40), such as the end of the
    /// objection period a hook on the announcement gives (Awb 6:8).
    pub held: &'a BTreeMap<String, Value>,
    /// The variant of the record by its full name, or null when it has none
    /// ([`LawExecutionService::referred_variant`]). `None` when the caller
    /// cannot tell, such as for a record whose article is not loaded: a hook
    /// then reads it as unknown.
    pub variant: Option<&'a Value>,
}

impl Concerning<'_> {
    /// The record as `$act.refers_to`: every value it holds, by name, and
    /// beside them its `article`, its `outputs` and its `variant`, which go
    /// before a value of the same name. A rulework reads the article as
    /// `article` alone, as an act names it (RFC-062). It carries no record of
    /// its own that it refers to in turn: `$act.refers_to` is what is
    /// established about the one record the act refers to.
    pub fn value(&self) -> Value {
        let mut entries = self.held.clone();
        entries.insert("article".to_string(), Value::String(self.basis.to_string()));
        entries.insert("outputs".to_string(), Value::Object(self.outputs.clone()));
        match self.variant {
            Some(variant) => entries.insert("variant".to_string(), variant.clone()),
            None => entries.remove("variant"),
        };
        Value::Object(entries)
    }
}

impl RunAt<'_> {
    /// The stage as a trace names it: BESLUIT for a run not through a
    /// procedure, as before schema v0.10.0.
    pub(crate) fn label(&self) -> &str {
        match self {
            RunAt::Stage(name) => name,
            RunAt::Unstaged => DEFAULT_STAGE,
            RunAt::Outside => "outside the procedure",
            RunAt::FactAct(kind, _) => kind,
        }
    }
}

/// The act `stage` of `procedure` performs: the kind of its node in a
/// procedure the transitions make up (schema v0.10.0), and in a stage list
/// written before that version the act the stage's name comes to
/// ([`named_stage_act`]), where BESLUIT performs the decision the list is
/// for, a `BESCHIKKING` read as a `BESLUIT` ([`legacy_kind`]).
pub(crate) fn stage_act<'a>(
    procedure: &'a ProcedureDefinition,
    stage: &'a Stage,
) -> Option<&'a str> {
    if procedure.names_acts() {
        stage.kind.as_deref()
    } else {
        named_stage_act(
            &stage.name,
            Some(legacy_kind(&procedure.applies_to.legal_character)),
        )
    }
}

/// The kind of act a hook fires on, which the hooks index files it under:
/// `applies_to.kind`, or for a filter written before schema v0.10.0 the act
/// its stage performs on a decision of its legal character, or its kind of
/// submission. `None` for a filter the loader refuses
/// (`RuleResolver::check_hook_filters`).
pub(crate) fn act_of_filter(filter: &HookFilter) -> Option<&str> {
    match (&filter.kind, &filter.legal_character, &filter.submission) {
        (Some(act), _, _) => Some(act),
        (None, Some(lc), _) => named_stage_act(
            filter.stage.as_deref().unwrap_or(DEFAULT_STAGE),
            Some(legacy_kind(lc)),
        ),
        (None, None, Some(kind)) => Some(kind),
        (None, None, None) => None,
    }
}

/// What is wrong with a hook filter, if anything, for the loader to refuse
/// it with. `act_required` is whether the regelwerk declares schema v0.10.0
/// or later, where every hook names its act.
pub(crate) fn filter_problem(filter: &HookFilter, act_required: bool) -> Option<&'static str> {
    if filter.kind.is_some() {
        return if filter.stage.is_some() || filter.submission.is_some() {
            Some(
                "a hook on an act takes no applies_to.stage or applies_to.submission; \
                 applies_to.kind replaces both (RFC-062)",
            )
        } else if filter.established_by.is_some() {
            Some(
                "a hook on an act takes no applies_to.established_by; article narrows it \
                 (RFC-062)",
            )
        } else if filter.basis.is_some() {
            Some(
                "a hook on an act takes no applies_to.basis; article narrows the act itself and \
                 refers_to the record it is about (RFC-062)",
            )
        } else if filter.decision_type.is_some() {
            Some("a hook on an act takes no applies_to.decision_type; variant narrows it (RFC-062)")
        } else {
            None
        };
    }
    if act_required {
        return Some(
            "hook names no act; give applies_to.kind, the kind of act on which the hook fires",
        );
    }
    if filter.variant.is_some() {
        return Some("applies_to.variant only narrows a hook on an act (RFC-062)");
    }
    if filter.article.is_some() || filter.relations().next().is_some() {
        return Some(
            "applies_to.article, refers_to and leads_to only narrow a hook on an act (RFC-062)",
        );
    }
    match (&filter.legal_character, &filter.submission) {
        (None, None) => Some(
            "hook declares neither applies_to.legal_character nor \
             applies_to.submission, so it can never fire",
        ),
        (Some(_), Some(_)) => Some(
            "hook declares both applies_to.legal_character and applies_to.submission; \
             a hook applies to a decision or to a submission (RFC-045)",
        ),
        (Some(_), None) if filter.established_by.is_some() => {
            Some("applies_to.established_by only narrows a hook on a submission")
        }
        (None, Some(_)) if filter.basis.is_some() => {
            Some("applies_to.basis only narrows a hook on a decision")
        }
        (None, Some(_)) if filter.stage.is_some() || filter.decision_type.is_some() => Some(
            "a hook on a submission takes no stage or decision_type; \
             established_by narrows it",
        ),
        _ => None,
    }
}

/// How an act comes to be performed in the run of an article.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PerformedBy<'a> {
    /// A node of a procedure the transitions make up (schema v0.10.0).
    Stage,
    /// A stage of a stage list written before schema v0.10.0, by its name;
    /// also the stage BESLUIT a run outside a procedure stands at.
    NamedStage(&'a str),
    /// The submission the article establishes, in a run outside a procedure,
    /// where the hooks on a submission fire on every run (RFC-045).
    Submission,
    /// A fact an article requires, recorded as an act of a kind
    /// (an act of a declared kind, schema v0.10.0), outside any procedure.
    Fact,
}

/// The variant of a decision as a hook sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum VariantOf {
    /// The variant, or none.
    Is(Option<String>),
    /// The variant follows from an output and the question is which hooks
    /// may take part in the run, before it ran: a hook narrowed by
    /// `variant` may.
    NotYetKnown,
    /// The variant follows from an output that the outputs at hand lack,
    /// as before the actions ran: a hook narrowed by `variant` does not
    /// fire, and one at `pre_actions` is refused ([`refuse_unknown_variant`]).
    Missing,
}

impl VariantOf {
    /// The variant of `item`: its name, or the value of the string output
    /// it names in `outputs` (`variant: $<output>`, RFC-062). An output not among `outputs`, as before the
    /// actions ran, gives none; without `outputs` it is not known yet.
    pub(crate) fn of(
        item: regelrecht_law_model::Produced<'_>,
        outputs: Option<&BTreeMap<String, Value>>,
    ) -> Self {
        let Some(spec) = item.variant_spec().filter(|s| s.name().is_none()) else {
            return VariantOf::Is(item.variant().map(str::to_string));
        };
        let Some(outputs) = outputs else {
            return VariantOf::NotYetKnown;
        };
        match spec.output().and_then(|name| outputs.get(name)) {
            None => VariantOf::Missing,
            Some(Value::String(text)) => VariantOf::Is(Some(spec.of_value(text))),
            Some(_) => VariantOf::Is(None),
        }
    }

    /// The variant, when known.
    pub(crate) fn known(self) -> Option<String> {
        match self {
            VariantOf::Is(is) => is,
            VariantOf::NotYetKnown | VariantOf::Missing => None,
        }
    }
}

/// A record an act concerns, as a hook narrows on it: its kind, its
/// characteristic and its variant, and the regelwerk of the article that
/// gives it, where a short name of its variant is read.
#[derive(Debug, Clone)]
pub(crate) struct DecisionKind<'a> {
    pub(crate) kind: &'a str,
    pub(crate) legal_character: Option<&'a str>,
    pub(crate) variant: VariantOf,
    pub(crate) law: &'a ArticleBasedLaw,
    /// The number of the article of the record, in `law`.
    pub(crate) article: &'a str,
}

/// The full name of `variant`, a variant of a record of the kind `kind` in
/// `law`: the name itself when full, `<law>#<VARIANT>` when `law` is on
/// schema v0.10.0 and declares it for that kind, and else the short name,
/// as a regelwerk below v0.10.0 writes it (RFC-062).
pub(crate) fn full_variant(law: &ArticleBasedLaw, kind: &str, variant: &str) -> String {
    if !variant.contains('#') && law.derives_roles() && law.declares_variant(Some(kind), variant) {
        format!("{}#{variant}", law.id)
    } else {
        variant.to_string()
    }
}

/// Whether two names of a variant name the same one (RFC-062). Two full
/// names `<law>#<VARIANT>` are the same when they are equal; a short name,
/// as an output gives one that its own regelwerk does not declare or a
/// regelwerk written before schema v0.10.0 writes one, is the same as any
/// name with that short part.
pub(crate) fn same_variant(a: &str, b: &str) -> bool {
    if a.contains('#') && b.contains('#') {
        a == b
    } else {
        short_kind(a) == short_kind(b)
    }
}

// Two records are the same kind of record when their regelwerken have the
// same id: the regelwerk itself is compared by name, not field by field.
impl PartialEq for DecisionKind<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
            && self.legal_character == other.legal_character
            && self.variant == other.variant
            && self.law.id == other.law.id
            && self.article == other.article
    }
}

impl Eq for DecisionKind<'_> {}

impl DecisionKind<'_> {
    /// The full name of `variant` as this record's regelwerk gives it: the
    /// name itself when full, `<law>#<VARIANT>` when the regelwerk is on
    /// schema v0.10.0 and declares it, and else the short name.
    fn qualified(&self, variant: &str) -> String {
        full_variant(self.law, self.kind, variant)
    }

    /// The variant of this record by its full name, as `$act.variant`
    /// gives it: `<law>#<VARIANT>` where [`Self::qualified`] knows the
    /// owner, and else the name as it is written. `None` when the record
    /// has no variant or it is not known yet.
    pub(crate) fn full_variant(&self) -> Option<String> {
        match &self.variant {
            VariantOf::Is(Some(is)) => Some(self.qualified(is)),
            VariantOf::Is(None) | VariantOf::NotYetKnown | VariantOf::Missing => None,
        }
    }

    /// Whether a hook of `hook_law` narrowed to `variant` may fire on this
    /// record. A short name in the hook is the variant of the hook's own
    /// regelwerk.
    pub(crate) fn admits_variant(&self, variant: &str, hook_law: &str) -> bool {
        let wanted = if variant.contains('#') {
            variant.to_string()
        } else {
            format!("{hook_law}#{variant}")
        };
        match &self.variant {
            VariantOf::Is(Some(is)) => same_variant(&wanted, &self.qualified(is)),
            VariantOf::Is(None) | VariantOf::Missing => false,
            VariantOf::NotYetKnown => true,
        }
    }
}

impl<'a> DecisionKind<'a> {
    /// The record `item` of `article`, whose items have `roles`, gives, with
    /// what its actions gave in `outputs` once they ran.
    pub(crate) fn of_item(
        law: &'a ArticleBasedLaw,
        article: &'a Article,
        roles: &ArticleRoles<'a>,
        item: Produced<'a>,
        outputs: Option<&BTreeMap<String, Value>>,
    ) -> Option<Self> {
        Some(Self {
            kind: roles.kind(item)?,
            legal_character: roles.characteristic(item),
            variant: VariantOf::of(item, outputs),
            law,
            article: &article.number,
        })
    }

    /// The record `article`, whose items have `roles`, concludes with
    /// ([`ArticleRoles::concluding`]), if any.
    pub(crate) fn of(
        law: &'a ArticleBasedLaw,
        article: &'a Article,
        roles: &ArticleRoles<'a>,
        outputs: Option<&BTreeMap<String, Value>>,
    ) -> Option<Self> {
        Self::of_item(law, article, roles, roles.concluding()?, outputs)
    }

    /// Whether this record is the act `wanted` names, as a hook of
    /// `hook_law` writes it: its kind, by short name, and each narrowing,
    /// a short article or variant being one of `hook_law` (RFC-062).
    pub(crate) fn is(&self, wanted: &NamedAct<'_>, hook_law: &str) -> bool {
        short_kind(wanted.kind) == short_kind(self.kind)
            && wanted.article.is_none_or(|a| {
                full_article(a, hook_law).split_once('#')
                    == Some((self.law.id.as_str(), self.article))
            })
            && wanted
                .legal_character
                .is_none_or(|lc| Some(lc) == self.legal_character)
            && wanted
                .variant
                .is_none_or(|v| self.admits_variant(v, hook_law))
    }

    /// The record `member` gives; its variant from `outputs` when it is an
    /// item of `article`, and else as it names it.
    pub(crate) fn of_member(
        member: &Member<'a>,
        article: &Article,
        outputs: Option<&BTreeMap<String, Value>>,
    ) -> Option<Self> {
        let empty = BTreeMap::new();
        let outputs = if std::ptr::eq(member.article, article) {
            outputs
        } else {
            Some(&empty)
        };
        Some(Self {
            kind: member.kind()?,
            legal_character: member.characteristic(),
            variant: VariantOf::of(member.item, outputs),
            law: member.law,
            article: &member.article.number,
        })
    }
}

/// The records an act concerns (RFC-062): for a decision the decision
/// itself, for an act that refers to nothing yet, such as an application,
/// the items of its procedure it leads to, for an announcement the decision
/// announced, and for an act recorded as a fact the record it refers to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Concerns<'a> {
    Records(Vec<DecisionKind<'a>>),
    /// The act concerns no record, such as a submission in a procedure
    /// that leads nowhere.
    Nothing,
    /// The record the act concerns cannot be found on the date: the error
    /// a hook narrowed to it reports. `under` is the article
    /// (`<law>#<article>`) the record is said to be under, where that is
    /// known: a hook narrowed to another article does not match it, and
    /// reports nothing.
    Unresolved {
        under: Option<String>,
        message: String,
    },
    /// The record is one the caller names, and the question is which hooks
    /// may take part in a run, before any call: a hook narrowed to it may,
    /// as with [`VariantOf::NotYetKnown`].
    NotYetKnown,
}

impl<'a> Concerns<'a> {
    /// The first record concerned, if any.
    pub(crate) fn first(&self) -> Option<&DecisionKind<'a>> {
        match self {
            Concerns::Records(records) => records.first(),
            _ => None,
        }
    }
}

/// What the records an act concerns are to it (RFC-062), which decides the
/// narrowing of `applies_to` they answer to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Relation {
    /// The act's own record, such as a decision: `legal_character` and
    /// `variant` at the top of the address.
    Own,
    /// The record the act is about, such as the decision an announcement
    /// makes known or the record a fact refers to: `refers_to`.
    RefersTo,
    /// The items the act leads to through the transitions, such as the
    /// decision an application asks for: `leads_to`.
    LeadsTo,
}

impl Relation {
    /// The key of `applies_to` that narrows on records of this relation;
    /// `None` for the act's own record, narrowed at the top.
    fn key(self) -> Option<&'static str> {
        match self {
            Relation::Own => None,
            Relation::RefersTo => Some("refers_to"),
            Relation::LeadsTo => Some("leads_to"),
        }
    }
}

/// An act performed in the run of an article, as the hooks on it see it.
#[derive(Debug, Clone)]
pub(crate) struct ActPerformed<'a> {
    /// The kind of act, such as `AANVRAAG` or `BEKENDMAKING`.
    pub(crate) act: &'a str,
    pub(crate) by: PerformedBy<'a>,
    /// The law and article whose run performs it.
    pub(crate) law_id: &'a str,
    /// The regelwerk whose text names `act`, where a short name is read
    /// first: `law_id`, except for an act at a node a transition of another
    /// regelwerk leads to, such as an announcement after the decision.
    pub(crate) named_in: &'a str,
    pub(crate) article: &'a Article,
    /// What each item of the article is to its procedure (RFC-062).
    pub(crate) roles: ArticleRoles<'a>,
    /// Whether the act is a submission: its item leads on through the
    /// transitions to an item of another kind in its procedure, as an
    /// application does. Its record is one of its own kind.
    pub(crate) submission: bool,
    pub(crate) concerns: Concerns<'a>,
    /// What `concerns` are to the act.
    pub(crate) relation: Relation,
    /// The record the caller says the act refers to, which a narrowing by
    /// `refers_to` matches where `concerns` are no records under
    /// `refers_to` (RFC-062): for a submission, whose `concerns` are the
    /// items it leads to, the record it refers to ([`Referred::Given`]); for
    /// a decision, whose `concerns` are its own record, the submission it is
    /// taken on. [`Concerns::Nothing`] otherwise.
    pub(crate) referred: Concerns<'a>,
    /// The article the act is performed under, `<law>#<article>`: the
    /// article of its item, or for an act without one the article that
    /// declares its kind (RFC-062). `$act.article` reads it.
    pub(crate) act_article: String,
}

impl<'a> ActPerformed<'a> {
    /// The records the narrowing under `key` (`refers_to` or `leads_to`)
    /// matches: those of the act's relation, and under `refers_to` of a
    /// submission or a decision the record the caller says it refers to
    /// ([`Self::referred`]). `None` when the act has no records of that
    /// relation.
    fn records_under(&self, key: &str) -> Option<&Concerns<'a>> {
        if self.relation.key() == Some(key) {
            Some(&self.concerns)
        } else if key == "refers_to" && self.relation != Relation::RefersTo {
            Some(&self.referred)
        } else {
            None
        }
    }

    /// Whether the act is the submission the running article establishes.
    pub(crate) fn is_own_submission(&self) -> bool {
        self.roles.submission_kind_of_article().is_some_and(|k| {
            crate::resolver::short_kind(k) == crate::resolver::short_kind(self.act)
        })
    }
}

/// Refuse a `pre_actions` hook narrowed by `variant` on an act that
/// concerns a record whose variant follows from an output not given yet
/// ([`VariantOf::Missing`], RFC-062): before the actions ran, whether it
/// applies is not known, and passing it over would read as "not that
/// variant".
///
/// # Errors
///
/// Such a hook, named by `hook` with the article the act is performed in.
pub(crate) fn refuse_unknown_variant(
    filter: &HookFilter,
    hook: &str,
    performed: &ActPerformed<'_>,
) -> Result<()> {
    let Some(wanted) = narrowing_on(filter, performed.relation) else {
        return Ok(());
    };
    let Some(variant) = wanted.variant else {
        return Ok(());
    };
    let Concerns::Records(records) = &performed.concerns else {
        return Ok(());
    };
    let unknown = records.iter().any(|record| {
        record.variant == VariantOf::Missing
            && wanted
                .legal_character
                .is_none_or(|lc| Some(lc) == record.legal_character)
    });
    if unknown {
        return Err(EngineError::InvalidOperation(format!(
            "the pre_actions hook {hook} is narrowed to the variant {variant}, and the {} in \
             {}#{} concerns a record whose variant follows from an output that is not known \
             before the actions ran; make it a post_actions hook (RFC-062)",
            performed.act, performed.law_id, performed.article.number
        )));
    }
    Ok(())
}

/// The narrowing of `filter` on the records of `relation` to an act, if it
/// has one: its own `legal_character` and `variant` for the act's own
/// record, and the act under `refers_to` or `leads_to` otherwise. The kind
/// is left out of it for the act's own record, which the hooks index
/// matched already.
fn narrowing_on(filter: &HookFilter, relation: Relation) -> Option<NamedAct<'_>> {
    match relation.key() {
        None => (filter.legal_character.is_some() || filter.variant.is_some()).then(|| NamedAct {
            kind: filter.kind.as_deref().unwrap_or_default(),
            article: None,
            legal_character: filter.legal_character.as_deref(),
            variant: filter.variant.as_deref(),
        }),
        Some(key) => filter
            .relations()
            .find(|(k, _)| *k == key)
            .map(|(_, related)| related.named()),
    }
}

/// Whether a hook with `filter` fires on `performed`.
///
/// A filter that names its act fires on that act, wherever it is performed,
/// narrowed by `article` to the article the act is performed under, by
/// `legal_character` and `variant` to its own record, by `refers_to` to the
/// record it is about and by `leads_to` to an item it leads to (RFC-062). A
/// filter written before schema v0.10.0 fires where it fired before: on a
/// decision of its legal character at the stage it names, or on the
/// submission the running article establishes.
///
/// # Errors
///
/// When the filter narrows to the records the act concerns and those cannot
/// be found on the date.
pub(crate) fn hook_admits(
    filter: &HookFilter,
    hook_law: &str,
    performed: &ActPerformed<'_>,
) -> Result<bool> {
    let number = &performed.article.number;
    match (&filter.kind, &filter.legal_character, &filter.submission) {
        (Some(act), _, _) => {
            // Which regelwerk owns the kind, the hooks index has checked
            // (`RuleResolver::hooks_on_act`).
            if short_kind(act) != short_kind(performed.act)
                || filter
                    .article
                    .as_deref()
                    .is_some_and(|a| full_article(a, hook_law) != performed.act_article)
            {
                return Ok(false);
            }
            let own_narrowed = filter.legal_character.is_some() || filter.variant.is_some();
            if own_narrowed && performed.relation != Relation::Own {
                return Ok(false);
            }
            if let Some(wanted) = narrowing_on(filter, Relation::Own)
                && !any_record_is(&performed.concerns, &wanted, true, hook_law)?
            {
                return Ok(false);
            }
            // Each other narrowing is on the records of its relation; an act
            // without records of that relation matches none of it.
            for (key, related) in filter.relations() {
                let Some(records) = performed.records_under(key) else {
                    return Ok(false);
                };
                if !any_record_is(records, &related.named(), false, hook_law)? {
                    return Ok(false);
                }
            }
            Ok(true)
        }
        (None, Some(lc), _) => {
            let at_stage = match performed.by {
                PerformedBy::Stage => act_of_filter(filter).is_some_and(|a| {
                    crate::resolver::short_kind(a) == crate::resolver::short_kind(performed.act)
                }),
                PerformedBy::NamedStage(name) => {
                    filter.stage.as_deref().unwrap_or(DEFAULT_STAGE) == name
                }
                PerformedBy::Submission | PerformedBy::Fact => false,
            };
            let Some(decision) = performed.roles.concluding() else {
                return Ok(false);
            };
            Ok(at_stage
                && performed.roles.characteristic(decision) == Some(lc.as_str())
                && filter
                    .decision_type
                    .as_deref()
                    .is_none_or(|dt| decision.variant() == Some(dt))
                && names_or_absent(filter.basis.as_deref(), performed.law_id, number))
        }
        (None, None, Some(kind)) => Ok(short_kind(kind) == short_kind(performed.act)
            && performed.is_own_submission()
            && names_or_absent(filter.established_by.as_deref(), performed.law_id, number)),
        (None, None, None) => Ok(false),
    }
}

/// Whether one of `concerns` is the act `wanted` names, as a hook of
/// `hook_law` writes it. The kind of the act's own record (`own`) is the
/// act's, which the hooks index matched already.
///
/// # Errors
///
/// When the records cannot be found on the date.
fn any_record_is(
    concerns: &Concerns<'_>,
    wanted: &NamedAct<'_>,
    own: bool,
    hook_law: &str,
) -> Result<bool> {
    let records = match concerns {
        Concerns::Records(records) => records,
        Concerns::Nothing => return Ok(false),
        Concerns::NotYetKnown => return Ok(true),
        Concerns::Unresolved { under, message } => {
            // A narrowing to another article cannot match, whatever the
            // record turns out to be.
            let elsewhere = under
                .as_deref()
                .zip(wanted.article)
                .is_some_and(|(under, wanted)| full_article(wanted, hook_law) != under);
            if elsewhere {
                return Ok(false);
            }
            return Err(EngineError::ResolutionError(message.clone()));
        }
    };
    Ok(records.iter().any(|record| {
        let wanted = NamedAct {
            kind: if own { record.kind } else { wanted.kind },
            ..*wanted
        };
        record.is(&wanted, hook_law)
    }))
}

/// A run of an article, as the hooks on it see it: where it stands, whether
/// it reached there through its procedure, and what its actions gave once
/// they ran.
#[derive(Clone, Copy)]
pub(crate) struct Run<'a> {
    pub(crate) at: RunAt<'a>,
    pub(crate) staged: bool,
    pub(crate) outputs: Option<&'a BTreeMap<String, Value>>,
    /// What the caller says the act of the run refers to: what a hook on
    /// it narrowed by `refers_to` matches.
    pub(crate) refers_to: Referred<'a>,
}

/// What the caller says an act refers to (RFC-062), as `$act.refers_to`
/// reads it.
#[derive(Clone, Copy)]
pub(crate) enum Referred<'a> {
    /// In a run: the record a submission refers to
    /// ([`crate::Call::refers_to`]), such as the decision an objection
    /// contests, and the article of the submission a decision is taken on
    /// ([`crate::Call::taken_on`]). Either is absent when the caller does
    /// not say.
    Given {
        refers_to: Option<Concerning<'a>>,
        taken_on: Option<&'a str>,
    },
    /// In a listing of the hooks that may take part, before any call
    /// ([`Concerns::NotYetKnown`]).
    NotYetKnown,
}

impl Referred<'_> {
    /// A run whose caller names nothing the act refers to.
    pub(crate) const NONE: Referred<'static> = Referred::Given {
        refers_to: None,
        taken_on: None,
    };
}

/// Which acts a run performs, and which records they concern (RFC-062).
impl LawExecutionService {
    /// The procedure a run of `article` of `law`, whose items have `roles`,
    /// goes through: the one of the item it concludes with, else of its
    /// submission, else of its first item. `None` when it produces nothing.
    pub(crate) fn procedure_key(
        law: &ArticleBasedLaw,
        article: &Article,
        roles: &ArticleRoles<'_>,
    ) -> Option<GroupKey> {
        let item = roles
            .concluding()
            .or_else(|| roles.submission())
            .or_else(|| article.get_produced().into_iter().next())?;
        Some(group_of(law, article, item))
    }

    /// The item the submission of `article` of `law`, whose items have
    /// `roles`, leads to through the transitions (Awb 1:3 lid 3): the
    /// decision it asks for, the first in the order of its procedure where
    /// it leads to more than one. `None` when the article establishes no
    /// submission, or it leads to nothing.
    ///
    /// # Errors
    ///
    /// When its procedure cannot be composed ([`crate::resolver::RuleResolver::compose`]).
    pub(crate) fn requested_decision_of<'a>(
        &'a self,
        law: &'a ArticleBasedLaw,
        article: &'a Article,
        roles: &ArticleRoles<'a>,
        ref_date: Option<NaiveDate>,
    ) -> Result<Option<Member<'a>>> {
        // Below schema v0.10.0 an application is a submission by its kind,
        // also when no transition leads it on to a decision that is loaded.
        let legacy_submission = || {
            article.get_produced().into_iter().find(|p| {
                p.kind()
                    .is_some_and(regelrecht_law_model::legacy_submission_kind)
            })
        };
        let Some(submission) = roles
            .submission()
            .or_else(|| roles.legacy().then(legacy_submission).flatten())
        else {
            return Ok(None);
        };
        let key = group_of(law, article, submission);
        // Below schema v0.10.0 an application asks for the decision it
        // names with `requests`, or the one beside it, as it did.
        if roles.legacy() {
            return match self.resolver().legacy_decision_of(&key, ref_date) {
                Some(member) => Ok(Some(member)),
                None => self.requested_not_there(law, article, &key, ref_date),
            };
        }
        Ok(self
            .resolver()
            .compose(&key, ref_date)?
            .led_to_from(article)
            .into_iter()
            .next())
    }

    /// Below schema v0.10.0: an application that names an article with
    /// `requests` that takes no decision, or that is not in force, cannot
    /// say what it requests, and a hook narrowed to that decision cannot be
    /// matched: an error. Any other application requests nothing.
    fn requested_not_there<'a>(
        &self,
        law: &ArticleBasedLaw,
        article: &Article,
        key: &GroupKey,
        ref_date: Option<NaiveDate>,
    ) -> Result<Option<Member<'a>>> {
        let GroupKey::Requested {
            law_id,
            article: number,
        } = key
        else {
            return Ok(None);
        };
        let asking = format!("{}#{}", law.id, article.number);
        let target = format!("{law_id}#{number}");
        let date = ref_date
            .map(|d| d.format("%Y-%m-%d").to_string())
            .unwrap_or_default();
        self.article_in_force(law_id, number, &date).map_err(|e| {
            EngineError::ResolutionError(format!("{asking} requests the decision of {target}: {e}"))
        })?;
        Err(EngineError::ResolutionError(format!(
            "{asking} requests the decision of {target}, which takes no decision"
        )))
    }

    /// The article `reference` (`<law>#<article>`) in force on `ref_date`,
    /// with the roles of its items, as the record of `what` under it needs
    /// them. A reference that is no article in force, or whose roles cannot
    /// be established, gives [`Concerns::Unresolved`] under `reference`.
    fn record_at<'a>(
        &'a self,
        reference: &str,
        what: &str,
        ref_date: Option<NaiveDate>,
    ) -> std::result::Result<(&'a ArticleBasedLaw, &'a Article, ArticleRoles<'a>), Concerns<'a>>
    {
        let unresolved = |message: String| Concerns::Unresolved {
            under: Some(reference.to_string()),
            message,
        };
        let (law, article) = reference
            .split_once('#')
            .and_then(|(law_id, number)| {
                let law = self.resolver().get_law_for_date(law_id, ref_date)?;
                Some((law, law.find_article_by_number(number)?))
            })
            .ok_or_else(|| {
                unresolved(format!(
                    "{what} under '{reference}', which is no article in force"
                ))
            })?;
        let roles = self
            .resolver()
            .article_roles(law, article, ref_date)
            .map_err(|e| unresolved(e.to_string()))?;
        Ok((law, article, roles))
    }

    /// The record the record `concerning` refers to: what the article it
    /// was taken under concludes with, the variant as its outputs give it
    /// (RFC-062). Nothing when that article concludes with nothing, and
    /// unresolved when it is not in force on `ref_date`.
    pub(crate) fn concerned_record<'a>(
        &'a self,
        concerning: Concerning<'_>,
        ref_date: Option<NaiveDate>,
    ) -> Concerns<'a> {
        match self.record_at(concerning.basis, "the act refers to a record", ref_date) {
            Ok((law, article, roles)) => {
                DecisionKind::of(law, article, &roles, Some(concerning.outputs))
                    .map_or(Concerns::Nothing, |record| Concerns::Records(vec![record]))
            }
            Err(unresolved) => unresolved,
        }
    }

    /// The submission a decision is taken on, from the article `taken_on`
    /// (`<law>#<article>`) the caller names ([`crate::Call::taken_on`]): the
    /// submission that article establishes, as `$act.refers_to` of the
    /// decision names it. Nothing when it establishes none, and unresolved
    /// when it is no article in force on `ref_date`.
    pub(crate) fn taken_on_record<'a>(
        &'a self,
        taken_on: &str,
        ref_date: Option<NaiveDate>,
    ) -> Concerns<'a> {
        match self.record_at(taken_on, "the decision is taken on a submission", ref_date) {
            Ok((law, article, roles)) => roles
                .submission()
                .and_then(|item| {
                    DecisionKind::of_item(law, article, &roles, item, Some(&BTreeMap::new()))
                })
                .map_or(Concerns::Nothing, |record| Concerns::Records(vec![record])),
            Err(unresolved) => unresolved,
        }
    }

    /// What the submission `article` of `law` establishes concerns, outside
    /// a procedure: the items it leads to, or below schema v0.10.0 the
    /// decision beside it.
    pub(crate) fn concerned_by_submission<'a>(
        &'a self,
        law: &'a ArticleBasedLaw,
        article: &'a Article,
        roles: &ArticleRoles<'a>,
        ref_date: Option<NaiveDate>,
    ) -> Concerns<'a> {
        match self.requested_decision_of(law, article, roles, ref_date) {
            Ok(Some(member)) => DecisionKind::of_member(&member, article, Some(&BTreeMap::new()))
                .map_or(Concerns::Nothing, |record| Concerns::Records(vec![record])),
            Ok(None) => Concerns::Nothing,
            Err(e) => Concerns::Unresolved {
                under: None,
                message: e.to_string(),
            },
        }
    }

    /// The acts the run of `article` of `law` at `stage` performs (RFC-062).
    ///
    /// In a procedure (`staged`) the act of the node the run stands at,
    /// concerning the records that node concerns; in a stage list written
    /// before schema v0.10.0 the act the stage's name comes to
    /// ([`named_stage_act`]). Outside a procedure a rulework on schema
    /// v0.10.0 or later performs no act; one written before performs the
    /// act of the stage BESLUIT it stands at, and the submission the article
    /// establishes, whose hooks fire on every such run (RFC-045).
    pub(crate) fn acts_performed<'a>(
        &'a self,
        article: &'a Article,
        law: &'a ArticleBasedLaw,
        Run {
            at: run_at,
            staged,
            outputs,
            refers_to,
        }: Run<'a>,
        ref_date: Option<NaiveDate>,
    ) -> Result<Vec<ActPerformed<'a>>> {
        let roles = self.resolver().article_roles(law, article, ref_date)?;
        let stage = match run_at {
            // A required fact recorded as an act of a kind is that act
            // alone, concerning the record it refers to.
            RunAt::FactAct(act, concerning) => {
                return Ok(vec![ActPerformed {
                    act,
                    by: PerformedBy::Fact,
                    law_id: &law.id,
                    named_in: &law.id,
                    article,
                    concerns: concerning
                        .map_or(Concerns::Nothing, |c| self.concerned_record(c, ref_date)),
                    roles,
                    submission: true,
                    relation: Relation::RefersTo,
                    referred: Concerns::Nothing,
                    act_article: format!("{}#{}", law.id, article.number),
                }]);
            }
            RunAt::Stage(name) => name,
            RunAt::Outside => return Ok(Vec::new()),
            RunAt::Unstaged if law.derives_roles() => return Ok(Vec::new()),
            RunAt::Unstaged => DEFAULT_STAGE,
        };
        // What a submission refers to, and the submission a decision is
        // taken on, as the caller names them.
        let referred = |relation: Relation| match (refers_to, relation) {
            (Referred::NotYetKnown, _) => Concerns::NotYetKnown,
            (Referred::Given { refers_to, .. }, Relation::LeadsTo) => {
                refers_to.map_or(Concerns::Nothing, |c| self.concerned_record(c, ref_date))
            }
            (Referred::Given { taken_on, .. }, Relation::Own) => {
                taken_on.map_or(Concerns::Nothing, |a| self.taken_on_record(a, ref_date))
            }
            (Referred::Given { .. }, Relation::RefersTo) => Concerns::Nothing,
        };
        let mut acts: Vec<ActPerformed<'a>> = Vec::new();
        if staged {
            // The run reached this stage through the procedure, so it is
            // found again; an error there is passed on.
            let key = Self::procedure_key(law, article, &roles).ok_or_else(|| {
                EngineError::InvalidOperation(format!(
                    "{}#{} produces nothing, so it runs through no procedure",
                    law.id, article.number
                ))
            })?;
            let composed = self.resolver().compose(&key, ref_date)?;
            if let Some(mut performed) =
                self.act_at_node(&composed, stage, law, article, &roles, outputs, ref_date)?
            {
                performed.referred = referred(performed.relation);
                acts.push(performed);
            }
        } else {
            // Below schema v0.10.0, outside a procedure: the stage BESLUIT
            // the run stands at, then the submission the article
            // establishes.
            let own = roles.concluding().and_then(|item| roles.kind(item));
            let running = format!("{}#{}", law.id, article.number);
            if let Some(act) = named_stage_act(stage, own) {
                let submission = regelrecht_law_model::legacy_submission_kind(act);
                acts.push(ActPerformed {
                    act,
                    by: PerformedBy::NamedStage(stage),
                    law_id: &law.id,
                    named_in: &law.id,
                    article,
                    concerns: DecisionKind::of(law, article, &roles, outputs)
                        .map_or(Concerns::Nothing, |record| Concerns::Records(vec![record])),
                    roles: roles.clone(),
                    submission,
                    relation: legacy_relation(act, own, submission),
                    referred: referred(legacy_relation(act, own, submission)),
                    act_article: running.clone(),
                });
            }
            if let Some(kind) = roles.submission_kind_of_article() {
                acts.push(ActPerformed {
                    act: kind,
                    by: PerformedBy::Submission,
                    law_id: &law.id,
                    named_in: &law.id,
                    article,
                    concerns: self.concerned_by_submission(law, article, &roles, ref_date),
                    roles: roles.clone(),
                    submission: true,
                    relation: Relation::LeadsTo,
                    referred: referred(Relation::LeadsTo),
                    act_article: running,
                });
            }
        }
        Ok(acts)
    }

    /// The act performed at the node named `stage` of `composed`, in the
    /// run of `article` of `law`; `None` when it has no such node.
    ///
    /// # Errors
    ///
    /// When the kind of an act without an item of its own is declared by
    /// two regelwerken under its short name ([`crate::resolver::RuleResolver::kind_article`]).
    #[allow(clippy::too_many_arguments)]
    fn act_at_node<'a>(
        &'a self,
        composed: &Composed<'a>,
        stage: &str,
        law: &'a ArticleBasedLaw,
        article: &'a Article,
        roles: &ArticleRoles<'a>,
        outputs: Option<&'a BTreeMap<String, Value>>,
        ref_date: Option<NaiveDate>,
    ) -> Result<Option<ActPerformed<'a>>> {
        let Some(node) = composed.node_at_stage(stage) else {
            return Ok(None);
        };
        let legacy = composed.is_legacy();
        // An act without an item of its own that follows two acts, such as
        // the announcement after two decisions of one procedure, concerns in
        // the run of one of them the record of that one.
        let in_run = |m: &usize| {
            let member = &composed.members[*m];
            member.law.id == law.id && member.article.number == article.number
        };
        let own: Vec<usize> = match node.filled_by {
            None if node.concerns.iter().any(in_run) => {
                node.concerns.iter().copied().filter(in_run).collect()
            }
            _ => node.concerns.clone(),
        };
        let records: Vec<DecisionKind<'a>> = own
            .iter()
            .filter_map(|m| DecisionKind::of_member(&composed.members[*m], article, outputs))
            .collect();
        let leads_on = node.filled_by.is_some_and(|m| composed.leads_on(m));
        let submission =
            leads_on || (legacy && regelrecht_law_model::legacy_submission_kind(node.kind));
        let by = if legacy {
            let Some(name) = composed.stage_name(stage) else {
                return Ok(None);
            };
            PerformedBy::NamedStage(name)
        } else {
            PerformedBy::Stage
        };
        // An act with an item is performed under the item's article; one
        // without, under the article that declares its kind (RFC-062).
        let filler = node.filled_by.map(|m| &composed.members[m]);
        let act_article = match filler {
            Some(member) => member.basis(),
            None if legacy => format!("{}#{}", law.id, article.number),
            None => self
                .resolver()
                .kind_article(node.kind, Some(node.named_in), ref_date)?
                .unwrap_or_else(|| format!("{}#{}", law.id, article.number)),
        };
        let relation = if legacy {
            // Every stage of the list concerns its decision.
            legacy_relation(node.kind, records.first().map(|r| r.kind), submission)
        } else if leads_on {
            Relation::LeadsTo
        } else if filler.is_some() {
            Relation::Own
        } else {
            Relation::RefersTo
        };
        Ok(Some(ActPerformed {
            act: node.kind,
            by,
            law_id: &law.id,
            named_in: node.named_in,
            article,
            concerns: if records.is_empty() {
                Concerns::Nothing
            } else {
                Concerns::Records(records)
            },
            roles: roles.clone(),
            submission,
            relation,
            referred: Concerns::Nothing,
            act_article,
        }))
    }
}

/// What the decision a stage list written before schema v0.10.0 is for is
/// to the act `act` of one of its stages: the act's own record when the act
/// is that decision, the item it leads to for a submission, and else the
/// record it is about, as for its announcement.
fn legacy_relation(act: &str, decision: Option<&str>, submission: bool) -> Relation {
    if submission {
        Relation::LeadsTo
    } else if decision.is_some_and(|d| short_kind(d) == short_kind(act)) {
        Relation::Own
    } else {
        Relation::RefersTo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filter(yaml: &str) -> HookFilter {
        serde_yaml_ng::from_str(yaml).unwrap_or_else(|e| panic!("{e}"))
    }

    /// An old filter is filed under the act its stage performs: BESLUIT and
    /// UITSPRAAK the decision, any other stage the act it is named after.
    #[test]
    fn an_old_filter_is_filed_under_the_act_its_stage_performs() {
        let cases = [
            ("{kind: BEKENDMAKING}", Some("BEKENDMAKING")),
            ("{legal_character: BESCHIKKING}", Some("BESLUIT")),
            (
                "{legal_character: BESCHIKKING, stage: BEKENDMAKING}",
                Some("BEKENDMAKING"),
            ),
            (
                "{legal_character: UITSPRAAK, stage: UITSPRAAK}",
                Some("UITSPRAAK"),
            ),
            ("{submission: AANVRAAG}", Some("AANVRAAG")),
            ("{basis: 'w#1'}", None),
        ];
        for (yaml, act) in cases {
            assert_eq!(act_of_filter(&filter(yaml)), act, "{yaml}");
        }
    }

    /// From schema v0.10.0 a hook names its act, and an act takes none of
    /// the old fields beside it.
    #[test]
    fn a_hook_on_an_act_takes_none_of_the_old_fields() {
        assert_eq!(filter_problem(&filter("{kind: AANVRAAG}"), true), None);
        assert_eq!(
            filter_problem(
                &filter(
                    "{kind: AANVRAAG, article: '1', legal_character: B, variant: V, \
                     refers_to: {kind: BESLUIT, article: 'w#2'}}"
                ),
                true
            ),
            None
        );
        for yaml in [
            "{kind: AANVRAAG, stage: AANVRAAG}",
            "{kind: AANVRAAG, submission: AANVRAAG}",
            "{kind: AANVRAAG, established_by: 'w#1'}",
            "{kind: BEKENDMAKING, basis: 'w#1'}",
            "{legal_character: BESCHIKKING, article: '1'}",
            "{legal_character: BESCHIKKING, refers_to: {kind: BESLUIT}}",
            "{kind: BESCHIKKING, decision_type: TOEKENNING}",
            "{legal_character: BESCHIKKING, variant: TOEKENNING}",
        ] {
            assert!(filter_problem(&filter(yaml), false).is_some(), "{yaml}");
        }
        assert_eq!(
            filter_problem(&filter("{legal_character: BESCHIKKING}"), true),
            Some(
                "hook names no act; give applies_to.kind, the kind of act on which the hook fires"
            )
        );
        assert_eq!(
            filter_problem(&filter("{legal_character: BESCHIKKING}"), false),
            None
        );
    }
}
