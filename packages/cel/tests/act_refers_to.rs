//! A submission reads the record it refers to (schema v0.10.0, RFC-062): a
//! hook on an objection reads what the contested decision and its
//! announcement hold as `$act.refers_to.<name>`, such as the end of the
//! objection period a hook on the announcement gives. The cell couples no
//! field of the objection to the decision by name.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{bare_cell, object_map, service_of};

use regelrecht_cel::{Cell, Gram, Reference};
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, json};

/// The kinds of act and their order, a hook on the announcement that gives
/// the end of the objection period, an objection with a decision on it, and
/// a hook on the objection that reads the contested decision.
const GENERAL_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: wet_algemeen_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '0'
    text: De soorten handeling, elk met de dag waarop zij verricht is, en hun volgorde.
    machine_readable:
      act_kinds:
        - kind: AANVRAAG
        - kind: BESLUIT
          fields:
            - {name: besluit_datum, type: date, act_date: true}
        - kind: BEKENDMAKING
          fields:
            - {name: bekendmaking_datum, type: date, act_date: true}
        - kind: BEZWAAR
          fields:
            - {name: datum_ontvangst, type: date, act_date: true}
      procedure_transitions:
        - {from: AANVRAAG, to: BESLUIT}
        - {from: BESLUIT, to: BEKENDMAKING}
        - from: BEZWAAR
          to: {kind: BESLUIT, basis: 'wet_algemeen_fictief#2'}
  - number: '1'
    text: De bezwaartermijn eindigt zes weken na de bekendmaking.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BEKENDMAKING}
      execution:
        output:
          - {name: termijn_einde, type: date}
        actions:
          - output: termijn_einde
            value: {operation: DATE_ADD, date: $act.bekendmaking_datum, weeks: 6}
  - number: '2'
    text: Tegen een besluit kan bezwaar worden gemaakt.
    machine_readable:
      execution:
        acts:
          - kind: BEZWAAR
            parameters: [bestreden_besluit]
          - kind: BESLUIT
            outputs: [bezwaar_behandeld]
        parameters:
          - {name: bestreden_besluit, type: decision}
        output:
          - {name: bezwaar_behandeld, type: boolean}
        actions:
          - {output: bezwaar_behandeld, value: true}
  - number: '3'
    text: Een bezwaar is tijdig als het voor het einde van de termijn is ontvangen.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BEZWAAR}
      execution:
        output:
          - {name: tijdig, type: boolean}
          - {name: bestreden_besluit_verleende, type: boolean}
        actions:
          - output: tijdig
            value:
              operation: GREATER_THAN_OR_EQUAL
              subject:
                operation: DATE_DIFF
                from: $act.datum_ontvangst
                to: $act.refers_to.termijn_einde
                in: days
              value: 0
          - {output: bestreden_besluit_verleende, value: $act.refers_to.verlof_verleend}
"#;

const SPECIAL_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: wet_verlof_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het hoofd verleent op aanvraag verlof.
    machine_readable:
      execution:
        acts:
          - kind: AANVRAAG
            parameters: [dagen]
          - kind: BESLUIT
            legal_character: BESCHIKKING
            outputs: [verlof_verleend]
        parameters:
          - {name: dagen, type: number}
        output:
          - {name: verlof_verleend, type: boolean}
        actions:
          - output: verlof_verleend
            value: {operation: LESS_THAN_OR_EQUAL, subject: $dagen, value: 3}
"#;

/// A decision on an application, taken and announced on 13 October 2026.
fn announced_decision(service: &LawExecutionService, cell: &mut Cell) -> Gram {
    let on = common::day("2026-10-13");
    let app = cell
        .record_submission(
            service,
            &[],
            "wet_verlof_fictief",
            "1",
            None,
            &object_map(json!({"dagen": 2})),
            on,
        )
        .unwrap();
    let decided = cell
        .decide(
            service,
            &[],
            "wet_verlof_fictief",
            "1",
            &app.id,
            &Map::new(),
            &Map::new(),
            on,
        )
        .unwrap()
        .remove(0);
    cell.announce(service, &[], &decided.id, &Map::new(), on)
        .unwrap();
    decided
}

fn objection(service: &LawExecutionService, cell: &mut Cell, decision: &str, on: &str) -> Gram {
    cell.record_submission(
        service,
        &[],
        "wet_algemeen_fictief",
        "2",
        Some(Reference::Local(decision)),
        &Map::new(),
        common::day(on),
    )
    .unwrap()
}

#[test]
fn a_hook_on_a_submission_reads_the_decision_and_its_announcement() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = announced_decision(&service, &mut cell);

    // The period ends six weeks after the announcement: 24 November.
    let in_time = objection(&service, &mut cell, &decided.id, "2026-11-24");
    let outputs = cell.submission_outputs(&service, &[], &in_time.id).unwrap();
    assert_eq!(outputs["tijdig"], json!(true), "{outputs:?}");
    assert_eq!(outputs["bestreden_besluit_verleende"], json!(true));
    // The objection holds the decision it contests and its own date, and
    // nothing of the decision or its announcement by name.
    assert_eq!(in_time.fields["bestreden_besluit"], json!(decided.id));
    assert!(
        !in_time.fields.contains_key("termijn_einde"),
        "{:?}",
        in_time.fields
    );
    assert!(!in_time.fields.contains_key("verlof_verleend"));

    let late = objection(&service, &mut cell, &decided.id, "2026-11-25");
    let outputs = cell.submission_outputs(&service, &[], &late.id).unwrap();
    assert_eq!(outputs["tijdig"], json!(false), "{outputs:?}");
}

/// A submission against a copy of another cell's decision reads the same
/// record when it is recorded and when it is computed again: the decision
/// value the copy holds, and what the copy's announcement held, which the
/// submission keeps (`received.announced`).
#[test]
fn a_hook_on_a_submission_reads_a_copied_decision_and_its_announcement() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut school = bare_cell("fictieve_school");
    let decided = announced_decision(&service, &mut school);
    let copy = school.afschrift(&service, &[], &decided.id).unwrap();

    let mut other = bare_cell("fictieve_instantie");
    let in_time = other
        .record_submission(
            &service,
            &[],
            "wet_algemeen_fictief",
            "2",
            Some(Reference::Received(&copy)),
            &Map::new(),
            common::day("2026-11-24"),
        )
        .unwrap();
    let received = in_time.received.as_ref().unwrap();
    assert_eq!(
        received.announced.as_ref().unwrap()["termijn_einde"],
        json!("2026-11-24")
    );
    let outputs = other
        .submission_outputs(&service, &[], &in_time.id)
        .unwrap();
    assert_eq!(outputs["tijdig"], json!(true), "{outputs:?}");
    assert_eq!(outputs["bestreden_besluit_verleende"], json!(true));
}
