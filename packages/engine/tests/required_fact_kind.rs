//! A fact is an act of a declared kind (schema v0.10.0, RFC-062), named by
//! that kind. Recording it performs that act: the hooks on that kind fire,
//! with the fields of the act, which include the field of the kind that holds
//! the date of the act. A name that is no kind of the article records
//! nothing.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::{Call, LawExecutionService, Value};
use std::collections::BTreeMap;

const DATE: &str = "2026-06-01";

/// A fictional pass that is handed out after it is granted. Article 1
/// declares the kind UITREIKING with its date field, article 2 has the
/// college perform the hand-out as an act of that kind, and article 3 hooks
/// on that kind.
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
      execution:
        acts:
          - kind: UITREIKING
            competent_authority: {name: college van burgemeester en wethouders}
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
        service.act_date_of_kind("UITREIKING", None, DATE).unwrap(),
        ["dag_van_uitreiking"]
    );
}

#[test]
fn a_hook_fires_on_a_fact_act_of_a_kind() {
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
                fact: "UITREIKING",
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
                fact: "UITREIKING",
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
fn a_name_that_is_no_kind_of_the_article_performs_no_act() {
    let service = service();
    let e = service
        .execute_fact_act_in(
            "wet_pas_fictief",
            "2",
            regelrecht_engine::FactAct {
                fact: "BESTELLING",
                refers_to: None,
            },
            BTreeMap::new(),
            Call::default(),
            DATE,
        )
        .unwrap_err();
    assert!(
        e.to_string().contains("requires no fact 'BESTELLING'"),
        "{e}"
    );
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
                fact: "UITREIKING",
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

/// A kind of act has an owner (RFC-062). A short name names the kind of its
/// own regelwerk first: another regelwerk that declares a kind of the same
/// short name does not make it ambiguous. The full name `<law>#<KIND>` says
/// which is meant from anywhere, and its date fields and hooks are its
/// owner's only.
#[test]
fn a_kind_of_act_belongs_to_the_regelwerk_that_declares_it() {
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    service.load_law(OTHER_LAW).unwrap();
    assert_eq!(
        handed_out(&service).unwrap(),
        Value::Date("2027-06-01".parse().unwrap())
    );
    assert_eq!(
        service
            .act_date_of_kind("wet_pas_fictief#UITREIKING", None, DATE)
            .unwrap(),
        ["dag_van_uitreiking"]
    );
    assert_eq!(
        service
            .act_date_of_kind("wet_vergunning_fictief#UITREIKING", None, DATE)
            .unwrap(),
        ["dag_van_overhandiging"]
    );
}

/// Where a regelwerk names a short kind it does not declare itself and two
/// others do, the short name is ambiguous, and the error names both.
#[test]
fn a_short_kind_two_other_regelwerken_declare_is_ambiguous() {
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    service.load_law(OTHER_LAW).unwrap();
    let e = service
        .act_date_of_kind("UITREIKING", Some("wet_derde_fictief"), DATE)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("wet_pas_fictief") && e.contains("wet_vergunning_fictief"),
        "{e}"
    );
    assert_eq!(
        service
            .act_date_of_kind("UITREIKING", Some("wet_vergunning_fictief"), DATE)
            .unwrap(),
        ["dag_van_overhandiging"],
        "a regelwerk that declares the short kind itself names its own"
    );
}

/// A pass whose article 6 declares the decision and its variants and grants
/// or refuses it, the variant following from `verleend`, and whose article
/// 7 hooks on a hand-out of a granted pass only (`variant: TOEKENNING`).
/// Article 1 to 3 are those of [`LAW`].
fn law_with_a_decision() -> String {
    format!(
        "{}{}",
        LAW.trim_start(),
        r#"  - number: '6'
    text: De pas wordt verleend of geweigerd.
    machine_readable:
      act_kinds:
        - kind: BESLUIT
          variants: [TOEKENNING, AFWIJZING]
      execution:
        acts:
          - kind: BESLUIT
            legal_character: BESCHIKKING
            variant: $soort
            outputs: [verleend, soort]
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
          applies_to: {kind: UITREIKING, refers_to: {kind: BESLUIT, variant: TOEKENNING}}
      execution:
        output:
          - {name: geregistreerd, type: boolean}
        actions:
          - {output: geregistreerd, value: true}
"#
    )
}

/// An act refers to the record it concerns, such as the beschikking an
/// issue hands out (RFC-062): a hook on the act narrowed by
/// `refers_to.variant` fires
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
                    fact: "UITREIKING",
                    refers_to: Some(regelrecht_engine::Concerning {
                        basis: "wet_pas_fictief#6",
                        outputs: &outputs,
                        held: &outputs,
                        variant: None,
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
