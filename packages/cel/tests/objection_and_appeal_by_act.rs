//! An objection and an appeal in the cell on schema v0.10.0 (RFC-062), from
//! the first decision to the one taken again after a judgment: what the cell
//! records, what counts, and what can be done next. `appeal_across_cells`
//! covers the variations on schema v0.8, `act_refers_to` the period of an
//! objection.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::collections::BTreeMap;

use common::{bare_cell, day, object_map, service_of};
use regelrecht_cel::reading::chronicle_records;
use regelrecht_cel::{Cell, Gram, Reference};
use regelrecht_engine::{LawExecutionService, Value as EngineValue};
use serde_json::{Map, Value, json};

/// The kinds of act, their transitions and the hooks on them, shared with
/// the conformance suite.
const ACTS: &str = include_str!(
    "../../../bdd/conformance/fixtures/regulation/nl/wet/test_procedure_acts/2026-01-01.yaml"
);

const LAW: &str = "wet_rechtsbescherming_fictief";

/// A permit the authority decides on by a finding (1), the decision on an
/// objection against it (2), the judgment on an appeal (3, 4) and its
/// receipt (5).
const PROTECTION: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: wet_rechtsbescherming_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het college verleent op aanvraag een vergunning als het bouwwerk past in de omgeving.
    machine_readable:
      open_terms:
        - {id: past_in_omgeving, type: boolean, required: true, decided_per_case_by: het college}
      execution:
        acts:
          - {kind: test_procedure_acts#AANVRAAG, parameters: [oppervlakte]}
          - {kind: test_procedure_acts#BESLUIT, outputs: [vergunning_verleend]}
        parameters:
          - {name: oppervlakte, type: number}
        output:
          - {name: vergunning_verleend, type: boolean}
        actions:
          - {output: vergunning_verleend, value: $past_in_omgeving}
  - number: '2'
    text: >-
      Op een tijdig bezwaar wordt het besluit heroverwogen. Valt dat anders uit,
      dan wordt het herroepen en vervangen.
    machine_readable:
      procedure_transitions:
        - from: {kind: test_procedure_acts#BEZWAAR}
          to: {kind: test_procedure_acts#BESLUIT, article: '2'}
      execution:
        acts:
          - {kind: test_procedure_acts#BEZWAAR, parameters: [bestreden_besluit]}
          - kind: test_procedure_acts#BESLUIT
            outputs: [herroepen, nieuw_besluit]
            effects:
              - {revokes: $bestreden_besluit, when: $herroepen}
        parameters:
          - {name: bestreden_besluit, type: decision}
          - {name: bezwaar_tijdig, type: boolean}
        input:
          - name: heroverweging
            type: decision
            nullable: true
            source: {article: $bestreden_besluit}
        output:
          - {name: herroepen, type: boolean}
          - {name: nieuw_besluit, type: decision, nullable: true}
        actions:
          - output: herroepen
            value:
              operation: IF
              cases:
                - when: $bezwaar_tijdig
                  then:
                    operation: NOT
                    value:
                      operation: EQUALS
                      subject: $heroverweging.outputs
                      value: $bestreden_besluit.outputs
              default: false
          - output: nieuw_besluit
            value:
              operation: IF
              cases:
                - {when: $herroepen, then: $heroverweging}
              default: null
  - number: '3'
    text: De rechter vernietigt op een tijdig beroep het besluit dat een rechtsregel schendt.
    machine_readable:
      act_kinds:
        - kind: BEROEP
          fields:
            - {name: datum_ontvangst, type: date, act_date: true}
        - kind: UITSPRAAK
        - kind: TOEZENDING
      procedure_transitions:
        - {from: {kind: BEROEP}, to: {kind: UITSPRAAK}}
      open_terms:
        - {id: rechtsregel_geschonden, type: boolean, required: true, decided_per_case_by: de rechter}
      execution:
        acts:
          - {kind: BEROEP, parameters: [bestreden_besluit]}
          - {kind: UITSPRAAK, outputs: [vernietigd]}
        parameters:
          - {name: bestreden_besluit, type: decision}
          - {name: beroep_tijdig, type: boolean}
        output:
          - {name: vernietigd, type: boolean}
        actions:
          - output: vernietigd
            value: {operation: AND, conditions: [$beroep_tijdig, $rechtsregel_geschonden]}
  - number: '4'
    text: Een beroep is tijdig tot en met de laatste dag van de termijn.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BEROEP}
      execution:
        output:
          - {name: beroep_tijdig, type: boolean}
        actions:
          - output: beroep_tijdig
            value:
              operation: GREATER_THAN_OR_EQUAL
              subject:
                operation: DATE_DIFF
                from: $act.datum_ontvangst
                to: $act.refers_to.bezwaartermijn_einde
                in: days
              value: 0
  - number: '5'
    text: Een vernietigd besluit vervalt als het college het afschrift van de uitspraak ontvangt.
    machine_readable:
      execution:
        acts:
          - kind: TOEZENDING
            parameters: [vernietigd]
            effects:
              - {revokes: refers_to, when: $vernietigd}
        parameters:
          - {name: vernietigd, type: boolean}
"#;

/// The decisions on a permit that count, and how many of them grant it.
const GRANTS: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: reductie_vergunningen_fictief
regulatory_layer: REDUCTIE
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: besluit
    text: Per besluit of het de vergunning verleent. Geen regelgeving.
    machine_readable:
      projection:
        per: &besluit {kind: test_procedure_acts#BESLUIT, article: wet_rechtsbescherming_fictief#1}
        state:
          - {name: verleend, type: boolean}
        steps:
          - record: *besluit
            actions:
              - {output: verleend, value: $record.vergunning_verleend}
  - number: aantal
    text: Het aantal verleende vergunningen. Geen regelgeving.
    machine_readable:
      execution:
        input:
          - {name: besluiten, type: array, source: {projections: reductie_vergunningen_fictief#besluit}}
        output:
          - {name: vergunningen, type: number}
        actions:
          - output: vergunningen
            value:
              operation: FOREACH
              collection: $besluiten
              as: b
              filter: {operation: EQUALS, subject: $b.verleend, value: true}
              body: 1
              combine: ADD
"#;

/// The laws, and the cell of the authority or of the court.
struct Party {
    service: LawExecutionService,
    cell: Cell,
}

impl Party {
    fn new(actor: &str) -> Self {
        Self {
            service: service_of(&[ACTS, PROTECTION, GRANTS]),
            cell: bare_cell(actor),
        }
    }

    fn submit(&mut self, article: &str, to: Option<Reference<'_>>, on: &str) -> Gram {
        let fields = match to {
            None => object_map(json!({ "oppervlakte": 40 })),
            Some(_) => Map::new(),
        };
        self.cell
            .record_submission(&self.service, &[], LAW, article, to, &fields, day(on))
            .unwrap()
    }

    fn decide(&mut self, on_submission: &Gram, findings: Value, on: &str) -> Vec<Gram> {
        let article = on_submission.basis.rsplit('#').next().unwrap();
        self.cell
            .decide(
                &self.service,
                &[],
                LAW,
                article,
                &on_submission.id,
                &Map::new(),
                &object_map(findings),
                day(on),
            )
            .unwrap()
    }

    fn announce(&mut self, decision: &Gram, on: &str) -> Gram {
        self.cell
            .announce(&self.service, &[], &decision.id, &Map::new(), day(on))
            .unwrap()
    }

    /// The decision on an application, announced on 15 October 2026: the
    /// period for an objection ends on 26 November.
    fn first_decision(&mut self, granted: bool) -> Gram {
        let application = self.submit("1", None, "2026-10-12");
        let findings = json!({ "past_in_omgeving": granted });
        let decision = self.decide(&application, findings, "2026-10-13").remove(0);
        self.announce(&decision, "2026-10-15");
        decision
    }

    /// How many granted permits in the chronicle count.
    fn grants(&self) -> EngineValue {
        let records = chronicle_records(self.cell.grams()).unwrap();
        self.service
            .evaluate_projection(
                "reductie_vergunningen_fictief",
                &["vergunningen"],
                &records,
                BTreeMap::new(),
                "2027-06-01",
                false,
            )
            .unwrap()
            .result
            .outputs["vergunningen"]
            .clone()
    }
}

#[test]
fn an_objection_revokes_a_decision_only_in_time_and_with_another_outcome() {
    for (received, findings, revoked) in [
        ("2026-11-26", json!({ "past_in_omgeving": false }), true),
        ("2026-11-26", json!({ "past_in_omgeving": true }), false),
        // Too late, so nothing is reconsidered and no finding is asked.
        ("2026-11-27", json!({}), false),
    ] {
        let mut authority = Party::new("fictief_college");
        let grant = authority.first_decision(true);
        let objection = authority.submit("2", Some(Reference::Local(&grant.id)), received);
        let decided = authority.decide(&objection, findings, "2026-12-10");

        let on_objection = &decided[0];
        assert_eq!(on_objection.kind, "BESLUIT");
        assert_eq!(on_objection.refers_to, Some(objection.id));
        assert_eq!(on_objection.outputs["herroepen"], json!(revoked));
        assert_eq!(decided.len(), if revoked { 2 } else { 1 });
        assert_eq!(authority.grants(), EngineValue::Int((!revoked).into()));
    }
}

/// A refusal becomes a grant on objection. The court annuls that decision, and
/// the authority decides on the same objection again.
#[test]
fn a_judgment_annuls_a_decision_on_objection_which_is_then_taken_again() {
    let mut authority = Party::new("fictief_college");
    let refusal = authority.first_decision(false);
    let objection = authority.submit("2", Some(Reference::Local(&refusal.id)), "2026-11-01");
    let suits = json!({ "past_in_omgeving": true });
    let decided = authority.decide(&objection, suits.clone(), "2026-11-20");
    let [on_objection, new] = decided.as_slice() else {
        panic!("expected two decisions, got {decided:?}");
    };
    // The new decision is a record of its own, on the facts of the application.
    assert_eq!(new.basis, refusal.basis);
    assert_eq!(new.refers_to.as_ref(), Some(&on_objection.id));
    assert_eq!(new.fields["oppervlakte"], json!(40));
    assert_eq!(new.outputs["vergunning_verleend"], json!(true));
    let announcement = authority.announce(on_objection, "2026-11-23");
    assert_eq!(
        announcement.outputs["bezwaartermijn_einde"],
        json!("2027-01-04")
    );

    let copy = authority
        .cell
        .afschrift(&authority.service, &[], &on_objection.id)
        .unwrap();
    for (received, annulled) in [("2027-01-05", false), ("2027-01-04", true)] {
        let mut court = Party::new("fictieve_rechtbank");
        let appeal = court.submit("3", Some(Reference::Received(&copy)), received);
        assert_eq!(appeal.kind, "BEROEP");
        assert_eq!(appeal.received.as_ref().unwrap().id, on_objection.id);
        let breach = json!({ "rechtsregel_geschonden": true });
        let judgment = court.decide(&appeal, breach, "2027-03-01").remove(0);
        assert_eq!(judgment.kind, "UITSPRAAK");
        assert_eq!(judgment.outputs["vernietigd"], json!(annulled));
        if !annulled {
            continue;
        }

        // The judgment works in the chronicle of the authority on receipt.
        assert_eq!(authority.grants(), EngineValue::Int(1));
        let judgment = court
            .cell
            .afschrift(&court.service, &[], &judgment.id)
            .unwrap();
        let receipt = authority
            .cell
            .record_receipt(
                &authority.service,
                &format!("{LAW}#5#TOEZENDING"),
                &judgment,
                &on_objection.id,
                day("2027-03-03"),
            )
            .unwrap();
        assert_eq!(receipt.refers_to.as_ref(), Some(&on_objection.id));
        assert_eq!(authority.grants(), EngineValue::Int(0));

        let again = authority
            .cell
            .decide_after(
                &authority.service,
                &[],
                LAW,
                "2",
                &objection.id,
                &receipt.id,
                &Map::new(),
                &object_map(suits.clone()),
                day("2027-03-10"),
            )
            .unwrap();
        assert_eq!(again[0].refers_to.as_ref(), Some(&objection.id));
        assert_eq!(again[0].after.as_ref(), Some(&receipt.id));
        assert_eq!(again[1].outputs["vergunning_verleend"], json!(true));
        assert_eq!(authority.grants(), EngineValue::Int(1));
    }
    // The annulled decision still explains as it was taken.
    authority
        .cell
        .explain(&authority.service, &[], &on_objection.id)
        .unwrap();
}
