//! A procedure composed from transitions (schema v0.10.0, RFC-062): the
//! cell finds the stages of a decision by the kind of act of each node, fills
//! the field a kind of act marks with `act_date` (under `act_kinds`) with the
//! day it records the decision, and leaves any other requirement to the
//! deciding authority.

// Test helpers outside a `#[test]` fn may unwrap and panic too; that is how
// a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use common::{bare_cell, object_map, service_of};

use chrono::NaiveDate;
use regelrecht_cel::{Cell, Source, decision};
use serde_json::{Map, json};

/// The kinds of act, the transitions between them, and a hook on each act.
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
          fields:
            - {name: aanvraag_datum, type: date, act_date: true}
        - kind: BESLUIT
          fields:
            - {name: besluit_datum, type: date, act_date: true}
        - kind: BEKENDMAKING
          fields:
            - {name: bekendmaking_datum, type: date, act_date: true}
        - kind: BEZWAAR
      procedure_transitions:
        - {from: {kind: AANVRAAG}, to: {kind: BESLUIT}}
        - {from: {kind: BESLUIT}, to: {kind: BEKENDMAKING}}
  - number: '1'
    text: Een besluit wordt gemotiveerd.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BESLUIT}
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
          applies_to: {kind: AANVRAAG}
      execution:
        output:
          - {name: beslistermijn_einddatum, type: date}
        actions:
          - output: beslistermijn_einddatum
            value: {operation: DATE_ADD, date: $act.aanvraag_datum, weeks: 8}
  - number: '3'
    text: Wie het besluit verzendt, legt vast wie het verzond.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: BEKENDMAKING}
      execution:
        parameters:
          - {name: verzonden_door, type: string}
        output:
          - {name: verzending_vastgelegd, type: boolean}
          - {name: bekendgemaakt_op, type: date}
          - {name: bekendgemaakt_besluit, type: string}
          - {name: bekendgemaakt_door, type: string}
          - {name: aangevraagde_dagen, type: number, nullable: true}
        actions:
          - {output: verzending_vastgelegd, value: true}
          - {output: bekendgemaakt_op, value: $act.bekendmaking_datum}
          - {output: bekendgemaakt_besluit, value: $act.refers_to.article}
          - {output: bekendgemaakt_door, value: $verzonden_door}
          - {output: aangevraagde_dagen, value: $act.dagen}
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
    // The decision is the node of its kind; the nodes the transitions lead
    // to from it are its announcement.
    assert_eq!(names, ["BESLUIT"]);
    let announcement = shape.announcement.as_ref().unwrap();
    let announcing: Vec<&str> = announcement
        .stages
        .iter()
        .map(|s| s.stage.as_str())
        .collect();
    assert_eq!(announcement.kind, "BEKENDMAKING");
    assert_eq!(announcing, ["BEKENDMAKING"]);
    let source = |name: &str| shape.input(name).map(|i| i.source.clone());
    let announced = |name: &str| announcement.input(name).map(|i| i.source.clone());
    assert_eq!(source("besluit_datum"), Some(Source::Cell));
    assert_eq!(source("bekendmaking_datum"), None);
    assert_eq!(announced("bekendmaking_datum"), Some(Source::Cell));
    assert_eq!(announced("verzonden_door"), Some(Source::Supplied));
    // What a hook on the application asks is no part of the decision.
    assert_eq!(source("aanvraag_datum"), None);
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

/// Where the application leads on, but not to the decision, nothing orders
/// the two: the procedure has two starts, an error that names them when the
/// decision is derived (RFC-062).
#[test]
fn a_procedure_with_two_starts_is_an_error() {
    let general = GENERAL_LAW.replace(
        "{from: {kind: AANVRAAG}, to: {kind: BESLUIT}}",
        "{from: {kind: AANVRAAG}, to: {kind: BEZWAAR}}",
    );
    let service = service_of(&[&general, SPECIAL_LAW]);
    let e = decision::derive(&service, LAW, "1", day()).unwrap_err();
    assert!(e.to_string().contains("has two starts"), "{e}");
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

/// A chronicle kept before schema v0.10.0 holds a decision as a BESCHIKKING.
/// The law now takes a BESLUIT with that legal character, and the cell
/// still announces the old record: the two name the same kind (RFC-062).
#[test]
fn a_decision_recorded_as_a_beschikking_is_still_announced() {
    let service = service_of(&[GENERAL_LAW, SPECIAL_LAW]);
    let mut cell = bare_cell("fictieve_school");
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
    let decided = cell
        .decide(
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
        .remove(0);
    let mut grams = cell.grams().to_vec();
    for gram in &mut grams {
        if gram.id == decided.id {
            gram.kind = "BESCHIKKING".to_string();
        }
    }
    let dir = common::cell_tempdir();
    let mut kept =
        Cell::restore(&regelrecht_cel::Disk, "fictieve_school", dir.path(), grams).unwrap();
    let announced = kept
        .announce(
            &service,
            &[],
            &decided.id,
            &object_map(json!({"verzonden_door": "de administratie"})),
            day(),
        )
        .unwrap();
    assert_eq!(announced.kind, "BEKENDMAKING");
    assert_eq!(announced.refers_to.as_deref(), Some(decided.id.as_str()));
}

/// A decision whose variant follows from an output: it grants or refuses as
/// the case comes out.
const VARIANT_LAW: &str = r#"
$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json
$id: wet_vergunning_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het college verleent of weigert op aanvraag een vergunning.
    machine_readable:
      act_kinds:
        - extends: wet_algemeen_fictief#BESLUIT
          variants: [TOEKENNING, AFWIJZING]
      execution:
        acts:
          - kind: wet_algemeen_fictief#AANVRAAG
            parameters: [dagen]
          - kind: wet_algemeen_fictief#BESLUIT
            legal_character: BESCHIKKING
            variant: $soort_besluit
            outputs: [verleend, soort_besluit]
        parameters:
          - {name: dagen, type: number}
        output:
          - {name: verleend, type: boolean}
          - {name: soort_besluit, type: string}
        actions:
          - output: verleend
            value: {operation: LESS_THAN_OR_EQUAL, subject: $dagen, value: 3}
          - output: soort_besluit
            value:
              operation: IF
              cases:
                - {when: $verleend, then: TOEKENNING}
              default: AFWIJZING
  - number: '2'
    text: Bij de bekendmaking van een verleende vergunning wordt de vergunninghouder ingeschreven.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: wet_algemeen_fictief#BEKENDMAKING, refers_to: {kind: wet_algemeen_fictief#BESLUIT, variant: TOEKENNING}}
      execution:
        output:
          - {name: inschrijving_vereist, type: boolean}
        actions:
          - {output: inschrijving_vereist, value: true}
  - number: '3'
    text: Bij de bekendmaking van een verleende vergunning wordt vermeld hoe lang zij geldt.
    machine_readable:
      hooks:
        - hook_point: pre_actions
          applies_to: {kind: wet_algemeen_fictief#BEKENDMAKING, refers_to: {kind: wet_algemeen_fictief#BESLUIT, variant: TOEKENNING}}
      execution:
        output:
          - {name: geldigheid_vermeld, type: boolean}
        actions:
          - {output: geldigheid_vermeld, value: true}
"#;

/// A hook on the announcement of one variant fires when the cell announces
/// a decision of that variant, also where the variant follows from an
/// output of the decision, and not on the announcement of another variant
/// (RFC-062).
#[test]
fn a_hook_on_the_announcement_of_a_variant_fires_on_that_variant_only() {
    let service = service_of(&[GENERAL_LAW, VARIANT_LAW]);
    let mut cell = bare_cell("fictieve_gemeente");
    let mut announce = |dagen: i64| {
        let app = cell
            .record_submission(
                &service,
                &[],
                "wet_vergunning_fictief",
                "1",
                None,
                &object_map(json!({"dagen": dagen})),
                day(),
            )
            .unwrap();
        let decided = cell
            .decide(
                &service,
                &[],
                "wet_vergunning_fictief",
                "1",
                &app.id,
                &Map::new(),
                &Map::new(),
                day(),
            )
            .unwrap()
            .remove(0);
        cell.announce(
            &service,
            &[],
            &decided.id,
            &object_map(json!({"verzonden_door": "de administratie"})),
            day(),
        )
        .unwrap()
    };
    let granted = announce(2);
    assert_eq!(
        granted.outputs.get("inschrijving_vereist"),
        Some(&json!(true))
    );
    assert_eq!(
        granted.outputs.get("geldigheid_vermeld"),
        Some(&json!(true))
    );
    let refused = announce(9);
    for hook_output in ["inschrijving_vereist", "geldigheid_vermeld"] {
        assert!(
            !refused.outputs.contains_key(hook_output),
            "{:?}",
            refused.outputs
        );
    }
}

/// A hook reads the act it fires on as `$act`: a field of its kind, a
/// parameter of the article that performs it, and the record it refers to
/// (RFC-062). What the hook asks of the act beyond that, it declares as a
/// parameter of its own.
#[test]
fn a_hook_reads_the_act_it_fires_on() {
    let service = service_of(&[GENERAL_LAW, VARIANT_LAW]);
    let mut cell = bare_cell("fictieve_gemeente");
    let app = cell
        .record_submission(
            &service,
            &[],
            "wet_vergunning_fictief",
            "1",
            None,
            &object_map(json!({"dagen": 2})),
            day(),
        )
        .unwrap();
    let outputs = cell.submission_outputs(&service, &[], &app.id).unwrap();
    assert_eq!(outputs["beslistermijn_einddatum"], json!("2026-12-08"));
    let decided = cell
        .decide(
            &service,
            &[],
            "wet_vergunning_fictief",
            "1",
            &app.id,
            &Map::new(),
            &Map::new(),
            day(),
        )
        .unwrap()
        .remove(0);
    let announced = cell
        .announce(
            &service,
            &[],
            &decided.id,
            &object_map(json!({"verzonden_door": "de administratie"})),
            day(),
        )
        .unwrap();
    assert_eq!(
        announced.outputs.get("bekendgemaakt_op"),
        Some(&json!(day().to_string()))
    );
    assert_eq!(
        announced.outputs.get("bekendgemaakt_besluit"),
        Some(&json!("wet_vergunning_fictief#1"))
    );
    assert_eq!(
        announced.outputs.get("bekendgemaakt_door"),
        Some(&json!("de administratie"))
    );
    assert_eq!(announced.outputs.get("aangevraagde_dagen"), Some(&json!(2)));
}
