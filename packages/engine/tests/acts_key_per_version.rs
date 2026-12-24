//! The acts of an article sit under the key of the schema version the
//! regelwerk declares (RFC-062): `acts`, each act naming its `kind`, from
//! v0.10.0; `produces` before it. The model reads both keys in every version;
//! the loader refuses the one the declared version does not have.
//!
//! The regelwerk here is fictional and written for the engine.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use regelrecht_engine::LawExecutionService;

fn regelwerk(version: &str, acts: &str) -> String {
    // From v0.10.0 a regelwerk declares the kinds it names by their short
    // name; before it there are none to declare.
    let kinds = if version == "v0.10.0" {
        "      act_kinds:\n        - {kind: BESLUIT}\n"
    } else {
        ""
    };
    format!(
        r#"$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: wet_verlof_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het hoofd verleent verlof.
    machine_readable:
{kinds}      execution:
{acts}
        output:
          - {{name: verleend, type: boolean}}
        actions:
          - {{output: verleend, value: true}}
"#
    )
}

fn load(version: &str, acts: &str) -> Result<(), String> {
    LawExecutionService::new()
        .load_law(&regelwerk(version, acts))
        .map(|_| ())
        .map_err(|e| e.to_string())
}

const ACTS: &str = "        acts:\n          - {kind: BESLUIT, outputs: [verleend]}";
const PRODUCES: &str = "        produces:\n          - {type: BESLUIT}";

#[test]
fn each_version_loads_the_key_it_has() {
    load("v0.10.0", ACTS).unwrap();
    load("v0.9.0", PRODUCES).unwrap();
}

#[test]
fn produces_on_v0_10_0_is_refused() {
    let error = load("v0.10.0", PRODUCES).unwrap_err();
    assert!(error.contains("replaces by `acts`"), "{error}");
}

#[test]
fn acts_before_v0_10_0_is_refused() {
    let error = load("v0.9.0", ACTS).unwrap_err();
    assert!(error.contains("is from schema v0.10.0 on"), "{error}");
}
