//! A step or a projection that addresses an act by the record it refers to
//! (`record: {kind, refers_to: {kind, article}}`, schema v0.10.0, RFC-062)
//! takes only an act whose referred record is of that article and of that
//! kind, the kind compared by its full name.
//!
//! A fictional law takes an application and a decision under one article,
//! and its procedure ends in a notice (MEDEDELING) after the decision. A
//! notice carries the article of the record it refers to, so a notice of
//! the application and a notice of the decision rest on the same article;
//! only the kind of the record they refer to tells them apart. Every name
//! here is made up.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use chrono::NaiveDate;
use regelrecht_engine::{ChronicleRecord, LawExecutionService, Value};

const V0_10_0: &str = "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json";

const LAW: &str = r#"
$id: wet_mededeling_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: soorten
    text: Na een aanvraag volgt een besluit, en na het besluit een mededeling.
    machine_readable:
      act_kinds:
        - kind: AANVRAAG
        - kind: BESLUIT
        - kind: MEDEDELING
      procedure_transitions:
        - {from: {kind: AANVRAAG}, to: {kind: BESLUIT}}
        - {from: {kind: BESLUIT}, to: {kind: MEDEDELING}}
  - number: '1'
    text: Het college beslist op de aanvraag van een vergunning.
    machine_readable:
      execution:
        acts:
          - kind: AANVRAAG
          - kind: BESLUIT
            outputs: [verleend]
        output:
          - {name: verleend, type: boolean}
        actions:
          - {output: verleend, value: true}
"#;

/// One aggregate per application, with a step on the notice of the
/// application and one on the notice of the decision: two steps on notices
/// under the same article, apart by the kind of the record referred to.
const REDUCTION: &str = r#"
$id: reductie_mededeling_fictief
regulatory_layer: REDUCTIE
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: aanvraag
    text: t
    machine_readable:
      projection:
        per: {kind: wet_mededeling_fictief#AANVRAAG, article: wet_mededeling_fictief#1}
        state:
          - {name: aanvraag_meegedeeld, type: string, nullable: true}
          - {name: besluit_meegedeeld, type: string, nullable: true}
        steps:
          - record:
              kind: wet_mededeling_fictief#MEDEDELING
              refers_to:
                kind: wet_mededeling_fictief#AANVRAAG
                article: wet_mededeling_fictief#1
            actions:
              - {output: aanvraag_meegedeeld, value: $record.id}
          - record:
              kind: wet_mededeling_fictief#MEDEDELING
              refers_to:
                kind: wet_mededeling_fictief#BESLUIT
                article: wet_mededeling_fictief#1
            actions:
              - {output: besluit_meegedeeld, value: $record.id}
"#;

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()
}

fn record(id: &str, kind: &str, refers_to: Option<&str>) -> ChronicleRecord {
    ChronicleRecord {
        id: id.to_string(),
        kind: kind.to_string(),
        basis: "wet_mededeling_fictief#1".to_string(),
        fact: None,
        recorded_on: day(),
        refers_to: refers_to.map(str::to_string),
        fields: BTreeMap::new(),
        outputs: BTreeMap::new(),
    }
}

fn state(records: &[ChronicleRecord]) -> BTreeMap<String, Value> {
    let mut service = LawExecutionService::new();
    service.load_law(&format!("{V0_10_0}{LAW}")).unwrap();
    service.load_law(&format!("{V0_10_0}{REDUCTION}")).unwrap();
    service
        .aggregates(
            "reductie_mededeling_fictief#aanvraag",
            records,
            &BTreeMap::new(),
            "2026-03-01",
        )
        .unwrap()
        .into_iter()
        .find(|a| a.root == "a")
        .unwrap()
        .state
}

#[test]
fn a_step_takes_only_the_act_that_refers_to_a_record_of_its_kind() {
    let records = [
        record("a", "AANVRAAG", None),
        record("b", "BESLUIT", Some("a")),
        record("m1", "MEDEDELING", Some("a")),
        record("m2", "MEDEDELING", Some("b")),
    ];
    let state = state(&records);
    assert_eq!(state["aanvraag_meegedeeld"], Value::String("m1".into()));
    assert_eq!(state["besluit_meegedeeld"], Value::String("m2".into()));
}

#[test]
fn an_act_that_refers_to_a_record_of_another_kind_takes_no_step() {
    let records = [
        record("a", "AANVRAAG", None),
        record("b", "BESLUIT", Some("a")),
        record("m2", "MEDEDELING", Some("b")),
    ];
    let state = state(&records);
    assert_eq!(state["aanvraag_meegedeeld"], Value::Null);
    assert_eq!(state["besluit_meegedeeld"], Value::String("m2".into()));
}

/// The kind is compared by its owner: a BESLUIT another regelwerk declares
/// is not the BESLUIT of this one, though the short names agree.
#[test]
fn a_kind_of_the_same_short_name_from_another_regelwerk_is_not_it() {
    // Only the step on the notice of the other regelwerk's BESLUIT.
    let reduction = REDUCTION
        .replace(
            "          - record:
              kind: wet_mededeling_fictief#MEDEDELING
              refers_to:
                kind: wet_mededeling_fictief#AANVRAAG
                article: wet_mededeling_fictief#1
            actions:
              - {output: aanvraag_meegedeeld, value: $record.id}
",
            "",
        )
        .replace(
            "                kind: wet_mededeling_fictief#BESLUIT",
            "                kind: wet_ander_fictief#BESLUIT",
        );
    assert!(
        !reduction.contains("aanvraag_meegedeeld, value"),
        "{reduction}"
    );
    let other = r#"
$id: wet_ander_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Er is een besluit.
    machine_readable:
      act_kinds:
        - kind: BESLUIT
"#;
    let mut service = LawExecutionService::new();
    service.load_law(&format!("{V0_10_0}{LAW}")).unwrap();
    service.load_law(&format!("{V0_10_0}{other}")).unwrap();
    service.load_law(&format!("{V0_10_0}{reduction}")).unwrap();
    let records = [
        record("a", "AANVRAAG", None),
        record("b", "BESLUIT", Some("a")),
        record("m2", "MEDEDELING", Some("b")),
    ];
    let state = service
        .aggregates(
            "reductie_mededeling_fictief#aanvraag",
            &records,
            &BTreeMap::new(),
            "2026-03-01",
        )
        .unwrap()
        .into_iter()
        .find(|a| a.root == "a")
        .unwrap()
        .state;
    assert_eq!(state["besluit_meegedeeld"], Value::Null);
}
