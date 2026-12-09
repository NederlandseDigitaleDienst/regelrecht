//! A number that crosses a field with a declared `precision` has no more
//! decimals than that (RFC-055, "Precision"): a parameter and an input where
//! they enter, and every output where it is computed, one only another action
//! reads included. The engine reports such a number and never rounds it; a
//! rulework that rounds says so with `ROUND`, `CEIL` or `FLOOR`. While the
//! rules of RFC-055 are reported (`typecheck::REPORTED`) the report is a
//! warning in the log and the value goes on as it is; once they refuse, it
//! is the error `PrecisionExceeded`. The tests hold for both.
//!
//! The laws here are toys, written for the engine.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "common/log.rs"]
mod log;

use std::collections::BTreeMap;

use log::logged;
use regelrecht_engine::diagnostic::Severity;
use regelrecht_engine::typecheck::REPORTED;
use regelrecht_engine::{EngineError, LawExecutionService, Value};
use serde_json::json;

const DATE: &str = "2025-06-01";

/// An allowance of a share of an amount. The checker sees no decimals in a
/// product of two fields, so what the fields hold decides at run time.
const LAW: &str = r#"
$id: wet_toeslag
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: De toeslag is een aandeel van het bedrag, afgerond op hele centen.
    machine_readable:
      execution:
        parameters:
          - name: bsn
            type: string
            required: true
          - name: bedrag
            type: amount
            type_spec:
              precision: 0
          - name: aandeel
            type: number
            type_spec:
              unit: ratio
              precision: 2
        input:
          - name: korting
            type: amount
            type_spec:
              precision: 0
            source: {}
          - name: opslag
            type: amount
            type_spec:
              precision: 0
            source: {}
        output:
          - name: deel
            type: amount
            type_spec:
              precision: 0
          - name: toeslag
            type: amount
            type_spec:
              precision: 0
          - name: toeslag_via_deel
            type: amount
            type_spec:
              precision: 0
          - name: deel_in_tienden
            type: amount
            type_spec:
              precision: 1
          - name: vrij_deel
            type: amount
          - name: na_korting
            type: amount
          - name: met_opslag
            type: amount
        actions:
          - output: deel
            value:
              operation: MULTIPLY
              values:
                - $bedrag
                - $aandeel
          - output: toeslag
            value:
              operation: ROUND
              precision: 0
              value:
                operation: MULTIPLY
                values:
                  - $bedrag
                  - $aandeel
          - output: toeslag_via_deel
            value:
              operation: ROUND
              precision: 0
              value: $deel
          - output: deel_in_tienden
            value:
              operation: MULTIPLY
              values:
                - $bedrag
                - $aandeel
          - output: vrij_deel
            value:
              operation: MULTIPLY
              values:
                - $bedrag
                - $aandeel
          - output: na_korting
            value:
              operation: SUBTRACT
              values:
                - $bedrag
                - $korting
          - output: met_opslag
            value:
              operation: ADD
              values:
                - $bedrag
                - $opslag
"#;

fn params(value: serde_json::Value) -> BTreeMap<String, Value> {
    match Value::from(value) {
        Value::Object(map) => map,
        other => panic!("not an object: {other:?}"),
    }
}

/// A number as it is written, whether the engine holds it as an integer or
/// as a fraction.
fn written(value: &Value) -> String {
    match value {
        Value::Int(number) => number.to_string(),
        Value::Decimal(number) => number.to_string(),
        other => panic!("not a number: {other:?}"),
    }
}

/// A service whose register holds `korting` for person `1`.
fn service(korting: &serde_json::Value) -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    let row = params(json!({ "bsn": "1", "korting": korting }));
    service
        .register_dict_source_for_law("wet_toeslag", "register", "bsn", vec![row], 10)
        .unwrap();
    service
}

fn output(name: &str, parameters: serde_json::Value) -> Result<Value, EngineError> {
    service(&json!(100))
        .evaluate_law_output("wet_toeslag", name, params(parameters), DATE)
        .map(|result| result.outputs[name].clone())
}

/// `run` meets a number with more decimals than its field declares, and the
/// engine reports it with `message`. While RFC-055's rules are reported the
/// engine logs the message as a warning and computes on with the value as
/// it is, which makes the result `unrounded`; once they refuse, the message
/// is that of the `PrecisionExceeded` the run fails with.
fn assert_exceeded(
    run: impl FnOnce() -> Result<Value, EngineError>,
    message: &str,
    unrounded: &str,
) {
    let (result, log) = logged(run);
    match result {
        Ok(value) => {
            assert_eq!(REPORTED, Severity::Warning, "let through: {value:?}");
            assert!(log.contains("WARN"), "{log}");
            assert!(log.contains(message), "{log}");
            assert_eq!(written(&value), unrounded);
        }
        Err(error) => {
            assert_eq!(REPORTED, Severity::Error, "refused: {error}");
            assert!(
                matches!(error, EngineError::PrecisionExceeded { .. }),
                "{error:?}"
            );
            assert_eq!(error.to_string(), message);
        }
    }
}

/// `run` meets no number with more decimals than declared: the engine logs
/// nothing about precision, and the result is `expected`.
fn assert_kept(run: impl FnOnce() -> Result<Value, EngineError>, expected: &str) {
    let (result, log) = logged(run);
    assert_eq!(written(&result.unwrap()), expected);
    assert!(!log.contains("declares precision"), "{log}");
}

#[test]
fn a_parameter_with_more_decimals_than_declared_is_reported_where_it_enters() {
    assert_exceeded(
        || {
            output(
                "vrij_deel",
                json!({ "bsn": "1", "bedrag": 1000.5, "aandeel": 0.25 }),
            )
        },
        "parameter 'bedrag' of wet_toeslag declares precision 0 and received 1000.5",
        "250.125",
    );
    assert_exceeded(
        || {
            output(
                "vrij_deel",
                json!({ "bsn": "1", "bedrag": 1000, "aandeel": 0.125 }),
            )
        },
        "parameter 'aandeel' of wet_toeslag declares precision 2 and received 0.125",
        "125",
    );
}

#[test]
fn a_parameter_with_no_more_decimals_than_declared_enters_as_it_is() {
    let deel = output(
        "vrij_deel",
        json!({ "bsn": "1", "bedrag": 1001, "aandeel": 0.25 }),
    )
    .unwrap();
    // Not rounded on the way in or out: a quarter of 1001.
    assert_eq!(written(&deel), "250.25");
    // A whole number written with a decimal point is a whole number.
    let deel = output(
        "vrij_deel",
        json!({ "bsn": "1", "bedrag": 1000.0, "aandeel": 0.5 }),
    )
    .unwrap();
    assert_eq!(written(&deel), "500");
}

#[test]
fn an_input_with_more_decimals_than_declared_is_reported_when_it_is_read() {
    let evaluate = |korting: serde_json::Value, name: &str| {
        service(&korting)
            .evaluate_law_output(
                "wet_toeslag",
                name,
                params(json!({ "bsn": "1", "bedrag": 1000, "aandeel": 0.5 })),
                DATE,
            )
            .map(|result| result.outputs[name].clone())
    };
    assert_eq!(written(&evaluate(json!(100), "na_korting").unwrap()), "900");
    assert_exceeded(
        || evaluate(json!(99.5), "na_korting"),
        "input 'korting' of wet_toeslag declares precision 0 and received 99.5",
        "900.5",
    );
    // An input no action reads is not held against anything (RFC-043).
    assert_eq!(written(&evaluate(json!(99.5), "vrij_deel").unwrap()), "500");
}

#[test]
fn a_value_passed_under_the_name_of_an_input_is_held_against_its_precision() {
    let with_opslag = |opslag: serde_json::Value| {
        output(
            "met_opslag",
            json!({ "bsn": "1", "bedrag": 1000, "aandeel": 0.5, "opslag": opslag }),
        )
    };
    assert_eq!(written(&with_opslag(json!(25)).unwrap()), "1025");
    assert_exceeded(
        || with_opslag(json!(25.75)),
        "input 'opslag' of wet_toeslag declares precision 0 and received 25.75",
        "1025.75",
    );
}

#[test]
fn an_output_with_more_decimals_than_declared_is_reported_and_not_rounded() {
    assert_exceeded(
        || {
            output(
                "deel",
                json!({ "bsn": "1", "bedrag": 1001, "aandeel": 0.25 }),
            )
        },
        "output 'deel' of wet_toeslag declares precision 0 and received 250.25",
        "250.25",
    );
    // The same value in an output that declares one decimal: two is one too
    // many, and a value with one decimal fits.
    let tenths = |bedrag: i64| {
        output(
            "deel_in_tienden",
            json!({ "bsn": "1", "bedrag": bedrag, "aandeel": 0.25 }),
        )
    };
    assert_exceeded(
        || tenths(1001),
        "output 'deel_in_tienden' of wet_toeslag declares precision 1 and received 250.25",
        "250.25",
    );
    assert_eq!(written(&tenths(1002).unwrap()), "250.5");
    // Where the value fits, the output is what was computed.
    let deel = output(
        "deel",
        json!({ "bsn": "1", "bedrag": 1000, "aandeel": 0.25 }),
    )
    .unwrap();
    assert_eq!(written(&deel), "250");
}

#[test]
fn an_intermediate_output_is_held_against_its_precision_too() {
    // `toeslag_via_deel` rounds, but reads `deel`, which declares whole cents
    // and is not whole: the engine refuses where `deel` is computed.
    assert_exceeded(
        || {
            output(
                "toeslag_via_deel",
                json!({ "bsn": "1", "bedrag": 1001, "aandeel": 0.25 }),
            )
        },
        "output 'deel' of wet_toeslag declares precision 0 and received 250.25",
        "250",
    );
    let toeslag = output(
        "toeslag_via_deel",
        json!({ "bsn": "1", "bedrag": 1000, "aandeel": 0.25 }),
    )
    .unwrap();
    assert_eq!(written(&toeslag), "250");
}

#[test]
fn a_rounding_makes_the_value_fit_its_output() {
    let toeslag = output(
        "toeslag",
        json!({ "bsn": "1", "bedrag": 1001, "aandeel": 0.25 }),
    )
    .unwrap();
    assert_eq!(written(&toeslag), "250");
    // A tie goes away from zero, as the rulework's ROUND says, not the field.
    let toeslag = output(
        "toeslag",
        json!({ "bsn": "1", "bedrag": 1002, "aandeel": 0.25 }),
    )
    .unwrap();
    assert_eq!(written(&toeslag), "251");
}

#[test]
fn an_output_without_precision_takes_any_number_of_decimals() {
    let deel = output(
        "vrij_deel",
        json!({ "bsn": "1", "bedrag": 1001, "aandeel": 0.25 }),
    )
    .unwrap();
    assert_eq!(written(&deel), "250.25");
}

#[test]
fn an_override_is_held_against_the_precision_of_the_output_it_replaces() {
    let general = r#"
$id: wet_algemeen
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het tarief is 12.
    machine_readable:
      execution:
        output:
          - name: tarief
            type: number
            type_spec:
              precision: 0
        actions:
          - output: tarief
            value: 12
"#;
    let special = |value: &str| {
        format!(
            r#"
$id: wet_bijzonder
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: In afwijking daarvan is het tarief anders.
    machine_readable:
      overrides:
        - law: wet_algemeen
          article: '1'
          output: tarief
      execution:
        output:
          - name: tarief
            type: number
        actions:
          - output: tarief
            value: {value}
  - number: '2'
    text: Het gevolg is het tarief.
    machine_readable:
      execution:
        input:
          - name: tarief
            type: number
            source:
              regulation: wet_algemeen
              output: tarief
        output:
          - name: gevolg
            type: number
        actions:
          - output: gevolg
            value: $tarief
"#
        )
    };
    let gevolg = |special: &str| {
        let mut service = LawExecutionService::new();
        service.load_law(general).unwrap();
        service.load_law(special).unwrap();
        service
            .evaluate_law_output("wet_bijzonder", "gevolg", BTreeMap::new(), DATE)
            .map(|result| result.outputs["gevolg"].clone())
    };
    assert_kept(|| gevolg(&special("15")), "15");
    assert_exceeded(
        || gevolg(&special("15.5")),
        "override of output 'tarief' of wet_algemeen declares precision 0 and received 15.5",
        "15.5",
    );
}

/// A decision whose term of weeks no action of its own computes.
const HOOK_HOST: &str = r#"
$id: wet_gastheer
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het besluit op de aanvraag.
    machine_readable:
      execution:
        produces:
          legal_character: BESCHIKKING
        output:
          - name: toegekend
            type: boolean
          - name: termijn_weken
            type: number
            type_spec:
              precision: 0
        actions:
          - output: toegekend
            value: true
"#;

/// The hook that fills the term of [`HOOK_HOST`].
const HOOK: &str = r#"
$id: wet_termijn
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Bij een besluit geldt een termijn van zes weken.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            legal_character: BESCHIKKING
            stage: BESLUIT
      execution:
        output:
          - name: termijn_weken
            type: number
        actions:
          - output: termijn_weken
            value: 6
"#;

#[test]
fn an_override_of_an_output_a_hook_filled_is_held_against_its_precision() {
    // The host computes the term in no action of its own: a hook fills it,
    // and the override replaces what the hook gave.
    let special = |value: &str| {
        format!(
            r#"
$id: wet_afwijkend
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: In afwijking daarvan is de termijn anders.
    machine_readable:
      overrides:
        - law: wet_gastheer
          article: '1'
          output: termijn_weken
      execution:
        output:
          - name: termijn_weken
            type: number
        actions:
          - output: termijn_weken
            value: {value}
  - number: '2'
    text: Het gevolg is de termijn.
    machine_readable:
      execution:
        input:
          - name: termijn
            type: number
            source:
              regulation: wet_gastheer
              output: termijn_weken
        output:
          - name: gevolg
            type: number
        actions:
          - output: gevolg
            value: $termijn
"#
        )
    };
    let gevolg = |special: &str| {
        let mut service = LawExecutionService::new();
        service.load_law(HOOK_HOST).unwrap();
        service.load_law(HOOK).unwrap();
        service.load_law(special).unwrap();
        service
            .evaluate_law_output("wet_afwijkend", "gevolg", BTreeMap::new(), DATE)
            .map(|result| result.outputs["gevolg"].clone())
    };
    assert_eq!(written(&gevolg(&special("4")).unwrap()), "4");
    assert_exceeded(
        || gevolg(&special("4.5")),
        "override of output 'termijn_weken' of wet_gastheer declares precision 0 and received 4.5",
        "4.5",
    );
}

/// A decision with a fee the article declares in whole numbers: the output
/// `leges`, which no action computes, and the input `grondslag`, which the
/// action for `dubbel` reads.
const FEE_HOST: &str = r#"
$id: wet_leges
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het besluit op de aanvraag.
    machine_readable:
      execution:
        produces:
          legal_character: BESCHIKKING
        input:
          - name: grondslag
            type: number
            type_spec:
              precision: 0
            source: {}
        output:
          - name: toegekend
            type: boolean
          - name: leges
            type: number
            type_spec:
              precision: 0
          - name: dubbel
            type: number
        actions:
          - output: toegekend
            value: true
          - output: dubbel
            value:
              operation: MULTIPLY
              values:
                - $grondslag
                - 2
"#;

/// A hook on every decision that produces `value` under `output`, before
/// or after the actions of its host (`pre_actions`, `post_actions`).
fn fee_hook(hook_point: &str, output: &str, value: &str) -> String {
    typed_fee_hook(hook_point, output, "number", value)
}

fn typed_fee_hook(hook_point: &str, output: &str, ty: &str, value: &str) -> String {
    format!(
        r#"
$id: wet_tarief
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Bij een besluit gelden leges.
    machine_readable:
      hooks:
        - hook_point: {hook_point}
          applies_to:
            legal_character: BESCHIKKING
            stage: BESLUIT
      execution:
        output:
          - name: {output}
            type: {ty}
        actions:
          - output: {output}
            value: {value}
"#
    )
}

fn fee_output(hook: &str, name: &str) -> Result<Value, EngineError> {
    let mut service = LawExecutionService::new();
    service.load_law(FEE_HOST).unwrap();
    service.load_law(hook).unwrap();
    service
        .evaluate_law("wet_leges", &["toegekend", name], BTreeMap::new(), DATE)
        .map(|result| result.outputs[name].clone())
}

#[test]
fn what_a_hook_fills_into_an_output_of_its_host_is_held_against_its_precision() {
    for hook_point in ["post_actions", "pre_actions"] {
        assert_kept(
            || fee_output(&fee_hook(hook_point, "leges", "40"), "leges"),
            "40",
        );
        assert_exceeded(
            || fee_output(&fee_hook(hook_point, "leges", "40.5"), "leges"),
            "output 'leges' of wet_leges declares precision 0 and received 40.5",
            "40.5",
        );
    }
}

#[test]
fn what_a_pre_hook_gives_for_an_input_of_its_host_is_held_against_its_precision() {
    assert_kept(
        || fee_output(&fee_hook("pre_actions", "grondslag", "20"), "dubbel"),
        "40",
    );
    assert_exceeded(
        || fee_output(&fee_hook("pre_actions", "grondslag", "20.5"), "dubbel"),
        "input 'grondslag' of wet_leges declares precision 0 and received 20.5",
        "41",
    );
}

#[test]
fn a_hook_value_of_another_type_than_declared_passes_as_it_is() {
    // Only the precision of a hook value is held; its type is not, and the
    // value is not converted to the declared one.
    for hook_point in ["post_actions", "pre_actions"] {
        let hook = typed_fee_hook(hook_point, "leges", "string", "veertig");
        let (result, log) = logged(|| fee_output(&hook, "leges"));
        assert_eq!(result.unwrap(), Value::String("veertig".to_string()));
        assert!(!log.contains("declares precision"), "{log}");
    }
}

/// A law that leaves a rate open, in tenths of a percent at the finest
/// (`precision: 1`, schema v0.9.0), and gives it back. `term` adds lines to
/// the term: a default, or who decides it per case. What fills the term reads
/// the parameter `gegeven`, of which the checker sees no decimals, so the
/// engine decides when the law runs.
fn rate_law(term: &str) -> String {
    format!(
        r#"
$id: wet_tarief
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het tarief wordt bij regeling vastgesteld.
    machine_readable:
      open_terms:
        - id: tarief
          type: number
          type_spec:
            unit: percentage
            precision: 1
          required: true
{term}
      execution:
        parameters:
          - name: gegeven
            type: number
        output:
          - name: tarief_terug
            type: number
            type_spec:
              unit: percentage
        actions:
          - output: tarief_terug
            value: $tarief
"#
    )
}

const RATE_DEFAULT: &str = "          default:\n            actions:\n              - output: tarief\n                value: $gegeven";

const RATE_REGULATION: &str = r#"
$id: regeling_tarief
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het tarief is het gegeven tarief.
    machine_readable:
      implements:
        - law: wet_tarief
          article: '1'
          open_term: tarief
      execution:
        parameters:
          - name: gegeven
            type: number
        output:
          - name: tarief
            type: number
            type_spec:
              unit: percentage
        actions:
          - output: tarief
            value: $gegeven
"#;

/// The rate [`rate_law`] gives back with `term` on its term, the laws in
/// `others` loaded beside it, and `parameters` passed.
fn rate(term: &str, others: &[&str], parameters: serde_json::Value) -> Result<Value, EngineError> {
    let mut service = LawExecutionService::new();
    service.load_law(&rate_law(term)).unwrap();
    for other in others {
        service.load_law(other).unwrap();
    }
    service
        .evaluate_law_output("wet_tarief", "tarief_terug", params(parameters), DATE)
        .map(|result| result.outputs["tarief_terug"].clone())
}

const RATE_EXCEEDED: &str = "'tarief' of wet_tarief declares precision 1 and received 20.55";

#[test]
fn a_default_is_held_against_the_precision_its_open_term_declares() {
    assert_exceeded(
        || rate(RATE_DEFAULT, &[], json!({ "gegeven": 20.55 })),
        &format!("open term {RATE_EXCEEDED}"),
        "20.55",
    );
    assert_kept(
        || rate(RATE_DEFAULT, &[], json!({ "gegeven": 20.5 })),
        "20.5",
    );
}

#[test]
fn an_implementation_is_held_against_the_precision_its_open_term_declares() {
    assert_exceeded(
        || rate("", &[RATE_REGULATION], json!({ "gegeven": 20.55 })),
        &format!("open term {RATE_EXCEEDED}"),
        "20.55",
    );
    assert_kept(
        || rate("", &[RATE_REGULATION], json!({ "gegeven": 20.5 })),
        "20.5",
    );
}

#[test]
fn a_finding_is_held_against_the_precision_its_open_term_declares() {
    let per_case = "          decided_per_case_by: de inspecteur";
    assert_exceeded(
        || rate(per_case, &[], json!({ "tarief": 20.55 })),
        &format!("finding for open term {RATE_EXCEEDED}"),
        "20.55",
    );
    assert_kept(|| rate(per_case, &[], json!({ "tarief": 20.5 })), "20.5");
}
