//! A required fact may name the kind of act an instance of it is
//! (`facts[].kind`, schema v0.10.0, RFC-062). Recording it performs that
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
$schema: https://regelrecht.rijks.app/schema/v0.10.0/schema.json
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
      facts:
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
          applies_to: {kind: UITREIKING}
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
            regelrecht_engine::FactAct {
                fact: "pas_uitgereikt",
                refers_to: None,
            },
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
            regelrecht_engine::FactAct {
                fact: "pas_uitgereikt",
                refers_to: None,
            },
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
            regelrecht_engine::FactAct {
                fact: "pas_besteld",
                refers_to: None,
            },
            BTreeMap::new(),
            Call::default(),
            DATE,
        )
        .unwrap_err();
    assert!(e.to_string().contains("names no kind of act"), "{e}");
}

/// Another fictional regelwerk that declares a kind of the same short name,
/// UITREIKING, with a date field of its own.
const OTHER_LAW: &str = r#"
$id: wet_vergunning_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: De vergunning wordt uitgereikt.
    machine_readable:
      act_kinds:
        - kind: UITREIKING
          fields:
            - {name: dag_van_overhandiging, type: date, act_date: true}
"#;

fn handed_out(service: &LawExecutionService) -> regelrecht_engine::Result<Value> {
    let parameters = BTreeMap::from([(
        "dag_van_uitreiking".to_string(),
        Value::String(DATE.to_string()),
    )]);
    service
        .execute_fact_act_in(
            "wet_pas_fictief",
            "2",
            regelrecht_engine::FactAct {
                fact: "pas_uitgereikt",
                refers_to: None,
            },
            parameters,
            Call::default(),
            DATE,
        )
        .map(|(_, result)| {
            result
                .outputs
                .get("geldig_tot")
                .cloned()
                .unwrap_or(Value::Null)
        })
}

/// A kind of act has an owner (RFC-062). Where two regelwerken declare a
/// kind of one short name, the short name is ambiguous where it is used, and
/// the error names both; the full name `<law>#<KIND>` says which is meant,
/// and its date fields and hooks are its owner's only.
#[test]
fn a_kind_of_act_belongs_to_the_regelwerk_that_declares_it() {
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    service.load_law(OTHER_LAW).unwrap();
    let e = handed_out(&service).unwrap_err().to_string();
    assert!(
        e.contains("wet_pas_fictief") && e.contains("wet_vergunning_fictief"),
        "{e}"
    );

    let owned = LAW
        .replace(
            "kind: UITREIKING\n          parameters",
            "kind: wet_pas_fictief#UITREIKING\n          parameters",
        )
        .replace("{kind: UITREIKING}", "{kind: wet_pas_fictief#UITREIKING}");
    let mut service = LawExecutionService::new();
    service.load_law(&owned).unwrap();
    service.load_law(OTHER_LAW).unwrap();
    assert_eq!(
        handed_out(&service).unwrap(),
        Value::Date("2027-06-01".parse().unwrap())
    );
    assert_eq!(
        service
            .act_date_of_kind("wet_pas_fictief#UITREIKING", DATE)
            .unwrap(),
        ["dag_van_uitreiking"]
    );
    assert_eq!(
        service
            .act_date_of_kind("wet_vergunning_fictief#UITREIKING", DATE)
            .unwrap(),
        ["dag_van_overhandiging"]
    );
}

/// A pass whose article 6 grants or refuses it, the variant following from
/// `verleend`, and whose article 7 hooks on a hand-out of a granted pass
/// only (`variant: TOEKENNING`). Article 1 to 3 are those of [`LAW`].
fn law_with_a_decision() -> String {
    format!(
        "{}{}",
        LAW.trim_start(),
        r#"  - number: '6'
    text: De pas wordt verleend of geweigerd.
    machine_readable:
      execution:
        acts:
          - kind: BESLUIT
            legal_character: BESCHIKKING
            variant: $soort
        output:
          - {name: verleend, type: boolean}
          - {name: soort, type: string}
        actions:
          - {output: verleend, value: true}
          - output: soort
            value:
              operation: IF
              cases:
                - {when: $verleend, then: TOEKENNING}
              default: AFWIJZING
  - number: '7'
    text: Een verleende pas die is uitgereikt, wordt geregistreerd.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: UITREIKING, variant: TOEKENNING}
      execution:
        output:
          - {name: geregistreerd, type: boolean}
        actions:
          - {output: geregistreerd, value: true}
"#
    )
}

/// An act refers to the record it concerns, such as the beschikking an
/// issue hands out (RFC-062): a hook on the act narrowed by `variant` fires
/// when that record's decision is of that variant, which may follow from
/// its outputs.
#[test]
fn an_act_concerns_the_record_it_refers_to() {
    let mut service = LawExecutionService::new();
    service.load_law(&law_with_a_decision()).unwrap();
    let hand_out = |verleend: bool| {
        let soort = if verleend { "TOEKENNING" } else { "AFWIJZING" };
        let outputs = BTreeMap::from([
            ("verleend".to_string(), Value::Bool(verleend)),
            ("soort".to_string(), Value::String(soort.to_string())),
        ]);
        let (_, result) = service
            .execute_fact_act_in(
                "wet_pas_fictief",
                "2",
                regelrecht_engine::FactAct {
                    fact: "pas_uitgereikt",
                    refers_to: Some(regelrecht_engine::Concerning {
                        basis: "wet_pas_fictief#6",
                        outputs: &outputs,
                    }),
                },
                BTreeMap::from([(
                    "dag_van_uitreiking".to_string(),
                    Value::String(DATE.to_string()),
                )]),
                Call::default(),
                DATE,
            )
            .unwrap();
        result.outputs.contains_key("geregistreerd")
    };
    assert!(hand_out(true));
    assert!(!hand_out(false));
}
