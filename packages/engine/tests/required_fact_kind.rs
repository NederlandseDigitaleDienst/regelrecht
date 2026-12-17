//! A required fact may name the kind of act an instance of it is
//! (`requires[].kind`, schema v0.10.0, RFC-062). Recording it performs that
//! act: the hooks on that kind fire, with the fields of the fact, which
//! include the field of the kind that holds the date of the act. A fact that
//! names no kind performs no act.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::{Call, LawExecutionService, Value};
use std::collections::BTreeMap;

const DATE: &str = "2026-06-01";

/// A fictional pass that is handed out after it is granted. Article 1
/// declares the kind UITREIKING with its date field, article 2 requires the
/// hand-out as a fact of that kind, article 3 hooks on that kind, and
/// article 4 requires a fact that names no kind.
const LAW: &str = r#"
$id: wet_pas_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: De pas wordt uitgereikt.
    machine_readable:
      act_kinds:
        - kind: UITREIKING
          fields:
            - {name: dag_van_uitreiking, type: date, act_date: true}
  - number: '2'
    text: Het college reikt de pas uit.
    machine_readable:
      requires:
        - fact: pas_uitgereikt
          kind: UITREIKING
          parameters: [dag_van_uitreiking]
        - fact: pas_besteld
          parameters: [besteld_op]
      execution:
        parameters:
          - {name: dag_van_uitreiking, type: date}
          - {name: besteld_op, type: date}
  - number: '3'
    text: De pas is geldig tot een jaar na de uitreiking.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {act: UITREIKING}
      execution:
        parameters:
          - {name: dag_van_uitreiking, type: date}
        output:
          - {name: geldig_tot, type: date}
        actions:
          - output: geldig_tot
            value:
              operation: DATE_ADD
              date: $dag_van_uitreiking
              years: 1
"#;

fn service() -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    service
}

#[test]
fn a_required_fact_with_a_kind_fills_its_act_date_field() {
    let service = service();
    assert_eq!(
        service.act_date_of_kind("UITREIKING", DATE).unwrap(),
        ["dag_van_uitreiking"]
    );
}

#[test]
fn a_hook_fires_on_a_required_fact_with_a_kind() {
    let service = service();
    let parameters = BTreeMap::from([(
        "dag_van_uitreiking".to_string(),
        Value::String(DATE.to_string()),
    )]);
    let (kind, result) = service
        .execute_fact_act_in(
            "wet_pas_fictief",
            "2",
            "pas_uitgereikt",
            parameters,
            Call::default(),
            DATE,
        )
        .unwrap();
    assert_eq!(kind, "UITREIKING");
    assert_eq!(
        result.outputs.get("geldig_tot"),
        Some(&Value::Date("2027-06-01".parse().unwrap()))
    );
}

#[test]
fn a_required_fact_with_a_kind_needs_its_act_date() {
    let service = service();
    let e = service
        .execute_fact_act_in(
            "wet_pas_fictief",
            "2",
            "pas_uitgereikt",
            BTreeMap::new(),
            Call::default(),
            DATE,
        )
        .unwrap_err();
    assert!(e.to_string().contains("dag_van_uitreiking"), "{e}");
}

#[test]
fn a_required_fact_without_a_kind_performs_no_act() {
    let service = service();
    let e = service
        .execute_fact_act_in(
            "wet_pas_fictief",
            "2",
            "pas_besteld",
            BTreeMap::new(),
            Call::default(),
            DATE,
        )
        .unwrap_err();
    assert!(e.to_string().contains("names no kind of act"), "{e}");
}
