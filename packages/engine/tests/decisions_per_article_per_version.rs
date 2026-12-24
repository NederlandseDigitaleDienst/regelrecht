//! How many decisions an article takes, and what a submission may request,
//! per schema version. Below v0.10.0 an article takes one decision, and a
//! submission requests the decision of an article that takes one (RFC-045
//! §1): an old version keeps that reading, since no upcast rewrites it. From
//! v0.10.0 an article lists one act of a kind and `requests` is gone
//! (RFC-062).
//!
//! The regelwerk here is fictional and written for the engine.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use regelrecht_engine::LawExecutionService;

/// A regelwerk on `version` whose article 1 lists `first`, under `key`, and
/// whose article 2 holds `second` as its machine-readable section, or no
/// section when `second` is empty. Article 1 declares the outputs `a` and
/// `b`.
fn regelwerk(version: &str, kinds: &str, key: &str, first: &str, second: &str) -> String {
    let second = if second.is_empty() {
        String::new()
    } else {
        format!("    machine_readable:\n{second}")
    };
    format!(
        r#"$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json
$id: wet_besluiten_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het college beslist en toetst.
    machine_readable:
{kinds}      execution:
        {key}:
{first}
        output:
          - {{name: a, type: boolean}}
          - {{name: b, type: boolean}}
        actions:
          - {{output: a, value: true}}
          - {{output: b, value: true}}
  - number: '2'
    text: Een tweede artikel.
{second}"#
    )
}

fn load(text: &str) -> Result<(), String> {
    LawExecutionService::new()
        .load_law(text)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

const BELOW: &str = "v0.9.0";
const FROM: &str = "v0.10.0";

/// Below v0.10.0 two items with a legal character are two decisions of one
/// article, also when their types differ.
#[test]
fn below_v0_10_0_an_article_takes_one_decision() {
    let two =
        "          - {type: BESCHIKKING, outputs: [a]}\n          - {type: TOETS, outputs: [b]}";
    let error = load(&regelwerk(BELOW, "", "produces", two, "")).unwrap_err();
    assert!(
        error.contains("produces 2 decisions; it may produce one"),
        "{error}"
    );

    let one = "          - {type: BESCHIKKING, outputs: [a, b]}";
    load(&regelwerk(BELOW, "", "produces", one, "")).unwrap();
}

/// From v0.10.0 a decision is an act of the kind BESLUIT with a legal
/// character, and an article lists one act of a kind: two decisions are
/// refused as two acts of one kind.
#[test]
fn from_v0_10_0_an_article_lists_one_act_of_a_kind() {
    let kinds = "      act_kinds:\n        - kind: BESLUIT\n";
    let two = "          - {kind: BESLUIT, legal_character: BESCHIKKING, outputs: [a]}\n          - {kind: BESLUIT, legal_character: TOETS, outputs: [b]}";
    let error = load(&regelwerk(FROM, kinds, "acts", two, "")).unwrap_err();
    assert!(
        error.contains("lists two acts of kind 'BESLUIT'"),
        "{error}"
    );
    assert!(!error.contains("decisions; it may produce one"), "{error}");
}

/// Below v0.10.0 a submission requests the decision of an article that
/// takes one; an article of the same regelwerk without a decision is
/// refused.
#[test]
fn below_v0_10_0_a_submission_requests_an_article_that_decides() {
    let application =
        "          - {type: AANVRAAG, outputs: [a], requests: 'wet_besluiten_fictief#2'}";
    let error = load(&regelwerk(BELOW, "", "produces", application, "")).unwrap_err();
    assert!(
        error.contains(
            "requests the decision of 'wet_besluiten_fictief#2', which takes no decision"
        ),
        "{error}"
    );

    let deciding = "      execution:\n        produces:\n          - {type: BESCHIKKING, outputs: [c]}\n        output:\n          - {name: c, type: boolean}\n        actions:\n          - {output: c, value: true}\n";
    load(&regelwerk(BELOW, "", "produces", application, deciding)).unwrap();
}

/// From v0.10.0 `requests` is gone: a transition joins a submission to the
/// decision on it.
#[test]
fn from_v0_10_0_a_submission_requests_nothing() {
    let kinds = "      act_kinds:\n        - kind: AANVRAAG\n";
    let application =
        "          - {kind: AANVRAAG, outputs: [a], requests: 'wet_besluiten_fictief#2'}";
    let error = load(&regelwerk(FROM, kinds, "acts", application, "")).unwrap_err();
    assert!(error.contains("which schema v0.10.0 drops"), "{error}");
    assert!(!error.contains("which takes no decision"), "{error}");
}

/// Below v0.10.0 only a submission names the decision it asks for: a
/// decision with `requests` is refused at load.
#[test]
fn below_v0_10_0_only_a_submission_requests_a_decision() {
    let decision =
        "          - {type: BESCHIKKING, outputs: [a, b], requests: 'wet_besluiten_fictief#2'}";
    let error = load(&regelwerk(BELOW, "", "produces", decision, "")).unwrap_err();
    assert!(
        error.contains(
            "requests 'wet_besluiten_fictief#2' on a decision; only a submission requests a decision"
        ),
        "{error}"
    );
}
