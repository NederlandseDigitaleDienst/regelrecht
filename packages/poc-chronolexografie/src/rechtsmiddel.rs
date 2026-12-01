//! Which submission can be made against a decision, as the law said it when
//! the decision was made known ([`tegen`]), so a screen never works it out
//! from the kind of a record.
//!
//! Awb 3:45 fires as a hook on the announcement of a decision, reads the
//! decision it fires on and asks Awb 7:1 whether objection comes first; its
//! output `rechtsmiddel` names the kind of submission that is open
//! (`BEZWAAR`, `BEROEP`), or is `null` (RFC-059). The decision holds that
//! output; this module only finds the submission of that kind the case
//! knows, with the cell that decides on it and the last day. The server
//! computes nothing of its own about what is open.
//!
//! Which cell: a submission whose deciding article names no competent
//! authority of its own is decided on by the authority of the cell that runs
//! it, so such a submission is made with the cell that took the decision
//! (Awb 6:4, first paragraph). One whose article names an authority of its
//! own, such as the court of artikel 8:70, is not.

use std::collections::BTreeMap;

use regelrecht_cel::Gram;
use regelrecht_engine::{LawExecutionService, ParameterType};
use regelrecht_law_model::Article;
use serde::Serialize;

use crate::casus::Indiening;
use crate::kern::{Result, termijnveld};

/// Of a submission against a decision: the parameter of its deciding
/// article that holds the contested decision, and with which cell it is
/// made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bestreden {
    /// The parameter that holds the contested decision.
    pub parameter: String,
    /// Whether the submission is made with the cell that took the contested
    /// decision: its deciding article names no competent authority.
    pub bij_dezelfde_cel: bool,
}

impl Bestreden {
    /// Of the submission `article` decides on: the parameter of type
    /// `decision` it takes; `None` when it takes none, so the submission
    /// contests nothing. `eigen_bevoegdheid` says whether the article names a
    /// competent authority of its own.
    pub fn van(article: &Article, eigen_bevoegdheid: bool) -> Option<Self> {
        let parameter = article
            .get_parameters()
            .iter()
            .find(|p| p.param_type == ParameterType::Decision)?
            .name
            .clone();
        Some(Self {
            parameter,
            bij_dezelfde_cel: !eigen_bevoegdheid,
        })
    }
}

/// The output of a decision that names the kind of submission open against
/// it, as the hook of Awb 3:45 gives it on the announcement (RFC-059).
pub const RECHTSMIDDEL: &str = "rechtsmiddel";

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

/// Per decision in `grams`, by its id, the submissions of `indieningen` of
/// the kind its output [`RECHTSMIDDEL`] names, made with the cell that
/// decides on them ([`Bestreden::bij_dezelfde_cel`]), in the order of
/// `indieningen`. A decision without that output, or with `null`, is left
/// out: the law named nothing open against it.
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
        let Some(soort) = besluit
            .outputs
            .get(RECHTSMIDDEL)
            .and_then(serde_json::Value::as_str)
        else {
            continue;
        };
        let mut middelen = Vec::new();
        for i in indieningen.iter().filter(|i| i.soort == soort) {
            let open = i
                .bestreden
                .as_ref()
                .is_some_and(|b| !b.bij_dezelfde_cel || besluit.recording_actor == i.cel);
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

    fn gram(id: &str, actor: &str, outputs: serde_json::Value) -> Gram {
        serde_json::from_value(serde_json::json!({
            "id": id, "kind": "BESCHIKKING", "basis": "wet#1", "fields": {},
            "outputs": outputs, "recorded_on": "2026-03-02", "recording_actor": actor
        }))
        .unwrap_or_else(|e| panic!("{e}"))
    }

    fn indiening(soort: &str, cel: &str, bij_dezelfde_cel: bool) -> Indiening {
        Indiening {
            artikel: format!("awb#{soort}"),
            soort: soort.into(),
            besluit: format!("awb#{soort}"),
            cel: cel.into(),
            ontvangst: None,
            bestreden: Some(Bestreden {
                parameter: "bestreden_besluit".into(),
                bij_dezelfde_cel,
            }),
        }
    }

    /// What is open comes from the decision's own output, which the law gave
    /// when it was made known: the server computes nothing of its own.
    #[test]
    fn the_remedy_is_the_one_the_decision_names() {
        let service = LawExecutionService::new();
        let indieningen = [
            indiening("BEZWAAR", "orgaan", true),
            indiening("BEROEP", "rechtbank", false),
        ];
        let grams = [
            gram(
                "b1",
                "orgaan",
                serde_json::json!({"rechtsmiddel": "BEZWAAR"}),
            ),
            gram(
                "b2",
                "orgaan",
                serde_json::json!({"rechtsmiddel": "BEROEP"}),
            ),
            gram("b3", "orgaan", serde_json::json!({"rechtsmiddel": null})),
            gram("b4", "orgaan", serde_json::json!({})),
            // An objection goes to the body that took the decision.
            gram(
                "b5",
                "ander",
                serde_json::json!({"rechtsmiddel": "BEZWAAR"}),
            ),
        ];
        let open =
            tegen(&service, &indieningen, &grams, |_| true).unwrap_or_else(|e| panic!("{e}"));
        let soort = |id: &str| open.get(id).map(|m| m[0].soort.as_str());
        assert_eq!(soort("b1"), Some("BEZWAAR"));
        assert_eq!(soort("b2"), Some("BEROEP"));
        assert_eq!(open.get("b2").map(|m| m[0].cel.as_str()), Some("rechtbank"));
        assert_eq!(soort("b3"), None);
        assert_eq!(soort("b4"), None);
        assert_eq!(soort("b5"), None);
    }

    #[test]
    fn a_submission_names_the_parameter_of_the_decision_it_contests() {
        let yaml = r#"
number: '1'
text: x
machine_readable:
  execution:
    parameters:
      - {name: aanleiding, type: string}
      - {name: bestreden_besluit, type: decision}
    output:
      - {name: ok, type: boolean}
    actions:
      - {output: ok, value: true}
"#;
        let article: Article = serde_yaml_ng::from_str(yaml).unwrap_or_else(|e| panic!("{e}"));
        let b = Bestreden::van(&article, false).unwrap_or_else(|| panic!("a decision parameter"));
        assert_eq!(b.parameter, "bestreden_besluit");
        assert!(b.bij_dezelfde_cel);
    }
}
