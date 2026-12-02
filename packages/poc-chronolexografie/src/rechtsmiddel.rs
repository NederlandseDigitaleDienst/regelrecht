//! Which submissions can be made against a decision, as the law says it
//! per decision in a chronicle ([`tegen`]), so a screen never works it out
//! from the kind of a record.
//!
//! A submission contests a decision when the article that decides on it
//! takes a parameter of type `decision`: the contested decision (Awb 7:11
//! and 8:70 call it "het bestreden besluit"). Whether it can be made against
//! a given decision, the server asks the law itself: it runs that article
//! through the engine with the decision as that parameter and every other
//! parameter and judgement unknown (`Call::hypothetical`). Where the law
//! settles the outcome on the decision alone, such as the inadmissibility of
//! an objection against a decision taken on an objection (artikel 7:11 with
//! 7:1, eerste lid, onder a), the submission is not open. Where the outcome
//! still depends on what the submission or the authority brings, it is. The
//! server knows nothing of how the law writes its conditions: an exception
//! under `OR` or `IF` counts as the engine evaluates it.
//!
//! The law says nothing here about who took the contested decision, except
//! through the competent authority: an article that names none is decided
//! on by the authority of the cell that runs it, so such a submission is
//! made with the cell that took the decision (Awb 6:4, first paragraph: the
//! objection goes to the body that took it). One whose article names an
//! authority of its own, such as the court of artikel 8:70, is not.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use regelrecht_cel::Gram;
use regelrecht_engine::{Call, LawExecutionService, ParameterType};
use regelrecht_law_model::{Article, MissingKind, Value, stored};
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

/// Whether the law leaves the outcome of the decision on the submission
/// `indiening` against `besluit` open: its deciding article, run with
/// `besluit` (taken on `taken_on`) as the contested decision and everything
/// else unknown, gives an outcome that is still unknown. An outcome the law
/// settles on the contested decision alone means the submission cannot
/// succeed against it, and is no remedy to offer. An article that does not
/// resolve, or an execution that fails, settles nothing: the submission is
/// offered and the authority decides.
fn staat_open(
    service: &LawExecutionService,
    indiening: &Indiening,
    bestreden: &Bestreden,
    besluit: &Gram,
    taken_on: &str,
) -> bool {
    let Some((law, number)) = indiening.besluit.split_once('#') else {
        return true;
    };
    let Some(article) = service
        .resolver()
        .get_law_for_date(law, Some(besluit.recorded_on))
        .and_then(|l| l.find_article_by_number(number))
    else {
        return true;
    };
    let uitkomst: Vec<&str> = article
        .get_decision()
        .map(|d| article.outputs_of(d))
        .unwrap_or_default();
    if uitkomst.is_empty() {
        return true;
    }
    let waarde = serde_json::json!({
        "basis": besluit.basis,
        "taken_on": taken_on,
        "fields": besluit.fields,
        "findings": {},
        "outputs": besluit.outputs,
    });
    let waarde = match stored::from_stored(&waarde) {
        Ok(w) => w,
        Err(e) => {
            tracing::warn!(besluit = %besluit.id, error = %e, "the contested decision does not read as a value; the remedy is offered");
            return true;
        }
    };
    let parameters = article
        .get_parameters()
        .iter()
        .map(|p| {
            let v = if p.name == bestreden.parameter {
                waarde.clone()
            } else {
                Value::unknown(law, &p.name, MissingKind::NotPassed)
            };
            (p.name.clone(), v)
        })
        .collect();
    let call = Call {
        hypothetical: true,
        ..Call::default()
    };
    let dag = besluit.recorded_on.to_string();
    match service.evaluate_law_in(law, &uitkomst, parameters, call, &dag) {
        Ok(result) => uitkomst
            .iter()
            .any(|o| result.outputs.get(*o).is_none_or(Value::contains_unknown)),
        // Fail open: a remedy the law might allow is offered, and the
        // authority decides. Said in the log, so a law that never runs here
        // does not go unnoticed.
        Err(e) => {
            tracing::warn!(besluit = %besluit.id, artikel = %indiening.besluit, error = %e, "the deciding article of a remedy did not run; the remedy is offered");
            true
        }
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

/// The remedies against decisions already worked out by [`tegen`], so a
/// chronicle read again does not run the deciding articles again. A record is
/// never changed once recorded, so the key is the decision as recorded with
/// the article of the submission it answers: a chronicle that changes adds
/// decisions, and a decision that differs in any way has another key. Hold
/// one per law, as [`crate::kern::Corpus`] does: another law is another
/// cache.
#[derive(Debug, Default)]
pub struct Cache(Mutex<BTreeMap<String, Vec<Rechtsmiddel>>>);

/// How many decisions a [`Cache`] holds before it starts over.
const CACHE_CAPACITY: usize = 4096;

impl Cache {
    fn get(&self, key: &str) -> Option<Vec<Rechtsmiddel>> {
        // A panic while the lock was held leaves no half-written entry: an
        // entry goes in whole, so the map is read on.
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(key)
            .cloned()
    }

    fn insert(&self, key: String, middelen: Vec<Rechtsmiddel>) {
        let mut map = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if map.len() >= CACHE_CAPACITY {
            map.clear();
        }
        map.insert(key, middelen);
    }

    /// How many decisions it holds.
    pub fn len(&self) -> usize {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The key of `besluit`, taken on `taken_on`, in a [`Cache`]; `None` when
/// the decision does not serialize, and then it is not cached.
fn sleutel(besluit: &Gram, taken_on: &str) -> Option<String> {
    let gram = serde_json::to_string(besluit).ok()?;
    Some(format!("{taken_on}\n{gram}"))
}

/// Per decision in `grams` that refers to a submission in them, by its id,
/// the submissions of `indieningen` that can be made against it
/// ([`staat_open`]), in the order of `indieningen`. A decision against which
/// none can be made is left out. Per decision one execution of the deciding
/// article of each submission against a decision that its cell can take, the
/// first time `cache` meets that decision; after that it answers from `cache`.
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
    cache: &Cache,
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
        let sleutel = sleutel(besluit, taken_on);
        if let Some(middelen) = sleutel.as_deref().and_then(|k| cache.get(k)) {
            if !middelen.is_empty() {
                uit.insert(besluit.id.clone(), middelen);
            }
            continue;
        }
        let mut middelen = Vec::new();
        for i in indieningen {
            let open = i.bestreden.as_ref().is_some_and(|b| {
                (!b.bij_dezelfde_cel || besluit.recording_actor == i.cel)
                    && staat_open(service, i, b, besluit, taken_on)
            });
            if open {
                middelen.push(Rechtsmiddel {
                    artikel: i.artikel.clone(),
                    soort: i.soort.clone(),
                    cel: i.cel.clone(),
                    termijneinde: termijneinde(service, &i.artikel, besluit)?,
                });
            }
        }
        if let Some(k) = sleutel {
            cache.insert(k, middelen.clone());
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

    /// A fictional rulework for the construct "an exception under `OR`": an
    /// objection (article 2) is inadmissible against a decision taken on
    /// article 3, or when the objector waived it, which nobody knows before
    /// the objection is made. None of it is the text of a law.
    const UITZONDERING_ONDER_OF: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.8.15/schema/v0.8.15/schema.json
$id: remedy_exception_under_or
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
name: Testwet uitzondering onder OR
url: https://example.com/remedy_exception_under_or
articles:
  - number: '2'
    text: FICTIEF. Bezwaar.
    url: https://example.com/remedy_exception_under_or/2
    machine_readable:
      execution:
        produces:
          - type: BEZWAAR
            requests: remedy_exception_under_or#2
            parameters: [bestreden_besluit]
          - type: BESCHIKKING
            outputs: [bezwaar_ontvankelijk]
        parameters:
          - {name: bestreden_besluit, type: decision}
          - {name: afstand_gedaan, type: boolean}
        output:
          - {name: bezwaar_ontvankelijk, type: boolean}
        actions:
          - output: bezwaar_ontvankelijk
            value:
              operation: NOT
              value:
                operation: OR
                conditions:
                  - operation: EQUALS
                    subject: $bestreden_besluit.taken_on
                    value: remedy_exception_under_or#3
                  - $afstand_gedaan
"#;

    fn besluit(id: &str, op: &str) -> Gram {
        serde_json::from_value(serde_json::json!({
            "id": id, "kind": "BESCHIKKING", "basis": "remedy_exception_under_or#1",
            "refers_to": op, "fields": {}, "outputs": {},
            "recorded_on": "2026-03-02", "recording_actor": "orgaan"
        }))
        .unwrap_or_else(|e| panic!("{e}"))
    }

    fn aanvraag(id: &str, basis: &str) -> Gram {
        serde_json::from_value(serde_json::json!({
            "id": id, "kind": "AANVRAAG", "basis": basis, "fields": {},
            "recorded_on": "2026-03-01", "recording_actor": "orgaan"
        }))
        .unwrap_or_else(|e| panic!("{e}"))
    }

    /// The server evaluates the law and knows nothing of its conditions: an
    /// exception under `OR` that the contested decision settles closes the
    /// remedy, one that waits for a fact nobody has yet leaves it open.
    #[test]
    fn an_exception_under_or_is_read_by_evaluating_the_law() {
        let mut service = LawExecutionService::new();
        service
            .load_law(UITZONDERING_ONDER_OF)
            .unwrap_or_else(|e| panic!("{e}"));
        let bezwaar = Indiening {
            artikel: "remedy_exception_under_or#2".into(),
            soort: "BEZWAAR".into(),
            besluit: "remedy_exception_under_or#2".into(),
            cel: "orgaan".into(),
            ontvangst: None,
            bestreden: Some(Bestreden {
                parameter: "bestreden_besluit".into(),
                bij_dezelfde_cel: true,
            }),
        };
        let grams = [
            aanvraag("a1", "remedy_exception_under_or#1"),
            besluit("b1", "a1"),
            aanvraag("a3", "remedy_exception_under_or#3"),
            besluit("b3", "a3"),
        ];
        let cache = Cache::default();
        let open = tegen(
            &service,
            std::slice::from_ref(&bezwaar),
            &grams,
            |g| g.kind == "BESCHIKKING",
            &cache,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(open.contains_key("b1"), "{open:?}");
        assert!(!open.contains_key("b3"), "{open:?}");

        // Read again, the chronicle is answered from the cache, also for the
        // decision against which nothing can be made.
        assert_eq!(cache.len(), 2);
        let leeg = LawExecutionService::new();
        let weer = tegen(
            &leeg,
            &[bezwaar],
            &grams,
            |g| g.kind == "BESCHIKKING",
            &cache,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(weer, open);
    }

    /// A decision recorded differently is another decision to the cache.
    #[test]
    fn the_cache_is_keyed_by_the_decision_as_recorded() {
        let b = besluit("b1", "a1");
        let mut ander = b.clone();
        ander.recorded_on =
            chrono::NaiveDate::from_ymd_opt(2026, 3, 3).unwrap_or_else(|| panic!("date"));
        assert_ne!(sleutel(&b, "w#1"), sleutel(&ander, "w#1"));
        assert_ne!(sleutel(&b, "w#1"), sleutel(&b, "w#3"));
        assert_eq!(sleutel(&b, "w#1"), sleutel(&b.clone(), "w#1"));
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
