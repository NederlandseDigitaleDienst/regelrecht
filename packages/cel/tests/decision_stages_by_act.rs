//! A procedure whose stages name the act they perform (schema v0.10.0,
//! RFC-062): the cell finds the stages of a decision by their act, not by
//! their name, fills the field a kind of act marks with `act_date` (under
//! `act_kinds`) with the day it records the decision, and leaves any other requirement to the deciding
//! authority.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{bare_cell, object_map, service_of};

use chrono::NaiveDate;
use regelrecht_cel::{Cell, Error, Source, decision};
use serde_json::{Map, json};

/// Stage names no hook or cell knows: only their acts say what they do.
const GENERAL_LAW: &str = r#"
$id: wet_algemeen_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
procedure:
  - id: beschikking
    default: true
    applies_to: {legal_character: BESCHIKKING}
    stages:
      - name: INDIENEN
        act: AANVRAAG
      - name: WACHTEN
        requires: [{name: wachttijd_start, type: date}]
      - name: BESLISSEN
        act: BESCHIKKING
      - name: VERZENDEN
        act: BEKENDMAKING
        requires: [{name: verzonden_door, type: string}]
      - name: BEZWAAR_MAKEN
        act: BEZWAAR
articles:
  - number: '0'
    text: De soorten handeling, elk met de dag waarop zij verricht is.
    machine_readable:
      act_kinds:
        - kind: AANVRAAG
          fields:
            - {name: aanvraag_datum, type: date, act_date: true}
        - kind: BESCHIKKING
          fields:
            - {name: besluit_datum, type: date, act_date: true}
        - kind: BEKENDMAKING
          fields:
            - {name: bekendmaking_datum, type: date, act_date: true}
        - kind: BEZWAAR
  - number: '1'
    text: Een besluit wordt gemotiveerd.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {act: BESCHIKKING}
      execution:
        output:
          - {name: motivering_vereist, type: boolean}
        actions:
          - {output: motivering_vereist, value: true}
  - number: '2'
    text: Op een aanvraag wordt binnen acht weken beslist.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {act: AANVRAAG}
      execution:
        parameters:
          - {name: aanvraag_datum, type: date}
        output:
          - {name: beslistermijn_einddatum, type: date}
        actions:
          - output: beslistermijn_einddatum
            value: {operation: DATE_ADD, date: $aanvraag_datum, weeks: 8}
"#;

const SPECIAL_LAW: &str = r#"
$id: wet_verlof_fictief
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
            requests: wet_verlof_fictief#1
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

const LAW: &str = "wet_verlof_fictief";
const ON: &str = "2026-10-13";

fn day() -> NaiveDate {
    common::day(ON)
}

#[test]
fn the_stages_of_a_decision_are_found_by_their_act() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let shape = decision::derive(&service, LAW, "1", day()).unwrap();
    let names: Vec<&str> = shape.stages.iter().map(|s| s.stage.as_str()).collect();
    // The decision is the stage that performs it; the stages after it that
    // perform an act, up to the next submission, are its announcement.
    assert_eq!(names, ["BESLISSEN"]);
    let announcement = shape.announcement.as_ref().unwrap();
    let announcing: Vec<&str> = announcement
        .stages
        .iter()
        .map(|s| s.stage.as_str())
        .collect();
    assert_eq!(announcement.kind, "BEKENDMAKING");
    assert_eq!(announcing, ["VERZENDEN"]);
    let source = |name: &str| shape.input(name).map(|i| i.source.clone());
    let announced = |name: &str| announcement.input(name).map(|i| i.source.clone());
    assert_eq!(source("besluit_datum"), Some(Source::Cell));
    assert_eq!(source("bekendmaking_datum"), None);
    assert_eq!(announced("bekendmaking_datum"), Some(Source::Cell));
    assert_eq!(announced("verzonden_door"), Some(Source::Supplied));
    // A stage before the decision is no part of it.
    assert_eq!(source("wachttijd_start"), None);
}

/// The decision and its announcement are two acts, recorded apart (Awb
/// 3:40, RFC-062): the announcement refers to the decision and holds its own
/// date, which is the day the cell records it unless an earlier one is given.
#[test]
fn a_decision_and_its_announcement_are_two_records() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut cell = bare_cell("fictieve_school");
    let decide = |cell: &mut Cell| {
        let app = cell
            .record_submission(
                &service,
                &[],
                LAW,
                "1",
                None,
                &object_map(json!({"dagen": 2})),
                day(),
            )
            .unwrap();
        cell.decide(
            &service,
            &[],
            LAW,
            "1",
            &app.id,
            &Map::new(),
            &Map::new(),
            day(),
        )
        .unwrap()
        .remove(0)
    };
    let decided = decide(&mut cell);
    // Two more, announced below with an earlier and a later day.
    let second = decide(&mut cell);
    let third = decide(&mut cell);
    assert_eq!(decided.fields["besluit_datum"], json!(ON));
    assert!(!decided.fields.contains_key("bekendmaking_datum"));
    assert_eq!(decided.outputs["verlof_verleend"], json!(true));

    let later = common::day("2026-10-15");
    // What the announcement asks of whoever records it must be given, and
    // nothing else may be.
    let missing = cell
        .announce(&service, &[], &decided.id, &Map::new(), later)
        .unwrap_err();
    assert!(
        missing.to_string().contains("asks 'verzonden_door'"),
        "{missing}"
    );
    let unknown = cell
        .announce(
            &service,
            &[],
            &decided.id,
            &object_map(json!({"verzonden_door": "de administratie", "kleur": "rood"})),
            later,
        )
        .unwrap_err();
    assert!(
        unknown
            .to_string()
            .contains("'kleur' is no parameter of the BEKENDMAKING"),
        "{unknown}"
    );
    let announced = cell
        .announce(
            &service,
            &[],
            &decided.id,
            &object_map(json!({"verzonden_door": "de administratie"})),
            later,
        )
        .unwrap();
    assert_eq!(announced.kind, "BEKENDMAKING");
    assert_eq!(announced.refers_to.as_deref(), Some(decided.id.as_str()));
    assert_eq!(announced.fields["bekendmaking_datum"], json!("2026-10-15"));
    assert_eq!(
        announced.fields["verzonden_door"],
        json!("de administratie")
    );

    // A decision is announced once: a second announcement would move the
    // period that counts from it (Awb 6:8).
    let again = cell
        .announce(
            &service,
            &[],
            &decided.id,
            &object_map(json!({"verzonden_door": "de administratie"})),
            later,
        )
        .unwrap_err();
    assert!(
        again.to_string().contains("is announced already"),
        "{again}"
    );

    // An earlier day of announcement is the recorder's to give, a later
    // one is not.
    let before = cell
        .announce(
            &service,
            &[],
            &second.id,
            &object_map(
                json!({"verzonden_door": "de administratie", "bekendmaking_datum": "2026-10-01"}),
            ),
            later,
        )
        .unwrap_err();
    assert!(
        before
            .to_string()
            .contains("the day of the decision it announces"),
        "{before}"
    );
    // Compared as days, not as text: an unpadded day is still before.
    let unpadded = cell
        .announce(
            &service,
            &[],
            &second.id,
            &object_map(json!({"verzonden_door": "x", "bekendmaking_datum": "2026-10-2"})),
            later,
        )
        .unwrap_err();
    assert!(
        unpadded
            .to_string()
            .contains("the day of the decision it announces"),
        "{unpadded}"
    );
    let earlier = cell
        .announce(
            &service,
            &[],
            &second.id,
            &object_map(
                json!({"verzonden_door": "de administratie", "bekendmaking_datum": "2026-10-14"}),
            ),
            later,
        )
        .unwrap();
    assert_eq!(earlier.fields["bekendmaking_datum"], json!("2026-10-14"));
    let after = cell
        .announce(
            &service,
            &[],
            &third.id,
            &object_map(json!({"verzonden_door": "x", "bekendmaking_datum": "2026-10-16"})),
            later,
        )
        .unwrap_err();
    assert!(
        after
            .to_string()
            .contains("is never later than its recording"),
        "{after}"
    );
}

#[test]
fn a_procedure_without_a_stage_for_the_decision_is_a_setup_error() {
    let general = GENERAL_LAW.replace("act: BESCHIKKING", "act: ADVIES");
    let service = service_of(&[&general, SPECIAL_LAW]);
    let e = decision::derive(&service, LAW, "1", day()).unwrap_err();
    let Error::Setup(message) = &e else {
        panic!("not a setup error: {e}");
    };
    assert!(
        message.contains("has no stage that performs an act of kind BESCHIKKING"),
        "{message}"
    );
}

/// An application that came in on Friday and that the cell records on
/// Monday is dated Friday when the recorder says so, and the period that
/// runs from it counts from Friday (RFC-062, P14). Without that the date is
/// the day of recording.
#[test]
fn an_application_recorded_later_counts_from_the_day_it_came_in() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut cell = bare_cell("fictieve_school");
    let monday = common::day("2026-10-12");
    let app = cell
        .record_submission(
            &service,
            &[],
            LAW,
            "1",
            None,
            &object_map(json!({"dagen": 2, "aanvraag_datum": "2026-10-09"})),
            monday,
        )
        .unwrap();
    assert_eq!(app.fields["aanvraag_datum"], json!("2026-10-09"));
    assert_eq!(app.supplied_dates, ["aanvraag_datum"]);
    let outputs = cell.submission_outputs(&service, &[], &app.id).unwrap();
    assert_eq!(outputs["beslistermijn_einddatum"], json!("2026-12-04"));

    let later = cell
        .record_submission(
            &service,
            &[],
            LAW,
            "1",
            None,
            &object_map(json!({"dagen": 1})),
            monday,
        )
        .unwrap();
    assert_eq!(later.fields["aanvraag_datum"], json!("2026-10-12"));
    assert!(later.supplied_dates.is_empty());
}
