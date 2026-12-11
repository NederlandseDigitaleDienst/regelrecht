//! A value that enters a declared field is held against the type the field
//! declares (RFC-055, "Where a value meets a declaration"): a parameter when
//! the article is called, an input when it is first read. A string in the
//! form `YYYY-MM-DD` becomes a date in a field declared `date`, and an integer
//! becomes its text in a field declared `string`.
//!
//! The law here is a toy, written for the engine.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;

use regelrecht_engine::{EngineError, LawExecutionService, Value};
use serde_json::json;

const DATE: &str = "2025-06-01";

const LAW: &str = r#"
$id: wet_velden
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: De registratie bevat de geboortedatum en de leeftijd.
    machine_readable:
      execution:
        parameters:
          - name: bsn
            type: string
            required: true
          - name: dag
            type: date
          - name: namen
            type: array
          - name: code
            type: string
        input:
          - name: geboortedatum
            type: date
            source: {}
          - name: sterfdatum
            type: date
            nullable: true
            source: {}
          - name: leeftijd
            type: number
            source: {}
          - name: registratienummer
            type: string
            source: {}
        output:
          - name: dag_terug
            type: date
          - name: geboortejaar
            type: number
          - name: sterfdatum_terug
            type: date
            nullable: true
          - name: leeftijd_terug
            type: number
          - name: namen_terug
            type: array
          - name: code_terug
            type: string
          - name: registratienummer_terug
            type: string
        actions:
          - output: dag_terug
            value: $dag
          - output: geboortejaar
            value:
              operation: DATE_PART
              date: $geboortedatum
              in: year
          - output: leeftijd_terug
            value: $leeftijd
          - output: sterfdatum_terug
            value: $sterfdatum
          - output: namen_terug
            value: $namen
          - output: code_terug
            value: $code
          - output: registratienummer_terug
            value: $registratienummer
"#;

fn params(value: serde_json::Value) -> BTreeMap<String, Value> {
    match Value::from(value) {
        Value::Object(map) => map,
        other => panic!("not an object: {other:?}"),
    }
}

/// A service whose register holds one row for person `1`.
fn service(row: serde_json::Value) -> LawExecutionService {
    let mut service = LawExecutionService::new();
    service.load_law(LAW).unwrap();
    let mut row = params(row);
    row.insert("bsn".to_string(), Value::String("1".to_string()));
    service
        .register_dict_source_for_law("wet_velden", "register", "bsn", vec![row], 10)
        .unwrap();
    service
}

fn output(
    service: &LawExecutionService,
    name: &str,
    parameters: serde_json::Value,
) -> Result<Value, EngineError> {
    service
        .evaluate_law_output("wet_velden", name, params(parameters), DATE)
        .map(|result| result.outputs[name].clone())
}

#[test]
fn a_date_written_as_text_is_a_date_once_it_is_in_a_date_parameter() {
    let service = service(json!({ "leeftijd": 30 }));
    let dag = output(
        &service,
        "dag_terug",
        json!({ "bsn": "1", "dag": "2025-03-01" }),
    )
    .unwrap();
    assert_eq!(dag, Value::Date("2025-03-01".parse().unwrap()));
}

#[test]
fn text_that_is_no_calendar_day_is_refused_in_a_date_parameter() {
    let service = service(json!({ "leeftijd": 30 }));
    for no_date in ["2025-02-30", "1 maart 2025", ""] {
        let error =
            output(&service, "dag_terug", json!({ "bsn": "1", "dag": no_date })).unwrap_err();
        assert!(
            matches!(&error, EngineError::InvalidDate(message)
                if message.contains("parameter 'dag' of wet_velden")),
            "{no_date:?}: {error}"
        );
    }
}

#[test]
fn a_value_of_another_type_is_refused_in_a_parameter() {
    let service = service(json!({ "leeftijd": 30 }));
    for (parameters, expected, actual) in [
        (
            json!({ "bsn": 1.5 }),
            "string for parameter 'bsn'",
            "number",
        ),
        (
            json!({ "bsn": "1", "dag": 20250301 }),
            "date for parameter 'dag'",
            "number",
        ),
        (
            json!({ "bsn": "1", "dag": true }),
            "date for parameter 'dag'",
            "boolean",
        ),
        (
            json!({ "bsn": "1", "namen": "Ada" }),
            "array for parameter 'namen'",
            "string",
        ),
    ] {
        let error = output(&service, "leeftijd_terug", parameters.clone()).unwrap_err();
        assert!(
            matches!(&error, EngineError::TypeMismatch { expected: e, actual: a }
                if e.contains(expected) && a == actual),
            "{parameters}: {error}"
        );
    }
    // A date becomes its text only in a string field.
    let mut parameters = params(json!({ "bsn": "1" }));
    parameters.insert(
        "namen".to_string(),
        Value::Date("2025-03-01".parse().unwrap()),
    );
    let error = service
        .evaluate_law_output("wet_velden", "leeftijd_terug", parameters, DATE)
        .unwrap_err();
    assert!(
        matches!(&error, EngineError::TypeMismatch { expected: e, actual: a }
            if e.contains("array for parameter 'namen'") && a == "date"),
        "{error}"
    );
}

#[test]
fn a_list_enters_a_parameter_declared_an_array() {
    let service = service(json!({ "leeftijd": 30 }));
    let namen = output(
        &service,
        "namen_terug",
        json!({ "bsn": "1", "namen": ["Ada", "Bob"] }),
    )
    .unwrap();
    assert_eq!(namen, Value::from(json!(["Ada", "Bob"])));
}

#[test]
fn a_date_a_source_delivers_as_text_is_a_date_once_read() {
    let service = service(json!({
        "leeftijd": 30,
        "geboortedatum": "1995-04-12",
        "sterfdatum": "2020-01-31"
    }));
    let jaar = output(&service, "geboortejaar", json!({ "bsn": "1" })).unwrap();
    assert_eq!(jaar, Value::Int(1995));
    // Passed on unchanged, the input shows what it became: a date, not the
    // text the source delivered.
    let dag = output(&service, "sterfdatum_terug", json!({ "bsn": "1" })).unwrap();
    assert_eq!(dag, Value::Date("2020-01-31".parse().unwrap()));
}

#[test]
fn a_source_value_of_another_type_is_refused_when_the_input_is_read() {
    let service = service(json!({ "leeftijd": "dertig", "geboortedatum": "12-04-1995" }));
    let error = output(&service, "leeftijd_terug", json!({ "bsn": "1" })).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("expected number for input 'leeftijd' of wet_velden, got string"),
        "{error}"
    );
    let error = output(&service, "geboortejaar", json!({ "bsn": "1" })).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("input 'geboortedatum' of wet_velden is declared a date"),
        "{error}"
    );
}

#[test]
fn an_input_that_is_not_read_is_not_checked() {
    // `leeftijd` holds text, and nothing that is asked for reads it (RFC-043).
    let service = service(json!({ "leeftijd": "dertig", "geboortedatum": "1995-04-12" }));
    let jaar = output(&service, "geboortejaar", json!({ "bsn": "1" })).unwrap();
    assert_eq!(jaar, Value::Int(1995));
}

#[test]
fn an_absence_is_left_to_the_nullability_check() {
    let service = service(json!({ "leeftijd": 30, "sterfdatum": null }));
    let dag = output(&service, "sterfdatum_terug", json!({ "bsn": "1" })).unwrap();
    assert_eq!(dag, Value::Null);
}

#[test]
fn a_value_passed_under_the_name_of_an_input_is_held_against_the_input_when_read() {
    let service = service(json!({ "leeftijd": 30, "geboortedatum": "1995-04-12" }));
    // Passed, it takes the place of what the register holds.
    let jaar = output(
        &service,
        "geboortejaar",
        json!({ "bsn": "1", "geboortedatum": "2001-01-01" }),
    )
    .unwrap();
    assert_eq!(jaar, Value::Int(2001));
    let error = output(
        &service,
        "leeftijd_terug",
        json!({ "bsn": "1", "leeftijd": "dertig" }),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("expected number for input 'leeftijd' of wet_velden, got string"),
        "{error}"
    );
    // Nothing that is asked for reads `leeftijd`, so what was passed for it
    // is not looked at (RFC-043).
    let jaar = output(
        &service,
        "geboortejaar",
        json!({ "bsn": "1", "leeftijd": "dertig" }),
    )
    .unwrap();
    assert_eq!(jaar, Value::Int(1995));
}

#[test]
fn the_reference_date_enters_a_date_parameter_as_its_day() {
    let service = service(json!({ "leeftijd": 30 }));
    let reference = json!({ "iso": "2025-06-01", "year": 2025, "month": 6, "day": 1 });
    let dag = output(
        &service,
        "dag_terug",
        json!({ "bsn": "1", "dag": reference }),
    )
    .unwrap();
    assert_eq!(dag, Value::Date("2025-06-01".parse().unwrap()));
    // The reference date the engine builds holds its day as a date.
    let mut parameters = params(json!({ "bsn": "1" }));
    parameters.insert(
        "dag".to_string(),
        Value::from(json!({ "year": 2025, "month": 6, "day": 1 })),
    );
    if let Some(Value::Object(reference)) = parameters.get_mut("dag") {
        reference.insert(
            "iso".to_string(),
            Value::Date("2025-06-01".parse().unwrap()),
        );
    }
    let dag = service
        .evaluate_law_output("wet_velden", "dag_terug", parameters, DATE)
        .unwrap()
        .outputs["dag_terug"]
        .clone();
    assert_eq!(dag, Value::Date("2025-06-01".parse().unwrap()));
    // A record without a day is no date.
    let error = output(
        &service,
        "dag_terug",
        json!({ "bsn": "1", "dag": { "year": 2025 } }),
    )
    .unwrap_err();
    assert!(
        error
            .to_string()
            .contains("expected date for parameter 'dag' of wet_velden, got object"),
        "{error}"
    );
}

#[test]
fn a_date_enters_a_string_parameter_as_its_text() {
    let service = service(json!({ "leeftijd": 30 }));
    let mut parameters = params(json!({ "bsn": "1" }));
    parameters.insert(
        "code".to_string(),
        Value::Date("2025-03-01".parse().unwrap()),
    );
    let code = service
        .evaluate_law_output("wet_velden", "code_terug", parameters, DATE)
        .unwrap()
        .outputs["code_terug"]
        .clone();
    assert_eq!(code, Value::String("2025-03-01".to_string()));
}

#[test]
fn an_integer_enters_a_string_parameter_as_its_text() {
    let service = service(json!({ "leeftijd": 30 }));
    let code = output(
        &service,
        "code_terug",
        json!({ "bsn": 999993653, "code": 6201 }),
    )
    .unwrap();
    assert_eq!(code, Value::String("6201".to_string()));
}

#[test]
fn an_integer_a_source_delivers_for_a_string_input_is_its_text_once_read() {
    let service = service(json!({ "leeftijd": 30, "registratienummer": 12345 }));
    let nummer = output(&service, "registratienummer_terug", json!({ "bsn": "1" })).unwrap();
    assert_eq!(nummer, Value::String("12345".to_string()));
}

#[test]
fn a_decimal_is_refused_in_a_string_input() {
    // Its notation is gone once it is a number: `1.50` would come back as
    // `1.5`, which is not what was written.
    let service = service(json!({ "leeftijd": 30, "registratienummer": 1.5 }));
    let error = output(&service, "registratienummer_terug", json!({ "bsn": "1" })).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("expected string for input 'registratienummer' of wet_velden, got number"),
        "{error}"
    );
}

/// A law that passes a number and a date on to `wet_velden`, whose fields
/// declare them `string`.
const CALLER: &str = r#"
$id: wet_aanroeper
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: De aanroeper geeft een code en een dag door.
    machine_readable:
      execution:
        parameters:
          - name: getal
            type: number
          - name: dag
            type: date
        input:
          - name: code_als_tekst
            type: string
            source:
              regulation: wet_velden
              output: code_terug
              parameters:
                bsn: $getal
                code: $getal
          - name: dag_als_tekst
            type: string
            source:
              regulation: wet_velden
              output: code_terug
              parameters:
                bsn: $getal
                code: $dag
        output:
          - name: code_doorgegeven
            type: string
          - name: dag_doorgegeven
            type: string
        actions:
          - output: code_doorgegeven
            value: $code_als_tekst
          - output: dag_doorgegeven
            value: $dag_als_tekst
"#;

fn caller() -> LawExecutionService {
    let mut service = service(json!({ "leeftijd": 30 }));
    service.load_law(CALLER).unwrap();
    service
}

fn caller_output(name: &str) -> Result<Value, EngineError> {
    caller()
        .evaluate_law_output(
            "wet_aanroeper",
            name,
            params(json!({ "getal": 6201, "dag": "2025-03-01" })),
            DATE,
        )
        .map(|result| result.outputs[name].clone())
}

#[test]
fn a_number_one_law_passes_to_a_string_parameter_of_another_arrives_as_its_text() {
    assert_eq!(
        caller_output("code_doorgegeven").unwrap(),
        Value::String("6201".to_string())
    );
}

#[test]
fn a_date_one_law_passes_to_a_string_parameter_of_another_arrives_as_its_text() {
    assert_eq!(
        caller_output("dag_doorgegeven").unwrap(),
        Value::String("2025-03-01".to_string())
    );
}

#[test]
fn an_integer_the_law_computes_for_a_string_output_is_refused() {
    // The conversions are for values whose writer the format does not
    // control; the law that computes an output declares it as it is. Where
    // the type check sees the integer it refuses the law (rule T4), so this
    // one reads it from a record, whose fields nothing declares.
    let law = r#"
$id: wet_berekend_getal
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het kenmerk is het nummer uit de registratie.
    machine_readable:
      execution:
        parameters:
          - name: rij
            type: object
        output:
          - name: getal_als_tekst
            type: string
        actions:
          - output: getal_als_tekst
            value: $rij.getal
"#;
    let mut service = LawExecutionService::new();
    service.load_law(law).unwrap();
    let error = service
        .evaluate_law_output(
            "wet_berekend_getal",
            "getal_als_tekst",
            params(json!({ "rij": { "getal": 6201 } })),
            DATE,
        )
        .unwrap_err();
    assert!(
        matches!(&error, EngineError::TypeMismatch { expected, actual }
            if expected.contains("string for output 'getal_als_tekst' of wet_berekend_getal")
                && actual == "number"),
        "{error}"
    );
}

/// A law with an open term filled by its default, and an output that a date
/// literal fills.
fn term_law(term_type: &str, default: &str) -> String {
    format!(
        r#"
$id: wet_term
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Bij regeling wordt een waarde vastgesteld.
    machine_readable:
      open_terms:
        - id: waarde
          type: {term_type}
          required: true
          default:
            actions:
              - output: waarde
                value: {default}
      execution:
        output:
          - name: waarde_terug
            type: {term_type}
          - name: ingang
            type: date
        actions:
          - output: waarde_terug
            value: $waarde
          - output: ingang
            value: '2025-07-01'
"#
    )
}

fn term_output(law: &str, name: &str) -> Result<Value, EngineError> {
    let mut service = LawExecutionService::new();
    service.load_law(law).unwrap();
    service
        .evaluate_law_output("wet_term", name, BTreeMap::new(), DATE)
        .map(|result| result.outputs[name].clone())
}

#[test]
fn a_default_gives_its_term_a_value_of_the_declared_type() {
    let law = term_law("number", "12");
    assert_eq!(term_output(&law, "waarde_terug").unwrap(), Value::Int(12));
    let law = term_law("string", "12");
    let error = term_output(&law, "waarde_terug").unwrap_err();
    assert!(
        matches!(&error, EngineError::TypeMismatch { expected, actual }
            if expected.contains("string for open term 'waarde' of wet_term")
                && actual == "number"),
        "{error}"
    );
}

#[test]
fn a_date_literal_fills_an_output_declared_a_date_as_a_date() {
    let law = term_law("number", "12");
    assert_eq!(
        term_output(&law, "ingang").unwrap(),
        Value::Date("2025-07-01".parse().unwrap())
    );
}

#[test]
fn an_override_puts_a_value_of_the_replaced_outputs_type_in_its_place() {
    let general = r#"
$id: wet_algemeen
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: De code is A.
    machine_readable:
      execution:
        output:
          - name: code
            type: string
        actions:
          - output: code
            value: A
"#;
    let special = |value: &str, output_type: &str| {
        format!(
            r#"
$id: wet_bijzonder
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: In afwijking daarvan is de code anders.
    machine_readable:
      overrides:
        - law: wet_algemeen
          article: '1'
          output: code
      execution:
        output:
          - name: code
            type: {output_type}
        actions:
          - output: code
            value: {value}
  - number: '2'
    text: Het gevolg is de code.
    machine_readable:
      execution:
        input:
          - name: code
            type: string
            source:
              regulation: wet_algemeen
              output: code
        output:
          - name: gevolg
            type: string
        actions:
          - output: gevolg
            value: $code
"#
        )
    };
    let code = |special: &str| {
        let mut service = LawExecutionService::new();
        service.load_law(general).unwrap();
        service.load_law(special).unwrap();
        service
            // The special rule applies within an execution its own law
            // starts (RFC-007).
            .evaluate_law_output("wet_bijzonder", "gevolg", BTreeMap::new(), DATE)
            .map(|result| result.outputs["gevolg"].clone())
    };
    assert_eq!(
        code(&special("B", "string")).unwrap(),
        Value::String("B".to_string())
    );
    let error = code(&special("5", "number")).unwrap_err();
    assert!(
        matches!(&error, EngineError::TypeMismatch { expected, actual }
            if expected.contains("string for override of output 'code' of wet_algemeen")
                && actual == "number"),
        "{error}"
    );
}

#[test]
fn a_regulation_fills_an_open_term_with_a_value_of_the_terms_type() {
    let delegating = r#"
$id: wet_delegerend
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Bij regeling wordt een code vastgesteld.
    machine_readable:
      open_terms:
        - id: code
          type: string
          required: true
      execution:
        output:
          - name: code_terug
            type: string
        actions:
          - output: code_terug
            value: $code
"#;
    let regulation = |output_type: &str, value: &str| {
        format!(
            r#"
$id: regeling_code
regulatory_layer: MINISTERIELE_REGELING
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: De code is vastgesteld.
    machine_readable:
      implements:
        - law: wet_delegerend
          article: '1'
          open_term: code
      execution:
        output:
          - name: code
            type: {output_type}
        actions:
          - output: code
            value: {value}
"#
        )
    };
    let code = |regulation: &str| {
        let mut service = LawExecutionService::new();
        service.load_law(delegating).unwrap();
        service.load_law(regulation).unwrap();
        service
            .evaluate_law_output("wet_delegerend", "code_terug", BTreeMap::new(), DATE)
            .map(|result| result.outputs["code_terug"].clone())
    };
    assert_eq!(
        code(&regulation("string", "B7")).unwrap(),
        Value::String("B7".to_string())
    );
    // What the regulation computes is held to the term's declaration; the
    // conversions on entry do not apply to it.
    let error = code(&regulation("number", "5")).unwrap_err();
    assert!(
        matches!(&error, EngineError::TypeMismatch { expected, actual }
            if expected.contains("string for open term 'code' of wet_delegerend")
                && actual == "number"),
        "{error}"
    );
}

#[test]
fn a_finding_passed_under_the_terms_id_enters_the_term_as_its_type() {
    // A finding can arrive other than through the caller's findings: under
    // the term's id among the parameters, as a decision value or
    // `parameters_from` passes it on (RFC-045 §5). It enters as any finding:
    // the integer for the `string` term shows that; the date would come back
    // as one through its `date` output in any case.
    let law = r#"
$id: wet_oordeel
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Het bestuursorgaan stelt de ingangsdatum en de code per geval vast.
    machine_readable:
      open_terms:
        - id: ingangsdatum
          type: date
          required: true
          decided_per_case_by: bestuursorgaan
        - id: code
          type: string
          required: true
          decided_per_case_by: bestuursorgaan
      execution:
        output:
          - name: ingang
            type: date
          - name: code_terug
            type: string
        actions:
          - output: ingang
            value: $ingangsdatum
          - output: code_terug
            value: $code
"#;
    let mut service = LawExecutionService::new();
    service.load_law(law).unwrap();
    let result = service
        .evaluate_law(
            "wet_oordeel",
            &["ingang", "code_terug"],
            params(json!({ "ingangsdatum": "2026-05-01", "code": 6201 })),
            DATE,
        )
        .unwrap();
    assert_eq!(
        result.outputs["ingang"],
        Value::Date("2026-05-01".parse().unwrap())
    );
    assert_eq!(
        result.outputs["code_terug"],
        Value::String("6201".to_string())
    );
}

#[test]
fn a_date_the_law_computes_for_a_string_output_is_refused() {
    // A date becomes its text only where it enters a `string` field
    // (conversion 6), not where the law computes it. Where the type check
    // sees the date it refuses the law (rule T4), so this one takes it out
    // of a list, whose elements nothing declares.
    let law = r#"
$id: wet_berekend
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: De einddatum is een maand na de ingangsdatum.
    machine_readable:
      execution:
        output:
          - name: einddatum
            type: string
        actions:
          - output: einddatum
            value:
              operation: FOREACH
              collection:
                operation: LIST
                items:
                  - operation: DATE_ADD
                    date: '2025-01-31'
                    months: 1
              as: dag
              body: $dag
              combine: ONLY
"#;
    let mut service = LawExecutionService::new();
    service.load_law(law).unwrap();
    let error = service
        .evaluate_law_output("wet_berekend", "einddatum", BTreeMap::new(), DATE)
        .unwrap_err();
    assert!(
        matches!(&error, EngineError::TypeMismatch { expected, actual }
            if expected.contains("string for output 'einddatum' of wet_berekend")
                && actual == "date"),
        "{error}"
    );
}

#[test]
fn an_override_of_an_output_a_hook_filled_has_the_outputs_type() {
    // The host declares the term but computes it in no action of its own:
    // a hook fills it after the actions, and the override replaces what the
    // hook gave. That path is held to the declaration as the action loop is.
    let host = r#"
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
        actions:
          - output: toegekend
            value: true
"#;
    let hook = r#"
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
    let special = |value: &str, output_type: &str| {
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
            type: {output_type}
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
        service.load_law(host).unwrap();
        service.load_law(hook).unwrap();
        service.load_law(special).unwrap();
        service
            .evaluate_law_output("wet_afwijkend", "gevolg", BTreeMap::new(), DATE)
            .map(|result| result.outputs["gevolg"].clone())
    };
    // A number in its place reaches the reading law, so the override
    // applied.
    assert_eq!(gevolg(&special("4", "number")).unwrap(), Value::Int(4));
    let error = gevolg(&special("vier", "string")).unwrap_err();
    assert!(
        matches!(&error, EngineError::TypeMismatch { expected, actual }
            if expected.contains("number for override of output 'termijn_weken' of wet_gastheer")
                && actual == "string"),
        "{error}"
    );
}

/// A decision whose article reads a register number and a start date, and
/// declares a term and an end date that no action of its own computes: hooks
/// fill those.
const HOOK_HOST: &str = r#"
$id: wet_besluit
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
          - name: kenmerk
            type: string
            source: {}
          - name: ingang
            type: date
            source: {}
        output:
          - name: toegekend
            type: boolean
          - name: termijn_weken
            type: number
          - name: einde
            type: date
          - name: kenmerk_terug
            type: string
          - name: ingang_terug
            type: date
        actions:
          - output: toegekend
            value: true
          - output: kenmerk_terug
            value: $kenmerk
          - output: ingang_terug
            value: $ingang
"#;

/// A hook on every decision that produces `value` under `output`, declared
/// `ty`, before or after the actions of its host.
fn decision_hook(hook_point: &str, output: &str, ty: &str, value: &str) -> String {
    format!(
        r#"
$id: wet_haak
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Bij een besluit geldt dit.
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

/// The output `name` of the host with `hook` loaded beside it.
fn hooked_output(hook: &str, name: &str) -> Result<Value, EngineError> {
    let mut service = LawExecutionService::new();
    service.load_law(HOOK_HOST).unwrap();
    service.load_law(hook).unwrap();
    service
        .evaluate_law("wet_besluit", &["toegekend", name], BTreeMap::new(), DATE)
        .map(|result| result.outputs[name].clone())
}

#[test]
fn a_hook_value_of_another_type_than_the_output_it_fills_is_refused() {
    // A hook produces an ordinary output, and the host declares the field
    // it lands in: the value is held as what an action computes for that
    // output is.
    for hook_point in ["post_actions", "pre_actions"] {
        let hook = decision_hook(hook_point, "termijn_weken", "string", "zes");
        let error = hooked_output(&hook, "termijn_weken").unwrap_err();
        assert!(
            matches!(&error, EngineError::TypeMismatch { expected, actual }
                if expected == "number for output 'termijn_weken' of wet_besluit"
                    && actual == "string"),
            "{hook_point}: {error}"
        );
        let fitting = decision_hook(hook_point, "termijn_weken", "number", "6");
        assert_eq!(
            hooked_output(&fitting, "termijn_weken").unwrap(),
            Value::Int(6),
            "{hook_point}"
        );
    }
}

#[test]
fn a_day_a_hook_writes_as_text_for_a_date_output_is_a_date() {
    // Conversion 1, as for what an action computes; text that is no day is
    // refused.
    for hook_point in ["post_actions", "pre_actions"] {
        let hook = decision_hook(hook_point, "einde", "string", "'2026-05-01'");
        assert_eq!(
            hooked_output(&hook, "einde").unwrap(),
            Value::Date("2026-05-01".parse().unwrap()),
            "{hook_point}"
        );
        let no_day = decision_hook(hook_point, "einde", "string", "binnenkort");
        let error = hooked_output(&no_day, "einde").unwrap_err();
        assert!(
            matches!(&error, EngineError::InvalidDate(message)
                if message.contains("output 'einde' of wet_besluit is declared a date")),
            "{hook_point}: {error}"
        );
    }
}

#[test]
fn a_pre_hook_value_of_another_type_than_the_input_it_stands_in_for_is_refused() {
    let hook = decision_hook("pre_actions", "ingang", "boolean", "true");
    let error = hooked_output(&hook, "ingang_terug").unwrap_err();
    assert!(
        matches!(&error, EngineError::TypeMismatch { expected, actual }
            if expected == "date for input 'ingang' of wet_besluit" && actual == "boolean"),
        "{error}"
    );
}

#[test]
fn a_pre_hook_value_enters_the_input_it_stands_in_for_as_a_value_from_a_source_does() {
    // The entry conversions: a number for a `string` input arrives as its
    // text (conversion 7), and a day written as text for a `date` input as
    // a date (conversion 1).
    let number = decision_hook("pre_actions", "kenmerk", "number", "6201");
    assert_eq!(
        hooked_output(&number, "kenmerk_terug").unwrap(),
        Value::String("6201".to_string())
    );
    let day = decision_hook("pre_actions", "ingang", "string", "'2026-05-01'");
    assert_eq!(
        hooked_output(&day, "ingang_terug").unwrap(),
        Value::Date("2026-05-01".parse().unwrap())
    );
}
