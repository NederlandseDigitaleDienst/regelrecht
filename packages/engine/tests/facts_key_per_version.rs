//! The facts an article declares sit under the key of the schema version the
//! regelwerk declares (RFC-062): `facts` from v0.10.0, `requires` before it.
//! The model reads both keys in every version; the loader refuses the one the
//! declared version does not have, an article that writes both, and on
//! v0.10.0 an entry that names no fact.
//!
//! The regelwerk here is fictional and written for the engine.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use regelrecht_engine::LawExecutionService;

fn regelwerk(version: &str, facts: &str) -> String {
    format!(
        r#"$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: wet_onderzoek_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Een onderzoek heeft plaatsgehad.
    machine_readable:
{facts}
      execution:
        parameters:
          - {{name: bsn, type: string}}
        output:
          - {{name: klaar, type: boolean}}
        actions:
          - {{output: klaar, value: true}}
"#
    )
}

fn load(version: &str, facts: &str) -> Result<(), String> {
    LawExecutionService::new()
        .load_law(&regelwerk(version, facts))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

const ENTRY: &str = "        - {fact: onderzoek, parameters: [bsn]}";

fn under(key: &str) -> String {
    format!("      {key}:\n{ENTRY}")
}

#[test]
fn each_version_loads_the_key_it_has() {
    load("v0.10.0", &under("facts")).unwrap();
    load("v0.9.0", &under("requires")).unwrap();
}

#[test]
fn requires_on_v0_10_0_is_refused() {
    let error = load("v0.10.0", &under("requires")).unwrap_err();
    assert!(error.contains("replaces by `facts`"), "{error}");
}

#[test]
fn facts_before_v0_10_0_is_refused() {
    let error = load("v0.9.0", &under("facts")).unwrap_err();
    assert!(error.contains("is from schema v0.10.0 on"), "{error}");
}

#[test]
fn both_keys_are_refused() {
    let both = format!("{}\n{}", under("facts"), under("requires"));
    let error = load("v0.10.0", &both).unwrap_err();
    assert!(error.contains("both `requires` and `facts`"), "{error}");
}

#[test]
fn a_dependency_entry_under_facts_is_refused() {
    let dependency = "      facts:\n        - {law: andere_wet, values: [regio]}";
    let error = load("v0.10.0", dependency).unwrap_err();
    assert!(error.contains("without `fact`"), "{error}");
}

#[test]
fn the_dependency_form_of_requires_still_loads_before_v0_10_0() {
    let dependency = "      requires:\n        - {law: andere_wet, values: [regio]}";
    load("v0.9.0", dependency).unwrap();
}
