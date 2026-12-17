//! A stage gives a field of its act the date of the act (`act_date`, schema
//! v0.10.0, RFC-062). The engine has no clock: in a run through the procedure
//! the caller gives that date, as any other the stage requires, and the
//! engine yields until it does.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::{ExecutionOutcome, LawExecutionService, Value};
use std::collections::BTreeMap;

const DATE: &str = "2026-06-01";

const LAW: &str = r#"
$id: wet_act_date
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
procedure:
  - id: besluit
    default: true
    applies_to: {legal_character: BESCHIKKING}
    stages:
      - name: BESLUIT
        act: BESCHIKKING
        act_date: [besluit_datum]
      - name: BEKENDMAKING
        act: BEKENDMAKING
        act_date: [bekendmaking_datum]
articles:
  - number: '1'
    text: Het besluit.
    machine_readable:
      execution:
        produces: {legal_character: BESCHIKKING}
        output:
          - {name: verleend, type: boolean}
        actions:
          - {output: verleend, value: true}
  - number: '2'
    text: De bekendmaking vermeldt de dag.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {act: BEKENDMAKING}
      execution:
        parameters:
          - {name: bekendmaking_datum, type: date}
        output:
          - {name: bekendgemaakt_op, type: date}
        actions:
          - {output: bekendgemaakt_op, value: $bekendmaking_datum}
"#;

fn date(s: &str) -> Value {
    Value::String(s.to_string())
}

#[test]
fn a_stage_waits_for_the_date_of_its_act() {
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    let start = BTreeMap::from([("besluit_datum".to_string(), date(DATE))]);
    let state = match service
        .execute_stage("wet_act_date", "verleend", None, start, DATE)
        .unwrap()
    {
        ExecutionOutcome::Yielded {
            state,
            pending_inputs,
            ..
        } => {
            assert_eq!(pending_inputs, ["bekendmaking_datum"]);
            state
        }
        other => panic!("expected a yield at BEKENDMAKING, got {other:?}"),
    };
    let given = BTreeMap::from([("bekendmaking_datum".to_string(), date("2026-06-03"))]);
    match service
        .execute_stage("wet_act_date", "verleend", Some(state), given, DATE)
        .unwrap()
    {
        ExecutionOutcome::Complete(result) => {
            assert_eq!(
                result
                    .outputs
                    .get("bekendgemaakt_op")
                    .map(|v| v.to_string()),
                Some(date("2026-06-03").to_string())
            );
        }
        other => panic!("expected the procedure to complete, got {other:?}"),
    }
}

/// What a stage requires includes each field under `act_date` as a date, and
/// the stage keeps that list, so a runtime that fills dates knows which get
/// the date of the act.
#[test]
fn what_a_stage_requires_names_the_dates_of_the_act() {
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    let stage = service
        .procedure_stage("wet_act_date", "1", "BEKENDMAKING", DATE)
        .unwrap();
    assert_eq!(stage.requires.len(), 1);
    assert_eq!(stage.requires[0].name, "bekendmaking_datum");
    assert_eq!(stage.act_date, ["bekendmaking_datum"]);
}
