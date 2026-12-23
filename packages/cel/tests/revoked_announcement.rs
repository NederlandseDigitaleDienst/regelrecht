//! What a hook reads of an announced decision (schema v0.10.0, RFC-062)
//! comes from the announcement that counts. An announcement a later record
//! revokes no longer makes the decision known (Awb 3:40), so a hook on a
//! submission that refers to the decision does not read it, and once the
//! decision is announced again the hook reads that announcement. When the
//! revocation is revoked in turn, the first announcement counts again and is
//! the one a hook reads.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{bare_cell, day, object_map, service_of};

use regelrecht_cel::{Cell, Gram, Reference};
use regelrecht_engine::LawExecutionService;
use serde_json::{Map, json};

/// A decision on an application and its announcement, a hook on the
/// announcement that gives the end of the objection period, a kind of act
/// that revokes an announcement, and an objection whose hook reads that
/// period of the decision it contests.
const LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: wet_bekendmaking_fictief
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
        - kind: INTREKKING_BEKENDMAKING
      procedure_transitions:
        - {from: {kind: AANVRAAG}, to: {kind: BESLUIT}}
        - {from: {kind: BESLUIT}, to: {kind: BEKENDMAKING}}
        - from: {kind: BEZWAAR}
          to: {kind: BESLUIT, article: '4'}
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
  - number: '2'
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
  - number: '3'
    text: Een bekendmaking die niet naar behoren is gedaan, wordt ingetrokken.
    machine_readable:
      execution:
        acts:
          - kind: INTREKKING_BEKENDMAKING
            effects:
              - revokes: refers_to
  - number: '4'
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
  - number: '5'
    text: Een bezwaar is tijdig als het voor het einde van de termijn is ontvangen.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BEZWAAR}
      execution:
        output:
          - {name: tijdig, type: boolean}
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
"#;

const REVOKED: &str = "wet_bekendmaking_fictief#3#INTREKKING_BEKENDMAKING";

/// A decision on an application, taken on 13 October 2026.
fn decision(service: &LawExecutionService, cell: &mut Cell) -> Gram {
    let on = day("2026-10-13");
    let app = cell
        .record_submission(
            service,
            &[],
            "wet_bekendmaking_fictief",
            "1",
            None,
            &object_map(json!({"dagen": 2})),
            on,
        )
        .unwrap();
    cell.decide(
        service,
        &[],
        "wet_bekendmaking_fictief",
        "1",
        &app.id,
        &Map::new(),
        &Map::new(),
        on,
    )
    .unwrap()
    .remove(0)
}

fn announce(service: &LawExecutionService, cell: &mut Cell, decision: &str, on: &str) -> Gram {
    cell.announce(service, &[], decision, &Map::new(), day(on))
        .unwrap()
}

/// Revoke the record `what`, an announcement or a revocation of one.
fn revoke(service: &LawExecutionService, cell: &mut Cell, what: &str, on: &str) -> Gram {
    cell.record_executogram_referring(service, REVOKED, &Map::new(), Some(what), day(on))
        .unwrap()
}

fn objection(service: &LawExecutionService, cell: &mut Cell, decision: &str, on: &str) -> Gram {
    cell.record_submission(
        service,
        &[],
        "wet_bekendmaking_fictief",
        "4",
        Some(Reference::Local(decision)),
        &Map::new(),
        day(on),
    )
    .unwrap()
}

#[test]
fn a_hook_does_not_read_a_revoked_announcement() {
    let service = service_of(&[LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = decision(&service, &mut cell);
    let announced = announce(&service, &mut cell, &decided.id, "2026-10-13");
    revoke(&service, &mut cell, &announced.id, "2026-10-14");

    // The revoked announcement would end the period on 24 November; with
    // no announcement that counts, the period has no end yet.
    let late = objection(&service, &mut cell, &decided.id, "2026-11-25");
    let outputs = cell.submission_outputs(&service, &[], &late.id).unwrap();
    assert_eq!(outputs["tijdig"]["__unknown"], json!(true), "{outputs:?}");
}

#[test]
fn a_hook_reads_the_announcement_made_after_a_revoked_one() {
    let service = service_of(&[LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = decision(&service, &mut cell);
    let first = announce(&service, &mut cell, &decided.id, "2026-10-13");
    revoke(&service, &mut cell, &first.id, "2026-10-14");
    let again = announce(&service, &mut cell, &decided.id, "2026-10-20");
    assert_ne!(again.id, first.id);

    // The new announcement ends the period on 1 December, a week after the
    // revoked one would have.
    let objected = objection(&service, &mut cell, &decided.id, "2026-11-30");
    let outputs = cell
        .submission_outputs(&service, &[], &objected.id)
        .unwrap();
    assert_eq!(outputs["tijdig"], json!(true), "{outputs:?}");
}

/// The decision is announced only once while its announcement counts: a
/// second one would move the day from which the decision counts.
#[test]
fn an_announcement_that_counts_is_not_made_again() {
    let service = service_of(&[LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = decision(&service, &mut cell);
    announce(&service, &mut cell, &decided.id, "2026-10-13");
    let err = cell
        .announce(&service, &[], &decided.id, &Map::new(), day("2026-10-20"))
        .unwrap_err();
    common::assert_refused(&err, "is announced already");
}

/// A submission reads the announcement as the cell held it when it recorded
/// the submission: a revocation recorded later leaves what it gives as it
/// was.
#[test]
fn a_later_revocation_leaves_what_a_submission_read() {
    let service = service_of(&[LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = decision(&service, &mut cell);
    let announced = announce(&service, &mut cell, &decided.id, "2026-10-13");
    let objected = objection(&service, &mut cell, &decided.id, "2026-11-24");
    let before = cell
        .submission_outputs(&service, &[], &objected.id)
        .unwrap();
    assert_eq!(before["tijdig"], json!(true), "{before:?}");

    revoke(&service, &mut cell, &announced.id, "2026-11-26");
    let after = cell
        .submission_outputs(&service, &[], &objected.id)
        .unwrap();
    assert_eq!(after, before);
}

/// When the revocation of the first announcement is revoked in turn, that
/// announcement counts again beside the one made after it. The first is the
/// one: the day of announcement fixes the objection period.
#[test]
fn a_hook_reads_the_first_announcement_once_its_revocation_is_revoked() {
    let service = service_of(&[LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = decision(&service, &mut cell);
    let first = announce(&service, &mut cell, &decided.id, "2026-10-13");
    let revocation = revoke(&service, &mut cell, &first.id, "2026-10-14");
    announce(&service, &mut cell, &decided.id, "2026-10-20");
    revoke(&service, &mut cell, &revocation.id, "2026-10-21");

    // The first announcement ends the period on 24 November, the second on
    // 1 December: an objection on 25 November is late.
    let objected = objection(&service, &mut cell, &decided.id, "2026-11-25");
    let outputs = cell
        .submission_outputs(&service, &[], &objected.id)
        .unwrap();
    assert_eq!(outputs["tijdig"], json!(false), "{outputs:?}");
}

/// A regelwerk beside the one the decision rests on: a register the cell
/// keeps, whose entries revoke nothing.
const REGISTER_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: wet_register_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het hoofd houdt een register bij.
    machine_readable:
      act_kinds:
        - kind: INSCHRIJVING
"#;

const ENTERED: &str = "wet_register_fictief#1#INSCHRIJVING";

/// An announced decision, an entry in the register that refers to the
/// announcement when `names_announcement` and to nothing otherwise, and an objection on
/// 24 November, all recorded under a service that loads both regelwerken.
fn with_register_entry(names_announcement: bool) -> (Cell, Gram, Gram) {
    let both = service_of(&[LAW, REGISTER_LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decided = decision(&both, &mut cell);
    let announced = announce(&both, &mut cell, &decided.id, "2026-10-13");
    let refers_to = names_announcement.then_some(announced.id.as_str());
    cell.record_executogram_referring(&both, ENTERED, &Map::new(), refers_to, day("2026-10-14"))
        .unwrap();
    let objected = objection(&both, &mut cell, &decided.id, "2026-11-24");
    (cell, decided, objected)
}

/// Without a record that refers to or names an announcement, the cell does
/// not play the chronicle to see which announcement counts, so a record
/// whose regelwerk is not loaded does not stand in the way.
#[test]
fn an_announcement_nothing_names_is_read_without_the_other_regelwerken() {
    let (mut cell, decided, objected) = with_register_entry(false);
    let only_law = service_of(&[LAW]);

    let outputs = cell
        .submission_outputs(&only_law, &[], &objected.id)
        .unwrap();
    assert_eq!(outputs["tijdig"], json!(true), "{outputs:?}");
    let copy = cell.afschrift(&only_law, &[], &decided.id).unwrap();
    assert!(copy.announcement.is_some());
    let err = cell
        .announce(&only_law, &[], &decided.id, &Map::new(), day("2026-10-20"))
        .unwrap_err();
    common::assert_refused(&err, "is announced already");
}

/// A record that refers to the announcement could revoke it, so the cell
/// plays the chronicle, and that needs the regelwerk of every record in it.
#[test]
fn an_announcement_a_record_names_needs_the_regelwerk_of_every_record() {
    let (cell, _, objected) = with_register_entry(true);
    let only_law = service_of(&[LAW]);

    let err = cell
        .submission_outputs(&only_law, &[], &objected.id)
        .unwrap_err();
    let message = err.to_string();
    assert!(
        message.contains("rests on 'wet_register_fictief#1', which names no article"),
        "{message}"
    );
}
