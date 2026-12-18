//! Hooks fire on acts (RFC-062).
//!
//! When a stage performs an act of kind K in the run of article X, every hook
//! whose `applies_to.act` is K fires, if its narrowings match: `basis` names
//! X, and `legal_character` and `variant` match the decision the act concerns.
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
use crate::resolver::names_or_absent;
use crate::types::Value;
use regelrecht_law_model::ArticleRoles;
use std::collections::BTreeMap;

/// The stage a hook on a decision fires at when its filter names none, before
/// schema v0.10.0 (RFC-008), and the stage a run outside a procedure stands
/// at.
pub(crate) const DEFAULT_STAGE: &str = "BESLUIT";

/// The act a stage named `name` performs in a procedure whose stages name no
/// act, written before schema v0.10.0 (RFC-062, Migration): BESLUIT and
/// UITSPRAAK perform the decision, of kind `decision`, and any other stage
/// the act its name says, such as AANVRAAG or BEKENDMAKING. `None` for
/// BESLUIT or UITSPRAAK when there is no decision.
pub(crate) fn named_stage_act<'a>(name: &'a str, decision: Option<&'a str>) -> Option<&'a str> {
    match name {
        "BESLUIT" | "UITSPRAAK" => decision,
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
    /// (`requires[].kind`, schema v0.10.0), concerning the record it
    /// refers to, if any.
    FactAct(&'a str, Option<Concerning<'a>>),
}

/// A required fact recorded as an act of a kind (`requires[].kind`, schema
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

/// The act `stage` of `procedure` performs: its `act` in a procedure whose
/// stages name their act (schema v0.10.0), none at a stage of such a
/// procedure that names none, and in a procedure whose stages name no act
/// the act the stage's name comes to ([`named_stage_act`]), for a decision of
/// kind `decision`.
pub(crate) fn stage_act<'a>(
    procedure: &'a ProcedureDefinition,
    stage: &'a Stage,
    decision: Option<&'a str>,
) -> Option<&'a str> {
    if procedure.stages.iter().any(|s| s.act.is_some()) {
        stage.act.as_deref()
    } else {
        named_stage_act(&stage.name, decision)
    }
}

/// The kind of act a hook fires on, which the hooks index files it under:
/// `applies_to.act`, or for a filter written before schema v0.10.0 the act
/// its stage performs on a decision of its legal character, or its kind of
/// submission. `None` for a filter the loader refuses
/// (`RuleResolver::check_hook_filters`).
pub(crate) fn act_of_filter(filter: &HookFilter) -> Option<&str> {
    match (&filter.act, &filter.legal_character, &filter.submission) {
        (Some(act), _, _) => Some(act),
        (None, Some(lc), _) => {
            named_stage_act(filter.stage.as_deref().unwrap_or(DEFAULT_STAGE), Some(lc))
        }
        (None, None, Some(kind)) => Some(kind),
        (None, None, None) => None,
    }
}

/// What is wrong with a hook filter, if anything, for the loader to refuse
/// it with. `act_required` is whether the regelwerk declares schema v0.10.0
/// or later, where every hook names its act.
pub(crate) fn filter_problem(filter: &HookFilter, act_required: bool) -> Option<&'static str> {
    if filter.act.is_some() {
        return if filter.stage.is_some() || filter.submission.is_some() {
            Some(
                "a hook on an act takes no applies_to.stage or applies_to.submission; \
                 applies_to.act replaces both (RFC-062)",
            )
        } else if filter.established_by.is_some() {
            Some("a hook on an act takes no applies_to.established_by; basis narrows it (RFC-062)")
        } else if filter.decision_type.is_some() {
            Some("a hook on an act takes no applies_to.decision_type; variant narrows it (RFC-062)")
        } else {
            None
        };
    }
    if act_required {
        return Some(
            "hook names no act; give applies_to.act, the kind of act on which the hook fires",
        );
    }
    if filter.variant.is_some() {
        return Some("applies_to.variant only narrows a hook on an act (RFC-062)");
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
    /// A stage that names the act it performs (`stages[].act`, schema
    /// v0.10.0).
    Stage,
    /// A stage of a procedure whose stages name no act, by its name; also the
    /// stage BESLUIT a run outside a procedure stands at.
    NamedStage(&'a str),
    /// The submission the article establishes, in a run outside a procedure,
    /// where the hooks on a submission fire on every run (RFC-045).
    Submission,
    /// A fact an article requires, recorded as an act of a kind
    /// (`requires[].kind`, schema v0.10.0), outside any procedure.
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
}

impl VariantOf {
    /// The variant of `item`: its name, or the name the value of its
    /// output in `outputs` gives (`variant: $<output>` or `{output,
    /// cases}`, RFC-062). An output not among `outputs`, as before the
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
        VariantOf::Is(match spec.output().and_then(|name| outputs.get(name)) {
            Some(Value::Bool(b)) => spec.of_value(if *b { "true" } else { "false" }),
            Some(Value::String(text)) => spec.of_value(text),
            _ => None,
        })
    }

    /// Whether a hook narrowed to `variant` may fire on this one.
    pub(crate) fn admits(&self, variant: &str) -> bool {
        match self {
            VariantOf::Is(is) => is.as_deref() == Some(variant),
            VariantOf::NotYetKnown => true,
        }
    }

    /// The variant, when known.
    pub(crate) fn known(self) -> Option<String> {
        match self {
            VariantOf::Is(is) => is,
            VariantOf::NotYetKnown => None,
        }
    }
}

/// The kind and variant of a decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DecisionKind<'a> {
    pub(crate) legal_character: &'a str,
    pub(crate) variant: VariantOf,
}

impl<'a> DecisionKind<'a> {
    /// The decision the article of `roles` takes, if it takes one, with
    /// what its actions gave in `outputs` once they ran.
    pub(crate) fn of(
        roles: &ArticleRoles<'a>,
        outputs: Option<&BTreeMap<String, Value>>,
    ) -> Option<Self> {
        let decision = roles.decision()?;
        Some(Self {
            legal_character: roles.legal_character(decision)?,
            variant: VariantOf::of(decision, outputs),
        })
    }
}

/// The decision an act concerns (RFC-062): for a decision the decision
/// itself, for a submission the decision it requests, for an announcement
/// the decision announced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Concerns<'a> {
    Decision(DecisionKind<'a>),
    /// The act concerns no decision, such as a submission that requests none.
    Nothing,
    /// The submission requests a decision that cannot be found on the date:
    /// the error a hook narrowed to that decision reports.
    Unresolved(String),
}

/// An act performed in the run of an article, as the hooks on it see it.
#[derive(Debug, Clone)]
pub(crate) struct ActPerformed<'a> {
    /// The kind of act, such as `AANVRAAG` or `BEKENDMAKING`.
    pub(crate) act: &'a str,
    pub(crate) by: PerformedBy<'a>,
    /// The law and article whose run performs it.
    pub(crate) law_id: &'a str,
    pub(crate) article: &'a Article,
    /// What each item of the article is to its procedure (RFC-062).
    pub(crate) roles: ArticleRoles<'a>,
    /// Whether the act is performed before the decision of its procedure,
    /// as an application is: its record is one of its own kind.
    pub(crate) precedes_outcome: bool,
    pub(crate) concerns: Concerns<'a>,
    /// What the actions of the run gave, once they ran: the variant of a
    /// decision may follow from it ([`VariantOf`]).
    pub(crate) outputs: Option<&'a BTreeMap<String, Value>>,
}

impl ActPerformed<'_> {
    /// Whether the act is the submission the running article establishes.
    pub(crate) fn is_own_submission(&self) -> bool {
        self.roles.submission_kind_of_article() == Some(self.act)
    }
}

/// Whether a hook with `filter` fires on `performed`.
///
/// A filter that names its act fires on that act, wherever it is performed,
/// narrowed by `basis` to the running article and by `legal_character` and
/// `variant` to the decision the act concerns. A filter written before schema
/// v0.10.0 fires where it fired before: on a decision of its legal character
/// at the stage it names, or on the submission the running article
/// establishes.
///
/// # Errors
///
/// When the filter narrows to the decision a submission requests and that
/// decision cannot be found on the date.
pub(crate) fn hook_admits(filter: &HookFilter, performed: &ActPerformed<'_>) -> Result<bool> {
    let number = &performed.article.number;
    match (&filter.act, &filter.legal_character, &filter.submission) {
        (Some(act), _, _) => {
            // Which regelwerk owns the kind, the hooks index has checked
            // (`RuleResolver::hooks_on_act`).
            if crate::resolver::short_kind(act) != crate::resolver::short_kind(performed.act)
                || !names_or_absent(filter.basis.as_deref(), performed.law_id, number)
            {
                return Ok(false);
            }
            if filter.legal_character.is_none() && filter.variant.is_none() {
                return Ok(true);
            }
            let decision = match &performed.concerns {
                Concerns::Decision(decision) => decision,
                Concerns::Nothing => return Ok(false),
                Concerns::Unresolved(message) => {
                    return Err(EngineError::ResolutionError(message.clone()));
                }
            };
            Ok(filter
                .legal_character
                .as_deref()
                .is_none_or(|lc| lc == decision.legal_character)
                && filter
                    .variant
                    .as_deref()
                    .is_none_or(|v| decision.variant.admits(v)))
        }
        (None, Some(lc), _) => {
            let at_stage = match performed.by {
                PerformedBy::Stage => act_of_filter(filter) == Some(performed.act),
                PerformedBy::NamedStage(name) => {
                    filter.stage.as_deref().unwrap_or(DEFAULT_STAGE) == name
                }
                PerformedBy::Submission | PerformedBy::Fact => false,
            };
            let Some(decision) = performed.roles.decision() else {
                return Ok(false);
            };
            Ok(at_stage
                && performed.roles.legal_character(decision) == Some(lc.as_str())
                && filter
                    .decision_type
                    .as_deref()
                    .is_none_or(|dt| decision.variant() == Some(dt))
                && names_or_absent(filter.basis.as_deref(), performed.law_id, number))
        }
        (None, None, Some(kind)) => Ok(*kind == performed.act
            && performed.is_own_submission()
            && names_or_absent(filter.established_by.as_deref(), performed.law_id, number)),
        (None, None, None) => Ok(false),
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
            ("{act: BEKENDMAKING}", Some("BEKENDMAKING")),
            ("{legal_character: BESCHIKKING}", Some("BESCHIKKING")),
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
        assert_eq!(filter_problem(&filter("{act: AANVRAAG}"), true), None);
        assert_eq!(
            filter_problem(
                &filter("{act: AANVRAAG, basis: 'w#1', legal_character: B, variant: V}"),
                true
            ),
            None
        );
        for yaml in [
            "{act: AANVRAAG, stage: AANVRAAG}",
            "{act: AANVRAAG, submission: AANVRAAG}",
            "{act: AANVRAAG, established_by: 'w#1'}",
            "{act: BESCHIKKING, decision_type: TOEKENNING}",
            "{legal_character: BESCHIKKING, variant: TOEKENNING}",
        ] {
            assert!(filter_problem(&filter(yaml), false).is_some(), "{yaml}");
        }
        assert_eq!(
            filter_problem(&filter("{legal_character: BESCHIKKING}"), true),
            Some("hook names no act; give applies_to.act, the kind of act on which the hook fires")
        );
        assert_eq!(
            filter_problem(&filter("{legal_character: BESCHIKKING}"), false),
            None
        );
    }
}
