//! A parameter a caller passes as unknown (RFC-036): a form that asks one
//! question after another passes every question not yet answered as an
//! Unknown, and reads from the outcome which of them the law still needs.
//! `AND`, `OR` and `IF` are Kleene: a definite operand settles the result,
//! and then the unknown one is not missing. These tests pin that a fact the
//! law no longer reads does not stand in the outcome's missing facts.
//!
//! The parameters are optional (`required: false`): a required parameter
//! passed as unknown names nobody and is refused at the top (RFC-036,
//! `required_parameter_for_nobody` in `service.rs`).

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::{LawExecutionService, MissingKind, Value};
use std::collections::BTreeMap;

/// A fictional regeling: a starter is someone who was not established before
/// and had few grants; a branch picks the amount by the kind of costs.
const REGELING: &str = r#"
$id: onbekende_parameter
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: Starter is wie niet eerder gevestigd was en weinig subsidies kreeg.
    machine_readable:
      execution:
        parameters:
          - name: nieuw_gevestigd
            type: boolean
            required: false
          - name: aantal_subsidies
            type: number
            required: false
          - name: vast_bedrag
            type: boolean
            required: false
          - name: werkelijke_kosten
            type: number
            required: false
          - name: al_vrijgesteld
            type: boolean
            required: false
        output:
          - name: is_starter
            type: boolean
          - name: kosten
            type: number
          - name: vrijgesteld
            type: boolean
        actions:
          - output: is_starter
            value:
              operation: AND
              conditions:
                - $nieuw_gevestigd
                - operation: LESS_THAN
                  subject: $aantal_subsidies
                  value: 3
          - output: kosten
            value:
              operation: IF
              cases:
                - when: $vast_bedrag
                  then: 100
              default: $werkelijke_kosten
          - output: vrijgesteld
            value:
              operation: OR
              conditions:
                - $al_vrijgesteld
                - $nieuw_gevestigd
"#;

const WET: &str = "onbekende_parameter";

/// The value `naam` as a form that has not answered it passes it.
fn onbekend(naam: &str) -> Value {
    Value::unknown(WET, naam, MissingKind::NotPassed)
}

/// Every parameter of the regeling, the answered ones as given and the
/// others unknown.
fn invoer(gegeven: &[(&str, Value)]) -> BTreeMap<String, Value> {
    [
        "nieuw_gevestigd",
        "aantal_subsidies",
        "vast_bedrag",
        "werkelijke_kosten",
        "al_vrijgesteld",
    ]
    .iter()
    .map(|naam| {
        let waarde = gegeven
            .iter()
            .find(|(n, _)| n == naam)
            .map_or_else(|| onbekend(naam), |(_, w)| w.clone());
        ((*naam).to_string(), waarde)
    })
    .collect()
}

/// The names the outcome `output` misses, on `gegeven`.
fn ontbreekt(output: &str, gegeven: &[(&str, Value)]) -> Vec<String> {
    let mut service = LawExecutionService::new();
    service.load_law(REGELING).unwrap();
    let result = service
        .evaluate_law_output(WET, output, invoer(gegeven), "2025-06-01")
        .unwrap();
    result.outputs[output]
        .missing_facts()
        .iter()
        .map(|f| f.name.clone())
        .collect()
}

#[test]
fn and_with_a_false_operand_does_not_miss_the_other() {
    assert_eq!(
        ontbreekt("is_starter", &[("nieuw_gevestigd", Value::Bool(false))]),
        Vec::<String>::new()
    );
    assert_eq!(
        ontbreekt("is_starter", &[("nieuw_gevestigd", Value::Bool(true))]),
        ["aantal_subsidies"]
    );
    // Neither answered: both are missing, so a form asks both.
    let mut beide = ontbreekt("is_starter", &[]);
    beide.sort();
    assert_eq!(beide, ["aantal_subsidies", "nieuw_gevestigd"]);
}

#[test]
fn or_with_a_true_operand_does_not_miss_the_other() {
    assert_eq!(
        ontbreekt("vrijgesteld", &[("al_vrijgesteld", Value::Bool(true))]),
        Vec::<String>::new()
    );
    assert_eq!(
        ontbreekt("vrijgesteld", &[("al_vrijgesteld", Value::Bool(false))]),
        ["nieuw_gevestigd"]
    );
}

#[test]
fn if_misses_only_the_branch_its_condition_takes() {
    assert_eq!(
        ontbreekt("kosten", &[("vast_bedrag", Value::Bool(true))]),
        Vec::<String>::new()
    );
    assert_eq!(
        ontbreekt("kosten", &[("vast_bedrag", Value::Bool(false))]),
        ["werkelijke_kosten"]
    );
    // An unknown condition misses only itself: the branch comes after it.
    assert_eq!(ontbreekt("kosten", &[]), ["vast_bedrag"]);
}
