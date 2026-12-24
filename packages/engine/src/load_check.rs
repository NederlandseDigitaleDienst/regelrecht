//! Checks on a law document at load time that the schema cannot express.
//!
//! An Unknown (RFC-036) is a fact nobody has, and only resolution produces it:
//! a `source: {}` input without data, an optional parameter the caller left
//! out. Its serialized form `{"__unknown": true, "missing": [...]}` exists so
//! results and traces round-trip, and `Value`'s deserializer therefore builds
//! the variant from any document that carries the sentinel, a law's YAML
//! included. A law that wrote one would put an invented provenance into an
//! outcome, so the loader walks every literal in the definitions and the
//! actions and refuses the document.
//!
//! An article that produces several things (schema v0.8.1) lists them, one
//! item per type, each with its own parameters and outputs. The loader
//! refuses a list with two items of one type, an output given to two items
//! or to none, a parameter or output the article lacks, or a submission that
//! requests a decision this law does not take (RFC-045 §1).
//!
//! A reduction (`regulatory_layer: REDUCTIE`, schema v0.8.2) is no
//! regulation: a cell's reading of its own chronicle (RFC-048), which the
//! cell gives as a named answer. Only a reduction reads the decisions taken
//! under an article (`source.decisions`) or the recorded facts an article
//! requires (`source.facts`); policy and law never do. A reduction does not
//! act on law: it fills no open term (`implements`), hooks onto nothing
//! (`hooks`), replaces no output (`overrides`), takes no decision
//! (`execution.acts`, `execution.produces` before schema v0.10.0) and delegates nothing (`open_terms`). It names no
//! holder (`competent_authority`): it sits with its cell, or with none.
//!
//! The engine has no behavior per schema version: every file runs on one code
//! path. Not every version was issued for use, and the engine does not
//! support a construct that was later rejected. Such a construct is refused
//! with its replacement named:
//! `source.executograms` (v0.8.6), which v0.8.7 replaced by `source.facts`;
//! `implements` on a reduction (v0.8.5 to v0.8.8), which v0.8.9 replaced by
//! a named answer that a policy binds with `source.reduction`; and `combine`
//! on an open term (v0.8.8 to v0.8.12) or in a `source` (v0.8.9 to v0.8.12),
//! which v0.8.13 removed, since one question goes to one cell.
//!
//! The policy of the authority that decides binds an open term to an answer
//! (schema v0.8.9, RFC-048): a policy article that fills the term
//! (`implements`) and takes the answer as an input, `source: {reduction:
//! <answer>, parameters: {...}}`. Only such an article takes one, in a
//! policy that names its holder (`competent_authority`), whose cell the
//! engine asks where the term names no competent authorities. The answer
//! stands apart from every other way to a value (`regulation`, `output`,
//! `endpoint`, `decisions`, `facts`, `article`).
//!
//! The loader refuses any of these the other way round, and a `decisions`
//! beside another way to the value.
//!
//! A call to an article (`source.article`, schema v0.8.4, RFC-045 §6) stands
//! apart from `regulation`, `decisions` and `endpoint`, and only such a call
//! takes `parameters_from`.
//!
//! Who may answer an open term, or establish a fact, sits on that term or
//! fact (`competent_authority`, schema v0.8.8, RFC-051); on an article the
//! field keeps its meaning of RFC-002, who decides, and names one authority.

use std::collections::BTreeMap;
use std::fmt;

use crate::answer::ChronicleRead;
use crate::article::ArticleBasedLaw;
use crate::diagnostic::Place;
use crate::error::{EngineError, Result};
use crate::resolver::RuleResolver;
use crate::typecheck::UnitOn;
use regelrecht_law_model::{
    ActRelation, Action, ActionOperation, ActionValue, Article, ArticleFact, ArticleRoles, Column,
    CombineOp, CompetentAuthority, HookDeclaration, HookPoint, MachineReadable, NamedAct,
    ParameterType, Produced, ProjectionStep, RecordAddress, RegulatoryLayer, Role, StateProperty,
    names_fact,
};

/// Refuse a construct that a later schema version removed, naming what
/// replaced it. The engine runs every file on one code path (see the module
/// docs), so it cannot run such a construct; dropping it silently would run
/// the file without it. So far there are three: `source.executograms`
/// (v0.8.6), which v0.8.7 replaced by `source.facts` (RFC-051); `implements`
/// on a `REDUCTIE` (v0.8.5 to v0.8.8), which v0.8.9 replaced by a named
/// answer of the cell that a policy binds to the term (`source.reduction`,
/// RFC-048); and `combine` on an open term (v0.8.8 to v0.8.12) or in a
/// `source` (v0.8.9 to v0.8.12), which v0.8.13 removed: one question goes to
/// one cell, and an article makes one outcome of the answers of different
/// cells (RFC-048 §4).
pub(crate) fn reject_removed_constructs(law: &ArticleBasedLaw) -> Result<()> {
    let reduction = law.regulatory_layer == RegulatoryLayer::Reductie;
    for (where_, section) in sections(law) {
        let refuse = |why: String| -> Result<()> {
            Err(where_.refuse(Place::Article, format!("law '{}' {why}", law.id)))
        };
        if reduction && section.implements.is_some() {
            return refuse(format!(
                "{where_}: a REDUCTIE fills no open term (implements), which schema v0.8.9 \
                 removed; its cell gives it as a named answer, which a policy binds to the term \
                 with source.reduction (RFC-048)"
            ));
        }
        for term in section.open_terms.iter().flatten() {
            if term.combine.is_some() {
                return refuse(format!(
                    "{where_}: open term '{}' has combine, which schema v0.8.13 removed; one \
                     question goes to one cell, and an article makes one outcome of the answers \
                     of different cells (RFC-048 §4)",
                    term.id
                ));
            }
        }
        for input in inputs(section) {
            if input
                .source
                .as_ref()
                .is_some_and(|source| source.combine.is_some())
            {
                return refuse(format!(
                    "{where_}: input '{}' has source.combine, which schema v0.8.13 removed; one \
                     question goes to one cell, and an article makes one outcome of the answers \
                     of different cells (RFC-048 §4)",
                    input.name
                ));
            }
            if input
                .source
                .as_ref()
                .is_some_and(|source| source.executograms.is_some())
            {
                return refuse(format!(
                    "{where_}: input '{}' reads source.executograms, which schema v0.8.7 \
                     replaced; use source.facts (RFC-051)",
                    input.name
                ));
            }
        }
    }
    Ok(())
}

/// Refuse an `implements` that names the article a hook fires on (`host`) in
/// a file on a schema version before v0.8.24, which does not know the field.
/// The schema refuses it there too; the loader repeats that because a
/// document can reach the engine without passing schema validation, and the
/// filling would then apply to one decision only under a version whose
/// readers take it to apply to every one.
pub(crate) fn reject_host_before_its_version(law: &ArticleBasedLaw) -> Result<()> {
    if from_version(law, (0, 8, 24)) {
        return Ok(());
    }
    for (where_, section) in sections(law) {
        let named = section
            .implements
            .iter()
            .flatten()
            .find(|declaration| declaration.host.is_some());
        if let Some(declaration) = named {
            return Err(where_.refuse(
                Place::Article,
                format!(
                    "law '{}' {where_}: implements open term '{}' of {} article {} with a host, \
                 which schema v0.8.24 introduced; declare v0.8.24 or later",
                    law.id, declaration.open_term, declaration.law, declaration.article
                ),
            ));
        }
    }
    Ok(())
}

/// Refuse a hook narrowed to the decision of one article (`applies_to.basis`)
/// in a document whose declared schema version does not know it yet: it
/// arrived with v0.8.25. The schema refuses it there too; the loader repeats
/// that for a document that reaches the engine without passing schema
/// validation.
pub(crate) fn reject_basis_before_its_version(law: &ArticleBasedLaw) -> Result<()> {
    if from_version(law, (0, 8, 25)) {
        return Ok(());
    }
    for (where_, section) in sections(law) {
        let narrowed = section
            .hooks
            .iter()
            .flatten()
            .any(|hook| hook.applies_to.basis.is_some());
        if narrowed {
            return Err(where_.refuse(
                Place::Article,
                format!(
                    "law '{}' {where_}: a hook with applies_to.basis, which schema v0.8.25 \
                     introduced; declare v0.8.25 or later",
                    law.id
                ),
            ));
        }
    }
    Ok(())
}

/// Refuse a `when` on a required fact (`requires[].when`, schema v0.8.26,
/// RFC-060) that the article cannot give: on an entry that names no fact, in
/// a document on v0.8.25 or earlier, on an article that fires as no hook, or
/// naming no boolean output of the article. The schema refuses the first two
/// as well; the loader repeats that for a document that reaches the engine
/// without passing schema validation, and checks the rest, which the schema
/// cannot see.
pub(crate) fn reject_malformed_required_when(law: &ArticleBasedLaw) -> Result<()> {
    for (where_, section) in sections(law) {
        let required = section
            .fact_entries()
            .iter()
            .filter_map(|r| r.when.as_deref().map(|w| (r, w)));
        for (requirement, when) in required {
            let Some(fact) = requirement.fact.as_deref() else {
                return Err(where_.refuse(
                    Place::Article,
                    format!(
                        "law '{}' {where_}: `when` on a requirement that names no fact; only a \
                         fact is required when",
                        law.id
                    ),
                ));
            };
            let refuse = |why: String| {
                Err(where_.refuse(
                    Place::Article,
                    format!("law '{}' {where_}: the fact '{fact}' {why}", law.id),
                ))
            };
            if !from_version(law, (0, 8, 26)) {
                return refuse(
                    "is required `when`, which schema v0.8.26 introduced; declare v0.8.26 or \
                     later"
                        .to_string(),
                );
            }
            let key = when_key(requirement);
            if section.hooks.as_deref().unwrap_or_default().is_empty() {
                return refuse(format!(
                    "is required with {key}, but the article fires as no hook; a required fact \
                     follows from a record a hook fires on"
                ));
            }
            let output = section
                .execution
                .as_ref()
                .and_then(|e| e.output.as_ref())
                .into_iter()
                .flatten()
                .find(|o| when.strip_prefix('$') == Some(o.name.as_str()));
            if !output.is_some_and(|o| o.output_type == ParameterType::Boolean) {
                return refuse(format!(
                    "is required with {key} '{when}', which is no boolean output of the article"
                ));
            }
        }
        reject_malformed_after(law, section).map_err(|why| {
            where_.refuse(Place::Article, format!("law '{}' {where_}: {why}", law.id))
        })?;
    }
    Ok(())
}

/// The key that says when a fact is required, as `fact` writes it: `when`
/// on a fact up to schema v0.9.0, `required_when` on an act from v0.10.0
/// (RFC-062).
fn when_key(fact: &ArticleFact) -> &'static str {
    if fact.from_act {
        "`required_when`"
    } else {
        "`when`"
    }
}

/// Refuse a reference to a fact another article declares, and an `after`
/// (schema v0.8.27, RFC-061), that do not fit `section`: in a document on
/// v0.8.26 or earlier; a reference that gives what its declaration gives or
/// lacks `when` ([`reject_malformed_reference`]); an `after` on a fact that is not required `when`; an
/// `after` that names no other fact of the article that is required `when`,
/// since only such a fact is recorded for the same record; and a cycle of
/// `after`s, in which no fact would ever be required.
fn reject_malformed_after(
    law: &ArticleBasedLaw,
    section: &MachineReadable,
) -> std::result::Result<(), String> {
    let requires = section.fact_entries();
    for requirement in requires {
        let Some(fact) = requirement.fact.as_deref() else {
            if requirement.after.is_some() {
                return Err(
                    "`after` on a requirement that names no fact; only a fact waits for another"
                        .to_string(),
                );
            }
            continue;
        };
        if fact.contains('#') && !requirement.names_declared_fact() {
            return Err(format!(
                "the fact '{fact}' is neither a name nor a reference \
                 <regulation>#<article>#<fact>"
            ));
        }
        let new_here = requirement.names_declared_fact() || requirement.after.is_some();
        if new_here && !from_version(law, (0, 8, 27)) {
            return Err(format!(
                "the fact '{fact}' names a fact another article declares, or `after`, which \
                 schema v0.8.27 introduced; declare v0.8.27 or later"
            ));
        }
        if requirement.names_declared_fact() {
            reject_malformed_reference(requirement, fact)?;
        }
        let Some(after) = requirement.after.as_deref() else {
            continue;
        };
        let key = when_key(requirement);
        if requirement.when.is_none() {
            return Err(format!(
                "the fact '{fact}' is required after '{after}' but has no {key}; only a fact \
                 required when a hook fires waits for another"
            ));
        }
        let earlier = requires
            .iter()
            .find(|r| r.fact.as_deref() == Some(after) && r.when.is_some());
        if after == fact || earlier.is_none() {
            return Err(format!(
                "the fact '{fact}' is required after '{after}', which is no other fact the \
                 article requires with {key}"
            ));
        }
    }
    // Every `after` names another fact required `when`, so following them
    // from any fact either ends or comes back to a fact it passed: that fact
    // is in a cycle.
    for requirement in requires {
        let mut passed: Vec<&str> = requirement.fact.as_deref().into_iter().collect();
        let mut next = requirement.after.as_deref();
        while let Some(after) = next {
            if passed.contains(&after) {
                return Err(format!(
                    "the fact '{after}' is required after a fact that is, in turn, required \
                     after it; no fact in that cycle would ever be required"
                ));
            }
            passed.push(after);
            next = requires
                .iter()
                .find(|r| r.fact.as_deref() == Some(after))
                .and_then(|r| r.after.as_deref());
        }
    }
    Ok(())
}

/// Refuse a FOREACH `combine` that the declared schema version does not
/// know yet: `DISTINCT` arrived with v0.8.21. The schema refuses it there
/// too, and the loader repeats that because a document can reach the engine
/// without passing schema validation, and would otherwise run a construct
/// its version does not have. The walk reaches every action of the
/// preamble and the articles, the default actions of their open terms and
/// the steps of a projection, and descends into every operand. A step takes
/// only bare references (`reject_malformed_projection`), so it is walked for
/// completeness; the conformance fixture covers an execution action.
pub(crate) fn reject_combine_before_its_version(law: &ArticleBasedLaw) -> Result<()> {
    if from_version(law, (0, 8, 21)) {
        return Ok(());
    }
    for (where_, section) in sections(law) {
        for (place, action) in placed_actions(section) {
            if action.operands().any(contains_distinct) {
                return Err(where_.refuse(
                    place,
                    format!(
                        "law '{}' {where_}: action for output '{}' has a FOREACH with combine \
                     DISTINCT, which schema v0.8.21 introduced; declare v0.8.21 or later",
                        law.id,
                        action.output.as_deref().unwrap_or("(unnamed)")
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Every action of a section with its place: those of its execution, the
/// default actions of its open terms and the actions of the steps of its
/// projection.
///
/// An action of the execution is placed as the type check places it
/// ([`Place::of_action`]), so both mark the same row. An action of a default
/// or a step is in no such list: it is placed on the output it assigns, or on
/// the article.
fn placed_actions(section: &MachineReadable) -> impl Iterator<Item = (Place, &Action)> {
    let execution = section
        .execution
        .iter()
        .flat_map(|e| e.actions.iter().flatten())
        .enumerate()
        .map(|(position, action)| (Place::of_action(position, action.output.as_deref()), action));
    let defaults = section
        .open_terms
        .iter()
        .flatten()
        .flat_map(|term| term.default.iter().flat_map(|d| d.actions.iter().flatten()));
    let steps = section
        .projection
        .iter()
        .flat_map(|p| p.steps.iter().flat_map(|step| step.actions.iter()));
    execution.chain(
        defaults
            .chain(steps)
            .map(|action| (outside_the_list(action), action)),
    )
}

/// Refuse a `RECORD` in a file on schema v0.8.21 or earlier, which does not
/// know the operation, and a `RECORD` that names no column or a column whose
/// name is not a lowercase identifier (the pattern of `arrayColumn`) or
/// starts with two underscores. The schema refuses the same; the loader
/// repeats it because a document can reach the engine without passing schema
/// validation. The walk reaches the actions [`all_actions`] lists and
/// descends into every operand, a `RECORD` inside a `RECORD` included.
pub(crate) fn reject_malformed_records(law: &ArticleBasedLaw) -> Result<()> {
    let records_allowed = from_version(law, (0, 8, 22));
    for (where_, section) in sections(law) {
        for (place, action) in placed_actions(section) {
            let mut records = Vec::new();
            action
                .operands()
                .for_each(|v| collect_records(v, &mut records));
            let refuse = |why: String| {
                Err(where_.refuse(
                    place.clone(),
                    format!(
                        "law '{}' {where_}: action for output '{}' {why}",
                        law.id,
                        action.output.as_deref().unwrap_or("(unnamed)")
                    ),
                ))
            };
            for fields in records {
                if !records_allowed {
                    return refuse(
                        "has a RECORD, which schema v0.8.22 introduced; declare v0.8.22 or later"
                            .to_string(),
                    );
                }
                if fields.is_empty() {
                    return refuse("has a RECORD without columns".to_string());
                }
                if let Some(name) = fields.keys().find(|n| !is_column_name(n)) {
                    return refuse(format!(
                        "has a RECORD with the column '{name}'; a column name is a lowercase \
                         identifier that does not start with two underscores"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// The fields of every `RECORD` in `value`, nested ones included.
fn collect_records<'v>(value: &'v ActionValue, into: &mut Vec<&'v BTreeMap<String, ActionValue>>) {
    let ActionValue::Operation(op) = value else {
        return;
    };
    if let ActionOperation::Record { fields } = op.as_ref() {
        into.push(fields);
    }
    op.operands()
        .into_iter()
        .for_each(|v| collect_records(v, into));
}

/// Whether `name` fits the pattern of a column name of a `RECORD`,
/// `^(?!__)[a-z_][a-z0-9_]*$`: a lowercase identifier that does not start
/// with two underscores, which the engine keeps for its own markers
/// (`__unknown`, `__untranslatable`).
fn is_column_name(name: &str) -> bool {
    if name.starts_with("__") {
        return false;
    }
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Whether a FOREACH with `combine: DISTINCT` sits anywhere in `value`.
fn contains_distinct(value: &ActionValue) -> bool {
    let ActionValue::Operation(op) = value else {
        return false;
    };
    matches!(
        op.as_ref(),
        ActionOperation::Foreach {
            combine: Some(CombineOp::Distinct),
            ..
        }
    ) || op.operands().into_iter().any(contains_distinct)
}

/// Whether a `PERCENTAGE_OF` sits anywhere in `value`.
fn contains_percentage_of(value: &ActionValue) -> bool {
    let ActionValue::Operation(op) = value else {
        return false;
    };
    matches!(op.as_ref(), ActionOperation::PercentageOf { .. })
        || op.operands().into_iter().any(contains_percentage_of)
}

/// Refuse what schema v0.9.0 introduced (RFC-055) in a file that declares an
/// earlier version: the operation `PERCENTAGE_OF`, and `type_spec` on an
/// open term or on a property of a projection's state. The schema refuses
/// them there too; the loader repeats that because a document can reach the
/// engine without passing schema validation, and would otherwise run a
/// construct its version does not have. The walk for the operation is that
/// of [`reject_combine_before_its_version`]: every action
/// [`placed_actions`] lists, into every operand.
///
/// The units v0.9.0 dropped and its shape of a definition have no gate: a
/// file on an earlier version reads those as before.
pub(crate) fn reject_constructs_before_v0_9_0(law: &ArticleBasedLaw) -> Result<()> {
    if from_version(law, (0, 9, 0)) {
        return Ok(());
    }
    for (where_, section) in sections(law) {
        let refuse = |place: Place, what: String| -> Result<()> {
            Err(where_.refuse(
                place,
                format!(
                    "law '{}' {where_}: {what}, which schema v0.9.0 introduced; declare v0.9.0 \
                     or later",
                    law.id
                ),
            ))
        };
        let typed_term = section
            .open_terms
            .iter()
            .flatten()
            .find(|term| term.type_spec.is_some());
        if let Some(term) = typed_term {
            return refuse(
                Place::OpenTerm {
                    name: term.id.clone(),
                },
                format!("open term '{}' has a type_spec", term.id),
            );
        }
        let typed_property = section
            .projection
            .iter()
            .flat_map(|projection| &projection.state)
            .find(|property| property.type_spec.is_some());
        if let Some(property) = typed_property {
            return refuse(
                Place::Article,
                format!("state property '{}' has a type_spec", property.name),
            );
        }
        for (place, action) in placed_actions(section) {
            if action.operands().any(contains_percentage_of) {
                return refuse(
                    place,
                    format!(
                        "action for output '{}' has a PERCENTAGE_OF",
                        action.output.as_deref().unwrap_or("(unnamed)")
                    ),
                );
            }
        }
    }
    Ok(())
}

/// Refuse a reading of a chronicle (`source.decisions`, `source.facts`)
/// outside a `REDUCTIE`, the keys that act on law and a holder
/// (`competent_authority`) in a `REDUCTIE`, and a misplaced answer of a
/// cell (`source.reduction`, RFC-048). An answer is taken only in a
/// `UITVOERINGSBELEID` that names its holder, by an article that fills an
/// open term; it stands apart from every other way to a value.
pub(crate) fn reject_misplaced_reduction(law: &ArticleBasedLaw) -> Result<()> {
    let refuse = |why: String| Err(EngineError::LoadError(format!("law '{}' {why}", law.id)));
    let reduction = law.regulatory_layer == RegulatoryLayer::Reductie;
    let policy = law.regulatory_layer == RegulatoryLayer::Uitvoeringsbeleid;
    for (where_, section) in sections(law) {
        let refuse = |why: String| -> Result<()> {
            Err(where_.refuse(Place::Article, format!("law '{}' {why}", law.id)))
        };
        if reduction && let Some(key) = acts_on_law(section) {
            return refuse(format!(
                "{where_}: a REDUCTIE is no regulation and does not act on law ({key})"
            ));
        }
        for input in inputs(section) {
            let Some(source) = input.source.as_ref() else {
                continue;
            };
            if let Err(why) = check_projections_read(
                input,
                source,
                section,
                reduction,
                from_version(law, (0, 8, 19)),
            ) {
                return refuse(format!("{where_}: {why}"));
            }
            if let Some(answer) = &source.reduction {
                let beside = [
                    ("regulation", source.regulation.is_some()),
                    ("output", source.output.is_some()),
                    ("endpoint", source.endpoint.is_some()),
                    ("decisions", source.decisions.is_some()),
                    ("facts", source.facts.is_some()),
                    ("article", source.article.is_some()),
                ];
                if let Some((key, _)) = beside.iter().find(|(_, present)| *present) {
                    return refuse(format!(
                        "{where_}: input '{}' takes the answer '{answer}' of a cell, which no \
                         {key} can stand beside",
                        input.name
                    ));
                }
                if !policy {
                    return refuse(format!(
                        "{where_}: input '{}' takes the answer '{answer}' of a cell; only the \
                         UITVOERINGSBELEID of the authority that decides binds a term to an \
                         answer (RFC-048)",
                        input.name
                    ));
                }
                if section.implements.is_none() {
                    return refuse(format!(
                        "{where_}: input '{}' takes the answer '{answer}' of a cell, but the \
                         article fills no open term (implements); a policy binds a term to an \
                         answer (RFC-048)",
                        input.name
                    ));
                }
                if !matches!(
                    law.competent_authority,
                    Some(CompetentAuthority::Structured(_))
                ) {
                    return refuse(format!(
                        "{where_}: input '{}' takes the answer '{answer}' of a cell, but the \
                         policy names no holder by name (competent_authority, one authority), \
                         whose cell gives it (RFC-048)",
                        input.name
                    ));
                }
            }
            let Some(read) = chronicle_read(source) else {
                continue;
            };
            if source.decisions.is_some() && source.facts.is_some() {
                return refuse(format!(
                    "{where_}: input '{}' reads {read} and facts besides; an input reads one \
                     of them",
                    input.name
                ));
            }
            if source.regulation.is_some()
                || source.output.is_some()
                || source.parameters.is_some()
                || source.endpoint.is_some()
            {
                return refuse(format!(
                    "{where_}: input '{}' reads {read}, which no regulation, output, parameters \
                     or endpoint can narrow",
                    input.name
                ));
            }
            if !reduction {
                return refuse(format!(
                    "{where_}: input '{}' reads {read}; only a REDUCTIE reads decisions or \
                     facts (RFC-048, RFC-051)",
                    input.name
                ));
            }
            // From schema v0.8.17 a reduction reads no decisions: a row about
            // a decision comes from an aggregate (`source.projections`).
            if source.decisions.is_some() && from_version(law, (0, 8, 17)) {
                return refuse(format!(
                    "{where_}: input '{}' reads {read}; since schema v0.8.17 a REDUCTIE reads \
                     the aggregates of the decisions (source.projections), not the decisions \
                     themselves (source.decisions)",
                    input.name
                ));
            }
            // From schema v0.8.19 a reduction reads no recorded facts either:
            // an aggregate plays them (`projection.per`), and a read model
            // reads that aggregate.
            if source.facts.is_some() && from_version(law, (0, 8, 19)) {
                return refuse(format!(
                    "{where_}: input '{}' reads {read}; since schema v0.8.19 a REDUCTIE reads \
                     the aggregates of the facts (source.projections), not the facts \
                     themselves (source.facts)",
                    input.name
                ));
            }
            // The article whose decisions it reads may be the value of a
            // parameter (schema v0.8.11): one the article declares itself.
            if let Some(name) = source
                .decisions
                .as_deref()
                .and_then(|d| d.strip_prefix('$'))
            {
                let declared = section
                    .execution
                    .as_ref()
                    .and_then(|e| e.parameters.as_ref())
                    .is_some_and(|ps| ps.iter().any(|p| p.name == name));
                if !declared {
                    return refuse(format!(
                        "{where_}: input '{}' reads {read}, but '{name}' is no parameter of the \
                         article; the decisions are named by a parameter it declares",
                        input.name
                    ));
                }
            }
        }
        // Checked after the inputs, so that a reading of the chronicle that
        // the version refuses names itself first.
        if reduction
            && from_version(law, (0, 8, 19))
            && let Some(why) = neither_aggregate_nor_read_model(section)
        {
            return refuse(format!("{where_}: {why}"));
        }
    }
    if reduction && law.competent_authority.is_some() {
        return refuse(
            "is a REDUCTIE and names no competent_authority: it sits with its cell, or with \
             none (schema v0.8.12)"
                .to_string(),
        );
    }
    Ok(())
}

/// Since schema v0.8.19 each article of a `REDUCTIE` with a
/// `machine_readable` takes one of two forms: an aggregate (a projection,
/// which plays the chronicle) or a read model, whose execution reads
/// aggregates (`source.projections`). One file may hold both kinds. Why
/// `section` is neither, or `None` when it is one of them; an article with
/// only text has no `machine_readable` and is not asked. An article that is
/// both, a projection with an execution, is refused with the projection.
fn neither_aggregate_nor_read_model(section: &MachineReadable) -> Option<String> {
    if section.projection.is_some() {
        return None;
    }
    let reads_aggregates = inputs(section)
        .iter()
        .any(|i| i.source.as_ref().is_some_and(|s| s.projections.is_some()));
    (!reads_aggregates).then(|| {
        "reads no aggregates (source.projections) and plays none (projection); since schema \
         v0.8.19 a REDUCTIE is an aggregate or a read model over one"
            .to_string()
    })
}

/// Since schema v0.8.19 an input that reads aggregates names an article that
/// plays them (`<regulation>#<article>`): an article of the same file, or of
/// a reduction the loader holds. A reduction the loader does not hold yet is
/// checked when the aggregates are played, because the two load in any
/// order.
fn check_projections_targets<'l>(
    law: &ArticleBasedLaw,
    lookup: &dyn Fn(&str) -> Option<&'l ArticleBasedLaw>,
) -> std::result::Result<(), String> {
    for (where_, section) in sections(law) {
        for input in inputs(section) {
            let Some(source) = input.source.as_ref() else {
                continue;
            };
            let Some(reference) = source.projections.as_deref() else {
                continue;
            };
            let (target, article) = regelrecht_law_model::split_projections(reference);
            // `lookup` gives this law for its own id.
            let Some(held) = lookup(target) else {
                continue;
            };
            let refuse = |why: String| format!("{where_}: input '{}': {why}", input.name);
            let projection =
                crate::projection::aggregate_projection(held, article).map_err(refuse)?;
            // The roots' law may load later; then the cell checks `where`
            // when it plays the aggregates.
            let root = projection
                .per_basis_and_kind()
                .and_then(|(basis, _)| basis.split_once('#'))
                .and_then(|(law_id, number)| lookup(law_id)?.find_article_by_number(number));
            if let (Some(root), Some(names)) = (root, source.where_.as_ref()) {
                crate::projection::check_where(
                    projection,
                    &[root],
                    names.keys().map(String::as_str),
                )
                .map_err(refuse)?;
            }
        }
    }
    Ok(())
}

/// An input that reads the aggregates of a reduction (`source.projections`,
/// schema v0.8.17) does so in a `REDUCTIE`, and stands alone: no other way
/// to a value beside it. `where` names the roots by values the reading
/// article declares as parameters, and stands only beside `projections`.
fn check_projections_read(
    input: &regelrecht_law_model::Input,
    source: &regelrecht_law_model::Source,
    section: &MachineReadable,
    reduction: bool,
    since_v0_8_19: bool,
) -> std::result::Result<(), String> {
    let name = &input.name;
    let Some(of) = &source.projections else {
        return match source.where_ {
            Some(_) => Err(format!(
                "input '{name}' has where without projections; where picks the aggregates a \
                 reduction reads"
            )),
            None => Ok(()),
        };
    };
    let beside = [
        ("regulation", source.regulation.is_some()),
        ("output", source.output.is_some()),
        ("parameters", source.parameters.is_some()),
        ("endpoint", source.endpoint.is_some()),
        ("decisions", source.decisions.is_some()),
        ("facts", source.facts.is_some()),
        ("reduction", source.reduction.is_some()),
        ("article", source.article.is_some()),
    ];
    if let Some((key, _)) = beside.iter().find(|(_, present)| *present) {
        return Err(format!(
            "input '{name}' reads the aggregates of {of}, which no {key} can stand beside"
        ));
    }
    if !reduction {
        return Err(format!(
            "input '{name}' reads the aggregates of {of}; only a REDUCTIE reads a chronicle \
             (RFC-048)"
        ));
    }
    let declared: Vec<&str> = section
        .execution
        .as_ref()
        .and_then(|e| e.parameters.as_deref())
        .unwrap_or_default()
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    // From schema v0.8.19 the reference names the article of the aggregate,
    // also in the reading file itself; up to v0.8.18 the reduction alone.
    if since_v0_8_19 && !regelrecht_law_model::is_article_reference(of) {
        return Err(format!(
            "input '{name}' reads the aggregates of {of}; since schema v0.8.19 \
             source.projections names the article of the aggregate, as {of}#<article>"
        ));
    }
    for (field, reference) in source.where_.iter().flatten() {
        let parameter = reference.strip_prefix('$').filter(|p| declared.contains(p));
        if parameter.is_none() {
            return Err(format!(
                "input '{name}' picks the aggregates of {of} where '{field}' is {reference}, \
                 which is no $-reference to a parameter of the article"
            ));
        }
    }
    Ok(())
}

/// The first key of `section` that acts on law: a hook, an override, a
/// decision, a delegated term, or what the engine takes from every rulework
/// it loads to compose a procedure: a kind of act or its variants, a
/// transition or a declared fact (schema v0.10.0, RFC-062).
fn acts_on_law(section: &MachineReadable) -> Option<&'static str> {
    [
        ("hooks", section.hooks.is_some()),
        ("overrides", section.overrides.is_some()),
        ("act_kinds", section.act_kinds.is_some()),
        (
            "procedure_transitions",
            section.procedure_transitions.is_some(),
        ),
        // No version has it, and a reduction is refused it before the
        // loader refuses it everywhere (`reject_facts_of_other_version`).
        ("facts", section.facts.is_some()),
        (
            // The key the section wrote its acts under (RFC-062).
            if section.execution.as_ref().is_some_and(|e| e.acts_form) {
                "acts"
            } else {
                "produces"
            },
            section
                .execution
                .as_ref()
                .is_some_and(|e| e.produces.is_some()),
        ),
        ("open_terms", section.open_terms.is_some()),
    ]
    .into_iter()
    .find(|(_, present)| *present)
    .map(|(key, _)| key)
}

/// What an input reads from the chronicle of a cell: the decisions taken
/// under an article (RFC-048), named in the law or by a parameter (schema
/// v0.8.11), or the recorded instances of a fact an article requires
/// (schema v0.8.7, RFC-051). `None` for an input that reads neither.
pub(crate) fn chronicle_read(source: &regelrecht_law_model::Source) -> Option<ChronicleRead<'_>> {
    match (&source.decisions, &source.facts) {
        (Some(decisions), _) => Some(ChronicleRead::Decisions(decisions)),
        (None, Some(fact)) => Some(ChronicleRead::Facts(fact)),
        (None, None) => None,
    }
}

/// Refuse a call to an article (`source.article`, schema v0.8.4, RFC-045 §6)
/// beside another way to the value (`regulation`, `decisions`, `endpoint`),
/// and `parameters_from` without `article`, which nothing would receive.
pub(crate) fn reject_misplaced_article_call(law: &ArticleBasedLaw) -> Result<()> {
    for (where_, section) in sections(law) {
        for input in inputs(section) {
            let Some(source) = input.source.as_ref() else {
                continue;
            };
            let Some(target) = &source.article else {
                if source.parameters_from.is_some() {
                    return Err(where_.refuse(
                        Place::Input {
                            name: input.name.clone(),
                        },
                        format!(
                            "law '{}' {where_}: input '{}' has parameters_from without an article \
                         to pass them to",
                            law.id, input.name
                        ),
                    ));
                }
                continue;
            };
            let beside = [
                ("regulation", source.regulation.is_some()),
                ("decisions", source.decisions.is_some()),
                ("facts", source.facts.is_some()),
                ("endpoint", source.endpoint.is_some()),
            ];
            if let Some((key, _)) = beside.iter().find(|(_, present)| *present) {
                return Err(where_.refuse(
                    Place::Input {
                        name: input.name.clone(),
                    },
                    format!(
                        "law '{}' {where_}: input '{}' calls the article {target}, which no {key} \
                     can stand beside",
                        law.id, input.name
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// Refuse competence where it does not belong (RFC-051):
///
/// - an article names one competent authority (RFC-002), never a list;
/// - an open term or a fact names its competent authorities by name, one or
///   a list of at least one, never a `#` reference;
/// - `competent_authority` on a `requires` entry only with `fact`.
pub(crate) fn reject_misplaced_competence(law: &ArticleBasedLaw) -> Result<()> {
    for (where_, section) in sections(law) {
        let refuse = |why: String| {
            Err(where_.refuse(
                Place::Article,
                format!("law '{}' {where_}: {why} (RFC-051)", law.id),
            ))
        };
        if matches!(
            section.competent_authority,
            Some(CompetentAuthority::List(_))
        ) {
            return refuse(
                "competent_authority on an article names who decides (RFC-002), one \
                 authority; a list of those who may answer belongs on an open term or a fact"
                    .to_string(),
            );
        }
        let named = |authority: &Option<CompetentAuthority>, what: &str| -> Result<bool> {
            match authority {
                None => Ok(false),
                Some(CompetentAuthority::String(reference)) => refuse(format!(
                    "{what} names its competent_authority as '{reference}'; name the \
                     authorities themselves"
                ))
                .map(|()| false),
                Some(CompetentAuthority::List(all)) if all.is_empty() => {
                    refuse(format!("{what} has an empty competent_authority list")).map(|()| false)
                }
                Some(_) => Ok(true),
            }
        };
        for requirement in section.fact_entries() {
            match &requirement.fact {
                Some(fact) => {
                    named(&requirement.competent_authority, &format!("fact '{fact}'"))?;
                }
                None if requirement.competent_authority.is_some() => {
                    return refuse(
                        "a requires entry has a competent_authority but no fact".to_string(),
                    );
                }
                None => {}
            }
        }
        for term in section.open_terms.iter().flatten() {
            named(
                &term.competent_authority,
                &format!("open term '{}'", term.id),
            )?;
        }
    }
    Ok(())
}

/// A machine-readable section, with how a message names it.
pub(crate) type Part<'a> = (Scope<'a>, &'a MachineReadable);

/// Every machine-readable section of `law`, the preamble's first.
pub(crate) fn sections(law: &ArticleBasedLaw) -> impl Iterator<Item = Part<'_>> {
    law.preamble
        .iter()
        .filter_map(|p| p.machine_readable.as_ref().map(|m| (Scope::Preamble, m)))
        .chain(law.articles.iter().filter_map(|a| {
            a.machine_readable
                .as_ref()
                .map(|m| (Scope::Article(&a.number), m))
        }))
}

/// The part of a law a machine-readable section belongs to. It prints as a
/// message names it: `the preamble`, `article 2`.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Scope<'a> {
    Preamble,
    Article(&'a str),
}

impl fmt::Display for Scope<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Scope::Preamble => f.write_str("the preamble"),
            Scope::Article(number) => write!(f, "article {number}"),
        }
    }
}

impl Scope<'_> {
    /// This part as a message names it from `other`: `this article` when
    /// both are the same part, and else as it prints (`article 2`).
    fn relative_to(self, other: Scope<'_>) -> String {
        match (self, other) {
            (Scope::Preamble, Scope::Preamble) => "the preamble itself".to_string(),
            (Scope::Article(a), Scope::Article(b)) if a == b => "this article".to_string(),
            _ => self.to_string(),
        }
    }

    /// The refusal for a problem at `place` in this part of the law. The
    /// preamble is no article, so a problem there carries no place.
    fn refuse(self, place: Place, message: String) -> EngineError {
        match self {
            Scope::Preamble => EngineError::LoadError(message),
            Scope::Article(number) => EngineError::refused_at(number, place, message),
        }
    }
}

/// The place of an action that is not in the execution's list of actions: the
/// output it assigns, or the article when it has none.
fn outside_the_list(action: &Action) -> Place {
    match &action.output {
        Some(name) => Place::Output { name: name.clone() },
        None => Place::Article,
    }
}

fn inputs(section: &MachineReadable) -> &[regelrecht_law_model::Input] {
    section
        .execution
        .as_ref()
        .and_then(|e| e.input.as_deref())
        .unwrap_or(&[])
}

/// Why the engine refuses to load `law`, as far as the law on its own says:
/// per article the first refusal of each rule.
///
/// [`RuleResolver::load_law`](crate::RuleResolver::load_law) refuses a law on
/// the first of these, so whoever delivers a law without loading it can ask
/// here. A rule that needs no other law belongs in this list.
///
/// Not in it are the rules [`LawLoad::from_yaml_str`](crate::LawLoad) applies
/// while it reads the text: a law they refuse never becomes an
/// [`ArticleBasedLaw`]. The type check and what depends on the other loaded
/// laws come after the list.
pub fn load_refusals(law: &ArticleBasedLaw) -> Vec<EngineError> {
    // Each rule stops at its first refusal, so it gets one article at a time:
    // a refusal in one does not hide the next.
    let of_articles = law
        .articles
        .iter()
        .map(std::slice::from_ref)
        .flat_map(|it| {
            [
                reject_unknown_literals(law, it),
                reject_ambiguous_produces(law, it),
                reject_moment_on_produces(law, it),
                reject_malformed_facts(law, it),
                RuleResolver::check_hook_filters(law, it),
            ]
        });
    let own_facts = |id: &str| (id == law.id).then_some(law);
    let of_parts = sections(law).flat_map(|part| {
        [
            reject_acts_of_other_version(law, &[part]),
            reject_facts_of_other_version(law, &[part]),
            reject_malformed_addresses(law, &[part]),
            reject_refers_to_chain(law, &[part]),
            reject_malformed_columns(law, &[part]),
            reject_malformed_projection(law, &[part]),
            reject_unknown_state(law, &[part]),
            check_required_fact_references(law, &[part], &own_facts),
        ]
    });
    of_articles
        .chain(of_parts)
        .chain([
            // Also refuses a top-level `procedure`, so it takes the whole law.
            reject_malformed_kinds(law),
            reject_kinds_declared_twice(law),
            RuleResolver::check_valid_dates(law),
        ])
        .filter_map(Result::err)
        .collect()
}

/// Refuse a law that writes an Unknown value as a literal anywhere in its
/// definitions or actions (RFC-036).
fn reject_unknown_literals(law: &ArticleBasedLaw, articles: &[Article]) -> Result<()> {
    for article in articles {
        if let Some(definitions) = article.get_definitions() {
            for (name, definition) in definitions {
                if definition.value().contains_unknown() {
                    return Err(unknown_literal(
                        law,
                        &article.number,
                        Place::Definition { name: name.clone() },
                    ));
                }
            }
        }
        let Some(actions) = article
            .get_execution_spec()
            .and_then(|e| e.actions.as_ref())
        else {
            continue;
        };
        for (index, action) in actions.iter().enumerate() {
            let operands = action.operands();
            for operand in operands {
                if action_value_contains_unknown(operand) {
                    let place = Place::of_action(index, action.output.as_deref());
                    return Err(unknown_literal(law, &article.number, place));
                }
            }
        }
    }
    Ok(())
}

/// Refuse a fact an article requires (`requires` with `fact`, schema v0.8.7,
/// RFC-051) that names a provision besides, holds no parameter or one the
/// article does not declare, or whose name another fact of the article has.
/// The law says what the fact holds; a reduction reads it by that shape.
fn reject_malformed_facts(law: &ArticleBasedLaw, articles: &[Article]) -> Result<()> {
    for article in articles {
        let refuse = |why: String| {
            Err(EngineError::refused_at(
                &article.number,
                Place::Article,
                format!(
                    "law '{}': article {} {why} (RFC-051)",
                    law.id, article.number
                ),
            ))
        };
        let mut names: Vec<&str> = Vec::new();
        for requirement in article.get_facts() {
            let Some(fact) = requirement.fact.as_deref() else {
                if requirement.parameters.is_some() {
                    return refuse(
                        "lists parameters on a requirement that names no fact".to_string(),
                    );
                }
                if requirement.effects.is_some() {
                    return refuse("lists effects on a requirement that names no fact".to_string());
                }
                continue;
            };
            if requirement.article.is_some()
                || requirement.law.is_some()
                || requirement.regeling.is_some()
                || requirement.koninklijk_besluit.is_some()
                || requirement.values.is_some()
            {
                return refuse(format!(
                    "requires the fact '{fact}' and names another provision in the same entry"
                ));
            }
            // Two acts of one kind without `outputs` are refused with the
            // other acts that are one ([`reject_ambiguous_produces`]).
            if names.contains(&fact) && !requirement.from_act {
                return refuse(format!("requires the fact '{fact}' twice"));
            }
            names.push(fact);
            // A reference holds what its declaration holds;
            // `reject_malformed_after` checks what it may give.
            if requirement.names_declared_fact() {
                continue;
            }
            let parameters = requirement.parameters.as_deref().unwrap_or_default();
            // An act of schema v0.10.0 holds the fields of its kind; its
            // item lists only what it holds beyond them.
            if parameters.is_empty() && !requirement.from_act {
                return refuse(format!(
                    "requires the fact '{fact}', which holds no parameters"
                ));
            }
            for name in parameters {
                if !article.get_parameters().iter().any(|p| &p.name == name) {
                    return refuse(format!(
                        "requires the fact '{fact}' holding '{name}', but declares no such parameter"
                    ));
                }
            }
            // An effect of a fact (schema v0.8.15) revokes the record the fact
            // refers to (`revokes: refers_to`), so which record it is about
            // has one source. Its `when` is a boolean the fact holds, not
            // nullable.
            let held = |name: &str| {
                parameters
                    .iter()
                    .any(|p| p == name)
                    .then(|| article.get_parameters().iter().find(|p| p.name == name))
                    .flatten()
            };
            // The effects of an act are those of its item, which
            // `reject_malformed_effects` checks as for any item.
            let effects = if requirement.from_act {
                &[][..]
            } else {
                requirement.effects()
            };
            for effect in effects {
                let check = |name: &str, role: &str, types: &[ParameterType]| {
                    let what = |why: String| {
                        Err(format!(
                            "requires the fact '{fact}' with an effect that names '{name}' as \
                             {role}, which {why}"
                        ))
                    };
                    match held(name) {
                        None => what("the fact does not hold".to_string()),
                        Some(p) if !types.contains(&p.param_type) => what(format!(
                            "is a {:?}, not a {}",
                            p.param_type,
                            types
                                .iter()
                                .map(|t| format!("{t:?}"))
                                .collect::<Vec<_>>()
                                .join(" or ")
                        )),
                        // A record without a target or a condition is refused
                        // when the chronicle is played; refuse it here first.
                        Some(p) if p.is_nullable() => what("may be null".to_string()),
                        Some(_) => Ok(()),
                    }
                };
                if effect.revokes != regelrecht_law_model::RecordEffect::REFERS_TO {
                    return refuse(format!(
                        "requires the fact '{fact}' with an effect that revokes '{}'; a fact \
                         revokes the record it refers to: write `revokes: {}`",
                        effect.revokes,
                        regelrecht_law_model::RecordEffect::REFERS_TO
                    ));
                }
                let named = effect
                    .when
                    .as_deref()
                    .map(|w| (w, "its condition", &[ParameterType::Boolean][..]));
                if let Some((name, role, types)) = named
                    && let Err(why) = check(name, role, types)
                {
                    return refuse(why);
                }
            }
        }
    }
    Ok(())
}

/// Refuse a requirement of a fact another article declares (`fact` as
/// `<regulation>#<article>#<fact>`, schema v0.8.27, RFC-061) that says what
/// the declaration says, or that requires the fact at no moment. What the
/// fact holds, who establishes it and what it does to other records come
/// from the declaration (RFC-051); the requirement says only when the fact
/// is required (`when`).
fn reject_malformed_reference(
    requirement: &ArticleFact,
    fact: &str,
) -> std::result::Result<(), String> {
    let declared = [
        ("parameters", requirement.parameters.is_some()),
        (
            "competent_authority",
            requirement.competent_authority.is_some(),
        ),
        ("effects", requirement.effects.is_some()),
    ];
    if let Some((field, _)) = declared.iter().find(|(_, present)| *present) {
        return Err(format!(
            "the fact '{fact}' is declared by another article, and the requirement gives it \
             `{field}`; that comes from the declaration"
        ));
    }
    if requirement.when.is_none() {
        return Err(format!(
            "the fact '{fact}' is declared by another article, and the requirement has no \
             `when`; a reference to a fact says when it is required and nothing else"
        ));
    }
    Ok(())
}

/// Whether `law` declares schema `version` or later, or no version at all.
/// A rule a released version did not have applies from the version that
/// introduces it, so a file valid under an earlier version still loads.
pub(crate) fn from_version(law: &ArticleBasedLaw, version: (u32, u32, u32)) -> bool {
    law.schema_version()
        .and_then(regelrecht_law_model::parse_schema_version)
        .is_none_or(|declared| declared >= version)
}

/// Why the acts of an article on schema v0.10.0 (RFC-062) hold two that are
/// one, or `None`: two of one kind. The acts of an article are in one
/// procedure, the procedure of that article, and a node of a procedure is
/// the item of its kind in its article, so the two would be one node. A
/// variant does not tell them apart, since it is what a record turns out to
/// be. An act without `outputs` is moreover recorded and addressed by its
/// kind (`<law>#<article>#<KIND>`). Until an item can carry a name of its
/// own, such as an advance beside the decision that settles it, they go in
/// two articles.
///
/// The kind compares by its short name, as the nodes of a procedure do.
fn two_of_a_kind(acts: &[Produced<'_>]) -> Option<String> {
    for (at, item) in acts.iter().enumerate() {
        let kind = crate::resolver::short_kind(item.item_type().unwrap_or(""));
        if acts[..at]
            .iter()
            .any(|other| crate::resolver::short_kind(other.item_type().unwrap_or("")) == kind)
        {
            return Some(format!(
                "lists two acts of kind '{kind}'; an article lists one act of a kind, \
                 because an act is known by its kind and its article and a variant does \
                 not tell two apart, so put them in two articles"
            ));
        }
    }
    None
}

/// Refuse an article whose `produces` list (schema v0.8.1, RFC-045 §1) has two
/// items that are one: below schema v0.10.0 two of one `type`, from v0.10.0
/// two of one kind (RFC-062) ([`two_of_a_kind`]). Refuse too an
/// item that gives an output another item gives (as one of its `outputs`,
/// or as data `derived` for the decision), that names a parameter or output
/// the article lacks, that uses a field v0.10.0 replaces, or that requests
/// a decision of an article this law lacks. Below v0.10.0, as that version
/// was read, refuse too two decisions in one article, and a request of an
/// article of this law that takes no decision. A request of another law's
/// article is checked when it is used, since that law may be loaded later.
///
/// What an item is to its procedure follows from the template, which may be
/// loaded later; here every item is read as on its own, and the checks that
/// need the role run when the article runs (`check_roles`).
///
/// An output that no item lists, beside a decision that lists its own,
/// belongs to no item: it is an output of the article that another article
/// may read, not part of the decision, and only computed when read
/// (RFC-045 §1).
fn reject_ambiguous_produces(law: &ArticleBasedLaw, articles: &[Article]) -> Result<()> {
    // What an item is to its procedure follows from the template the
    // procedure follows, which another regelwerk may define (RFC-062): the
    // checks that depend on it run when the article is executed
    // ([`check_roles`]), so that whether a regelwerk loads does not depend
    // on the order of loading. Here every item is read as on its own.
    for article in articles.iter().filter(|a| a.produces_list()) {
        let produced = article.get_produced();
        let roles = ArticleRoles::new(article, !law.derives_roles(), |_| {
            regelrecht_law_model::Place {
                role: Role::Alone,
                leads_on: false,
                leads_to_own_kind: false,
            }
        });
        let refuse = |why: String| {
            Err(EngineError::refused_at(
                &article.number,
                Place::Article,
                format!(
                    "law '{}': article {} {why} (RFC-045 §1)",
                    law.id, article.number
                ),
            ))
        };
        if law.derives_roles() {
            if let Some(why) = two_of_a_kind(&produced) {
                return Err(EngineError::refused_at(
                    &article.number,
                    Place::Article,
                    format!(
                        "law '{}': article {} {why} (RFC-062)",
                        law.id, article.number
                    ),
                ));
            }
        } else {
            // Below schema v0.10.0 the legal character is the kind, and an
            // article takes one decision, as it did when that version was
            // written: an old version keeps its meaning (RFC-045 §1).
            let decisions = produced
                .iter()
                .filter(|p| p.characteristic(true).is_some())
                .count();
            if decisions > 1 {
                return refuse(format!(
                    "produces {decisions} decisions; it may produce one"
                ));
            }
            let mut types: Vec<&str> = Vec::new();
            for item in &produced {
                let ty = item.item_type().unwrap_or("");
                if types.contains(&ty) {
                    return refuse(format!(
                        "produces two items of type {ty}; it may produce one"
                    ));
                }
                types.push(ty);
            }
        }
        for item in &produced {
            if law.derives_roles()
                && let Some(replaced) = replaced_field(*item)
            {
                return refuse(format!(
                    "gives {replaced} on an act, which schema v0.10.0 drops: an act \
                     belongs to the procedure of its article, and a transition in \
                     `procedure_transitions` whose `from` and `to` name an article \
                     each joins the acts of the two in one procedure (RFC-062)"
                ));
            }
            let Some(target) = item.requests() else {
                continue;
            };
            // Below schema v0.10.0 only a submission names the decision it
            // asks for, as on the versions that wrote `requests`.
            if !law.derives_roles() && legacy_submission(*item).is_none() {
                return refuse(format!(
                    "requests '{target}' on a decision; only a submission requests a decision"
                ));
            }
            let Some((regulation, number)) = target.split_once('#') else {
                continue;
            };
            if regulation != law.id {
                continue;
            }
            let Some(requested) = law.find_article_by_number(number) else {
                return refuse(format!(
                    "requests the decision of '{target}', but this law has no article {number}"
                ));
            };
            // Below schema v0.10.0 a submission names the article of its
            // decision with `requests`, and that article takes one; from
            // v0.10.0 `requests` is gone (`replaced_field` above).
            if !law.derives_roles() && !takes_legacy_decision(requested) {
                return refuse(format!(
                    "requests the decision of '{target}', which takes no decision"
                ));
            }
        }
        let mut listed: Vec<&str> = Vec::new();
        let named = produced
            .iter()
            .flat_map(|p| [p.listed_outputs(), p.listed_derived()])
            .flatten()
            .flatten();
        for name in named {
            if !article.has_output(name) {
                return refuse(format!(
                    "lists output '{name}' under produces, but declares no such output"
                ));
            }
            if listed.contains(&name.as_str()) {
                return refuse(format!("gives output '{name}' to two things it produces"));
            }
            listed.push(name);
        }
        for &item in &produced {
            for effect in item.effects() {
                // From schema v0.10.0 `revokes` names the record the act
                // revokes in one way for every act: `refers_to`, the record
                // it refers to, or a reference `$x` to a parameter that
                // holds one its `refers_to` reaches (RFC-062).
                let name = match effect_target(law, effect) {
                    Ok(name) => name,
                    Err(why) => return refuse(why),
                };
                let when = match effect_condition(law, effect) {
                    Ok(when) => when,
                    Err(why) => return refuse(why),
                };
                if name == regelrecht_law_model::RecordEffect::REFERS_TO && law.derives_roles() {
                    if let Some(when) = when
                        && let Err(why) = check_effect_condition(article, &roles, item, when)
                    {
                        return refuse(why);
                    }
                    continue;
                }
                let Some(parameter) = article.get_parameters().iter().find(|p| p.name == name)
                else {
                    return refuse(format!(
                        "names parameter '{name}' in an effect under produces, but declares no such parameter"
                    ));
                };
                // The parameter names the record it revokes: a string that
                // holds its id, or a decision, which the cell keeps by its id
                // in the chronicle (`bestreden_besluit` in Awb 7:11). Never
                // null: a decision without the record it revokes is refused
                // when the chronicle is played; refuse it here first. From
                // schema v0.8.15 on: a file valid under v0.8.14 still loads.
                let names_a_record = matches!(
                    parameter.param_type,
                    ParameterType::String | ParameterType::Decision
                );
                if !names_a_record && from_version(law, (0, 8, 15)) {
                    return refuse(format!(
                        "names parameter '{name}' in an effect under produces, which is a {:?}; \
                         the record an effect revokes is a string that holds its id, or a \
                         decision",
                        parameter.param_type
                    ));
                }
                if parameter.is_nullable() && from_version(law, (0, 8, 15)) {
                    return refuse(format!(
                        "names parameter '{name}' in an effect under produces, which may be null"
                    ));
                }
                // `when` reads a boolean the item itself holds, so the
                // effect holds or it does not: one of its own outputs, as
                // for a decision, or a parameter it lists that is never
                // null, as for a withdrawal of an application (RFC-062).
                if let Some(when) = when
                    && let Err(why) = check_effect_condition(article, &roles, item, when)
                {
                    return refuse(why);
                }
            }
            for name in article.parameters_of(item) {
                if !article.get_parameters().iter().any(|p| p.name == name) {
                    return refuse(format!(
                        "lists parameter '{name}' under produces, but declares no such parameter"
                    ));
                }
            }
        }
    }
    Ok(())
}

/// The kind of submission an item of a regelwerk below schema v0.10.0
/// gives, as those versions read it: AANVRAAG, BEZWAAR or BEROEP.
fn legacy_submission(item: Produced<'_>) -> Option<&str> {
    item.kind()
        .filter(|kind| regelrecht_law_model::legacy_submission_kind(kind))
}

/// Whether `article` of a regelwerk below schema v0.10.0 takes a decision:
/// an item it produces has a legal character, which there is its kind.
fn takes_legacy_decision(article: &Article) -> bool {
    article
        .get_produced()
        .iter()
        .any(|p| p.characteristic(true).is_some())
}

/// The record an effect revokes, by name: `refers_to`, or the parameter
/// that holds it. Schema v0.10.0 writes the parameter as a reference, `$x`,
/// as every other value an article reads (RFC-062); an earlier version
/// writes the bare name. Refused in the other form.
fn effect_target<'e>(
    law: &ArticleBasedLaw,
    effect: &'e regelrecht_law_model::RecordEffect,
) -> std::result::Result<&'e str, String> {
    let written = effect.revokes.as_str();
    let keyword = written == regelrecht_law_model::RecordEffect::REFERS_TO;
    match (law.derives_roles(), written.starts_with('$')) {
        (true, false) if !keyword => Err(format!(
            "revokes '{written}'; from schema v0.10.0 `revokes` is `{}` or a reference to \
             the parameter that holds the record, '${written}'",
            regelrecht_law_model::RecordEffect::REFERS_TO
        )),
        (false, true) => Err(format!(
            "revokes '{written}'; before schema v0.10.0 `revokes` names the parameter \
             without `$`"
        )),
        // `refers_to` is a keyword, not a parameter: `$refers_to` would read
        // as one.
        (true, true) if effect.revoked() == regelrecht_law_model::RecordEffect::REFERS_TO => {
            Err(format!(
                "revokes '{written}'; the record the act refers to is the keyword `{}`, \
                 without `$`",
                regelrecht_law_model::RecordEffect::REFERS_TO
            ))
        }
        _ => Ok(effect.revoked()),
    }
}

/// The path that would read one record further than the record an act
/// refers to: `$act.refers_to.refers_to`, and what follows it.
const REFERS_TO_CHAIN: &str = "$act.refers_to.refers_to";

/// Schema v0.10.0: `$act.refers_to.<name>` reads what is established about
/// the one record the act refers to, and no further (RFC-062). A path down
/// `refers_to` again (`$act.refers_to.refers_to.<name>`) would fix in the
/// regelwerk the order in which a procedure recorded its acts, so it is
/// refused, in every place an article reads a value.
fn reject_refers_to_chain(law: &ArticleBasedLaw, parts: &[Part<'_>]) -> Result<()> {
    for &(where_, section) in parts {
        // A section was deserialized from the document and holds only
        // values JSON can hold, so this does not fail; were it to, the
        // section is refused rather than passed unchecked.
        let value = serde_json::to_value(section).map_err(|e| {
            where_.refuse(
                Place::Article,
                format!(
                    "law '{}' {where_}: cannot be read for checking: {e}",
                    law.id
                ),
            )
        })?;
        if let Some(path) = chained_read(&value) {
            return Err(where_.refuse(
                Place::Article,
                format!(
                    "law '{}' {where_}: reads `{path}`; `$act.refers_to.<name>` reads what is \
                     established about the one record the act refers to, not a record that \
                     record refers to in turn. Read the value from the record the act refers \
                     to, or give the act a field of its own (RFC-062)",
                    law.id
                ),
            ));
        }
    }
    Ok(())
}

/// The first string in `value` that reads down `refers_to` twice
/// ([`REFERS_TO_CHAIN`]), as written.
fn chained_read(value: &serde_json::Value) -> Option<&str> {
    match value {
        serde_json::Value::String(s) => s
            .strip_prefix(REFERS_TO_CHAIN)
            .filter(|rest| rest.is_empty() || rest.starts_with('.'))
            .map(|_| s.as_str()),
        serde_json::Value::Array(values) => values.iter().find_map(chained_read),
        serde_json::Value::Object(map) => map.values().find_map(chained_read),
        _ => None,
    }
}

/// The boolean an effect's `when` reads, by name. Schema v0.10.0 writes it
/// as a reference, `$x`, as every other value an article reads (RFC-062);
/// an earlier version writes the bare name. Refused in the other form.
fn effect_condition<'e>(
    law: &ArticleBasedLaw,
    effect: &'e regelrecht_law_model::RecordEffect,
) -> std::result::Result<Option<&'e str>, String> {
    let Some(when) = effect.when.as_deref() else {
        return Ok(None);
    };
    match (law.derives_roles(), when.starts_with('$')) {
        (true, false) => Err(format!(
            "makes an effect depend on '{when}'; from schema v0.10.0 `when` reads it as \
             '${when}', as every value an article reads"
        )),
        (false, true) => Err(format!(
            "makes an effect depend on '{when}'; before schema v0.10.0 `when` names the \
             boolean without `$`"
        )),
        _ => Ok(effect.condition()),
    }
}

/// Whether `when`, the condition of an effect of `item`, names a boolean
/// the item holds: one of its outputs, or a parameter it lists that is not
/// nullable. Otherwise why not.
fn check_effect_condition(
    article: &Article,
    roles: &ArticleRoles<'_>,
    item: Produced<'_>,
    when: &str,
) -> std::result::Result<(), String> {
    if roles.outputs_of(item).contains(&when) {
        let boolean = article
            .get_outputs()
            .iter()
            .any(|o| o.name == when && o.output_type == ParameterType::Boolean);
        return if boolean {
            Ok(())
        } else {
            Err(format!(
                "makes an effect depend on '{when}', which is not a boolean"
            ))
        };
    }
    if article.parameters_of(item).contains(&when) {
        return match article.find_parameter(when) {
            Some(p) if p.param_type != ParameterType::Boolean => Err(format!(
                "makes an effect depend on '{when}', which is not a boolean"
            )),
            Some(p) if p.is_nullable() => Err(format!(
                "makes an effect depend on '{when}', which may be null"
            )),
            _ => Ok(()),
        };
    }
    if let Some(field) = kind_field(article, item, when) {
        return if field.field_type == ParameterType::Boolean {
            Ok(())
        } else {
            Err(format!(
                "makes an effect depend on '{when}', which is not a boolean"
            ))
        };
    }
    Err(format!(
        "makes an effect depend on '{when}', which is neither an output nor a parameter of \
         the item, nor a field of its kind"
    ))
}

/// Why the entry `kind` under `act_kinds` of the regelwerk `law_id` is
/// refused, if it is (RFC-062). An entry either declares a kind (`kind`, a
/// short name, with its fields, who performs it and its variants) or adds
/// variants to one (`extends`, with `variants` and nothing else): short for
/// a kind of its own regelwerk, in full for one of another. A variant is
/// listed once.
fn extension_error(law_id: &str, kind: &regelrecht_law_model::ActKind) -> Option<String> {
    let variants: Vec<&str> = kind.variants().collect();
    if let Some(twice) = variants
        .iter()
        .enumerate()
        .find_map(|(i, v)| variants[..i].contains(v).then_some(*v))
    {
        return Some(format!(
            "the kind {} lists the variant {twice} twice (RFC-062)",
            kind.name()
        ));
    }
    let Some(extended) = kind.extends.as_deref() else {
        return match kind.kind.as_deref() {
            None => Some(
                "an entry under `act_kinds` gives `kind`, to declare a kind, or `extends`, to \
                 add variants to one (RFC-062)"
                    .to_string(),
            ),
            Some(full) if full.contains('#') => Some(format!(
                "`act_kinds` declares the kind {full} by a full name; `kind` declares a kind of \
                 this regelwerk by its short name, and `extends: {full}` adds variants to a kind \
                 of another (RFC-062)"
            )),
            Some(_) => None,
        };
    };
    if kind.kind.is_some() {
        return Some(format!(
            "an entry under `act_kinds` gives both `kind` and `extends: {extended}`; it declares \
             a kind or adds variants to one (RFC-062)"
        ));
    }
    if let Some((owner, short)) = extended.rsplit_once('#')
        && owner == law_id
    {
        return Some(format!(
            "`extends` names its own kind in full, as {extended}; a kind of this regelwerk is \
             written short, `extends: {short}` (RFC-062)"
        ));
    }
    let only_variants = |what: &str| {
        format!(
            "`act_kinds` extends the kind {extended} and gives it `{what}`; an entry with \
             `extends` only adds `variants` to that kind (RFC-062)"
        )
    };
    if kind.fields.is_some() {
        return Some(only_variants("fields"));
    }
    if kind.competent_authority.is_some() {
        return Some(only_variants("competent_authority"));
    }
    variants.is_empty().then(|| {
        format!(
            "`act_kinds` extends the kind {extended} without `variants`; an entry with \
             `extends` adds variants to that kind (RFC-062)"
        )
    })
}

/// The field `name` of the kind of `item`, where `article` itself declares
/// that kind (schema v0.10.0, RFC-062). A field of a kind another rulework
/// declares is not known when one rulework loads.
fn kind_field<'a>(
    article: &'a Article,
    item: Produced<'_>,
    name: &str,
) -> Option<&'a regelrecht_law_model::ActField> {
    let kind = item.kind()?;
    let short = regelrecht_law_model::short_kind(kind);
    article
        .machine_readable
        .as_ref()?
        .act_kinds
        .iter()
        .flatten()
        .filter(|k| k.declared() == Some(short))
        .flat_map(|k| k.fields.iter().flatten())
        .find(|f| f.name == name)
}

/// Refuse `roles`, what the acts of an article of `law_id` are to their
/// procedures (RFC-062), where they do not fit together: data derived for
/// an act that leads on, an effect whose `when` the act does not hold, or,
/// without a concluding decision, an output that no act yields. These
/// depend on the transitions in force, which another regelwerk may hold, so
/// they run when the article is executed and never when a regelwerk loads.
/// A procedure with two starts or a cycle is refused where it is composed
/// (`procedure_group`).
///
/// # Errors
///
/// The first misfit found, as the loader once refused it (RFC-045 §1).
pub(crate) fn check_roles(law_id: &str, roles: &ArticleRoles<'_>) -> Result<()> {
    let article = roles.article();
    if !article.produces_list() {
        return Ok(());
    }
    let produced = article.get_produced();
    let refuse = |why: String| {
        Err(EngineError::refused_at(
            &article.number,
            Place::Article,
            format!(
                "law '{law_id}': article {} {why} (RFC-045 §1)",
                article.number
            ),
        ))
    };
    // An effect's `when` reads a boolean the item holds: a parameter it
    // lists or an output it holds (RFC-062, section 4). Which outputs an
    // item holds follows from the transitions, so this waits for them.
    for &item in &produced {
        if roles.role(item).is_none() {
            continue;
        }
        let parameters = article.parameters_of(item);
        let outputs = roles.outputs_of(item);
        if let Some(when) = item
            .effects()
            .iter()
            .filter_map(regelrecht_law_model::RecordEffect::condition)
            .find(|when| !parameters.contains(when) && !outputs.contains(when))
        {
            return refuse(format!(
                "makes an effect depend on '{when}', which its item neither lists as a \
                 parameter nor holds as an output"
            ));
        }
    }
    for &item in &produced {
        let Some(kind) = roles.submission_kind(item) else {
            continue;
        };
        if item.listed_derived().is_some() {
            return refuse(format!(
                "lists derived outputs on its {kind}; only a decision has derived data"
            ));
        }
    }
    // Without a decision, an output no submission lists would be read by
    // nothing the article produces: refused, so a forgotten or misspelt
    // output fails. Beside a decision that lists its outputs, it belongs to
    // no item (RFC-045 §1). From schema v0.10.0 an output no item lists is
    // an ordinary output of the article: a call to it computes it, and no
    // act does (RFC-062).
    if !roles.acts_form()
        && roles.concluding().is_none()
        && let Some(name) = article
            .get_outputs()
            .iter()
            .map(|o| o.name.as_str())
            .find(|name| !produced.iter().any(|&p| roles.outputs_of(p).contains(name)))
    {
        return refuse(format!(
            "declares output '{name}', but nothing it produces yields it; \
             a submission yields only the outputs it lists"
        ));
    }
    Ok(())
}

/// From schema v0.10.0 no item names its own moment: the kind of act marks
/// under `act_kinds` which of its fields gets the date of the act
/// (`act_date: true`), such as the receipt of an application (RFC-062). A rulework on an
/// earlier version keeps `produces.moment`.
fn reject_moment_on_produces(law: &ArticleBasedLaw, articles: &[Article]) -> Result<()> {
    if !law.derives_roles() {
        return Ok(());
    }
    for article in articles {
        if article.get_produced().iter().any(|p| p.moment().is_some()) {
            return Err(EngineError::refused_at(
                &article.number,
                Place::Article,
                format!(
                    "law '{}': article {} gives moment on an act, which schema v0.10.0 \
                     replaces: the kind of act marks the field with `act_date: true` \
                     under `act_kinds` (RFC-062)",
                    law.id, article.number
                ),
            ));
        }
    }
    Ok(())
}

/// Schema v0.10.0 lists the acts of an article under `acts`, each with its
/// `kind`, where earlier versions wrote `produces` with a `type` (RFC-062).
/// The model reads both keys in every version; the loader refuses the key
/// that the declared version does not have. It checks only that key: one
/// item struct serves both forms and reads `type` and `kind` on every item,
/// so `acts: [{type: ...}]` loads, and only the schema refuses it.
fn reject_acts_of_other_version(law: &ArticleBasedLaw, parts: &[Part<'_>]) -> Result<()> {
    let current = law.derives_roles();
    for &(where_, section) in parts {
        let Some(execution) = &section.execution else {
            continue;
        };
        if execution.produces.is_none() || execution.acts_form == current {
            continue;
        }
        let why = if current {
            "gives `produces`, which schema v0.10.0 replaces by `acts`: a list of the acts \
             performed under the article, each naming its `kind` (RFC-062)"
        } else {
            "gives `acts`, which is from schema v0.10.0 on; this version writes `produces`"
        };
        return Err(where_.refuse(Place::Article, format!("law '{}' {where_}: {why}", law.id)));
    }
    Ok(())
}

/// Refuse the address of an act (schema v0.10.0, RFC-062) that a hook's
/// `applies_to` or a transition writes with a short `article` that is no
/// article of the regelwerk itself: a short number names an article of the
/// regelwerk that writes it, never one of the regelwerk of the kind beside
/// it. In a transition, `refers_to` and `leads_to` are conditions on the
/// edge, as `variant` is ([`crate::procedure_group`]).
fn reject_malformed_addresses(law: &ArticleBasedLaw, parts: &[Part<'_>]) -> Result<()> {
    if !law.derives_roles() {
        return Ok(());
    }
    for &(where_, section) in parts {
        let refuse = |why: String| {
            Err(where_.refuse(Place::Article, format!("law '{}' {where_}: {why}", law.id)))
        };
        let patterns = section
            .procedure_transitions
            .iter()
            .flatten()
            .flat_map(|t| t.from.iter().chain(t.to.iter()));
        let mut named: Vec<NamedAct<'_>> = patterns.flat_map(|p| p.named_acts()).collect();
        for hook in section.hooks.iter().flatten() {
            named.extend(hook.applies_to.named_acts());
        }
        let unknown = named
            .iter()
            .filter_map(|n| n.article)
            .find(|a| !a.contains('#') && law.find_article_by_number(a).is_none());
        if let Some(article) = unknown {
            return refuse(format!(
                "names the article '{article}', which this regelwerk does not have; a short \
                 article is one of the regelwerk that writes it, and an article of another is \
                 written in full, as <law>#{article} (RFC-062)"
            ));
        }
        if let Some((kind, article)) = section
            .procedure_transitions
            .iter()
            .flatten()
            .find_map(|t| explicit_self_transition(law, t))
        {
            return refuse(format!(
                "has a transition from the item {kind} under {article} to that same item; a \
                 node has any number of records, so a transition orders nothing there. Name \
                 another item in `to` (RFC-062)"
            ));
        }
    }
    Ok(())
}

/// The item, as its full kind and its full article, that `transition` of
/// `law` names explicitly in both `from` and `to`: by kind and article on
/// both sides. A broad `to`, without an article, that also matches the
/// item of `from` is no such transition; the procedure drops that edge.
fn explicit_self_transition(
    law: &ArticleBasedLaw,
    transition: &regelrecht_law_model::ProcedureTransition,
) -> Option<(String, String)> {
    let item = |pattern: &regelrecht_law_model::ActPattern| {
        let article = pattern.article.as_deref()?;
        let kind = format!(
            "{}#{}",
            law.kind_owner(&pattern.kind),
            crate::resolver::short_kind(&pattern.kind)
        );
        let article = if article.contains('#') {
            article.to_string()
        } else {
            format!("{}#{article}", law.id)
        };
        Some((kind, article))
    };
    transition.from.iter().find_map(|from| {
        let from = item(from)?;
        transition
            .to
            .iter()
            .any(|to| item(to).as_ref() == Some(&from))
            .then_some(from)
    })
}

/// The names `$act` gives a meaning of its own beside the fields of the act
/// (schema v0.10.0, RFC-062), and `act` itself. A field or parameter of one
/// of these names would be hidden by it.
pub(crate) const ACT_NAMES: [&str; 5] = ["kind", "variant", "article", "refers_to", "act"];

/// What schema v0.10.0 holds of the kinds of act a regelwerk declares, and
/// what it drops (RFC-062):
///
/// - no top-level `procedure`: the transitions in the articles make up a
///   procedure, and a stage list would still steer it, since the resolver
///   reads the stage lists of every version;
/// - at most one field of a kind marks `act_date: true`, as the cell fills
///   one date of the act;
/// - no field of a kind and no parameter is named after a key `$act` reads
///   ([`ACT_NAMES`]): `$act` would hide it.
fn reject_malformed_kinds(law: &ArticleBasedLaw) -> Result<()> {
    if !law.derives_roles() {
        return Ok(());
    }
    if law.procedure.is_some() {
        return Err(EngineError::LoadError(format!(
            "law '{}' gives a top-level `procedure`, which schema v0.10.0 drops: the \
             `procedure_transitions` of the articles make up a procedure (RFC-062)",
            law.id
        )));
    }
    let reserved = |name: &str| ACT_NAMES.contains(&name);
    for (where_, section) in sections(law) {
        let refuse = |why: String| {
            Err(where_.refuse(Place::Article, format!("law '{}' {where_}: {why}", law.id)))
        };
        for kind in section.act_kinds.iter().flatten() {
            if let Some(why) = extension_error(&law.id, kind) {
                return refuse(why);
            }
            let fields = kind.fields.as_deref().unwrap_or_default();
            let dated: Vec<&str> = fields
                .iter()
                .filter(|f| f.act_date)
                .map(|f| f.name.as_str())
                .collect();
            if let [first, second, ..] = dated.as_slice() {
                return refuse(format!(
                    "the kind {} marks both '{first}' and '{second}' with `act_date`; a kind \
                     has one date of the act (RFC-062)",
                    kind.name()
                ));
            }
            if let Some(field) = fields.iter().find(|f| reserved(&f.name)) {
                return refuse(format!(
                    "the kind {} has a field '{}', which `$act` reads as a key of its own \
                     and would hide (RFC-062)",
                    kind.name(),
                    field.name
                ));
            }
        }
        let mut parameters = section
            .execution
            .iter()
            .flat_map(|e| e.parameters.iter().flatten());
        if let Some(parameter) = parameters.find(|p| reserved(&p.name)) {
            return refuse(format!(
                "has a parameter '{}', which `$act` reads as a key of its own and would hide \
                 (RFC-062)",
                parameter.name
            ));
        }
    }
    Ok(())
}

/// Refuse a regelwerk on schema v0.10.0 that declares a kind of act twice, or
/// lists one variant of a kind twice, in any of its articles (RFC-062).
///
/// A kind is declared once, in the article that defines it: that entry
/// holds its fields and who performs it, and another article adds variants
/// with `extends`. A variant is listed once too, since the article that
/// lists it is the ground of an act of that variant. Two entries that each
/// declare `kind: X`, or a variant under `kind: X` and again under
/// `extends: X`, would leave the regelwerk with two grounds. The variants of
/// a kind of another regelwerk count the same way: two entries with
/// `extends: <law>#X` in one regelwerk list a variant once between them.
/// [`extension_error`] already refuses a variant listed twice in one entry.
fn reject_kinds_declared_twice(law: &ArticleBasedLaw) -> Result<()> {
    if !law.derives_roles() {
        return Ok(());
    }
    let mut kinds: BTreeMap<&str, Scope<'_>> = BTreeMap::new();
    let mut variants: BTreeMap<(String, &str), Scope<'_>> = BTreeMap::new();
    for (where_, section) in sections(law) {
        let refuse = |why: String| {
            Err(where_.refuse(Place::Article, format!("law '{}' {where_}: {why}", law.id)))
        };
        for entry in section.act_kinds.iter().flatten() {
            if let Some(kind) = entry.declared()
                && let Some(first) = kinds.insert(kind, where_)
            {
                return refuse(format!(
                    "declares the kind {kind}, which {} declares already; a regelwerk \
                     declares a kind once, in the article that defines it, and another \
                     article adds variants with `extends: {kind}` (RFC-062)",
                    first.relative_to(where_)
                ));
            }
            let name = entry.name();
            let full = if name.contains('#') {
                name.to_string()
            } else {
                format!("{}#{name}", law.id)
            };
            for variant in entry.variants() {
                if let Some(first) = variants.insert((full.clone(), variant), where_) {
                    return refuse(format!(
                        "lists the variant {variant} of the kind {name}, which {} lists \
                         already; a regelwerk lists a variant once, in the article that \
                         defines it, since that article is the ground of an act of the \
                         variant (RFC-062)",
                        first.relative_to(where_)
                    ));
                }
            }
        }
    }
    Ok(())
}

/// Schema v0.10.0 writes a fact as an act, an item under `acts` or a kind
/// under `act_kinds`, where earlier versions wrote `requires` (RFC-062). The
/// model reads `requires` in every version, and the loader refuses it on
/// v0.10.0. It refuses `facts` and `act_variants`, which no released
/// version has, everywhere.
/// The dependency form of `requires` (`article`, `law`, `regeling`,
/// `koninklijk_besluit`, `values`) goes with it, as an article uses another
/// through `source` on an input.
fn reject_facts_of_other_version(law: &ArticleBasedLaw, parts: &[Part<'_>]) -> Result<()> {
    let current = law.derives_roles();
    for &(where_, section) in parts {
        if section.act_variants.is_some() {
            let why = "gives `act_variants`, which no version has; a variant is listed under \
                       `variants` of its kind under `act_kinds` (RFC-062)";
            return Err(where_.refuse(Place::Article, format!("law '{}' {where_}: {why}", law.id)));
        }
        let why = match (&section.requires, &section.facts) {
            (Some(_), _) if current => {
                "gives `requires`, which schema v0.10.0 drops: a fact is an act, an item \
                 under `acts` or a kind under `act_kinds` (RFC-062)"
            }
            (_, Some(_)) if current => {
                "gives `facts`, which no version has; from schema v0.10.0 on a fact is an \
                 act, an item under `acts` or a kind under `act_kinds` (RFC-062)"
            }
            (_, Some(_)) => "gives `facts`, which no version has; this version writes `requires`",
            _ => continue,
        };
        return Err(where_.refuse(Place::Article, format!("law '{}' {where_}: {why}", law.id)));
    }
    Ok(())
}

/// The field of `item` that schema v0.10.0 drops, if it gives one:
/// `requests`, `procedure_id` and the label `procedure`, whose place the
/// transitions take (RFC-062).
fn replaced_field(item: Produced<'_>) -> Option<&'static str> {
    match item {
        Produced::Item(i) if i.requests.is_some() => Some("requests"),
        Produced::Item(i) if i.procedure_id.is_some() => Some("procedure_id"),
        Produced::Item(i) if i.procedure.is_some() => Some("the label `procedure`"),
        Produced::Object(p) if p.procedure_id.is_some() => Some("procedure_id"),
        _ => None,
    }
}

/// A projection (schema v0.8.14) sits only in a reduction, names each
/// property of its state once, and its steps read and set only those
/// properties.
fn reject_malformed_projection(law: &ArticleBasedLaw, parts: &[Part<'_>]) -> Result<()> {
    let refuse = |where_: Scope<'_>, why: String| {
        Err(where_.refuse(Place::Article, format!("law '{}' {where_}: {why}", law.id)))
    };
    for &(where_, section) in parts {
        let Some(projection) = &section.projection else {
            continue;
        };
        if law.regulatory_layer != RegulatoryLayer::Reductie {
            return refuse(
                where_,
                "has a projection; only a reduction plays a chronicle forward".to_string(),
            );
        }
        if projection.state.is_empty() {
            return refuse(where_, "has a projection without a state".to_string());
        }
        // From schema v0.8.17 a projection plays one aggregate per record
        // (`per`); up to v0.8.16 it played the records of one `key`.
        if from_version(law, (0, 8, 17)) {
            if let Some(key) = &projection.key {
                return refuse(
                    where_,
                    format!(
                        "plays the records of one '{key}' (key); since schema v0.8.17 a \
                         projection plays one aggregate per record (per), read with \
                         source.projections"
                    ),
                );
            }
            if projection.per.is_none() {
                return refuse(
                    where_,
                    "has a projection without per; since schema v0.8.17 a projection plays \
                     one aggregate per record"
                        .to_string(),
                );
            }
        }
        // From schema v0.10.0 a record address is the address of an act
        // (RFC-062); before it, a string.
        let addresses = projection
            .per
            .iter()
            .chain(projection.steps.iter().map(|s| &s.record));
        let current = law.derives_roles();
        if let Some(address) = addresses.into_iter().find(|a| a.is_act() != current) {
            let why = if current {
                format!(
                    "names its records as '{address}'; from schema v0.10.0 a record address is \
                     the address of an act, `{{kind: <law>#<KIND>, article: <law>#<article>}}`, \
                     or with `refers_to` for an act that has no item of its own (RFC-062)"
                )
            } else {
                format!(
                    "names its records as {address}; the address of an act is from schema \
                     v0.10.0 on, this version writes <regulation>#<article>[#<KIND>]"
                )
            };
            return refuse(where_, why);
        }
        // A record address may name a fact since schema v0.8.18.
        if !from_version(law, (0, 8, 18)) {
            let named = projection
                .per_basis_and_kind()
                .into_iter()
                .chain(projection.steps.iter().map(|s| s.basis_and_kind()))
                .find_map(|(_, segment)| segment.filter(|s| names_fact(s)));
            if let Some(fact) = named {
                return refuse(
                    where_,
                    format!(
                        "names the fact '{fact}'; a fact name came with schema v0.8.18, \
                         before it a record address names a kind"
                    ),
                );
            }
        }
        if let Some(per) = &projection.per {
            if projection.key.is_some() {
                return refuse(
                    where_,
                    format!(
                        "has a projection with a key and per {per}; it plays the records of \
                         one key or one aggregate per record, not both"
                    ),
                );
            }
            if section.execution.is_some() {
                return refuse(
                    where_,
                    format!(
                        "has a projection per {per} and an execution; it answers no question \
                         of its own, a reduction reads its aggregates with source.projections"
                    ),
                );
            }
            // A row of the aggregates holds the id of its root under `id`.
            if projection
                .state
                .iter()
                .any(|p| p.name == crate::projection::ROOT_ID)
            {
                return refuse(
                    where_,
                    format!(
                        "has a projection per {per} with a state property '{}'; a row of its \
                         aggregates holds the id of its root under that name",
                        crate::projection::ROOT_ID
                    ),
                );
            }
        }
        let parameters = section
            .execution
            .as_ref()
            .and_then(|e| e.parameters.as_deref())
            .unwrap_or_default();
        if let Some(key) = &projection.key
            && !parameters.iter().any(|p| &p.name == key)
        {
            return refuse(
                where_,
                format!("plays the records of one '{key}', which is no parameter it declares"),
            );
        }
        let declares_state = section
            .execution
            .as_ref()
            .and_then(|e| e.parameters.as_ref())
            .is_some_and(|ps| ps.iter().any(|p| p.name == crate::projection::STATE));
        if declares_state {
            return refuse(
                where_,
                format!(
                    "declares a parameter '{}', which its projection gives",
                    crate::projection::STATE
                ),
            );
        }
        let mut names: Vec<&str> = Vec::new();
        let since_v0_8_20 = from_version(law, (0, 8, 20));
        for property in &projection.state {
            if let Err(why) = check_state_property(property, since_v0_8_20) {
                return refuse(where_, why);
            }
            if names.contains(&property.name.as_str()) {
                return refuse(
                    where_,
                    format!("names state property '{}' twice", property.name),
                );
            }
            names.push(&property.name);
        }
        for (i, step) in projection.steps.iter().enumerate() {
            // Two steps for one record would leave which one applies to the
            // order they are written in.
            let (basis, kind) = step.basis_and_kind();
            // A step on a fact (schema v0.8.18) and one on EXECUTOGRAM on
            // the same article both apply to an instance of that fact.
            let overlap = |a: Option<&str>, b: Option<&str>| match (a, b) {
                (None, _) | (_, None) => true,
                (Some(a), Some(b)) => {
                    a == b
                        || (names_fact(a) && b == crate::projection::EXECUTOGRAM)
                        || (a == crate::projection::EXECUTOGRAM && names_fact(b))
                }
            };
            // From v0.10.0 two steps on acts of one kind that refer to
            // records of different kinds or articles are about different
            // records (RFC-062).
            fn referred(step: &ProjectionStep) -> Option<&ActRelation> {
                match &step.record {
                    RecordAddress::Act(act) => act.refers_to.as_deref(),
                    RecordAddress::Legacy(_) => None,
                }
            }
            let apart = |earlier: &ProjectionStep| matches!((referred(earlier), referred(step)), (Some(a), Some(b)) if a != b);
            if projection.steps[..i].iter().any(|earlier| {
                let (earlier_basis, earlier_kind) = earlier.basis_and_kind();
                earlier_basis == basis && overlap(earlier_kind, kind) && !apart(earlier)
            }) {
                return refuse(
                    where_,
                    format!("has two steps for the same records under {basis}"),
                );
            }
            // Since schema v0.8.17 a step passes no parameter of the
            // question: the fold depends on the chronicle alone. A file
            // under an earlier version keeps what that version allowed.
            let question: Option<Vec<&str>> =
                passes_question(law).then(|| parameters.iter().map(|p| p.name.as_str()).collect());
            if let Err(why) = check_step_shape(step, &names, question.as_deref()) {
                return refuse(
                    where_,
                    format!("the step for records under {} {why}", step.record),
                );
            }
        }
    }
    Ok(())
}

/// Whether `ty` is a scalar: the type of a column of an array of rows, and
/// of every property of a projection's state but such an array.
fn is_scalar(ty: ParameterType) -> bool {
    matches!(
        ty,
        ParameterType::Boolean
            | ParameterType::Number
            | ParameterType::Amount
            | ParameterType::String
            | ParameterType::Date
    )
}

/// A property of a projection's state is a scalar without columns, or since
/// schema v0.8.20 (`since_v0_8_20`) an array with its columns
/// ([`check_columns`]). `nullable` also came with v0.8.20, and an array in
/// the state is never null. Before v0.8.20 an array in the state is refused
/// as any other type a state cannot have, unless it declares columns, which
/// the message then names.
///
/// A unit is declared on a number only, and is never `euro` (RFC-055, rule
/// U1): a state has a `type_spec` from schema v0.9.0, which has no unit on
/// an amount.
fn check_state_property(
    property: &StateProperty,
    since_v0_8_20: bool,
) -> std::result::Result<(), String> {
    let name = &property.name;
    let ty = property.property_type;
    if property.nullable.is_some() && !since_v0_8_20 {
        return Err(format!(
            "declares state property '{name}' nullable, which came with schema v0.8.20"
        ));
    }
    if property.nullable == Some(true) && ty == ParameterType::Array {
        return Err(format!(
            "declares state property '{name}' nullable; an array in the state is never null, \
             it starts as an empty list"
        ));
    }
    if let Some(why) =
        crate::typecheck::unread_unit(ty, property.type_spec.as_ref(), UnitOn::SinceV0_9_0)
    {
        return Err(format!("gives state property '{name}' a unit: {why}"));
    }
    match property.columns.as_deref() {
        Some(_) if ty == ParameterType::Array && !since_v0_8_20 => Err(format!(
            "gives state property '{name}' the type array with columns, which came with \
             schema v0.8.20"
        )),
        Some(columns) if ty == ParameterType::Array => {
            check_columns(columns).map_err(|why| format!("state property '{name}' {why}"))
        }
        None if ty == ParameterType::Array && since_v0_8_20 => Err(format!(
            "gives state property '{name}' the type array without columns; a state holds an \
             array only with its columns"
        )),
        _ if !is_scalar(ty) => Err(format!(
            "gives state property '{name}' the type {ty:?}, which a state cannot have"
        )),
        Some(_) => Err(format!(
            "declares columns for state property '{name}', which is no array"
        )),
        None => Ok(()),
    }
}

/// The columns of an array of rows (schema v0.8.20): at least one, each
/// named once and of a scalar type.
fn check_columns(columns: &[Column]) -> std::result::Result<(), String> {
    if columns.is_empty() {
        return Err("declares no columns".to_string());
    }
    for (i, column) in columns.iter().enumerate() {
        if columns[..i].iter().any(|c| c.name == column.name) {
            return Err(format!("names column '{}' twice", column.name));
        }
        if !is_scalar(column.column_type) {
            return Err(format!(
                "gives column '{}' the type {:?}; a column holds a boolean, number, string, \
                 amount or date",
                column.name, column.column_type
            ));
        }
    }
    Ok(())
}

/// Refuse a parameter that declares columns (schema v0.8.20) but is no
/// array, or whose columns [`check_columns`] refuses. This holds for a file
/// under any version: a projection compares the columns of the fact it reads
/// whatever version that fact's law declares, and no file before v0.8.20
/// has `columns` on a parameter. The same holds for an output (schema
/// v0.8.22), which a file on an earlier version may not give columns.
fn reject_malformed_columns(law: &ArticleBasedLaw, parts: &[Part<'_>]) -> Result<()> {
    for &(where_, section) in parts {
        let parameters = section
            .execution
            .as_ref()
            .and_then(|e| e.parameters.as_deref())
            .unwrap_or_default();
        for parameter in parameters {
            let Some(columns) = parameter.columns.as_deref() else {
                continue;
            };
            let why = if parameter.param_type == ParameterType::Array {
                check_columns(columns).err()
            } else {
                Some(format!(
                    "declares columns, but is a {:?}; only an array has columns",
                    parameter.param_type
                ))
            };
            if let Some(why) = why {
                return Err(where_.refuse(
                    Place::Article,
                    format!(
                        "law '{}' {where_}: parameter '{}' {why}",
                        law.id, parameter.name
                    ),
                ));
            }
        }
        let outputs = section
            .execution
            .as_ref()
            .and_then(|e| e.output.as_deref())
            .unwrap_or_default();
        for output in outputs {
            let Some(columns) = output.columns.as_deref() else {
                continue;
            };
            let why = if !from_version(law, (0, 8, 22)) {
                Some(
                    "declares columns, which an output has since schema v0.8.22; declare \
                     v0.8.22 or later"
                        .to_string(),
                )
            } else if output.output_type == ParameterType::Array {
                check_columns(columns).err()
            } else {
                Some(format!(
                    "declares columns, but is a {:?}; only an array has columns",
                    output.output_type
                ))
            };
            if let Some(why) = why {
                return Err(where_.refuse(
                    Place::Output {
                        name: output.name.clone(),
                    },
                    format!("law '{}' {where_}: output '{}' {why}", law.id, output.name),
                ));
            }
        }
    }
    Ok(())
}

/// Whether a step of `law` may pass a parameter of the question: from schema
/// v0.8.14 up to v0.8.16, which allowed it. A file that names no version is held to
/// the newest.
fn passes_question(law: &ArticleBasedLaw) -> bool {
    !from_version(law, (0, 8, 17))
}

/// The shape of a step, apart from the laws it calls (which are in other
/// regelwerken, so the engine checks them when it plays the projection).
/// Its inputs each take an output of a law, `source: {regulation, output,
/// parameters}` and nothing else, with parameters `$record.<field>` or
/// `$state.<property>`. It sets at least one property of its state, each to
/// a bare reference: one of its inputs, a field of the record or a property
/// of the state, through actions with an output and a value. A step
/// computes nothing itself.
fn check_step_shape(
    step: &regelrecht_law_model::ProjectionStep,
    names: &[&str],
    question: Option<&[&str]>,
) -> std::result::Result<(), String> {
    use regelrecht_law_model::StepSource;
    let own = |source: &StepSource| match source {
        StepSource::State(p) if !names.contains(&p.as_str()) => {
            Err(format!("reads {source}, which is no property of its state"))
        }
        StepSource::Input(i) if !step.input.iter().any(|input| &input.name == i) => {
            Err(format!("reads {source}, which is no input of the step"))
        }
        _ => Ok(()),
    };
    for (n, input) in step.input.iter().enumerate() {
        if step.input[..n]
            .iter()
            .any(|earlier| earlier.name == input.name)
        {
            return Err(format!("names input '{}' twice", input.name));
        }
        if let Some(why) =
            crate::typecheck::unread_unit(input.input_type, input.type_spec.as_ref(), UnitOn::Field)
        {
            return Err(format!("gives input '{}' a unit: {why}", input.name));
        }
        let allowed = ["regulation", "output", "parameters", "description"];
        let source = input
            .source
            .as_ref()
            .map(|s| serde_json::to_value(s).unwrap_or_default());
        let keys: Vec<String> = source
            .as_ref()
            .and_then(|s| s.as_object())
            .map(|o| {
                o.iter()
                    .filter(|(_, v)| !v.is_null())
                    .map(|(k, _)| k.clone())
                    .collect()
            })
            .unwrap_or_default();
        if !keys.iter().any(|k| k == "regulation") || !keys.iter().any(|k| k == "output") {
            return Err(format!(
                "has input '{}' that takes no output of a regulation; a step takes only \
                 source.regulation with an output",
                input.name
            ));
        }
        if let Some(other) = keys.iter().find(|k| !allowed.contains(&k.as_str())) {
            return Err(format!(
                "has input '{}' with source.{other}; a step takes only source.regulation with \
                 an output and parameters",
                input.name
            ));
        }
        let parameters = input.source.as_ref().and_then(|s| s.parameters.as_ref());
        for (name, value) in parameters.into_iter().flatten() {
            match StepSource::parse(value) {
                Some(source @ (StepSource::Record(_) | StepSource::State(_))) => own(&source)?,
                // A parameter of the question the reduction answers.
                Some(StepSource::Input(asked))
                    if question.is_some_and(|q| q.contains(&asked.as_str())) => {}
                _ if question.is_none() => {
                    return Err(format!(
                        "has input '{}' that passes '{name}' as '{value}'; a parameter of a step \
                         is $record.<field> or $state.<property>, and since schema v0.8.17 no \
                         parameter of the question",
                        input.name
                    ));
                }
                _ => {
                    return Err(format!(
                        "has input '{}' that passes '{name}' as '{value}'; a parameter of a step \
                         is $record.<field>, $state.<property> or a parameter of the question",
                        input.name
                    ));
                }
            }
        }
    }
    if step.actions.is_empty() {
        return Err("sets nothing".to_string());
    }
    let mut given: Vec<&str> = Vec::new();
    for action in &step.actions {
        // An action of a step names a property and gives it a value; it
        // computes nothing, so it has no operation of its own.
        let fields = serde_json::to_value(action).unwrap_or_default();
        let extra = fields.as_object().and_then(|o| {
            o.iter()
                .find(|(k, v)| {
                    !v.is_null() && !["output", "value", "legal_basis"].contains(&k.as_str())
                })
                .map(|(k, _)| k.clone())
        });
        let Some(property) = action.output.as_deref() else {
            return Err("has an action without an output".to_string());
        };
        if let Some(extra) = extra {
            return Err(format!(
                "sets '{property}' with {extra}; an action of a step has an output and a value, \
                 because a step computes nothing itself"
            ));
        }
        if !names.contains(&property) {
            return Err(format!(
                "sets '{property}', which is no property of its state"
            ));
        }
        if given.contains(&property) {
            return Err(format!("sets '{property}' twice"));
        }
        given.push(property);
        let source = match &action.value {
            Some(ActionValue::Literal(regelrecht_law_model::Value::String(s))) => {
                StepSource::parse(s)
            }
            _ => None,
        };
        let Some(source) = source else {
            return Err(format!(
                "sets '{property}' to something that is no bare reference; write $<input>, \
                 $record.<field> or $state.<property>, because a step computes nothing itself"
            ));
        };
        own(&source)?;
    }
    Ok(())
}

/// A projection fits the laws its steps name (schema v0.8.16), in the
/// versions `lookup` gives: the law each step's records rest on and each law
/// an input calls ([`crate::projection::check_step`]). The reduction and the
/// law are separate regelwerken that load in any order, so a law `lookup`
/// does not give is not checked here. A law that arrives later loads
/// whatever a reduction expects of it, so the law never depends on the
/// reduction; the engine checks the versions in force when it plays the
/// projection. The error names the article and the step.
///
/// The check at load came with schema v0.8.16. A reduction on v0.8.15 or
/// earlier is held to its steps only when it plays, as the released versions
/// were, so a law version that is not yet in force cannot refuse it at load.
pub(crate) fn check_projection_wiring<'l>(
    law: &ArticleBasedLaw,
    lookup: &dyn Fn(&str) -> Option<&'l ArticleBasedLaw>,
) -> std::result::Result<(), String> {
    if !from_version(law, (0, 8, 16)) {
        return Ok(());
    }
    if from_version(law, (0, 8, 19)) {
        check_projections_targets(law, lookup)?;
    }
    for (where_, section) in sections(law) {
        let Some(projection) = &section.projection else {
            continue;
        };
        let question = section
            .execution
            .as_ref()
            .and_then(|e| e.parameters.as_deref())
            .unwrap_or_default();
        crate::projection::check_per(
            projection,
            lookup,
            crate::projection::Versions::Loaded,
            from_version(law, (0, 8, 18)),
        )
        .map_err(|why| {
            format!(
                "{where_}: per {}: {why}",
                projection
                    .per
                    .as_ref()
                    .map(ToString::to_string)
                    .unwrap_or_default()
            )
        })?;
        for step in &projection.steps {
            crate::projection::check_step(
                projection,
                step,
                question,
                lookup,
                crate::projection::Versions::Loaded,
                crate::projection::StepRules {
                    since_v0_8_16: true,
                    // `$record.id` is the record's own id from v0.8.19, in a
                    // projection with `per`, as when the projection plays.
                    own_id: projection.per.is_some() && from_version(law, (0, 8, 19)),
                    own_variant: projection.per.is_some() && from_version(law, (0, 10, 0)),
                    since_v0_8_20: from_version(law, (0, 8, 20)),
                },
                None,
            )
            .map_err(|why| format!("{where_}: the step on {}: {why}", step.record))?;
        }
    }
    Ok(())
}

/// A fact required by reference (`fact` as `<regulation>#<article>#<fact>`,
/// schema v0.8.27, RFC-061) is declared there: the article exists in the
/// version of that regulation `lookup` gives and declares the fact under
/// that name in its own `requires`, not by a reference of its own. The two
/// are separate regelwerken that load in any order, so a regulation `lookup`
/// does not give is not checked here, and one that arrives later loads
/// whatever a reference expects of it: the declaring law never depends on
/// whoever requires its fact. The cell refuses a reference it cannot
/// resolve when it derives what is pending.
pub(crate) fn check_required_fact_references<'l>(
    law: &ArticleBasedLaw,
    parts: &[Part<'_>],
    lookup: &dyn Fn(&str) -> Option<&'l ArticleBasedLaw>,
) -> Result<()> {
    for &(where_, section) in parts {
        let references = section
            .fact_entries()
            .iter()
            .filter(|r| r.names_declared_fact())
            .filter_map(|r| r.fact.as_deref());
        for reference in references {
            let Some((basis, name)) = reference.rsplit_once('#') else {
                continue;
            };
            let Some((law_id, number)) = basis.split_once('#') else {
                continue;
            };
            let Some(declaring) = lookup(law_id) else {
                continue;
            };
            let declared = declaring
                .find_article_by_number(number)
                .and_then(|article| article.required_fact(name));
            if declared.is_none() {
                return Err(where_.refuse(
                    Place::Article,
                    format!(
                        "law '{}' {where_}: requires the fact '{reference}', which article \
                         {number} of '{law_id}' does not declare",
                        law.id
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// `$state` is the state a projection gives (schema v0.8.14). An article
/// with a projection reads it only as `$state.<property>`, and the property
/// must be one its state declares: a misspelt name would otherwise load and
/// fail only when a chronicle is played. Reading the state as a whole is
/// refused too, because an answer names what it reads. An article without a
/// projection has no state, so it cannot read `$state` unless it declares a
/// variable of that name itself.
fn reject_unknown_state(law: &ArticleBasedLaw, parts: &[Part<'_>]) -> Result<()> {
    use crate::projection::STATE;
    for &(where_, section) in parts {
        let Some(execution) = section.execution.as_ref() else {
            continue;
        };
        let from_actions = execution
            .actions
            .iter()
            .flatten()
            .flat_map(crate::demand::referenced_paths);
        let from_inputs = execution
            .input
            .iter()
            .flatten()
            .filter_map(|input| input.source.as_ref()?.parameters.as_ref())
            .flat_map(|parameters| parameters.values())
            .filter_map(|value| value.strip_prefix('$').map(str::to_string));
        let reads: std::collections::BTreeSet<String> = from_actions
            .chain(from_inputs)
            .filter(|path| path == STATE || path.starts_with(&format!("{STATE}.")))
            .collect();
        let Some(first) = reads.iter().next() else {
            continue;
        };
        let refuse = |why: String| {
            Err(where_.refuse(Place::Article, format!("law '{}' {where_}: {why}", law.id)))
        };
        let Some(projection) = &section.projection else {
            let declares = execution
                .parameters
                .iter()
                .flatten()
                .any(|p| p.name == STATE)
                || execution.input.iter().flatten().any(|i| i.name == STATE)
                || execution.output.iter().flatten().any(|o| o.name == STATE);
            if declares {
                continue;
            }
            return refuse(format!(
                "reads ${first}, but only a projection gives a state, and it has none"
            ));
        };
        let declared: Vec<&str> = projection.state.iter().map(|p| p.name.as_str()).collect();
        for path in &reads {
            let property = path
                .strip_prefix(&format!("{STATE}."))
                .map(|rest| rest.split('.').next().unwrap_or(rest));
            match property {
                None => {
                    return refuse(format!(
                        "reads $state as a whole; name a property of its state: {}",
                        declared.join(", ")
                    ));
                }
                Some(name) if !declared.contains(&name) => {
                    return refuse(format!(
                        "reads $state.{name}, which is no property of its state: {}",
                        declared.join(", ")
                    ));
                }
                Some(_) => {}
            }
        }
    }
    Ok(())
}

/// A coupling between a hook and its host that cannot work as written
/// (RFC-007, RFC-045, RFC-058): what the hook or a filling of its open term
/// reads is not where it looks for it. The loader warns and loads, because a
/// caller may still pass the value, or the law the host names may be loaded
/// later.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct HookCouplingWarning {
    /// The law of the hook article.
    pub hook_law: String,
    /// The hook article.
    pub hook_article: String,
    /// The law and article of the host it is about; `None` when the warning
    /// is about the hook alone.
    pub host: Option<(String, String)>,
    pub message: String,
}

impl std::fmt::Display for HookCouplingWarning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "law '{}' article {}: {}",
            self.hook_law, self.hook_article, self.message
        )
    }
}

/// Whether hook declaration `decl` of the regelwerk `hook_law` fires on
/// `article` of `law`, on any stage: the stage decides when the hook fires,
/// not what the host offers it.
fn hook_applies_to(
    decl: &HookDeclaration,
    hook_law: &str,
    law: &ArticleBasedLaw,
    article: &Article,
) -> bool {
    let f = &decl.applies_to;
    if f.kind.is_some() {
        // A hook on an act (RFC-062) fires on an act in the run of an
        // article: an act of an item it holds, or an act of the procedure
        // of its decision, which may refer to that decision or lead to it.
        // Which of the article's items fills which node the transitions
        // say, which another regelwerk may hold; this check reads the kinds
        // the items name.
        let host = format!("{}#{}", law.id, article.number);
        let under_host = |a: Option<&str>| {
            a.is_none_or(|a| regelrecht_law_model::full_article(a, hook_law) == host)
        };
        let item_is = |p: &regelrecht_law_model::Produced<'_>, named: &NamedAct<'_>| {
            p.names_kind(named.kind)
                && under_host(named.article)
                && named.legal_character.is_none_or(|lc| p.names_kind(lc))
                && named.variant.is_none_or(|v| {
                    p.variant().is_some_and(|own| {
                        regelrecht_law_model::short_kind(own) == regelrecht_law_model::short_kind(v)
                    })
                })
        };
        let produced = article.get_produced();
        let mut named = f.named_acts();
        let Some(own) = named.next() else {
            return false;
        };
        let related: Vec<NamedAct<'_>> = named.collect();
        if related.is_empty() {
            let unnarrowed =
                own.article.is_none() && own.legal_character.is_none() && own.variant.is_none();
            return produced.iter().any(|p| item_is(p, &own))
                || (unnarrowed && !produced.is_empty());
        }
        // An act about a record of the host, or leading to one, such as its
        // announcement: its own article is not the host's.
        return related
            .iter()
            .all(|r| produced.iter().any(|p| item_is(p, r)));
    }
    // A filter written before v0.10.0 names a kind; which item is the
    // decision its template says, so this reads the kinds the items name.
    let produced = article.get_produced();
    match (&f.legal_character, &f.submission) {
        (Some(lc), None) => produced.iter().any(|d| {
            d.names_kind(lc)
                && f.decision_type
                    .as_deref()
                    .is_none_or(|dt| d.variant() == Some(dt))
                && crate::resolver::names_or_absent(f.basis.as_deref(), &law.id, &article.number)
        }),
        (None, Some(kind)) => {
            produced.iter().any(|p| p.names_kind(kind))
                && crate::resolver::submission_filter_admits(f, &law.id, &article.number)
        }
        // Refused by the loader (`check_hook_filters`).
        _ => false,
    }
}

/// The names a host hands a hook: its parameters, inputs and open terms,
/// and to a `post_actions` hook also
/// its outputs. This is what `fire_hooks` passes on, less what a caller adds
/// at run time.
fn offered_by_host(article: &Article, with_outputs: bool) -> Vec<&str> {
    let mut offered: Vec<&str> = article
        .get_parameters()
        .iter()
        .map(|p| p.name.as_str())
        .chain(article.get_inputs().iter().map(|i| i.name.as_str()))
        .chain(
            article
                .get_open_terms()
                .into_iter()
                .flatten()
                .map(|t| t.id.as_str()),
        )
        .collect();
    if with_outputs {
        offered.extend(article.get_outputs().iter().map(|o| o.name.as_str()));
    }
    offered
}

/// What hook declaration `decl` fires on, for a message: the legal
/// character or the kind of submission.
fn hook_target(decl: &HookDeclaration) -> String {
    let f = &decl.applies_to;
    let on = f
        .kind
        .as_deref()
        .or(f.legal_character.as_deref())
        .or(f.submission.as_deref())
        .unwrap_or("?");
    format!("{} on {on}", decl.hook_point.as_str())
}

/// The couplings between the hooks in `laws` and their hosts in `laws` that
/// cannot work as written, in the order of `laws` and their articles. Each
/// is decided from the declarations, without guessing at names:
///
/// - A `pre_actions` hook whose parameter is an output of the host runs
///   before that output exists.
/// - An input of a hook with `source.output` and no `source.regulation`
///   reads the hook's own law, never the host (RFC-007). Where that law has
///   no such output, that is a warning, and so is each host that offers it.
/// - A filling of a hook's open term that names its host (`implements.host`,
///   schema v0.8.24, RFC-058) never applies when the host is an article its
///   law lacks, or one the hook does not fire on.
/// - Such a filling that asks for a required parameter its host does not
///   hand the hook fails under the hook, unless a caller passes it.
///
/// A law that is not loaded is not judged.
pub fn hook_coupling_warnings(laws: &[&ArticleBasedLaw]) -> Vec<HookCouplingWarning> {
    hook_coupling_warnings_touching(laws, None)
}

/// A hook article of the set, with its declarations.
struct HookArticle<'l> {
    law: &'l ArticleBasedLaw,
    article: &'l Article,
    decls: &'l [HookDeclaration],
}

/// The laws of a set by id, and its hook articles, collected once.
struct CouplingSet<'l> {
    laws: &'l [&'l ArticleBasedLaw],
    by_id: std::collections::HashMap<&'l str, &'l ArticleBasedLaw>,
    hooks: Vec<HookArticle<'l>>,
}

impl<'l> CouplingSet<'l> {
    fn new(laws: &'l [&'l ArticleBasedLaw]) -> Self {
        let hooks = laws
            .iter()
            .flat_map(|law| {
                law.articles.iter().filter_map(move |article| {
                    article.get_hooks().map(|decls| HookArticle {
                        law,
                        article,
                        decls,
                    })
                })
            })
            .collect();
        CouplingSet {
            laws,
            by_id: laws.iter().map(|law| (law.id.as_str(), *law)).collect(),
            hooks,
        }
    }

    /// The articles `hook` fires on, with the declarations that match, among
    /// `candidates`.
    fn hosts_of(
        &self,
        hook: &HookArticle<'l>,
        candidates: &[(&'l ArticleBasedLaw, &'l Article)],
    ) -> Vec<(&'l ArticleBasedLaw, &'l Article, Vec<&'l HookDeclaration>)> {
        candidates
            .iter()
            .copied()
            .filter(|(law, a)| !(law.id == hook.law.id && a.number == hook.article.number))
            .filter_map(|(law, a)| {
                let matching: Vec<&HookDeclaration> = hook
                    .decls
                    .iter()
                    .filter(|d| hook_applies_to(d, &hook.law.id, law, a))
                    .collect();
                (!matching.is_empty()).then_some((law, a, matching))
            })
            .collect()
    }

    /// The names `host` hands a hook (`offered_by_host`), and to a
    /// `post_actions` hook also the outputs of the `pre_actions` hooks on it.
    fn offered_to(
        &self,
        host_law: &ArticleBasedLaw,
        host: &'l Article,
        post: bool,
    ) -> Vec<&'l str> {
        let mut offered = offered_by_host(host, post);
        if post {
            for pre in &self.hooks {
                let fires = pre.decls.iter().any(|d| {
                    d.hook_point == HookPoint::PreActions
                        && hook_applies_to(d, &pre.law.id, host_law, host)
                });
                if fires {
                    offered.extend(pre.article.get_outputs().iter().map(|o| o.name.as_str()));
                }
            }
        }
        offered
    }
}

/// [`hook_coupling_warnings`], with `touching` only those a law that takes
/// part in is that one: the hook, the host or the filling. A law with a
/// `pre_actions` hook takes part in every coupling on a host it fires on,
/// since a host hands that hook's outputs on; loading one checks the whole
/// set again, which is rare. Together, the warnings for each law as it loads
/// hold those of the whole set. They can hold more: a warning already given
/// stays given when a law loaded later resolves it, such as a `pre_actions`
/// hook that supplies the missing value.
pub(crate) fn hook_coupling_warnings_touching(
    laws: &[&ArticleBasedLaw],
    touching: Option<&str>,
) -> Vec<HookCouplingWarning> {
    let set = CouplingSet::new(laws);
    let every = touching.is_none_or(|id| {
        set.hooks.iter().any(|h| {
            h.law.id == id
                && h.decls
                    .iter()
                    .any(|d| d.hook_point == HookPoint::PreActions)
        })
    });
    let touching = touching.filter(|_| !every);
    let mut warnings = Vec::new();
    let all: Vec<(&ArticleBasedLaw, &Article)> = laws
        .iter()
        .flat_map(|law| law.articles.iter().map(move |a| (*law, a)))
        .collect();
    // A hook of another law than the one loaded can only gain a host in the
    // loaded law, so only its articles are looked at.
    let touched: Vec<(&ArticleBasedLaw, &Article)> = all
        .iter()
        .copied()
        .filter(|(law, _)| touching.is_some_and(|id| law.id == id))
        .collect();
    for hook in &set.hooks {
        let own = touching.is_none_or(|id| id == hook.law.id);
        let hosts = set.hosts_of(hook, if own { &all } else { &touched });
        if own {
            input_warnings(hook, &mut warnings);
        }
        for (host_law, host, matching) in &hosts {
            host_warnings(hook, (host_law, host), matching, &mut warnings);
        }
    }
    filling_warnings(&set, touching, &mut warnings);
    warnings
}

fn coupling_warning(
    hook: &HookArticle<'_>,
    host: Option<(&str, &str)>,
    message: String,
) -> HookCouplingWarning {
    HookCouplingWarning {
        hook_law: hook.law.id.clone(),
        hook_article: hook.article.number.clone(),
        host: host.map(|(l, a)| (l.to_string(), a.to_string())),
        message,
    }
}

/// The outputs `hook` reads with `source.output` and no `source.regulation`
/// that its own law lacks, with the input that reads each.
fn own_outputs_missing<'h>(hook: &HookArticle<'h>) -> Vec<(&'h str, &'h str)> {
    hook.article
        .get_inputs()
        .iter()
        .filter_map(|input| {
            let source = input.source.as_ref()?;
            let output = source.output.as_deref()?;
            (source.regulation.is_none() && hook.law.find_article_by_output(output).is_none())
                .then_some((input.name.as_str(), output))
        })
        .collect()
}

/// An input of `hook` that reads an output of the hook's own law that the
/// law lacks. Which hosts offer it is a warning per host
/// ([`host_warnings`]), so this one does not depend on what is loaded.
fn input_warnings(hook: &HookArticle<'_>, warnings: &mut Vec<HookCouplingWarning>) {
    for (input, output) in own_outputs_missing(hook) {
        let message = format!(
            "input '{input}' reads output '{output}' with source.output and no \
             source.regulation, which reads the hook's own law '{}', and that law has no \
             output '{output}'; only a data source can answer it",
            hook.law.id
        );
        warnings.push(coupling_warning(hook, None, message));
    }
}

/// For `hook` on `host`: an input that reads, in the hook's own law, an
/// output the host offers, and a parameter of a `pre_actions` hook that is an
/// output of the host, which that hook does not see yet.
fn host_warnings(
    hook: &HookArticle<'_>,
    (host_law, host): (&ArticleBasedLaw, &Article),
    matching: &[&HookDeclaration],
    warnings: &mut Vec<HookCouplingWarning>,
) {
    let at = Some((host_law.id.as_str(), host.number.as_str()));
    // A hook that fires at both points meets the host before its actions
    // too, without their outputs.
    let post = matching
        .iter()
        .all(|d| d.hook_point == HookPoint::PostActions);
    for (input, output) in own_outputs_missing(hook) {
        if offered_by_host(host, post).contains(&output) {
            let message = format!(
                "input '{input}' reads output '{output}' of the hook's own law, not of its \
                 host {} article {}, which offers it. A hook receives a value of its host as \
                 a parameter of the same name",
                host_law.id, host.number
            );
            warnings.push(coupling_warning(hook, at, message));
        }
    }
    if post {
        return;
    }
    let offered = offered_by_host(host, false);
    let on = matching
        .iter()
        .map(|d| hook_target(d))
        .collect::<Vec<_>>()
        .join(", ");
    for parameter in hook.article.get_parameters() {
        let wanted = parameter.name.as_str();
        if !offered.contains(&wanted) && host.has_output(wanted) {
            let message = format!(
                "hooks onto {} article {} ({on}) and reads parameter '{wanted}', \
                 which the host produces as an output; a pre_actions hook runs \
                 before the host's actions and does not receive their outputs",
                host_law.id, host.number
            );
            warnings.push(coupling_warning(hook, at, message));
        }
    }
}

/// A filling of an open term of a hook article that names its host
/// (`implements.host`, RFC-058) that never applies, because the hook never
/// fires on that host, or that asks for a required parameter the host does
/// not hand the hook.
fn filling_warnings(
    set: &CouplingSet<'_>,
    touching: Option<&str>,
    warnings: &mut Vec<HookCouplingWarning>,
) {
    for law in set.laws {
        for (where_, section) in sections(law) {
            for decl in section.implements.iter().flatten() {
                let Some(named) = &decl.host else {
                    continue;
                };
                if !touching.is_none_or(|id| id == law.id || id == decl.law || id == named.law) {
                    continue;
                }
                let (Some(hook_law), Some(host_law)) = (
                    set.by_id.get(decl.law.as_str()),
                    set.by_id.get(named.law.as_str()),
                ) else {
                    continue;
                };
                let Some(hook_article) = hook_law.find_article_by_number(&decl.article) else {
                    continue;
                };
                let Some(decls) = hook_article.get_hooks() else {
                    continue;
                };
                let hook = HookArticle {
                    law: hook_law,
                    article: hook_article,
                    decls,
                };
                let fills = format!(
                    "law '{}' {where_} fills open term '{}' for host {} article {}",
                    law.id, decl.open_term, named.law, named.article
                );
                let at = Some((named.law.as_str(), named.article.as_str()));
                let Some(host) = host_law.find_article_by_number(&named.article) else {
                    let message = format!(
                        "{fills}, which law '{}' does not have; that filling never applies",
                        host_law.id
                    );
                    warnings.push(coupling_warning(&hook, at, message));
                    continue;
                };
                let matching: Vec<&HookDeclaration> = decls
                    .iter()
                    .filter(|d| hook_applies_to(d, &hook.law.id, host_law, host))
                    .collect();
                if matching.is_empty() {
                    let message = format!(
                        "{fills}, on which this article never fires as a hook; that filling \
                         never applies"
                    );
                    warnings.push(coupling_warning(&hook, at, message));
                    continue;
                }
                // A hook that fires at both points meets the filling before the
                // host's actions too, without their outputs.
                let post = matching
                    .iter()
                    .all(|d| d.hook_point == HookPoint::PostActions);
                let offered = set.offered_to(host_law, host, post);
                let missing: Vec<&str> = section
                    .execution
                    .as_ref()
                    .and_then(|e| e.parameters.as_ref())
                    .into_iter()
                    .flatten()
                    .filter(|p| p.required != Some(false))
                    .map(|p| p.name.as_str())
                    .filter(|name| !offered.contains(name))
                    .collect();
                if !missing.is_empty() {
                    let message = format!(
                        "{fills}, and asks for required parameter(s) '{}', which the host does \
                         not hand the hook; unless a caller passes them, the filling fails \
                         under the hook with VariableNotFound",
                        missing.join("', '")
                    );
                    warnings.push(coupling_warning(&hook, at, message));
                }
            }
        }
    }
}

fn unknown_literal(law: &ArticleBasedLaw, article: &str, place: Place) -> EngineError {
    // The sentence names an action by its output; the place does not say "action for".
    let where_ = match &place {
        Place::Output { name } => format!("action for output '{name}'"),
        other => other.to_string(),
    };
    EngineError::refused_at(
        article,
        place,
        format!(
            "law '{}': article {article} writes an unknown value as a literal ({where_}); \
             an unknown cannot be written in a law, only resolution produces it (RFC-036)",
            law.id
        ),
    )
}

/// Whether an Unknown literal sits anywhere in an action value: a literal at
/// this level, or one nested in an operation's operands.
fn action_value_contains_unknown(value: &ActionValue) -> bool {
    match value {
        ActionValue::Literal(literal) => literal.contains_unknown(),
        ActionValue::Operation(op) => operation_contains_unknown(op),
    }
}

/// Through [`ActionOperation::operands`], which is exhaustive over the
/// operation variants, so a new operation cannot carry a literal past this
/// check unnoticed.
fn operation_contains_unknown(op: &ActionOperation) -> bool {
    op.operands().into_iter().any(action_value_contains_unknown)
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::article::LawLoad;
    use crate::service::LawExecutionService;
    use crate::types::Value;

    /// A law under `version` whose open term defaults to the one unique
    /// value of a list, with the DISTINCT nested in an IF.
    fn distinct_in_open_term_default(version: &str) -> String {
        format!(
            r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: distinct_gate
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      open_terms:
        - id: kleur
          type: string
          required: false
          default:
            actions:
              - output: kleur
                value:
                  operation: IF
                  cases:
                    - when: true
                      then:
                        operation: FOREACH
                        collection:
                          operation: FOREACH
                          collection: ["rood", "rood"]
                          body: $item
                          combine: DISTINCT
                        body: $item
                        combine: ONLY
                  default: null
"#
        )
    }

    #[test]
    fn distinct_nested_in_an_open_term_default_is_refused_before_v0_8_21() {
        let old = distinct_in_open_term_default("v0.8.20");
        let law: ArticleBasedLaw = serde_yaml_ng::from_str(&old).unwrap();
        let err = reject_combine_before_its_version(&law).unwrap_err();
        assert!(
            err.to_string().contains("combine DISTINCT") && err.to_string().contains("v0.8.21"),
            "{err}"
        );
        let new = distinct_in_open_term_default("v0.8.21");
        let law: ArticleBasedLaw = serde_yaml_ng::from_str(&new).unwrap();
        reject_combine_before_its_version(&law).unwrap();
    }

    #[test]
    fn distinct_in_a_projection_step_is_refused_before_v0_8_21() {
        // The loader allows only bare references in a step, but this gate
        // stands on its own and walks the steps too.
        let law = |version: &str| {
            format!(
                r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: distinct_in_step
regulatory_layer: REDUCTIE
publication_date: '2025-01-01'
articles:
  - number: aggregaat
    text: t
    machine_readable:
      projection:
        per: elders#1
        state:
          - name: soorten
            type: string
        steps:
          - record: elders#1
            actions:
              - output: soorten
                value:
                  operation: FOREACH
                  collection: $record.soorten
                  body: $item
                  combine: DISTINCT
"#
            )
        };
        let old: ArticleBasedLaw = serde_yaml_ng::from_str(&law("v0.8.20")).unwrap();
        let err = reject_combine_before_its_version(&old).unwrap_err();
        assert!(
            err.to_string().contains("combine DISTINCT") && err.to_string().contains("v0.8.21"),
            "{err}"
        );
        let new: ArticleBasedLaw = serde_yaml_ng::from_str(&law("v0.8.21")).unwrap();
        reject_combine_before_its_version(&new).unwrap();
    }

    /// A law under `version` whose open term defaults to a percentage of an
    /// amount, with the PERCENTAGE_OF nested in an IF.
    fn percentage_of_in_open_term_default(version: &str) -> String {
        format!(
            r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: percentage_gate
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      open_terms:
        - id: korting
          type: amount
          required: false
          default:
            actions:
              - output: korting
                value:
                  operation: IF
                  cases:
                    - when: true
                      then:
                        operation: PERCENTAGE_OF
                        percentage: 5
                        of: 20000
                  default: 0
"#
        )
    }

    #[test]
    fn percentage_of_nested_in_an_open_term_default_is_refused_before_v0_9_0() {
        let old = percentage_of_in_open_term_default("v0.8.27");
        let law: ArticleBasedLaw = serde_yaml_ng::from_str(&old).unwrap();
        let err = reject_constructs_before_v0_9_0(&law).unwrap_err();
        assert!(
            err.to_string()
                .contains("output 'korting' has a PERCENTAGE_OF")
                && err.to_string().contains("v0.9.0"),
            "{err}"
        );
        let new = percentage_of_in_open_term_default("v0.9.0");
        let law: ArticleBasedLaw = serde_yaml_ng::from_str(&new).unwrap();
        reject_constructs_before_v0_9_0(&law).unwrap();
    }

    #[test]
    fn percentage_of_in_an_execution_action_is_refused_before_v0_9_0() {
        let law = |version: &str| {
            format!(
                r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: percentage_in_action
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        output:
          - name: korting
            type: amount
        actions:
          - output: korting
            value:
              operation: ADD
              values:
                - 100
                - operation: PERCENTAGE_OF
                  percentage: 5
                  of: 20000
"#
            )
        };
        let err = <ArticleBasedLaw as crate::article::LawLoad>::from_yaml_str(&law("v0.8.27"))
            .unwrap_err();
        assert!(
            err.to_string().contains("PERCENTAGE_OF") && err.to_string().contains("v0.9.0"),
            "{err}"
        );
        <ArticleBasedLaw as crate::article::LawLoad>::from_yaml_str(&law("v0.9.0")).unwrap();
    }

    #[test]
    fn a_type_spec_on_an_open_term_is_refused_before_v0_9_0() {
        let law = |version: &str| {
            format!(
                r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: typed_open_term
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      open_terms:
        - id: drempel
          type: amount
          type_spec:
            unit: eurocent
"#
            )
        };
        let old: ArticleBasedLaw = serde_yaml_ng::from_str(&law("v0.8.27")).unwrap();
        let err = reject_constructs_before_v0_9_0(&old).unwrap_err();
        assert!(
            err.to_string()
                .contains("open term 'drempel' has a type_spec")
                && err.to_string().contains("v0.9.0"),
            "{err}"
        );
        let new: ArticleBasedLaw = serde_yaml_ng::from_str(&law("v0.9.0")).unwrap();
        reject_constructs_before_v0_9_0(&new).unwrap();
    }

    #[test]
    fn a_type_spec_on_a_state_property_is_refused_before_v0_9_0() {
        let law = |version: &str| {
            format!(
                r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: typed_state_property
regulatory_layer: REDUCTIE
publication_date: '2025-01-01'
articles:
  - number: stand
    text: t
    machine_readable:
      projection:
        per: elders#1
        state:
          - name: bedrag
            type: amount
            type_spec:
              unit: eurocent
        steps:
          - record: elders#1
            actions:
              - output: bedrag
                value: $record.bedrag
"#
            )
        };
        let old: ArticleBasedLaw = serde_yaml_ng::from_str(&law("v0.8.27")).unwrap();
        let err = reject_constructs_before_v0_9_0(&old).unwrap_err();
        assert!(
            err.to_string()
                .contains("state property 'bedrag' has a type_spec")
                && err.to_string().contains("v0.9.0"),
            "{err}"
        );
        let new: ArticleBasedLaw = serde_yaml_ng::from_str(&law("v0.9.0")).unwrap();
        reject_constructs_before_v0_9_0(&new).unwrap();
    }

    /// A law under `version` whose open term defaults to a RECORD with
    /// `fields` (a YAML flow map), nested in an IF.
    fn record_in_open_term_default(version: &str, fields: &str) -> String {
        format!(
            r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: record_gate
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      open_terms:
        - id: regel
          type: object
          required: false
          default:
            actions:
              - output: regel
                value:
                  operation: IF
                  cases:
                    - when: true
                      then: {{operation: RECORD, fields: {fields}}}
                  default: null
"#
        )
    }

    /// A refusal on an action that assigns no output marks that action, by
    /// its position in the execution's list, as the type check does.
    #[test]
    fn a_refusal_on_an_action_without_an_output_names_its_position() {
        let yaml = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.21/schema/v0.8.21/schema.json
$id: record_gate
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        output:
          - name: eerste
            type: number
        actions:
          - output: eerste
            value: 1
          - value: {operation: RECORD, fields: {naam: 1}}
"#;
        let law: ArticleBasedLaw = serde_yaml_ng::from_str(yaml).unwrap();
        let err = reject_malformed_records(&law).unwrap_err();
        assert!(
            matches!(
                &err,
                EngineError::LoadCheck { article, place: Place::Action { index: 2 }, .. }
                    if article == "1"
            ),
            "{err:?}"
        );
    }

    #[test]
    fn a_record_is_refused_before_v0_8_22() {
        let old = record_in_open_term_default("v0.8.21", "{naam: $naam}");
        let law: ArticleBasedLaw = serde_yaml_ng::from_str(&old).unwrap();
        let err = reject_malformed_records(&law).unwrap_err();
        assert!(
            err.to_string().contains("RECORD") && err.to_string().contains("v0.8.22"),
            "{err}"
        );
        let new = record_in_open_term_default(
            "v0.8.22",
            "{naam: $naam, rij: {operation: RECORD, fields: {binnen: 1}}}",
        );
        let law: ArticleBasedLaw = serde_yaml_ng::from_str(&new).unwrap();
        reject_malformed_records(&law).unwrap();
    }

    #[test]
    fn a_record_names_its_columns_as_lowercase_identifiers() {
        for (fields, needle) in [
            ("{Naam: 1}", "'Naam'"),
            ("{rij: {operation: RECORD, fields: {'2e': 1}}}", "'2e'"),
            ("{}", "without columns"),
            ("{__eigen: 1}", "'__eigen'"),
            ("{naAm: 1}", "'naAm'"),
        ] {
            let law: ArticleBasedLaw =
                serde_yaml_ng::from_str(&record_in_open_term_default("v0.8.22", fields)).unwrap();
            let err = reject_malformed_records(&law).unwrap_err();
            assert!(err.to_string().contains(needle), "{fields}: {err}");
        }
    }

    /// A law under `version` with an output of type `ty` that declares one
    /// column.
    fn output_with_columns(version: &str, ty: &str) -> ArticleBasedLaw {
        serde_yaml_ng::from_str(&format!(
            r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: output_columns
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        output:
          - name: tabel
            type: {ty}
            columns:
              - name: gebied
                type: string
        actions:
          - output: tabel
            value: null
"#
        ))
        .unwrap()
    }

    #[test]
    fn an_output_has_columns_from_v0_8_22_and_only_as_an_array() {
        let refusal = |version, ty| {
            load_refusals(&output_with_columns(version, ty))
                .into_iter()
                .next()
        };
        assert!(refusal("v0.8.22", "array").is_none());
        let err = refusal("v0.8.21", "array").unwrap();
        assert!(err.to_string().contains("since schema v0.8.22"), "{err}");
        let err = refusal("v0.8.22", "string").unwrap();
        assert!(
            err.to_string().contains("only an array has columns"),
            "{err}"
        );
    }

    /// The review's `literal-unknown.json` law: an Unknown sentinel written
    /// straight into an `AND`.
    const LITERAL_IN_ACTION: &str = r#"
$id: lit
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        output:
          - name: x
            type: boolean
        actions:
          - output: x
            value:
              operation: AND
              conditions:
                - true
                - {"__unknown": true, "missing": [{"law": "verzonnen", "name": "iets", "kind": "no_data"}]}
"#;

    const LITERAL_IN_DEFINITION: &str = r#"
$id: lit_def
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '2'
    text: t
    machine_readable:
      definitions:
        GRENS:
          - 1
          - {"__unknown": true, "missing": [{"law": "verzonnen", "name": "iets", "kind": "no_data"}]}
      execution:
        output:
          - name: x
            type: number
        actions:
          - output: x
            value: $GRENS
"#;

    const LITERAL_DEEP_IN_IF: &str = r#"
$id: lit_if
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '3'
    text: t
    machine_readable:
      execution:
        output:
          - name: x
            type: number
        actions:
          - output: x
            value:
              operation: IF
              cases:
                - when: true
                  then:
                    operation: FOREACH
                    collection:
                      operation: LIST
                      items:
                        - 1
                    as: i
                    body:
                      operation: ADD
                      values:
                        - $i
                        - {"__unknown": true, "missing": [{"law": "verzonnen", "name": "iets", "kind": "no_data"}]}
"#;

    /// The sentinel as a law would write it, for splicing into a template.
    const SENTINEL: &str = r#"{"__unknown": true, "missing": [{"law": "verzonnen", "name": "iets", "kind": "no_data"}]}"#;

    /// An `IN` whose three operand positions are filled from the caller, so
    /// each position can carry the sentinel on its own.
    fn law_with_in(subject: &str, value: Option<&str>, values: Option<&str>) -> String {
        let mut op = format!("              operation: IN\n              subject: {subject}\n");
        if let Some(value) = value {
            op.push_str(&format!("              value: {value}\n"));
        }
        if let Some(values) = values {
            op.push_str(&format!(
                "              values:\n                - {values}\n"
            ));
        }
        format!(
            r#"
$id: lit_in
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        output:
          - name: x
            type: boolean
        actions:
          - output: x
            value:
{op}"#
        )
    }

    /// A `DATE_ADD` with one date and one optional part, likewise fillable per
    /// position.
    fn law_with_date_add(date: &str, part: &str, part_value: &str) -> String {
        format!(
            r#"
$id: lit_date_add
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        output:
          - name: x
            type: string
        actions:
          - output: x
            value:
              operation: DATE_ADD
              date: {date}
              {part}: {part_value}
"#
        )
    }

    fn assert_rejected(yaml: &str, case: &str) {
        let mut service = LawExecutionService::new();
        let err = service.load_law(yaml).err().unwrap_or_else(|| {
            panic!("{case}: a law with an Unknown literal must not load");
        });
        assert!(
            matches!(err, EngineError::LoadCheck { .. }) && err.to_string().contains("RFC-036"),
            "{case}: got {err:?}"
        );
    }

    /// An article with `produces` as a list, with `items` spliced in.
    fn law_producing(items: &str) -> String {
        format!(
            r#"
$id: lijst
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        produces:
{items}
        parameters:
          - name: p
            type: string
        output:
          - name: x
            type: boolean
        actions:
          - output: x
            value: true
"#
        )
    }

    /// `law_producing` with the decision only and `requires` spliced in.
    fn law_requiring(requires: &str) -> String {
        law_producing("          - type: BESCHIKKING").replace(
            "    machine_readable:\n      execution:\n",
            &format!("    machine_readable:\n      requires:\n{requires}\n      execution:\n"),
        )
    }

    /// A fact the article requires (schema v0.8.7, RFC-051) holds parameters
    /// the article declares, has a name of its own within the article, and
    /// names no other provision in the same entry.
    #[test]
    fn a_required_fact_holds_parameters_of_the_article() {
        let yaml = law_requiring("        - fact: onderzoek\n          parameters: [p]");
        let mut service = LawExecutionService::new();
        service.load_law(&yaml).expect("a well-formed fact loads");
        let law: ArticleBasedLaw = serde_yaml_ng::from_str(&yaml).expect("parses");
        let fact = law.articles[0]
            .required_fact("onderzoek")
            .expect("the fact");
        assert_eq!(fact.parameters.as_deref(), Some(&["p".to_string()][..]));
        assert!(law.articles[0].required_fact("ander").is_none());

        for (requires, why) in [
            (
                "        - fact: onderzoek\n          parameters: [q]",
                "holding 'q', but declares no such parameter",
            ),
            (
                "        - fact: onderzoek\n          parameters: [p]\n        - fact: onderzoek\n          parameters: [p]",
                "requires the fact 'onderzoek' twice",
            ),
            (
                "        - fact: onderzoek\n          parameters: [p]\n          law: ander",
                "names another provision in the same entry",
            ),
            (
                "        - fact: onderzoek\n          parameters: [p]\n          article: '2'",
                "names another provision in the same entry",
            ),
            (
                "        - fact: onderzoek\n          parameters: [p]\n          regeling: ander",
                "names another provision in the same entry",
            ),
            (
                "        - fact: onderzoek\n          parameters: [p]\n          koninklijk_besluit: ander",
                "names another provision in the same entry",
            ),
            (
                "        - fact: onderzoek\n          parameters: [p]\n          values: [x]",
                "names another provision in the same entry",
            ),
            ("        - fact: onderzoek", "which holds no parameters"),
            (
                "        - article: '2'\n          parameters: [p]",
                "lists parameters on a requirement that names no fact",
            ),
        ] {
            let mut service = LawExecutionService::new();
            let err = service
                .load_law(&law_requiring(requires))
                .expect_err("a malformed fact must not load");
            assert!(
                matches!(err, EngineError::LoadCheck { .. }) && err.to_string().contains(why),
                "{why}: got {err:?}"
            );
        }
    }

    #[test]
    fn a_produces_list_that_divides_the_outputs_loads() {
        let yaml = law_producing(
            "          - type: AANVRAAG\n            requests: lijst#1\n            parameters: [p]\n          - type: BESCHIKKING\n            outputs: [x]",
        );
        let mut service = LawExecutionService::new();
        service.load_law(&yaml).expect("a well-divided list loads");
    }

    /// A submission without `outputs` yields none, so the decision without
    /// `outputs` takes every output and the list is not ambiguous.
    #[test]
    fn a_submission_without_outputs_leaves_every_output_to_the_decision() {
        let yaml = law_producing(
            "          - type: AANVRAAG\n            parameters: [p]\n          - type: BESCHIKKING",
        );
        let mut service = LawExecutionService::new();
        service
            .load_law(&yaml)
            .expect("the decision takes the outputs no item lists");
        let law: ArticleBasedLaw = serde_yaml_ng::from_str(&yaml).expect("parses");
        let roles = by_template(&law.articles[0]);
        let submission = roles.submission().expect("a submission");
        let decision = roles.concluding().expect("a decision");
        assert!(roles.outputs_of(submission).is_empty());
        assert_eq!(roles.outputs_of(decision), ["x"]);
    }

    /// The places transitions give the items of `article`: an AANVRAAG
    /// leads on to the other item, which concludes (RFC-062).
    fn by_template(article: &Article) -> ArticleRoles<'_> {
        ArticleRoles::new(article, false, |i| regelrecht_law_model::Place {
            role: Role::Node,
            leads_on: i.item_type == "AANVRAAG",
            leads_to_own_kind: false,
        })
    }

    /// `law_producing` with a second output `afgeleid` and `items` spliced in.
    fn law_with_two_outputs(items: &str) -> String {
        law_producing(items)
        .replace(
            "        output:\n          - name: x\n            type: boolean\n",
            "        output:\n          - name: x\n            type: boolean\n          - name: afgeleid\n            type: boolean\n",
        )
        .replace(
            "          - output: x\n            value: true\n",
            "          - output: x\n            value: true\n          - output: afgeleid\n            value: false\n",
        )
    }

    /// An output the decision lists under `derived` is data derived for it
    /// (RFC-045 §1): the article loads, and it is no output of the decision,
    /// also when the decision lists no `outputs` of its own.
    #[test]
    fn an_output_the_decision_derives_is_no_output_of_it() {
        for decision in [
            "          - type: BESCHIKKING\n            outputs: [x]\n            derived: [afgeleid]",
            "          - type: BESCHIKKING\n            derived: [afgeleid]",
        ] {
            let yaml = law_with_two_outputs(&format!(
                "          - type: AANVRAAG\n            parameters: [p]\n{decision}"
            ));
            let mut service = LawExecutionService::new();
            service.load_law(&yaml).expect("derived data loads");
            let law: ArticleBasedLaw = serde_yaml_ng::from_str(&yaml).expect("parses");
            let roles = by_template(&law.articles[0]);
            let decision = roles.concluding().expect("a decision");
            assert_eq!(roles.outputs_of(decision), ["x"]);
            assert_eq!(roles.derived_of(decision), ["afgeleid"]);
        }
    }

    /// An output beside a decision that lists its own outputs belongs to no
    /// item (RFC-045 §1): the article loads, and the output is neither an
    /// output of the decision nor derived data for it.
    #[test]
    fn an_output_beside_the_decision_belongs_to_no_item() {
        let yaml = law_with_two_outputs(
            "          - type: AANVRAAG\n            parameters: [p]\n          - type: BESCHIKKING\n            outputs: [x]",
        );
        let mut service = LawExecutionService::new();
        service
            .load_law(&yaml)
            .expect("an output beside the decision loads");
        let law: ArticleBasedLaw = serde_yaml_ng::from_str(&yaml).expect("parses");
        let roles = by_template(&law.articles[0]);
        let decision = roles.concluding().expect("a decision");
        assert_eq!(roles.outputs_of(decision), ["x"]);
        assert!(roles.derived_of(decision).is_empty());
    }

    /// Derived data is listed, never inferred: `derived` names an output,
    /// and only a decision has it.
    #[test]
    fn derived_data_is_listed_on_the_decision() {
        for (items, why) in [
            (
                "          - type: BESCHIKKING\n            outputs: [x]\n            derived: [afgeleidd]",
                "lists output 'afgeleidd' under produces",
            ),
            (
                "          - type: BESCHIKKING\n            outputs: [x, afgeleid]\n            derived: [afgeleid]",
                "gives output 'afgeleid' to two things",
            ),
        ] {
            let mut service = LawExecutionService::new();
            let err = service
                .load_law(&law_with_two_outputs(items))
                .expect_err("an unlisted or misplaced derived output must not load");
            assert!(
                matches!(err, EngineError::LoadCheck { .. }) && err.to_string().contains(why),
                "{why}: got {err:?}"
            );
        }
    }

    /// What fits an item depends on its role, which follows from the
    /// template of its procedure (RFC-062). These checks run when the
    /// article runs, on the roles the loaded templates give, so a regelwerk
    /// loads whatever is loaded before it.
    #[test]
    fn what_fits_an_item_follows_from_its_role() {
        for (items, why) in [
            (
                "          - type: AANVRAAG\n            outputs: [x]\n            derived: [afgeleid]",
                "lists derived outputs on its AANVRAAG",
            ),
            (
                "          - type: AANVRAAG\n            parameters: [p]",
                "declares output 'x', but nothing it produces yields it",
            ),
        ] {
            let source = law_with_two_outputs(items);
            let mut service = LawExecutionService::new();
            service
                .load_law(&source)
                .expect("a role misfit is no reason to refuse loading");
            let law: ArticleBasedLaw = serde_yaml_ng::from_str(&source).unwrap();
            let err = check_roles(&law.id, &by_template(&law.articles[0]))
                .expect_err("a role misfit is refused when the article runs");
            assert!(err.to_string().contains(why), "{why}: got {err:?}");
        }
    }

    #[test]
    fn a_produces_list_must_divide_the_outputs_unambiguously() {
        for (items, why) in [
            (
                "          - type: BESCHIKKING\n            outputs: [y]",
                "lists output 'y' under produces",
            ),
            (
                "          - type: AANVRAAG\n            outputs: [x]\n          - type: BESCHIKKING\n            outputs: [x]",
                "gives output 'x' to two things",
            ),
            (
                "          - type: AANVRAAG\n            parameters: [q]\n          - type: BESCHIKKING",
                "lists parameter 'q' under produces",
            ),
            (
                "          - type: AANVRAAG\n          - type: AANVRAAG",
                "two items of type AANVRAAG",
            ),
            (
                "          - type: AANVRAAG\n            requests: lijst#2\n          - type: BESCHIKKING",
                "this law has no article 2",
            ),
            (
                "          - type: AANVRAAG\n            outputs: [x]\n          - type: BESCHIKKING\n            outputs: [x]",
                "gives output 'x' to two things",
            ),
            (
                "          - type: BESCHIKKING\n            effects:\n              - revokes: q",
                "names parameter 'q' in an effect",
            ),
            (
                "          - type: BESCHIKKING\n            effects:\n              - revokes: p\n                when: y",
                "depend on 'y', which is neither an output nor a parameter of the item",
            ),
            (
                "          - type: AANVRAAG\n            outputs: [x]\n          - type: BESCHIKKING\n            effects:\n              - revokes: p\n                when: x",
                "depend on 'x', which is neither an output nor a parameter of the item",
            ),
            (
                "          - type: BESCHIKKING\n            derived: [x]\n            effects:\n              - revokes: p\n                when: x",
                "depend on 'x', which is neither an output nor a parameter of the item",
            ),
        ] {
            let mut service = LawExecutionService::new();
            let err = service
                .load_law(&law_producing(items))
                .expect_err("an ambiguous list must not load");
            assert!(
                matches!(err, EngineError::LoadCheck { .. }) && err.to_string().contains(why),
                "{why}: got {err:?}"
            );
        }
    }

    /// Every article with a refusal is reported, and the service refuses the
    /// law on the first.
    #[test]
    fn load_refusals_names_every_article_and_loading_stops_at_the_first() {
        // Since schema v0.10.0 an article may take more than one decision
        // (RFC-062), so the refusal here is an output it does not declare.
        let one = law_producing("          - type: BESCHIKKING\n            outputs: [y]");
        let (_, article) = one.split_once("articles:\n").unwrap();
        let second = article.replace("number: '1'", "number: '2'");
        let yaml = format!("{one}{}", second.trim_start_matches('\n'));
        let law = ArticleBasedLaw::from_yaml_str(&yaml).unwrap();

        let refusals = load_refusals(&law);

        let articles: Vec<&str> = refusals
            .iter()
            .map(|refusal| match refusal {
                EngineError::LoadCheck { article, .. } => article.as_str(),
                other => panic!("no article: {other:?}"),
            })
            .collect();
        assert_eq!(articles, ["1", "2"]);
        let err = LawExecutionService::new().load_law(&yaml).unwrap_err();
        assert_eq!(err.to_string(), refusals[0].to_string());
    }

    /// A decision's effects name a parameter of the article, and may depend
    /// on a boolean output of the decision (schema v0.8.14). There is one
    /// kind of effect: `replaces` is no effect.
    #[test]
    fn a_decision_may_revoke_by_a_parameter() {
        let replaces =
            "          - type: BESCHIKKING\n            effects:\n              - replaces: p";
        let err = LawExecutionService::new()
            .load_law(&law_producing(replaces))
            .expect_err("replaces is no effect");
        assert!(
            err.to_string().contains("unknown field `replaces`"),
            "{err}"
        );
        for effect in ["revokes: p", "revokes: p\n                when: x"] {
            let items = format!(
                "          - type: BESCHIKKING\n            effects:\n              - {effect}"
            );
            LawExecutionService::new()
                .load_law(&law_producing(&items))
                .unwrap_or_else(|e| panic!("{effect}: {e}"));
        }
    }

    /// `when` names an outcome that holds or does not: a boolean output.
    #[test]
    fn an_effect_depends_on_a_boolean_output() {
        let items = "          - type: BESCHIKKING\n            effects:\n              - revokes: p\n                when: x";
        let law = law_producing(items)
            .replace("            type: boolean", "            type: string")
            .replace("            value: true", "            value: ja");
        let err = LawExecutionService::new()
            .load_law(&law)
            .expect_err("a string output cannot decide an effect");
        assert!(
            err.to_string()
                .contains("depend on 'x', which is not a boolean"),
            "{err}"
        );
    }

    /// `law_producing` with a date parameter `vanaf`, a boolean `b`, a
    /// decision `d`, and the nullable `q` (a string) and `c` (a boolean).
    fn law_with_kinds(items: &str) -> String {
        law_producing(items).replace(
            "        parameters:\n          - name: p\n            type: string\n",
            "        parameters:\n          - name: p\n            type: string\n          - {name: vanaf, type: date}\n          - {name: b, type: boolean}\n          - {name: d, type: decision}\n          - {name: q, type: string, nullable: true}\n          - {name: c, type: boolean, nullable: true}\n",
        )
    }

    /// `law_with_kinds` that declares schema version `v` (`v0.8.14`).
    fn law_with_kinds_on(items: &str, v: &str) -> String {
        law_with_kinds(items).replacen(
            "$id: lijst",
            &format!(
                "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{v}/schema/{v}/schema.json\n$id: lijst"
            ),
            1,
        )
    }

    /// An effect revokes from the start; it holds for no window of days
    /// (schema v0.8.15 has no `from` or `until`), and the record it revokes
    /// is never null.
    #[test]
    fn a_decision_revokes_by_a_parameter_that_is_never_null() {
        for (effect, why) in [
            ("{revokes: p, from: vanaf}", "unknown field `from`"),
            ("{revokes: p, until: vanaf}", "unknown field `until`"),
            (
                "{revokes: q}",
                "names parameter 'q' in an effect under produces, which may be null",
            ),
        ] {
            let err = LawExecutionService::new()
                .load_law(&law_with_kinds(&format!(
                    "          - type: BESCHIKKING\n            effects:\n              - {effect}"
                )))
                .expect_err(why);
            assert!(err.to_string().contains(why), "{why}: {err}");
        }
    }
    /// The refusal of a nullable `revokes` parameter came with schema
    /// v0.8.15: a law that declares v0.8.14, which the released schema
    /// allows, still loads.
    #[test]
    fn a_nullable_revokes_still_loads_on_v0_8_14() {
        let items =
            "          - type: BESCHIKKING\n            effects:\n              - {revokes: q}";
        let on = |v: &str| law_with_kinds_on(items, v);
        LawExecutionService::new()
            .load_law(&on("v0.8.14"))
            .expect("valid under v0.8.14");
        let err = LawExecutionService::new()
            .load_law(&on("v0.8.15"))
            .expect_err("refused from v0.8.15");
        assert!(
            err.to_string()
                .contains("names parameter 'q' in an effect under produces, which may be null"),
            "{err}"
        );
    }

    /// A decision names the record it revokes by a string that holds its
    /// id, or by a decision, which the cell keeps by its id. From schema
    /// v0.8.15 the loader refuses another type; a law that declares v0.8.14
    /// still loads.
    #[test]
    fn a_decision_revokes_by_a_string_or_a_decision_from_v0_8_15() {
        let items = |parameter: &str| {
            format!(
                "          - type: BESCHIKKING\n            effects:\n              - {{revokes: {parameter}}}"
            )
        };
        for parameter in ["p", "d"] {
            LawExecutionService::new()
                .load_law(&law_with_kinds_on(&items(parameter), "v0.8.15"))
                .unwrap_or_else(|e| panic!("{parameter} names a record: {e}"));
        }
        for (parameter, kind) in [("b", "Boolean"), ("vanaf", "Date")] {
            LawExecutionService::new()
                .load_law(&law_with_kinds_on(&items(parameter), "v0.8.14"))
                .unwrap_or_else(|e| panic!("{parameter} loads on v0.8.14: {e}"));
            let err = LawExecutionService::new()
                .load_law(&law_with_kinds_on(&items(parameter), "v0.8.15"))
                .expect_err(parameter);
            assert!(
                err.to_string().contains(&format!(
                    "names parameter '{parameter}' in an effect under produces, which is a {kind}; \
                     the record an effect revokes is a string that holds its id, or a decision"
                )),
                "{err}"
            );
        }
    }

    /// Before schema v0.10.0 `revokes` names its parameter bare; the `$` of
    /// v0.10.0 is refused there.
    #[test]
    fn a_reference_in_revokes_is_refused_before_v0_10_0() {
        let items =
            "          - type: BESCHIKKING\n            effects:\n              - {revokes: $p}";
        let err = LawExecutionService::new()
            .load_law(&law_with_kinds_on(items, "v0.9.0"))
            .expect_err("a reference before v0.10.0");
        assert!(
            err.to_string().contains(
                "revokes '$p'; before schema v0.10.0 `revokes` names the parameter without `$`"
            ),
            "{err}"
        );
    }

    /// A fact may revoke an earlier record (schema v0.8.15): the record it
    /// refers to, `revokes: refers_to`, so which record a fact is about has
    /// one source. Its condition is a boolean the fact holds, not nullable.
    #[test]
    fn a_fact_revokes_by_what_it_holds() {
        let fact = |parameters: &str, effect: &str| {
            law_with_kinds("          - type: BESCHIKKING").replace(
                "    machine_readable:\n      execution:\n",
                &format!(
                    "    machine_readable:\n      requires:\n        - fact: f\n          parameters: [{parameters}]\n          effects: [{{{effect}}}]\n      execution:\n"
                ),
            )
        };
        for (parameters, effect) in [
            ("p", "revokes: refers_to"),
            ("p, b", "revokes: refers_to, when: b"),
        ] {
            LawExecutionService::new()
                .load_law(&fact(parameters, effect))
                .unwrap_or_else(|e| panic!("{effect}: {e}"));
        }
        for (parameters, effect, why) in [
            (
                "p",
                "revokes: p",
                "with an effect that revokes 'p'; a fact revokes the record it refers to: write `revokes: refers_to`",
            ),
            (
                "p",
                "revokes: refers_to, when: b",
                "with an effect that names 'b' as its condition, which the fact does not hold",
            ),
            (
                "p, vanaf",
                "revokes: refers_to, when: vanaf",
                "with an effect that names 'vanaf' as its condition, which is a Date, not a Boolean",
            ),
            (
                "p, c",
                "revokes: refers_to, when: c",
                "with an effect that names 'c' as its condition, which may be null",
            ),
        ] {
            let err = LawExecutionService::new()
                .load_law(&fact(parameters, effect))
                .expect_err(why);
            assert!(
                err.to_string()
                    .contains(&format!("requires the fact 'f' {why}")),
                "{why}: {err}"
            );
        }
        let err = LawExecutionService::new()
            .load_law(&law_requiring(
                "        - article: '2'\n          effects: [{revokes: p}]",
            ))
            .expect_err("effects without a fact");
        assert!(
            err.to_string()
                .contains("lists effects on a requirement that names no fact"),
            "{err}"
        );
    }

    /// A rulework under schema v0.8.14, which allowed `key`, an `execution`
    /// beside the projection and a parameter of the question in a step.
    fn law_with_projection(layer: &str, projection: &str) -> String {
        format!(
            r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.14/schema/v0.8.14/schema.json
$id: projectie
regulatory_layer: {layer}
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      projection:
{projection}
      execution:
        output:
          - name: x
            type: boolean
        actions:
          - output: x
            value: $state.a
"#
        )
    }

    /// A unit on a state property or on an input of a step is read on a
    /// number only (RFC-055, rule U1), as on a field of an article.
    #[test]
    fn a_unit_on_a_state_property_or_a_step_input_that_is_no_number_is_refused() {
        let load = |state: &str, input: &str| {
            let law = format!(
                r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.9.0/schema/v0.9.0/schema.json
$id: projectie
regulatory_layer: REDUCTIE
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      projection:
        per: wet#1
        state:
          - {{name: a, {state}}}
        steps:
          - record: wet#1
            input:
              - {{name: x, {input}, source: {{regulation: wet, output: o}}}}
            actions:
              - {{output: a, value: $x}}
"#
            );
            LawExecutionService::new().load_law(&law)
        };
        let in_days = |ty: &str| format!("type: {ty}, type_spec: {{unit: days}}");
        let not_read = |named: &str| {
            format!(
                "a unit: the unit days is not read on {named}: only a number has a unit; drop \
                 the unit, or declare type number when the field holds a number in days"
            )
        };
        for (ty, named) in [
            ("string", "a string"),
            ("date", "a date"),
            ("boolean", "a boolean"),
        ] {
            let err = load(&in_days(ty), &format!("type: {ty}")).expect_err(ty);
            let why = format!("gives state property 'a' {}", not_read(named));
            assert!(err.to_string().contains(&why), "{why}: {err}");
            let err = load(&format!("type: {ty}"), &in_days(ty)).expect_err(ty);
            let why = format!("gives input 'x' {}", not_read(named));
            assert!(err.to_string().contains(&why), "{why}: {err}");
        }
        // A number has a unit, and a precision alone is no unit.
        load(&in_days("number"), &in_days("number")).unwrap();
        // A state has a `type_spec` from schema v0.9.0 only, which has no
        // unit on an amount. An input of a step is a field, and a field of
        // an earlier schema may carry one.
        let err = load(&in_days("amount"), "type: amount").expect_err("amount");
        let why = format!("gives state property 'a' {}", not_read("an amount"));
        assert!(err.to_string().contains(&why), "{why}: {err}");
        load("type: amount", &in_days("amount")).unwrap();
        // The unit RFC-055 drops is read on neither, as on a field.
        let in_euro = "type: number, type_spec: {unit: euro}";
        let euro = "a unit: the unit euro is not read: money is the type amount";
        let err = load(in_euro, "type: number").expect_err("euro");
        let why = format!("gives state property 'a' {euro}");
        assert!(err.to_string().contains(&why), "{why}: {err}");
        let err = load("type: number", in_euro).expect_err("euro");
        let why = format!("gives input 'x' {euro}");
        assert!(err.to_string().contains(&why), "{why}: {err}");
        let precise = "type: string, type_spec: {precision: 2}";
        load(precise, precise).unwrap();
    }

    /// A projection sits in a reduction, names each property once with a
    /// type a state can have, and its steps set only those (schema v0.8.14).
    #[test]
    fn a_projection_keeps_to_its_own_state() {
        let state = "        state:\n          - {name: a, type: boolean}\n";
        let ok = format!(
            "{state}        steps:\n          - {{record: wet#1, actions: [{{output: a, value: $record.v}}]}}"
        );
        LawExecutionService::new()
            .load_law(&law_with_projection("REDUCTIE", &ok))
            .unwrap();
        // Steps for different kinds of record under one article, and a
        // string that a step sets to null.
        let kinds = "        state:\n          - {name: a, type: boolean}\n          - {name: s, type: string}\n        steps:\n          - {record: wet#1#AANVRAAG, actions: [{output: a, value: $record.v}]}\n          - {record: wet#1#BESCHIKKING, input: [{name: x, type: boolean, source: {regulation: wet, output: o, parameters: {p: $state.s, q: $record.k}}}], actions: [{output: a, value: $x}, {output: s, value: $state.s}]}";
        LawExecutionService::new()
            .load_law(&law_with_projection("REDUCTIE", kinds))
            .unwrap();
        // A step may pass a parameter of the question the reduction answers.
        let asks = format!(
            "{state}        steps:\n          - {{record: wet#1, input: [{{name: x, type: boolean, source: {{regulation: wet, output: o, parameters: {{p: $peildatum}}}}}}], actions: [{{output: a, value: $x}}]}}"
        );
        let with_question = law_with_projection("REDUCTIE", &asks).replace(
            "      execution:\n",
            "      execution:\n        parameters:\n          - {name: peildatum, type: date}\n",
        );
        LawExecutionService::new().load_law(&with_question).unwrap();
        // Without that parameter, `$peildatum` is nothing the step can pass.
        let err = LawExecutionService::new()
            .load_law(&law_with_projection("REDUCTIE", &asks))
            .expect_err("no parameter peildatum");
        assert!(
            err.to_string().contains(
                "has input 'x' that passes 'p' as '$peildatum'; a parameter of a step is \
                 $record.<field>, $state.<property> or a parameter of the question"
            ),
            "{err}"
        );
        let declares_state = law_with_projection("REDUCTIE", &ok).replace(
            "      execution:\n",
            "      execution:\n        parameters:\n          - {name: state, type: object}\n",
        );
        let err = LawExecutionService::new()
            .load_law(&declares_state)
            .expect_err("a declared state");
        assert!(
            err.to_string().contains("declares a parameter 'state'"),
            "{err}"
        );
        for (layer, projection, why) in [
            (
                "WET",
                ok.clone(),
                "only a reduction plays a chronicle forward",
            ),
            (
                "REDUCTIE",
                format!(
                    "{state}        steps:\n          - {{record: wet#1, actions: [{{output: b, value: $record.v}}]}}"
                ),
                "the step for records under wet#1 sets 'b', which is no property of its state",
            ),
            (
                "REDUCTIE",
                format!("{state}          - {{name: a, type: number}}\n        steps: []"),
                "names state property 'a' twice",
            ),
            (
                "REDUCTIE",
                "        state:\n          - {name: a, type: array}\n        steps: []".to_string(),
                "the type Array, which a state cannot have",
            ),
            (
                "REDUCTIE",
                "        state: []\n        steps: []".to_string(),
                "has a projection without a state",
            ),
            (
                "REDUCTIE",
                format!("        key: aanvrager\n{state}        steps: []"),
                "plays the records of one 'aanvrager', which is no parameter it declares",
            ),
            (
                "REDUCTIE",
                format!(
                    "{state}        steps:\n          - {{record: wet#1, actions: [{{output: a, value: $record.v}}]}}\n          - {{record: wet#1#BESCHIKKING, actions: [{{output: a, value: $record.v}}]}}"
                ),
                "has two steps for the same records under wet#1",
            ),
            (
                "REDUCTIE",
                format!(
                    "{state}        steps:\n          - {{record: wet#1#BESCHIKKING, actions: [{{output: a, value: $record.v}}]}}\n          - {{record: wet#1#BESCHIKKING, actions: [{{output: a, value: $record.v}}]}}"
                ),
                "has two steps for the same records under wet#1",
            ),
        ] {
            let err = LawExecutionService::new()
                .load_law(&law_with_projection(layer, &projection))
                .expect_err(why);
            assert!(err.to_string().contains(why), "{why}: {err}");
        }
        // A step takes outputs of a law and sets properties to bare
        // references; it computes nothing itself.
        let input = |source: &str| format!("[{{name: x, type: boolean, source: {source}}}]");
        let law_input = input("{regulation: wet, output: o, parameters: {p: $state.a}}");
        for (inputs, set, why) in [
            (law_input.clone(), "[{output: a, value: {operation: NOT, value: $x}}]", "sets 'a' to something that is no bare reference"),
            (law_input.clone(), "[{output: a, value: true}]", "sets 'a' to something that is no bare reference"),
            (law_input.clone(), "[{output: a, value: $y}]", "reads $y, which is no input of the step"),
            (law_input.clone(), "[{output: a, value: $state.b}]", "reads $state.b, which is no property of its state"),
            (law_input.clone(), "[]", "the step for records under wet#1 sets nothing"),
            (law_input.clone(), "[{output: a, value: $x}, {output: a, value: $state.a}]", "sets 'a' twice"),
            (law_input.clone(), "[{output: a, operation: NOT, value: $x}]", "sets 'a' with operation"),
            (input("{reduction: antwoord}"), "[{output: a, value: $x}]", "has input 'x' that takes no output of a regulation"),
            (input("{regulation: wet}"), "[{output: a, value: $x}]", "has input 'x' that takes no output of a regulation"),
            (input("{output: o}"), "[{output: a, value: $x}]", "has input 'x' that takes no output of a regulation"),
            (input("{regulation: wet, output: o, decisions: 'wet#1'}"), "[{output: a, value: $x}]", "has input 'x' with source.decisions"),
            (input("{regulation: wet, output: o, parameters: {p: true}}"), "[{output: a, value: $x}]", "passes 'p' as 'true'"),
            (input("{regulation: wet, output: o, parameters: {p: $x}}"), "[{output: a, value: $x}]", "passes 'p' as '$x'"),
            (input("{regulation: wet, output: o, parameters: {p: $state.b}}"), "[{output: a, value: $x}]", "reads $state.b, which is no property of its state"),
            (
                "[{name: x, type: boolean, source: {regulation: wet, output: o}}, {name: x, type: boolean, source: {regulation: wet, output: o}}]".to_string(),
                "[{output: a, value: $x}]",
                "names input 'x' twice",
            ),
        ] {
            let projection = format!("{state}        steps:\n          - {{record: wet#1, input: {inputs}, actions: {set}}}");
            let err = LawExecutionService::new()
                .load_law(&law_with_projection("REDUCTIE", &projection))
                .expect_err(why);
            assert!(err.to_string().contains(why), "{why}: {err}");
        }
        // A kind is in capitals after a third `#`, a fact name (schema
        // v0.8.18) in lower case.
        for record in ["wet#1#Beschikking", "wet#1#"] {
            let projection = format!(
                "{state}        steps:\n          - {{record: '{record}', actions: [{{output: a, value: $record.v}}]}}"
            );
            let err = LawExecutionService::new()
                .load_law(&law_with_projection("REDUCTIE", &projection))
                .expect_err(record);
            assert!(
                err.to_string().contains(&format!(
                    "'{record}' is not <regulation>#<article>, optionally with #<KIND> or #<fact>"
                )),
                "{record}: {err}"
            );
        }
        // A fact name in a file on an earlier version.
        let projection = format!(
            "{state}        steps:\n          - {{record: 'wet#1#beschikking', actions: [{{output: a, value: $record.v}}]}}"
        );
        let err = LawExecutionService::new()
            .load_law(&law_with_projection("REDUCTIE", &projection))
            .expect_err("a fact name before v0.8.18");
        assert!(
            err.to_string()
                .contains("names the fact 'beschikking'; a fact name came with schema v0.8.18"),
            "{err}"
        );
    }

    /// A projection plays one aggregate per record (`per`, schema v0.8.17)
    /// or the records of one key, not both, and answers no question of its
    /// own.
    #[test]
    fn a_projection_per_record_answers_no_question() {
        let state = "        state:\n          - {name: a, type: boolean}\n        steps:\n          - {record: wet#1, actions: [{output: a, value: $record.v}]}";
        let per = law_with_projection(
            "REDUCTIE",
            &format!("        per: wet#1#BESCHIKKING\n{state}"),
        );
        let without_execution = |law: String| {
            let i = law.find("      execution:\n").unwrap();
            law[..i].to_string()
        };
        LawExecutionService::new()
            .load_law(&without_execution(per.clone()))
            .unwrap();
        for (law, why) in [
            (
                per.clone(),
                "has a projection per wet#1#BESCHIKKING and an execution; it answers no question of its own",
            ),
            (
                without_execution(per.replace("        per:", "        key: x\n        per:")),
                "has a projection with a key and per wet#1#BESCHIKKING",
            ),
            (
                without_execution(
                    per.replace("{name: a, type: boolean}", "{name: id, type: string}")
                        .replace("value: $record.v}", "value: $record.w}")
                        .replace("output: a,", "output: id,"),
                ),
                "has a projection per wet#1#BESCHIKKING with a state property 'id'; a row of its aggregates holds the id of its root under that name",
            ),
            (
                without_execution(
                    per.replace("per: wet#1#BESCHIKKING", "per: 'wet#1#Beschikking'"),
                ),
                "'wet#1#Beschikking' is not <regulation>#<article>, optionally with #<KIND> or #<fact>",
            ),
        ] {
            let err = LawExecutionService::new().load_law(&law).expect_err(why);
            assert!(err.to_string().contains(why), "{why}: {err}");
        }
    }

    /// Since schema v0.8.17 a step passes no parameter of the question and a
    /// projection plays one aggregate per record (`per`), not the records of
    /// one `key`. A file under v0.8.16 or earlier keeps both; a file that names no
    /// version is held to the newest.
    #[test]
    fn since_v0_8_17_a_projection_has_per_and_its_steps_ask_no_question() {
        const V0_8_14: &str = "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.14/schema/v0.8.14/schema.json\n";
        const V0_8_17: &str = "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.17/schema/v0.8.17/schema.json\n";
        let projection = "        key: peildatum\n        state:\n          - {name: a, type: boolean}\n        steps:\n          - {record: wet#1, input: [{name: x, type: boolean, source: {regulation: wet, output: o, parameters: {p: $peildatum}}}], actions: [{output: a, value: $x}]}";
        let keyed = law_with_projection("REDUCTIE", projection).replace(
            "      execution:\n",
            "      execution:\n        parameters:\n          - {name: peildatum, type: date}\n",
        );
        LawExecutionService::new().load_law(&keyed).unwrap();
        let without_execution = |law: &str| {
            let i = law.find("      execution:\n").unwrap();
            law[..i].to_string()
        };
        let per =
            without_execution(&keyed.replace("        key: peildatum\n", "        per: wet#1\n"));
        for (law, why) in [
            (
                keyed.replace(V0_8_14, V0_8_17),
                "plays the records of one 'peildatum' (key); since schema v0.8.17 a projection plays one aggregate per record (per)",
            ),
            (
                keyed.replace(V0_8_14, ""),
                "plays the records of one 'peildatum' (key)",
            ),
            (
                keyed
                    .replace(V0_8_14, V0_8_17)
                    .replace("        key: peildatum\n", ""),
                "has a projection without per; since schema v0.8.17 a projection plays one aggregate per record",
            ),
            (
                per.replace(V0_8_14, V0_8_17),
                "has input 'x' that passes 'p' as '$peildatum'; a parameter of a step is $record.<field> or $state.<property>, and since schema v0.8.17 no parameter of the question",
            ),
            (
                per.replace(V0_8_14, ""),
                "and since schema v0.8.17 no parameter of the question",
            ),
        ] {
            let err = LawExecutionService::new().load_law(&law).expect_err(why);
            assert!(err.to_string().contains(why), "{why}: {err}");
        }
    }

    /// An input that reads the aggregates of a reduction stands alone, in a
    /// REDUCTIE, and picks its roots by parameters of its article.
    #[test]
    fn the_aggregates_are_read_alone_in_a_reduction() {
        let reader = |layer: &str, source: &str| {
            format!(
                r#"
$id: lezer
regulatory_layer: {layer}
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        parameters: [{{name: wie, type: string}}]
        input:
          - {{name: rijen, type: array, source: {source}}}
        output: [{{name: n, type: number}}]
        actions:
          - {{output: n, value: 0}}
"#
            )
        };
        LawExecutionService::new()
            .load_law(&reader(
                "REDUCTIE",
                "{projections: per_besluit#1, where: {aanvrager: $wie}}",
            ))
            .unwrap();
        LawExecutionService::new()
            .load_law(&reader("REDUCTIE", "{projections: per_besluit#1}"))
            .unwrap();
        for (layer, source, why) in [
            (
                "WET",
                "{projections: per_besluit#1}",
                "input 'rijen' reads the aggregates of per_besluit#1; only a REDUCTIE reads a chronicle",
            ),
            (
                "REDUCTIE",
                "{projections: per_besluit#1, regulation: wet, output: o}",
                "input 'rijen' reads the aggregates of per_besluit#1, which no regulation can stand beside",
            ),
            (
                "REDUCTIE",
                "{projections: per_besluit#1, decisions: 'wet#1'}",
                "input 'rijen' reads the aggregates of per_besluit#1, which no decisions can stand beside",
            ),
            (
                "REDUCTIE",
                "{projections: per_besluit#1, where: {aanvrager: $niemand}}",
                "input 'rijen' picks the aggregates of per_besluit#1 where 'aanvrager' is $niemand, which is no $-reference to a parameter of the article",
            ),
            (
                "REDUCTIE",
                "{projections: per_besluit#1, where: {aanvrager: wie}}",
                "where 'aanvrager' is wie, which is no $-reference",
            ),
            (
                "REDUCTIE",
                "{regulation: wet, output: o, where: {aanvrager: $wie}}",
                "input 'rijen' has where without projections",
            ),
        ] {
            let err = LawExecutionService::new()
                .load_law(&reader(layer, source))
                .expect_err(why);
            assert!(err.to_string().contains(why), "{why}: {err}");
        }
    }

    /// From schema v0.8.17 a reduction reads the aggregates of decisions,
    /// not the decisions themselves; a reduction on v0.8.16 or earlier still
    /// reads them (`source.decisions`, schema v0.8.2).
    #[test]
    fn since_v0_8_17_a_reduction_reads_no_decisions() {
        let reduction = |version: &str| {
            let schema = if version.is_empty() {
                String::new()
            } else {
                format!(
                    "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json\n"
                )
            };
            format!(
                r#"
{schema}$id: lezer
regulatory_layer: REDUCTIE
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        input:
          - {{name: rijen, type: array, source: {{decisions: 'wet#1'}}}}
        output: [{{name: n, type: number}}]
        actions:
          - {{output: n, value: 0}}
"#
            )
        };
        LawExecutionService::new()
            .load_law(&reduction("v0.8.16"))
            .unwrap();
        let why = "input 'rijen' reads the decisions taken under wet#1; since schema v0.8.17 a REDUCTIE reads the aggregates of the decisions (source.projections), not the decisions themselves (source.decisions)";
        for version in ["v0.8.17", ""] {
            let err = LawExecutionService::new()
                .load_law(&reduction(version))
                .expect_err(why);
            assert!(err.to_string().contains(why), "{version}: {err}");
        }
    }

    /// The `$schema` line for `version`, or none, which counts as the latest.
    fn schema_line(version: &str) -> String {
        if version.is_empty() {
            String::new()
        } else {
            format!(
                "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json\n"
            )
        }
    }

    /// From schema v0.8.19 a reduction reads the aggregates of recorded
    /// facts, not the facts themselves (`source.facts`).
    #[test]
    fn since_v0_8_19_a_reduction_reads_no_facts() {
        let reduction = |version: &str| {
            let schema = schema_line(version);
            format!(
                r#"
{schema}$id: lezer
regulatory_layer: REDUCTIE
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        input:
          - {{name: rijen, type: array, source: {{facts: 'wet#1#feit'}}}}
        output: [{{name: n, type: number}}]
        actions:
          - {{output: n, value: 0}}
"#
            )
        };
        LawExecutionService::new()
            .load_law(&reduction("v0.8.18"))
            .unwrap();
        let why = "input 'rijen' reads the recorded facts wet#1#feit; since schema v0.8.19 a REDUCTIE reads the aggregates of the facts (source.projections), not the facts themselves (source.facts)";
        for version in ["v0.8.19", ""] {
            let err = LawExecutionService::new()
                .load_law(&reduction(version))
                .expect_err(why);
            assert!(err.to_string().contains(why), "{version}: {err}");
        }
    }

    /// From schema v0.8.19 a reduction is an aggregate (a projection) or a
    /// read model, whose every article with an execution reads aggregates
    /// (`source.projections`). An article without an execution is neither
    /// and is no reason to refuse.
    #[test]
    fn since_v0_8_19_a_reduction_is_an_aggregate_or_a_read_model() {
        let reduction = |version: &str, input: &str| {
            let schema = schema_line(version);
            format!(
                r#"
{schema}$id: lezer
regulatory_layer: REDUCTIE
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Alleen tekst.
  - number: '2'
    text: t
    machine_readable:
      execution:
        parameters: [{{name: wie, type: string}}]
        input:
{input}        output: [{{name: n, type: number}}]
        actions:
          - {{output: n, value: 0}}
"#
            )
        };
        let call = "          - {name: x, type: number, source: {regulation: wet, output: x}}\n";
        let read = "          - {name: rijen, type: array, source: {projections: aggregaat#1, where: {wie: $wie}}}\n";
        let load = |law: String| LawExecutionService::new().load_law(&law);
        // Up to v0.8.18 a reduction may only call other rulework.
        load(reduction("v0.8.18", call)).unwrap();
        // A read model may call other rulework beside the aggregates it reads.
        load(reduction("v0.8.19", &format!("{call}{read}"))).unwrap();
        load(reduction("", read)).unwrap();
        let why = "article 2: reads no aggregates (source.projections) and plays none (projection); since schema v0.8.19 a REDUCTIE is an aggregate or a read model over one";
        for version in ["v0.8.19", ""] {
            let err = load(reduction(version, call)).expect_err(why);
            assert!(err.to_string().contains(why), "{version}: {err}");
        }
        // Another layer is not held to it.
        load(
            reduction("v0.8.19", call)
                .replace("REDUCTIE", "UITVOERINGSBELEID")
                .replace(
                    "$id: lezer",
                    "$id: lezer\ncompetent_authority: {name: Iemand}",
                ),
        )
        .unwrap();
    }

    /// An answer reads `$state.<property>` of a property its state declares;
    /// a misspelt property, the state as a whole, or `$state` in an article
    /// without a projection fails to load (schema v0.8.14).
    #[test]
    fn an_answer_reads_only_declared_state() {
        let state = "        state:\n          - {name: a, type: boolean}\n        steps: []";
        let load = |law: String| LawExecutionService::new().load_law(&law);
        // A declared property, also inside a condition.
        load(law_with_projection("REDUCTIE", state).replace(
            "            value: $state.a\n",
            "            value: {operation: AND, conditions: [$state.a, true]}\n",
        ))
        .unwrap();
        for (law, why) in [
            (
                law_with_projection("REDUCTIE", state).replace("$state.a", "$state.b"),
                "reads $state.b, which is no property of its state: a",
            ),
            (
                law_with_projection("REDUCTIE", state).replace(
                    "            value: $state.a\n",
                    "            value: {operation: NOT, value: $state.vergunnig}\n",
                ),
                "reads $state.vergunnig, which is no property of its state: a",
            ),
            (
                law_with_projection("REDUCTIE", state).replace("$state.a", "$state"),
                "reads $state as a whole; name a property of its state: a",
            ),
            (
                law_with_projection("REDUCTIE", state).replace(
                    "      execution:\n",
                    "      execution:\n        input:\n          - {name: i, type: boolean, source: {regulation: elders, output: o, parameters: {p: $state.c}}}\n",
                ),
                "reads $state.c, which is no property of its state: a",
            ),
            (
                law_with_projection("REDUCTIE", state)
                    .replace("      projection:\n", "")
                    .replace(state, ""),
                "reads $state.a, but only a projection gives a state, and it has none",
            ),
            (
                law_with_projection("WET", state)
                    .replace("      projection:\n", "")
                    .replace(state, ""),
                "reads $state.a, but only a projection gives a state, and it has none",
            ),
        ] {
            let err = load(law).expect_err(why);
            assert!(err.to_string().contains(why), "{why}: {err}");
        }
        // Without a projection, an article may read a `state` it declares:
        // a parameter, an input or an output of that name.
        let without = law_with_projection("WET", state)
            .replace("      projection:\n", "")
            .replace(state, "");
        for declares in [
            "      execution:\n        parameters:\n          - {name: state, type: object}\n",
            "      execution:\n        input:\n          - {name: state, type: object, source: {regulation: elders, output: o}}\n",
        ] {
            load(without.replace("      execution:\n", declares)).unwrap();
        }
        load(
            without
                .replace(
                    "        output:\n",
                    "        output:\n          - name: state\n            type: object\n",
                )
                .replace(
                    "        actions:\n",
                    "        actions:\n          - output: state\n            value: {a: true}\n",
                ),
        )
        .unwrap();
    }

    /// Not an Unknown: a sentinel without a usable `missing` list stays a
    /// plain object, and a law may write whatever objects it likes.
    const MALFORMED_SENTINEL: &str = r#"
$id: obj
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: t
    machine_readable:
      execution:
        output:
          - name: x
            type: object
        actions:
          - output: x
            value: {"__unknown": true, "missing": []}
"#;

    #[test]
    fn a_law_cannot_write_an_unknown_literal() {
        for (yaml, where_) in [
            (
                LITERAL_IN_ACTION,
                "article 1 writes an unknown value as a literal (action for output 'x')",
            ),
            (
                LITERAL_IN_DEFINITION,
                "article 2 writes an unknown value as a literal (definition 'GRENS')",
            ),
            (
                LITERAL_DEEP_IN_IF,
                "article 3 writes an unknown value as a literal (action for output 'x')",
            ),
        ] {
            let mut service = LawExecutionService::new();
            let err = service
                .load_law(yaml)
                .expect_err("a law with an Unknown literal must not load");
            let message = err.to_string();
            assert!(
                matches!(err, EngineError::LoadCheck { .. }) && message.contains(where_),
                "got {err:?}"
            );
            assert!(message.contains("RFC-036"), "got {message}");
        }
    }

    /// The recursion has to look at every operand of an operation, not at some
    /// of them: a law that hides an Unknown in one position is as invalid as
    /// one that writes it in all of them. So each position is walked alone,
    /// with the others holding ordinary values.
    #[test]
    fn an_unknown_in_any_single_operand_of_in_is_found() {
        for (case, yaml) in [
            (
                "subject only",
                law_with_in(SENTINEL, Some("'a'"), Some("'b'")),
            ),
            (
                "value only",
                law_with_in("'a'", Some(SENTINEL), Some("'b'")),
            ),
            (
                "values only",
                law_with_in("'a'", Some("'b'"), Some(SENTINEL)),
            ),
            // The optional operands are absent one at a time as well: an
            // operand that is not there must not mask the one that is.
            ("subject, no value", law_with_in(SENTINEL, None, None)),
            ("value, no values", law_with_in("'a'", Some(SENTINEL), None)),
            ("values, no value", law_with_in("'a'", None, Some(SENTINEL))),
        ] {
            assert_rejected(&yaml, case);
        }
    }

    /// Same for DATE_ADD, whose date sits next to four optional parts.
    #[test]
    fn an_unknown_in_any_single_operand_of_date_add_is_found() {
        for (case, yaml) in [
            ("date only", law_with_date_add(SENTINEL, "years", "1")),
            (
                "years only",
                law_with_date_add("'2025-01-01'", "years", SENTINEL),
            ),
            (
                "months only",
                law_with_date_add("'2025-01-01'", "months", SENTINEL),
            ),
            (
                "weeks only",
                law_with_date_add("'2025-01-01'", "weeks", SENTINEL),
            ),
            (
                "days only",
                law_with_date_add("'2025-01-01'", "days", SENTINEL),
            ),
        ] {
            assert_rejected(&yaml, case);
        }
    }

    #[test]
    fn a_malformed_sentinel_is_an_ordinary_object_and_loads() {
        let mut service = LawExecutionService::new();
        service.load_law(MALFORMED_SENTINEL).unwrap();
        let result = service
            .evaluate_law_output("obj", "x", Default::default(), "2025-01-01")
            .unwrap();
        assert!(matches!(result.outputs.get("x"), Some(Value::Object(_))));
    }

    // A hook reads its host by name (RFC-007). The fixtures: a general
    // procedure law whose hook on every BESCHIKKING sets the last day for
    // the decision, the host's own last day when it gives one and eight
    // weeks after receipt otherwise; and a special law whose decision
    // gives its own last day.

    /// The general procedure law: one `post_actions` hook on a BESCHIKKING
    /// with a deliberate fallback, and an article producing the suspension
    /// that the hook reads from its own law.
    const PROCEDURE_LAW: &str = r#"
$id: fictieve_procedurewet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: De beslistermijn.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            legal_character: BESCHIKKING
            stage: BESLUIT
      execution:
        parameters:
          - name: datum_ontvangst
            type: date
            required: false
            nullable: true
          - name: uiterste_beslisdag
            type: date
            required: false
            nullable: true
        input:
          - name: dagen_opgeschort
            type: number
            source:
              output: dagen_opgeschort
        output:
          - name: beslistermijn_einddatum
            type: date
            nullable: true
        actions:
          - output: beslistermijn_einddatum
            value:
              operation: IF
              cases:
                - when:
                    operation: NOT
                    value:
                      operation: EQUALS
                      subject: $uiterste_beslisdag
                      value: null
                  then:
                    operation: DATE_ADD
                    date: $uiterste_beslisdag
                    days: $dagen_opgeschort
                - when:
                    operation: EQUALS
                    subject: $datum_ontvangst
                    value: null
                  then: null
              default:
                operation: DATE_ADD
                date:
                  operation: DATE_ADD
                  date: $datum_ontvangst
                  weeks: 8
                days: $dagen_opgeschort
  - number: '2'
    text: De opschorting.
    machine_readable:
      execution:
        output:
          - name: dagen_opgeschort
            type: number
        actions:
          - output: dagen_opgeschort
            value: 0
"#;

    /// A special law whose decision gives its own last day as `deadline`.
    fn special_law(deadline: &str) -> String {
        format!(
            r#"
$id: fictieve_subsidiewet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Het bestuursorgaan beslist voor 1 juli.
    machine_readable:
      execution:
        produces:
          legal_character: BESCHIKKING
          decision_type: TOEKENNING
        parameters:
          - name: datum_ontvangst
            type: date
        output:
          - name: {deadline}
            type: date
        actions:
          - output: {deadline}
            value: '2025-06-30'
"#
        )
    }

    fn service_with(laws: &[&str]) -> LawExecutionService {
        let mut service = LawExecutionService::new();
        for law in laws {
            service.load_law(law).unwrap();
        }
        service
    }

    /// A `pre_actions` hook runs before its host's actions: a parameter
    /// named after an output of the host never reaches it.
    #[test]
    fn a_pre_actions_hook_that_reads_an_output_of_its_host_is_reported() {
        let pre = PROCEDURE_LAW.replace("hook_point: post_actions", "hook_point: pre_actions");
        let host = special_law("uiterste_beslisdag");
        let warnings = service_with(&[&pre, &host]).hook_coupling_warnings();
        assert_eq!(warnings.len(), 1, "{warnings:#?}");
        assert!(
            warnings[0].message.contains("pre_actions hook runs before")
                && warnings[0].message.contains("(pre_actions on BESCHIKKING)"),
            "{}",
            warnings[0]
        );
    }

    /// `source.output` without `source.regulation` reads the hook's own
    /// law, not its host. An input that does so for an output only the
    /// host has is reported, naming the host; one for an output of its own
    /// law (`dagen_opgeschort` above) is not.
    #[test]
    fn a_hook_input_that_looks_for_its_host_in_its_own_law_is_reported() {
        let reads_host = PROCEDURE_LAW.replace(
            "          - name: dagen_opgeschort\n            type: number\n            source:\n              output: dagen_opgeschort",
            "          - name: dagen_opgeschort\n            type: number\n            source:\n              output: dagen_opgeschort\n          - name: einddag_gastheer\n            type: date\n            nullable: true\n            source:\n              output: uiterste_beslisdag",
        );
        assert_ne!(reads_host, PROCEDURE_LAW);
        let host = special_law("uiterste_beslisdag");
        let warnings = service_with(&[&reads_host, &host]).hook_coupling_warnings();
        assert_eq!(warnings.len(), 2, "{warnings:#?}");
        assert_eq!(warnings[0].host, None);
        assert!(
            warnings[0].message.contains("input 'einddag_gastheer'"),
            "{}",
            warnings[0]
        );
        assert_eq!(
            warnings[1].host,
            Some(("fictieve_subsidiewet".to_string(), "1".to_string()))
        );
        assert!(
            warnings[1]
                .message
                .contains("host fictieve_subsidiewet article 1, which offers it"),
            "{}",
            warnings[1]
        );
    }

    /// A filling that names a host (`implements.host`) the hook never
    /// reaches is reported: an article the host law lacks, and one the hook
    /// does not fire on. A host it fires on is not.
    #[test]
    fn a_filling_for_a_host_the_hook_never_reaches_is_reported() {
        let hook_law = PROCEDURE_LAW.replace(
            "      execution:\n        parameters:\n          - name: datum_ontvangst",
            "      open_terms:\n        - id: weken\n          type: number\n          required: false\n          default:\n            actions:\n              - output: weken\n                value: 8\n      execution:\n        parameters:\n          - name: datum_ontvangst",
        );
        assert_ne!(hook_law, PROCEDURE_LAW);
        let filling = |article: &str| {
            format!(
                r#"
$id: fictieve_regeling
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: De termijn is zes weken.
    machine_readable:
      implements:
        - law: fictieve_procedurewet
          article: '1'
          open_term: weken
          host:
            law: fictieve_subsidiewet
            article: '{article}'
      execution:
        output:
          - name: weken
            type: number
        actions:
          - output: weken
            value: 6
"#
            )
        };
        let host = special_law("uiterste_beslisdag");
        let reached = service_with(&[&hook_law, &host, &filling("1")]);
        assert_eq!(reached.hook_coupling_warnings(), vec![]);
        let missing = service_with(&[&hook_law, &host, &filling("9")]);
        let warnings = missing.hook_coupling_warnings();
        assert_eq!(warnings.len(), 1, "{warnings:#?}");
        assert!(
            warnings[0].message.contains("does not have"),
            "{}",
            warnings[0]
        );
        // Article 2 of the procedure law gives no decision: the hook never
        // fires on it.
        let not_reached = filling("1").replace(
            "law: fictieve_subsidiewet\n            article: '1'",
            "law: fictieve_procedurewet\n            article: '2'",
        );
        let warnings = service_with(&[&hook_law, &host, &not_reached]).hook_coupling_warnings();
        assert_eq!(warnings.len(), 1, "{warnings:#?}");
        assert!(
            warnings[0].message.contains("never fires as a hook"),
            "{}",
            warnings[0]
        );
    }

    /// A required fact with `when` (schema v0.8.26) on an article that
    /// fires as a hook names a boolean output; the loader refuses one that
    /// does not, one before v0.8.26 and one without a hook.
    #[test]
    fn a_required_fact_when_names_a_boolean_output() {
        let law = |when: &str, version: &str| {
            format!(
                r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: fictieve_vereistewet
regulatory_layer: WET
publication_date: '2026-01-01'
articles:
  - number: '1'
    text: Artikel 1.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {{submission: AANVRAAG}}
      requires:
        - {{fact: gevraagd, parameters: [dag], when: '{when}'}}
      execution:
        parameters:
          - {{name: dag, type: date}}
        output:
          - {{name: vragen, type: boolean}}
          - {{name: aantal, type: number}}
        actions:
          - {{output: vragen, value: true}}
          - {{output: aantal, value: 1}}
"#
            )
        };
        let load =
            |yaml: String| <ArticleBasedLaw as crate::article::LawLoad>::from_yaml_str(&yaml);
        load(law("$vragen", "v0.8.26")).unwrap();
        for (when, version, says) in [
            ("$vragen", "v0.8.25", "schema v0.8.26"),
            ("$aantal", "v0.8.26", "no boolean output"),
            ("$onbekend", "v0.8.26", "no boolean output"),
        ] {
            let e = load(law(when, version)).unwrap_err().to_string();
            assert!(e.contains(says), "{when} on {version}: {e}");
        }
        let without_hook = law("$vragen", "v0.8.26").replace(
            "      hooks:\n        - hook_point: post_actions\n          applies_to: {submission: AANVRAAG}\n",
            "",
        );
        let e = load(without_hook).unwrap_err().to_string();
        assert!(e.contains("fires as no hook"), "{e}");
        let without_fact = law("$vragen", "v0.8.26").replace(
            "{fact: gevraagd, parameters: [dag], when: '$vragen'}",
            "{article: '2', when: '$vragen'}",
        );
        let e = load(without_fact).unwrap_err().to_string();
        assert!(e.contains("names no fact"), "{e}");
    }

    /// The regulation that declares a fact another article requires by
    /// reference (schema v0.8.27): article 3 says what the examination holds
    /// and who carries it out.
    const DECLARING_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.27/schema/v0.8.27/schema.json
$id: fictieve_onderzoeksregeling
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '3'
    text: Het onderzoek wordt verricht door de onderzoeksdienst.
    machine_readable:
      requires:
        - fact: onderzoek_verricht
          parameters: [bsn, datum_onderzoek]
          competent_authority: {name: onderzoeksdienst, type: CATEGORY}
      execution:
        parameters:
          - {name: bsn, type: string}
          - {name: datum_onderzoek, type: date}
"#;

    /// A policy article that fires on an application and requires `entries`,
    /// under schema `version`.
    fn requiring_law(entries: &str, version: &str) -> String {
        format!(
            r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: fictief_kaartbeleid
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/kaartbeleid
articles:
  - number: '9'
    text: Komt een aanvraag binnen, dan vraagt het college om onderzoek.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {{submission: AANVRAAG}}
      requires:
{entries}
      execution:
        parameters:
          - {{name: dag, type: date}}
        output:
          - {{name: vragen, type: boolean}}
        actions:
          - {{output: vragen, value: true}}
"#
        )
    }

    const REFERENCE: &str =
        "        - {fact: 'fictieve_onderzoeksregeling#3#onderzoek_verricht', when: $vragen}";

    /// Load `yaml` alone, with every check a load runs.
    fn load(yaml: &str) -> Result<String> {
        LawExecutionService::new().load_law(yaml)
    }

    /// A requirement by reference (schema v0.8.27) says when the fact is
    /// required and nothing else: what it holds, who establishes it and its
    /// effects come from the declaration.
    #[test]
    fn a_fact_required_by_reference_says_only_when() {
        load(&requiring_law(REFERENCE, "v0.8.27")).unwrap();
        for (entry, says) in [
            (
                "        - {fact: 'fictieve_onderzoeksregeling#3#onderzoek_verricht', when: $vragen, parameters: [dag]}",
                "gives it `parameters`",
            ),
            (
                "        - {fact: 'fictieve_onderzoeksregeling#3#onderzoek_verricht', when: $vragen, competent_authority: {name: college, type: CATEGORY}}",
                "gives it `competent_authority`",
            ),
            (
                "        - {fact: 'fictieve_onderzoeksregeling#3#onderzoek_verricht', when: $vragen, effects: [{revokes: refers_to}]}",
                "gives it `effects`",
            ),
            (
                "        - {fact: 'fictieve_onderzoeksregeling#3#onderzoek_verricht'}",
                "has no `when`",
            ),
        ] {
            let e = load(&requiring_law(entry, "v0.8.27"))
                .unwrap_err()
                .to_string();
            assert!(e.contains(says), "{entry}: {e}");
        }
        let e = load(&requiring_law(REFERENCE, "v0.8.26"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("schema v0.8.27"), "{e}");
    }

    /// The loader resolves a reference against the declaring regulation as
    /// far as it is loaded: one that names a fact the article does not
    /// declare is refused, and the declaring regulation loads in any order.
    #[test]
    fn a_fact_required_by_reference_is_declared_where_it_points() {
        let both = service_with(&[DECLARING_LAW, &requiring_law(REFERENCE, "v0.8.27")]);
        assert_eq!(both.law_count(), 2);
        // The declaring regulation after the one that requires its fact.
        let after = service_with(&[&requiring_law(REFERENCE, "v0.8.27"), DECLARING_LAW]);
        assert_eq!(after.law_count(), 2);

        for (wrong, says) in [
            (
                REFERENCE.replace("#onderzoek_verricht", "#onderzoek_gedaan"),
                "does not declare",
            ),
            (REFERENCE.replace("#3#", "#4#"), "does not declare"),
        ] {
            let mut service = service_with(&[DECLARING_LAW]);
            let e = service
                .load_law(&requiring_law(&wrong, "v0.8.27"))
                .unwrap_err()
                .to_string();
            assert!(e.contains(says), "{wrong}: {e}");
        }
    }

    /// A reference to a fact of the law itself needs no other law to be
    /// refused; one to another regulation waits for that regulation.
    #[test]
    fn a_reference_to_an_undeclared_fact_of_the_law_itself_is_refused_alone() {
        let refusals = |yaml: &str| {
            let law = ArticleBasedLaw::from_yaml_str(yaml).unwrap();
            load_refusals(&law)
                .iter()
                .map(|refusal| refusal.to_string())
                .collect::<Vec<_>>()
        };
        let elsewhere = requiring_law(REFERENCE, "v0.8.27");
        let id = ArticleBasedLaw::from_yaml_str(&elsewhere).unwrap().id;
        let own = elsewhere.replace("fictieve_onderzoeksregeling#3#", &format!("{id}#3#"));

        assert_eq!(refusals(&elsewhere), Vec::<String>::new());
        let refused = refusals(&own);
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].contains("does not declare"), "{refused:?}");
    }

    /// `after` (schema v0.8.27) names another fact of the article that is
    /// required `when`; the loader refuses an unknown name, the fact itself,
    /// a fact without `when`, an `after` without `when`, and a cycle.
    #[test]
    fn a_fact_required_after_another_names_it() {
        let ordered = "        - {fact: besteld, parameters: [dag], when: $vragen}\n        - {fact: uitgereikt, parameters: [dag], when: $vragen, after: besteld}";
        load(&requiring_law(ordered, "v0.8.27")).unwrap();
        let after_reference = format!(
            "{REFERENCE}\n        - {{fact: uitgereikt, parameters: [dag], when: $vragen, after: 'fictieve_onderzoeksregeling#3#onderzoek_verricht'}}"
        );
        load(&requiring_law(&after_reference, "v0.8.27")).unwrap();
        for (entries, says) in [
            (
                ordered.replace("after: besteld", "after: verzonden"),
                "no other fact the article requires with `when`",
            ),
            (
                ordered.replace("after: besteld", "after: uitgereikt"),
                "no other fact the article requires with `when`",
            ),
            (
                ordered.replace(
                    "{fact: besteld, parameters: [dag], when: $vragen}",
                    "{fact: besteld, parameters: [dag]}",
                ),
                "no other fact the article requires with `when`",
            ),
            (
                ordered.replace(
                    "uitgereikt, parameters: [dag], when: $vragen,",
                    "uitgereikt, parameters: [dag],",
                ),
                "has no `when`",
            ),
            (
                ordered.replace(
                    "{fact: besteld, parameters: [dag], when: $vragen}",
                    "{fact: besteld, parameters: [dag], when: $vragen, after: uitgereikt}",
                ),
                "cycle",
            ),
        ] {
            let e = load(&requiring_law(&entries, "v0.8.27"))
                .unwrap_err()
                .to_string();
            assert!(e.contains(says), "{entries}: {e}");
        }
        let e = load(&requiring_law(ordered, "v0.8.26"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("schema v0.8.27"), "{e}");

        // A chain that runs into a cycle names a fact in the cycle.
        let chain = "        - {fact: a, parameters: [dag], when: $vragen, after: b}\n        - {fact: b, parameters: [dag], when: $vragen, after: c}\n        - {fact: c, parameters: [dag], when: $vragen, after: b}";
        let e = load(&requiring_law(chain, "v0.8.27"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("cycle") && !e.contains("'a'"), "{e}");
        let without_fact = "        - {article: '2', after: besteld}";
        let e = load(&requiring_law(without_fact, "v0.8.27"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("names no fact"), "{e}");
        let malformed = "        - {fact: 'regeling#3 lid 2#onderzoek', when: $vragen}";
        let e = load(&requiring_law(malformed, "v0.8.27"))
            .unwrap_err()
            .to_string();
        assert!(e.contains("neither a name nor a reference"), "{e}");
    }

    /// A hook narrowed by `applies_to.basis` applies, for the coupling
    /// check, to the decision of that article only.
    #[test]
    fn the_coupling_check_reads_a_hook_basis() {
        let law = <ArticleBasedLaw as crate::article::LawLoad>::from_yaml_str(
            r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.25/schema/v0.8.25/schema.json
$id: fictieve_basiswet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Artikel 1.
    machine_readable:
      hooks:
        - hook_point: pre_actions
          applies_to: {legal_character: BESCHIKKING, basis: 'fictieve_basiswet#3'}
  - number: '2'
    text: Artikel 2.
    machine_readable:
      execution:
        produces: {legal_character: BESCHIKKING}
  - number: '3'
    text: Artikel 3.
    machine_readable:
      execution:
        produces: {legal_character: BESCHIKKING}
"#,
        )
        .unwrap();
        let hook = &law.articles[0].get_hooks().unwrap()[0];
        assert!(!hook_applies_to(hook, &law.id, &law, &law.articles[1]));
        assert!(hook_applies_to(hook, &law.id, &law, &law.articles[2]));
    }

    /// A hook on an act (RFC-062) applies to an article that establishes a
    /// submission of that kind, or whose decision's procedure may perform
    /// it; a hook on a decision act only to a decision it is narrowed to.
    #[test]
    fn a_hook_on_an_act_applies_to_the_articles_that_may_perform_it() {
        let law = <ArticleBasedLaw as crate::article::LawLoad>::from_yaml_str(
            r#"
$id: fictieve_handelingenwet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Artikel 1.
    machine_readable:
      hooks:
        - hook_point: pre_actions
          applies_to: {kind: AANVRAAG}
        - hook_point: pre_actions
          applies_to: {kind: BEKENDMAKING, refers_to: {kind: BESLUIT, variant: TOEKENNING}}
  - number: '2'
    text: Artikel 2.
    machine_readable:
      execution:
        produces:
          - {type: AANVRAAG}
  - number: '3'
    text: Artikel 3.
    machine_readable:
      execution:
        produces: {legal_character: BESCHIKKING, variant: TOEKENNING}
  - number: '4'
    text: Artikel 4.
    machine_readable:
      execution:
        produces: {legal_character: BESCHIKKING, variant: AFWIJZING}
"#,
        )
        .unwrap();
        let hooks = law.articles[0].get_hooks().unwrap();
        let (aanvraag, bekendmaking) = (&hooks[0], &hooks[1]);
        let [_, only_application, granting, refusal] = &law.articles[..] else {
            panic!("four articles");
        };
        assert!(hook_applies_to(aanvraag, &law.id, &law, only_application));
        assert!(hook_applies_to(aanvraag, &law.id, &law, granting));
        assert!(!hook_applies_to(
            bekendmaking,
            &law.id,
            &law,
            only_application
        ));
        assert!(hook_applies_to(bekendmaking, &law.id, &law, granting));
        assert!(!hook_applies_to(bekendmaking, &law.id, &law, refusal));
    }

    /// The helpers of the coupling check: which submission a hook on a
    /// submission fires on, and what a host hands a hook after its actions,
    /// the outputs of the pre_actions hooks that fire on it included.
    #[test]
    fn the_coupling_helpers_match_submissions_and_pre_actions_outputs() {
        let law = <ArticleBasedLaw as crate::article::LawLoad>::from_yaml_str(
            r#"
$id: fictieve_indieningswet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Artikel 1.
    machine_readable:
      hooks:
        - hook_point: pre_actions
          applies_to: {submission: AANVRAAG}
  - number: '2'
    text: Artikel 2.
    machine_readable:
      execution:
        produces:
          submission: {kind: AANVRAAG}
  - number: '3'
    text: Artikel 3.
    machine_readable:
      execution:
        produces:
          submission: {kind: BEZWAAR}
"#,
        )
        .unwrap();
        let hook = &law.articles[0].get_hooks().unwrap()[0];
        assert!(hook_applies_to(hook, &law.id, &law, &law.articles[1]));
        assert!(!hook_applies_to(hook, &law.id, &law, &law.articles[2]));

        let hooks = <ArticleBasedLaw as crate::article::LawLoad>::from_yaml_str(
            r#"
$id: fictieve_haakwet
regulatory_layer: WET
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Artikel 1.
    machine_readable:
      hooks:
        - {hook_point: pre_actions, applies_to: {legal_character: BESCHIKKING}}
      execution:
        output: [{name: voor_vuurt, type: date}]
        actions: [{output: voor_vuurt, value: '2025-01-01'}]
  - number: '2'
    text: Artikel 2.
    machine_readable:
      hooks:
        - hook_point: pre_actions
          applies_to: {legal_character: BESCHIKKING, decision_type: AFWIJZING}
      execution:
        output: [{name: voor_vuurt_niet, type: date}]
        actions: [{output: voor_vuurt_niet, value: '2025-01-01'}]
  - number: '3'
    text: Artikel 3.
    machine_readable:
      hooks:
        - {hook_point: post_actions, applies_to: {legal_character: BESCHIKKING}}
      execution:
        output: [{name: na, type: date}]
        actions: [{output: na, value: '2025-01-01'}]
  - number: '4'
    text: Artikel 4.
    machine_readable:
      execution:
        produces: {legal_character: BESCHIKKING, decision_type: TOEKENNING}
        parameters: [{name: datum, type: date}]
        output: [{name: verleend, type: boolean}]
        actions: [{output: verleend, value: true}]
"#,
        )
        .unwrap();
        let laws = [&hooks];
        let set = CouplingSet::new(&laws);
        let host = &hooks.articles[3];
        let offered = |post| {
            let mut names = set.offered_to(&hooks, host, post);
            names.sort_unstable();
            names
        };
        assert_eq!(offered(false), ["datum"]);
        assert_eq!(offered(true), ["datum", "verleend", "voor_vuurt"]);
    }
}
