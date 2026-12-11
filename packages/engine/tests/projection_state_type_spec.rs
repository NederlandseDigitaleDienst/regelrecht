//! A property of the state of a projection that declares `type_spec`
//! (schema v0.9.0, RFC-055): it is held as a caller's parameter is. A step
//! fills a property in a unit from a source in that unit or in none, and a
//! property with a `precision` takes no number with more decimals. A
//! mismatch is an error.
//!
//! A fictional law records one fact per term set, with its length in days
//! and a fee. Every name here is made up.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "common/log.rs"]
mod log;

use std::collections::BTreeMap;

use chrono::NaiveDate;
use log::logged;
use regelrecht_engine::{ChronicleRecord, EngineError, LawExecutionService, Value};

const SCHEMA: &str = "https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.9.0/schema/v0.9.0/schema.json";

/// Article 1 requires the term that was set: its length in days and the fee
/// due for it.
fn law() -> String {
    format!(
        r#"
$schema: {SCHEMA}
$id: test_termijn
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het bestuursorgaan stelt de termijn en het daarvoor verschuldigde recht vast.
    machine_readable:
      requires:
        - fact: termijn_gesteld
          parameters: [looptijd, recht]
      execution:
        parameters:
          - {{name: looptijd, type: number, type_spec: {{unit: days}}}}
          - {{name: recht, type: amount}}
"#
    )
}

/// One aggregate per term, whose state holds the length as `looptijd` says
/// (a YAML flow mapping without the name) and the fee in whole cents.
fn reduction(looptijd: &str) -> String {
    format!(
        r#"
$schema: {SCHEMA}
$id: reductie_termijn
regulatory_layer: REDUCTIE
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: termijn
    text: t
    machine_readable:
      projection:
        per: test_termijn#1
        state:
          - {{name: looptijd, {looptijd}}}
          - {{name: recht, type: amount, type_spec: {{precision: 0}}}}
        steps:
          - record: test_termijn#1
            actions:
              - {{output: looptijd, value: $record.looptijd}}
              - {{output: recht, value: $record.recht}}
"#
    )
}

const IN_DAYS: &str = "type: number, type_spec: {unit: days}";
const IN_MONTHS: &str = "type: number, type_spec: {unit: months}";
const NO_UNIT: &str = "type: number";

/// What a step that fills a property in months from a field in days is
/// refused with.
const OTHER_UNIT: &str =
    "sets 'looptijd', which is in months, from $record.looptijd, which is in days";

fn load(looptijd: &str) -> Result<LawExecutionService, EngineError> {
    let mut service = LawExecutionService::new();
    service.load_law(&law())?;
    service.load_law(&reduction(looptijd))?;
    Ok(service)
}

fn term_set(recht: Value) -> ChronicleRecord {
    ChronicleRecord {
        id: "a".to_string(),
        kind: "EXECUTOGRAM".to_string(),
        basis: "test_termijn#1".to_string(),
        fact: Some("termijn_gesteld".to_string()),
        recorded_on: NaiveDate::from_ymd_opt(2025, 3, 1).unwrap(),
        refers_to: None,
        fields: BTreeMap::from([
            ("looptijd".to_string(), Value::Int(42)),
            ("recht".to_string(), recht),
        ]),
        outputs: BTreeMap::new(),
    }
}

/// The fee the state of the one aggregate holds after `record`.
fn fee_held(service: &LawExecutionService, record: ChronicleRecord) -> Result<Value, EngineError> {
    let aggregates = service.aggregates(
        "reductie_termijn#termijn",
        &[record],
        &BTreeMap::new(),
        "2025-03-01",
    )?;
    Ok(aggregates[0].state["recht"].clone())
}

#[test]
fn a_property_in_a_unit_is_filled_from_a_source_in_that_unit() {
    let (loaded, log) = logged(|| load(IN_DAYS));
    assert!(loaded.is_ok());
    assert!(!log.contains("unit:"), "{log}");
}

#[test]
fn a_property_in_a_unit_filled_from_another_unit_is_refused() {
    let Err(error) = load(IN_MONTHS) else {
        panic!("a step that fills months from days must be refused");
    };
    assert!(error.to_string().contains(OTHER_UNIT), "{error}");
}

#[test]
fn a_property_without_a_unit_is_not_held_against_the_unit_of_its_source() {
    let (loaded, log) = logged(|| load(NO_UNIT));
    assert!(loaded.is_ok());
    assert!(!log.contains("unit:"), "{log}");
}

#[test]
fn a_property_takes_a_number_within_its_precision_as_it_is() {
    let service = load(IN_DAYS).unwrap();
    let (held, log) = logged(|| fee_held(&service, term_set(Value::Int(1250))));
    assert_eq!(held.unwrap(), Value::Int(1250));
    assert!(!log.contains("declares precision"), "{log}");
}

#[test]
fn a_property_with_more_decimals_than_its_precision_is_refused_and_not_rounded() {
    let service = load(IN_DAYS).unwrap();
    let half_a_cent: Value = serde_json::json!(12.5).into();
    let message =
        "state property 'recht' of reductie_termijn declares precision 0 and received 12.5";
    // The refusal names the step and the record it failed on, and then why.
    let error = fee_held(&service, term_set(half_a_cent)).unwrap_err();
    let EngineError::InvalidOperation(why) = &error else {
        panic!("expected the step to be refused, got {error:?}");
    };
    assert_eq!(
        why,
        &format!(
            "the step of 'reductie_termijn' for record 'a' (test_termijn#1): it sets 'recht': {message}"
        )
    );
}
