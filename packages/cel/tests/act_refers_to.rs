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

use regelrecht_cel::{Cell, Error, Gram, Reference};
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
          - kind: wet_algemeen_fictief#AANVRAAG
            parameters: [dagen]
          - kind: wet_algemeen_fictief#BESLUIT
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
    let decided = decision(service, cell);
    cell.announce(
        service,
        &[],
        &decided.id,
        &Map::new(),
        common::day("2026-10-13"),
    )
    .unwrap();
    decided
}

/// A decision on an application, taken on 13 October 2026 and not yet
/// announced.
fn decision(service: &LawExecutionService, cell: &mut Cell) -> Gram {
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
    cell.decide(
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
    .remove(0)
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

/// A submission reads the record it refers to as the cell held it when it
/// recorded the submission: an announcement recorded later leaves what the
/// submission gives as it was.
#[test]
fn a_submission_reads_the_referred_record_as_it_was_when_recorded() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = decision(&service, &mut cell);
    let early = objection(&service, &mut cell, &decided.id, "2026-10-14");
    let before = cell.submission_outputs(&service, &[], &early.id).unwrap();
    // The decision is there; the end of the period, which its announcement
    // gives, is not yet, so whether the objection is in time is unknown.
    assert_eq!(
        before["bestreden_besluit_verleende"],
        json!(true),
        "{before:?}"
    );
    assert_eq!(before["tijdig"]["__unknown"], json!(true), "{before:?}");

    cell.announce(
        &service,
        &[],
        &decided.id,
        &Map::new(),
        common::day("2026-10-15"),
    )
    .unwrap();
    let after = cell.submission_outputs(&service, &[], &early.id).unwrap();
    assert_eq!(after, before);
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

/// The cell keeps a copy of another cell's decision only in a field of type
/// `decision`, so a submission without one cannot refer to such a copy: it
/// could not read the copy again when it is computed again.
#[test]
fn a_submission_without_a_decision_field_cannot_refer_to_a_copy() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut school = bare_cell("fictieve_school");
    let decided = announced_decision(&service, &mut school);
    let copy = school.afschrift(&service, &[], &decided.id).unwrap();

    let mut other = bare_cell("fictieve_instantie");
    let err = other
        .record_submission(
            &service,
            &[],
            "wet_verlof_fictief",
            "1",
            Some(Reference::Received(&copy)),
            &object_map(json!({"dagen": 2})),
            common::day("2026-11-24"),
        )
        .unwrap_err();
    let Error::Refused(message) = &err else {
        panic!("expected a refusal, got {err:?}");
    };
    assert!(
        message.contains("holds no field of type decision")
            && message.contains(&format!("the copy of '{}'", decided.id)),
        "{message}"
    );
    assert!(other.grams().is_empty());
}

/// The same application in a regelwerk below schema v0.10.0, where no hook
/// reads the record a submission refers to.
const OLD_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.9.0/schema/v0.9.0/schema.json
$id: wet_oud_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het hoofd verleent op aanvraag verlof.
    machine_readable:
      execution:
        produces:
          - type: AANVRAAG
            parameters: [dagen]
          - type: BESCHIKKING
            outputs: [verlof_verleend]
        parameters:
          - {name: dagen, type: number}
        output:
          - {name: verlof_verleend, type: boolean}
        actions:
          - output: verlof_verleend
            value: {operation: LESS_THAN_OR_EQUAL, subject: $dagen, value: 3}
"#;

/// Below schema v0.10.0 no hook reads the record a submission refers to,
/// so a submission without a field of type `decision` still refers to a
/// copy and reads nothing of it, when it is recorded and when it is
/// computed again.
#[test]
fn below_v0_10_0_a_submission_without_a_decision_field_refers_to_a_copy() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW, OLD_LAW]);
    let mut school = bare_cell("fictieve_school");
    let decided = announced_decision(&service, &mut school);
    let copy = school.afschrift(&service, &[], &decided.id).unwrap();

    let mut other = bare_cell("fictieve_instantie");
    let recorded = other
        .record_submission(
            &service,
            &[],
            "wet_oud_fictief",
            "1",
            Some(Reference::Received(&copy)),
            &object_map(json!({"dagen": 2})),
            common::day("2026-11-24"),
        )
        .unwrap();
    assert_eq!(recorded.received.as_ref().unwrap().id, decided.id);
    let outputs = other
        .submission_outputs(&service, &[], &recorded.id)
        .unwrap();
    assert_eq!(outputs, recorded.outputs.clone().into_iter().collect());
}

/// An act of a kind that refers to a submission, with a hook that reads
/// the record that submission refers to in turn.
const CONFIRMATION_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: wet_bevestiging_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het orgaan bevestigt de ontvangst van een bezwaar.
    machine_readable:
      act_kinds:
        - kind: BEVESTIGING
          fields:
            - {name: dag_van_bevestiging, type: date, act_date: true}
  - number: '2'
    text: De bevestiging noemt het einde van de termijn van het bestreden besluit.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BEVESTIGING}
      execution:
        output:
          - {name: termijn_van_bestreden_besluit, type: date}
        actions:
          - output: termijn_van_bestreden_besluit
            value: $act.refers_to.refers_to.termijn_einde
"#;

/// A submission against a copy of another cell's decision refers to that
/// copy, so a chain that passes through it takes its next step to the copy:
/// an act on the objection reads the end of the period from the copied
/// decision's announcement.
#[test]
fn a_chain_steps_from_a_submission_to_the_copy_it_holds() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW, CONFIRMATION_LAW]);
    let mut school = bare_cell("fictieve_school");
    let decided = announced_decision(&service, &mut school);
    let copy = school.afschrift(&service, &[], &decided.id).unwrap();

    let mut other = bare_cell("fictieve_instantie");
    let on = common::day("2026-11-20");
    let objection = other
        .record_submission(
            &service,
            &[],
            "wet_algemeen_fictief",
            "2",
            Some(Reference::Received(&copy)),
            &Map::new(),
            on,
        )
        .unwrap();
    assert!(objection.refers_to.is_none());
    let confirmed = other
        .record_executogram_referring(
            &service,
            "wet_bevestiging_fictief#1#BEVESTIGING",
            &Map::new(),
            Some(&objection.id),
            on,
        )
        .unwrap();
    assert_eq!(
        confirmed.outputs["termijn_van_bestreden_besluit"],
        json!("2026-11-24"),
        "{:?}",
        confirmed.outputs
    );
}
