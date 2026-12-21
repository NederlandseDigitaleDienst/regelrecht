//! The facts an article declares take the form of the schema version the
//! regelwerk declares: `requires` before v0.10.0, and from v0.10.0 an act of
//! a declared kind (RFC-062). The loader refuses `requires` on v0.10.0, and
//! `facts`, which a draft of v0.10.0 had and no released version has, in
//! every version.
//!
//! The regelwerk here is fictional and written for the engine.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use regelrecht_engine::LawExecutionService;

fn regelwerk(version: &str, facts: &str) -> String {
    let (facts, acts) = facts.split_once(ACTS).unwrap_or((facts, ""));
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
{acts}        parameters:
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

/// A fact as schema v0.10.0 writes it: a kind, and an item that names who
/// performs it.
const ACT: &str = "      act_kinds:\n        - kind: ONDERZOEK\n<acts>        acts:\n          - kind: ONDERZOEK\n            by: {name: Onderzoeksdienst}\n            parameters: [bsn]\n";

/// Where in [`ACT`] the part under `execution` starts.
const ACTS: &str = "<acts>";

const ENTRY: &str = "        - {fact: onderzoek, parameters: [bsn]}";

fn under(key: &str) -> String {
    format!("      {key}:\n{ENTRY}")
}

#[test]
fn each_version_loads_the_form_it_has() {
    load("v0.9.0", &under("requires")).unwrap();
    load("v0.10.0", ACT).unwrap();
}

#[test]
fn requires_on_v0_10_0_is_refused() {
    let error = load("v0.10.0", &under("requires")).unwrap_err();
    assert!(error.contains("which schema v0.10.0 drops"), "{error}");
}

#[test]
fn facts_is_refused_in_every_version() {
    for version in ["v0.9.0", "v0.10.0"] {
        let error = load(version, &under("facts")).unwrap_err();
        assert!(
            error.contains("gives `facts`, which no version has"),
            "{error}"
        );
    }
}

#[test]
fn the_dependency_form_of_requires_still_loads_before_v0_10_0() {
    let dependency = "      requires:\n        - {law: andere_wet, values: [regio]}";
    load("v0.9.0", dependency).unwrap();
}
