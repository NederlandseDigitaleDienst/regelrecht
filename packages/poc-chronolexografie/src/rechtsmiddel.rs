//! Which submissions can be made against a decision, read from the law once
//! for the case ([`Bestreden`]) and per decision in a chronicle
//! ([`tegen`]), so a screen never works it out from the kind of a record.
//!
//! A submission contests a decision when the article that decides on it
//! takes a parameter of type `decision`: the contested decision (Awb 7:11
//! and 8:70 call it "het bestreden besluit"). What that article requires of
//! the decision's `taken_on`, the article of the submission it was taken on,
//! is what the law says it can be made against: artikel 7:11 refuses an
//! objection against a decision taken on an objection, artikel 8:70 admits
//! an appeal only against such a decision. Both are conditions in the
//! article's own actions; [`Bestreden`] collects those that every outcome
//! depends on, so a requirement under an `OR` or an `IF` is not one.
//!
//! The law says nothing here about who took the contested decision, except
//! through the competent authority: an article that names none is decided
//! on by the authority of the cell that runs it, so such a submission is
//! made with the cell that took the decision (Awb 6:4, first paragraph: the
//! objection goes to the body that took it). One whose article names an
//! authority of its own, such as the court of artikel 8:70, is not.

use std::collections::BTreeMap;

use regelrecht_cel::Gram;
use regelrecht_engine::{LawExecutionService, ParameterType};
use regelrecht_law_model::{ActionOperation, ActionValue, Article, Value};
use serde::Serialize;

use crate::casus::Indiening;
use crate::kern::{Result, termijnveld};

/// What a submission against a decision requires of the decision it
/// contests, as the article that decides on it says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bestreden {
    /// The parameter that holds the contested decision.
    pub parameter: String,
    /// The articles the contested decision must have been taken on: each
    /// one the actions require `taken_on` to equal. Empty: any.
    pub genomen_op: Vec<String>,
    /// The articles the contested decision must not have been taken on.
    pub niet_genomen_op: Vec<String>,
    /// Whether the submission is made with the cell that took the contested
    /// decision: its deciding article names no competent authority.
    pub bij_dezelfde_cel: bool,
}

impl Bestreden {
    /// What `article`, which decides on a submission, requires of the
    /// decision it contests; `None` when it takes no parameter of type
    /// `decision`, so the submission contests nothing. `eigen_bevoegdheid`
    /// says whether the article names a competent authority of its own.
    pub fn van(article: &Article, eigen_bevoegdheid: bool) -> Option<Self> {
        let parameter = article
            .get_parameters()
            .iter()
            .find(|p| p.param_type == ParameterType::Decision)?
            .name
            .clone();
        let subject = format!("${parameter}.taken_on");
        let mut eisen = Vec::new();
        for action in article
            .get_execution_spec()
            .and_then(|e| e.actions.as_deref())
            .unwrap_or_default()
        {
            if let Some(value) = &action.value {
                eisen_op(value, &subject, true, &mut eisen);
            }
        }
        let (genomen_op, niet_genomen_op) = eisen.into_iter().fold(
            (Vec::new(), Vec::new()),
            |(mut ja, mut nee), (moet, artikel)| {
                if moet {
                    ja.push(artikel)
                } else {
                    nee.push(artikel)
                }
                (ja, nee)
            },
        );
        Some(Self {
            parameter,
            genomen_op,
            niet_genomen_op,
            bij_dezelfde_cel: !eigen_bevoegdheid,
        })
    }

    /// Whether the submission can be made against a decision taken on
    /// `taken_on` by the cell `door`, when the cell `beslist` decides on it.
    pub fn staat_open(&self, taken_on: &str, door: &str, beslist: &str) -> bool {
        (!self.bij_dezelfde_cel || door == beslist)
            && self.genomen_op.iter().all(|a| a == taken_on)
            && self.niet_genomen_op.iter().all(|a| a != taken_on)
    }
}

/// The requirements on `subject` in `value` that hold whenever `value` is
/// true (`moet`) or false (not `moet`): an `EQUALS` or `NOT_EQUALS` of
/// `subject` with an article reference, reached through `AND` and `NOT`
/// only. Each as whether `taken_on` must equal the article, and the article.
fn eisen_op(value: &ActionValue, subject: &str, moet: bool, eisen: &mut Vec<(bool, String)>) {
    let ActionValue::Operation(op) = value else {
        return;
    };
    let vergelijk = |s: &ActionValue, v: &ActionValue| match (s, v) {
        (ActionValue::Literal(Value::String(s)), ActionValue::Literal(Value::String(v)))
            if s == subject && regelrecht_law_model::is_article_reference(v) =>
        {
            Some(v.clone())
        }
        _ => None,
    };
    match op.as_ref() {
        ActionOperation::And { conditions } if moet => {
            for c in conditions {
                eisen_op(c, subject, moet, eisen);
            }
        }
        ActionOperation::Not { value } => eisen_op(value, subject, !moet, eisen),
        ActionOperation::Equals {
            subject: s,
            value: v,
        } => {
            eisen.extend(vergelijk(s, v).map(|a| (moet, a)));
        }
        ActionOperation::NotEquals {
            subject: s,
            value: v,
        } => {
            eisen.extend(vergelijk(s, v).map(|a| (!moet, a)));
        }
        _ => {}
    }
}

/// A submission that can be made against a decision: under which article,
/// of which kind, with which cell, and until when where the law names a
/// deadline the decision gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rechtsmiddel {
    /// The article that establishes it, `<law>#<article>`.
    pub artikel: String,
    /// Its kind, as `produces` names it (`BEZWAAR`, `BEROEP`).
    pub soort: String,
    /// The cell that decides on it, by its recording actor.
    pub cel: String,
    /// The last day to make it in time: the output of the decision that
    /// holds the submission's deadline field (`kern::termijnveld`), when the
    /// law names one and the decision gives it as a date.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub termijneinde: Option<String>,
}

/// Per decision in `grams` that refers to a submission in them, by its id,
/// the submissions of `indieningen` that can be made against it
/// ([`Bestreden::staat_open`]), in the order of `indieningen`. A decision
/// against which none can be made is left out.
///
/// # Errors
///
/// None yet: a deadline the law does not give on the day of the decision is
/// left out ([`Rechtsmiddel::termijneinde`] is `None`), as for a law that
/// names none. The `Result` keeps room for a check that fails.
pub fn tegen(
    service: &LawExecutionService,
    indieningen: &[Indiening],
    grams: &[Gram],
    is_besluit: impl Fn(&Gram) -> bool,
) -> Result<BTreeMap<String, Vec<Rechtsmiddel>>> {
    let mut uit = BTreeMap::new();
    for besluit in grams.iter().filter(|g| is_besluit(g)) {
        let Some(taken_on) = besluit
            .refers_to
            .as_deref()
            .and_then(|id| grams.iter().find(|g| g.id == id))
            .map(|s| s.basis.as_str())
        else {
            continue;
        };
        let mut middelen = Vec::new();
        for i in indieningen {
            let open = i
                .bestreden
                .as_ref()
                .is_some_and(|b| b.staat_open(taken_on, &besluit.recording_actor, &i.cel));
            if open {
                middelen.push(Rechtsmiddel {
                    artikel: i.artikel.clone(),
                    soort: i.soort.clone(),
                    cel: i.cel.clone(),
                    termijneinde: termijneinde(service, &i.artikel, besluit)?,
                });
            }
        }
        if !middelen.is_empty() {
            uit.insert(besluit.id.clone(), middelen);
        }
    }
    Ok(uit)
}

/// The last day to make the submission under `artikel` against `besluit`:
/// the output of `besluit` that holds the submission's deadline field, as a
/// date, in the law in force on the day the decision was recorded.
fn termijneinde(
    service: &LawExecutionService,
    artikel: &str,
    besluit: &Gram,
) -> Result<Option<String>> {
    let Some((law, article)) = artikel.split_once('#') else {
        return Ok(None);
    };
    let Ok(vorm) = regelrecht_cel::shape::derive(service, law, article, besluit.recorded_on) else {
        return Ok(None);
    };
    Ok(termijnveld(&vorm)
        .and_then(|veld| besluit.outputs.get(veld))
        .and_then(serde_json::Value::as_str)
        .filter(|s| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok())
        .map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bestreden(genomen_op: &[&str], niet: &[&str], bij_dezelfde_cel: bool) -> Bestreden {
        Bestreden {
            parameter: "bestreden_besluit".into(),
            genomen_op: genomen_op.iter().map(|s| s.to_string()).collect(),
            niet_genomen_op: niet.iter().map(|s| s.to_string()).collect(),
            bij_dezelfde_cel,
        }
    }

    #[test]
    fn an_objection_is_open_against_a_decision_of_its_own_cell_not_taken_on_an_objection() {
        let bezwaar = bestreden(&[], &["awb#7:11"], true);
        assert!(bezwaar.staat_open("wet#13a", "gemeente", "gemeente"));
        assert!(!bezwaar.staat_open("awb#7:11", "gemeente", "gemeente"));
        assert!(!bezwaar.staat_open("awb#8:70", "rechtbank", "gemeente"));
    }

    #[test]
    fn an_appeal_is_open_only_against_a_decision_taken_on_an_objection() {
        let beroep = bestreden(&["awb#7:11"], &[], false);
        assert!(beroep.staat_open("awb#7:11", "gemeente", "rechtbank"));
        assert!(!beroep.staat_open("wet#13a", "gemeente", "rechtbank"));
    }

    #[test]
    fn a_requirement_under_or_is_none() {
        let yaml = r#"
number: '1'
text: x
machine_readable:
  execution:
    parameters:
      - {name: bestreden_besluit, type: decision}
    output:
      - {name: ok, type: boolean}
    actions:
      - output: ok
        value:
          operation: AND
          conditions:
            - operation: NOT
              value: {operation: EQUALS, subject: $bestreden_besluit.taken_on, value: 'awb#7:11'}
            - operation: OR
              conditions:
                - {operation: EQUALS, subject: $bestreden_besluit.taken_on, value: 'awb#8:70'}
                - true
"#;
        let article: Article = serde_yaml_ng::from_str(yaml).unwrap_or_else(|e| panic!("{e}"));
        let b = Bestreden::van(&article, false).unwrap_or_else(|| panic!("a decision parameter"));
        assert!(b.genomen_op.is_empty());
        assert_eq!(b.niet_genomen_op, ["awb#7:11"]);
    }
}
