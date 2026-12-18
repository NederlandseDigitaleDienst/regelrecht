//! Which submissions can be made against a decision, as the law says it on
//! the decision itself ([`tegen`]), so a screen never works it out from the
//! kind of a record.
//!
//! The law says it through hooks that fire on the decision: an article that
//! requires a decision to state the remedy against it gives that remedy as
//! an output when the decision is taken or made known, and the decision
//! carries the outputs of every hook that fired on it. This module reads
//! those outputs and nothing else. It takes, from the engine, which hooks
//! fire on the decision at each stage of its procedure, and the names of
//! their outputs; it never names an article, a stage or an output itself.
//!
//! The law names a submission against the decision when an output of such a
//! hook holds its kind (`produces`, such as `BEZWAAR`), and the article that
//! decides on it takes a parameter of type `decision`: the decision it
//! contests. A hook that gives no kind, or `null`, names nothing: where the
//! law as modelled does not say that a remedy is open, none is listed. The
//! last day to make it is the output of the decision that the submission
//! reads its deadline from ([`crate::kern::termijnveld`]). What the law
//! names stays on the decision as recorded: whether it still stands, or the
//! last day has passed, is for the caller to weigh.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use regelrecht_cel::{Error, Gram};
use regelrecht_engine::{LawExecutionService, ParameterType};
use serde::Serialize;
use serde_json::Value;

use crate::berichten::{artikel_op, haken};
use crate::casus::Indiening;
use crate::kern::{Result, termijnveld};

/// A submission that can be made against a decision: under which article,
/// of which kind, with which cell, and until when where the decision gives
/// the deadline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rechtsmiddel {
    /// The article that establishes it, `<law>#<article>`.
    pub artikel: String,
    /// Its kind, as `produces` names it.
    pub soort: String,
    /// The cell that decides on it, by its recording actor.
    pub cel: String,
    /// The last day to make it in time: the output of the decision that
    /// holds the submission's deadline field, when the law names one and the
    /// decision gives it as a date.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub termijneinde: Option<String>,
}

/// Per decision in `grams`, by its id, the submissions of `indieningen`
/// that can be made against it, in the order of `indieningen`. A decision
/// against which none can be made is left out.
///
/// # Errors
///
/// When the engine cannot establish the procedure of a decision on the day
/// it was recorded.
pub fn tegen(
    service: &LawExecutionService,
    indieningen: &[Indiening],
    grams: &[Gram],
    is_besluit: impl Fn(&Gram) -> bool,
) -> Result<BTreeMap<String, Vec<Rechtsmiddel>>> {
    let mut uit = BTreeMap::new();
    for besluit in grams.iter().filter(|g| is_besluit(g)) {
        let uitvoer = met_bekendmaking(besluit, grams);
        let gegeven = door_haken_gegeven(service, besluit, &uitvoer)?;
        if gegeven.is_empty() {
            continue;
        }
        let middelen: Vec<Rechtsmiddel> = indieningen
            .iter()
            .filter(|i| gegeven.contains(i.soort.as_str()))
            .filter(|i| betwist_een_besluit(service, &i.besluit, besluit.recorded_on))
            .map(|i| Rechtsmiddel {
                artikel: i.artikel.clone(),
                soort: i.soort.clone(),
                cel: i.cel.clone(),
                termijneinde: termijneinde(service, &i.artikel, besluit, &uitvoer),
            })
            .collect();
        if !middelen.is_empty() {
            uit.insert(besluit.id.clone(), middelen);
        }
    }
    Ok(uit)
}

/// The outputs of `besluit` and of its announcement in `grams`, a record of
/// its own that refers to it (Awb 3:40, RFC-062), where the hooks on the
/// announcement put theirs, such as the remedy (Awb 3:45) and its period
/// (Awb 6:8).
fn met_bekendmaking<'g>(besluit: &'g Gram, grams: &'g [Gram]) -> BTreeMap<&'g str, &'g Value> {
    let bekendmakingen = grams.iter().filter(|g| {
        g.refers_to.as_deref() == Some(besluit.id.as_str())
            && g.basis == besluit.basis
            && g.kind != besluit.kind
            && !g.is_fact()
    });
    std::iter::once(besluit)
        .chain(bekendmakingen)
        .flat_map(|g| &g.outputs)
        .map(|(naam, waarde)| (naam.as_str(), waarde))
        .collect()
}

/// The text values `besluit` holds, with its announcement (`uitvoer`), in
/// the outputs of the hooks that fire on its deciding article at any stage
/// of its procedure, in the law in force on the day it was recorded.
fn door_haken_gegeven<'g>(
    service: &LawExecutionService,
    besluit: &Gram,
    uitvoer: &BTreeMap<&str, &'g Value>,
) -> Result<BTreeSet<&'g str>> {
    let Some((wet, _)) = besluit.basis.split_once('#') else {
        return Ok(BTreeSet::new());
    };
    let Some(artikel) = artikel_op(service, &besluit.basis, besluit.recorded_on) else {
        return Ok(BTreeSet::new());
    };
    let haken = haken(service, wet, artikel, besluit.recorded_on).map_err(|e| {
        Error::Setup(format!(
            "the procedure of decision '{}' ({}): {e}",
            besluit.id, besluit.basis
        ))
    })?;
    Ok(haken
        .iter()
        .flat_map(|h| &h.uitvoer)
        .filter_map(|naam| uitvoer.get(naam.as_str()).copied())
        .filter_map(Value::as_str)
        .collect())
}

/// Whether the article `beslissend` (`<law>#<article>`), which decides on a
/// submission, takes a parameter of type `decision` in the law in force on
/// `on`: the decision the submission contests.
fn betwist_een_besluit(service: &LawExecutionService, beslissend: &str, on: NaiveDate) -> bool {
    artikel_op(service, beslissend, on).is_some_and(|a| {
        a.get_parameters()
            .iter()
            .any(|p| p.param_type == ParameterType::Decision)
    })
}

/// The last day to make the submission under `artikel` against `besluit`:
/// the output of `besluit` that holds the submission's deadline field, as a
/// date, in the law in force on the day the decision was recorded.
fn termijneinde(
    service: &LawExecutionService,
    artikel: &str,
    besluit: &Gram,
    uitvoer: &BTreeMap<&str, &Value>,
) -> Option<String> {
    let (law, article) = artikel.split_once('#')?;
    let vorm = regelrecht_cel::shape::derive(service, law, article, besluit.recorded_on).ok()?;
    termijnveld(&vorm)
        .and_then(|veld| uitvoer.get(veld).copied())
        .and_then(Value::as_str)
        .filter(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").is_ok())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fictional rulework for the construct "a remedy named by a hook on
    /// the decision": article 1 takes a decision made known in two stages,
    /// article 2 is a hook on its announcement that names the remedy and the
    /// last day, article 3 establishes the objection and article 4 decides
    /// on it, taking the contested decision, in the procedure `bezwaar` whose
    /// stage BEZWAAR the objection fills. Article 5 establishes a
    /// complaint whose deciding article (6) contests no decision. Article 7
    /// names the moment of an objection and reads its last day beside it.
    /// None of it is the text of a law.
    const WET: &str = r#"
$id: remedy_named_by_a_hook
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
name: Testwet rechtsmiddel uit een hook
url: https://example.com/remedy_named_by_a_hook
procedure:
  - id: beschikking
    default: true
    applies_to:
      legal_character: BESCHIKKING
    stages:
      - name: BESLUIT
      - name: BEKENDMAKING
  - id: bezwaar
    applies_to:
      legal_character: BESCHIKKING
    stages:
      - name: BEZWAAR
      - name: BESLUIT
articles:
  - number: '1'
    text: FICTIEF. Het orgaan beslist.
    url: https://example.com/remedy_named_by_a_hook/1
    machine_readable:
      execution:
        produces:
          - type: BESCHIKKING
            outputs: [toegekend]
        output:
          - {name: toegekend, type: boolean}
        actions:
          - {output: toegekend, value: true}
  - number: '2'
    text: FICTIEF. De bekendmaking vermeldt het rechtsmiddel.
    url: https://example.com/remedy_named_by_a_hook/2
    machine_readable:
      hooks:
        - hook_point: pre_actions
          applies_to: {legal_character: BESCHIKKING, stage: BEKENDMAKING}
      execution:
        output:
          - {name: open_middel, type: string, nullable: true}
          - {name: laatste_dag, type: date, nullable: true}
        actions:
          - {output: open_middel, value: BEZWAAR}
          - {output: laatste_dag, value: '2026-04-13'}
  - number: '3'
    text: FICTIEF. Bezwaar.
    url: https://example.com/remedy_named_by_a_hook/3
    machine_readable:
      execution:
        produces:
          - type: BEZWAAR
            requests: remedy_named_by_a_hook#4
            outputs: [bezwaar_gemaakt]
        output:
          - {name: bezwaar_gemaakt, type: boolean}
        actions:
          - {output: bezwaar_gemaakt, value: true}
"#;

    fn besluit(outputs: serde_json::Value) -> Gram {
        serde_json::from_value(serde_json::json!({
            "id": "b1", "kind": "BESCHIKKING", "basis": "remedy_named_by_a_hook#1",
            "refers_to": "a1", "fields": {}, "outputs": outputs,
            "recorded_on": "2026-03-02", "recording_actor": "orgaan"
        }))
        .unwrap_or_else(|e| panic!("{e}"))
    }

    fn indiening(artikel: &str, soort: &str, besluit: &str) -> Indiening {
        Indiening {
            artikel: format!("remedy_named_by_a_hook#{artikel}"),
            soort: soort.into(),
            besluit: format!("remedy_named_by_a_hook#{besluit}"),
            cel: "orgaan".into(),
            ontvangst: None,
        }
    }

    /// Article 4 decides on the objection and takes the contested decision;
    /// article 6 decides on a complaint and contests none; article 7 is the
    /// hook on an objection that names its moment and its last day.
    fn service() -> LawExecutionService {
        let beslissend = r#"
  - number: '4'
    text: FICTIEF. Beslissing op bezwaar.
    url: https://example.com/remedy_named_by_a_hook/4
    machine_readable:
      execution:
        produces:
          - type: BESCHIKKING
            procedure_id: bezwaar
            outputs: [gegrond]
        parameters:
          - {name: bestreden_besluit, type: decision}
        output:
          - {name: gegrond, type: boolean}
        actions:
          - {output: gegrond, value: false}
  - number: '5'
    text: FICTIEF. Klacht.
    url: https://example.com/remedy_named_by_a_hook/5
    machine_readable:
      execution:
        produces:
          - type: BEZWAAR
            requests: remedy_named_by_a_hook#6
  - number: '6'
    text: FICTIEF. Beslissing op een klacht.
    url: https://example.com/remedy_named_by_a_hook/6
    machine_readable:
      execution:
        produces:
          - type: BESCHIKKING
            outputs: [terecht]
        output:
          - {name: terecht, type: boolean}
        actions:
          - {output: terecht, value: false}
  - number: '7'
    text: FICTIEF. Een bezwaar is tijdig als het uiterlijk op de laatste dag is ontvangen.
    url: https://example.com/remedy_named_by_a_hook/7
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {submission: BEZWAAR}
      execution:
        produces:
          moment:
            parameter: ontvangen_op
            legal_basis:
              law: Testwet rechtsmiddel uit een hook
              article: '7'
              url: https://example.com/remedy_named_by_a_hook/7
        parameters:
          - {name: ontvangen_op, type: date, required: false}
          - {name: laatste_dag, type: date, required: false}
        output:
          - {name: tijdig, type: boolean}
        actions:
          - {output: tijdig, value: true}
"#;
        let mut service = LawExecutionService::new();
        service
            .load_law(&format!("{WET}{beslissend}"))
            .unwrap_or_else(|e| panic!("{e}"));
        service
    }

    /// The decision names the kind of the objection in the output of a hook
    /// on its announcement: the law names the objection against it. The complaint
    /// has the same kind, but its deciding article contests no decision.
    #[test]
    fn a_remedy_is_named_when_a_hook_on_the_decision_gives_its_kind() {
        let service = service();
        let bezwaar = indiening("3", "BEZWAAR", "4");
        let klacht = indiening("5", "BEZWAAR", "6");
        let b = besluit(serde_json::json!({
            "toegekend": true, "open_middel": "BEZWAAR", "laatste_dag": "2026-04-13"
        }));
        let open =
            tegen(&service, &[bezwaar, klacht], &[b], |_| true).unwrap_or_else(|e| panic!("{e}"));
        let middelen = &open["b1"];
        assert_eq!(middelen.len(), 1, "{middelen:?}");
        assert_eq!(middelen[0].artikel, "remedy_named_by_a_hook#3");
        // The last day is the decision's output under the objection's
        // deadline field, the date article 7 reads beside its moment.
        assert_eq!(middelen[0].termijneinde.as_deref(), Some("2026-04-13"));
    }

    /// Where the hook gives `null`, the law as modelled names nothing, and
    /// an output of the decision itself that happens to hold the kind is no
    /// output of a hook.
    #[test]
    fn a_hook_that_gives_no_kind_names_no_remedy() {
        let service = service();
        let bezwaar = indiening("3", "BEZWAAR", "4");
        let b = besluit(serde_json::json!({"toegekend": "BEZWAAR", "open_middel": null}));
        let open = tegen(&service, &[bezwaar], &[b], |_| true).unwrap_or_else(|e| panic!("{e}"));
        assert!(open.is_empty(), "{open:?}");
    }
}
