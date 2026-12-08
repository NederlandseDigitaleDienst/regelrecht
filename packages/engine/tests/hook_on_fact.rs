//! A hook on a recorded fact (`applies_to.fact`, schema v0.8.27, RFC-061).
//!
//! The engine indexes such a hook and checks it on load, but never fires it:
//! a cell does, when it records an instance of the fact. What the loader
//! refuses is a hook on a fact that cannot work as written; what it warns
//! about is a coupling it can only judge with the other law loaded.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::{
    ArticleBasedLaw, LawExecutionService, LawLoad, RuleResolver, Value, hook_coupling_warnings,
};

/// Article 1 hooks on every application and requires a fact `when`;
/// article 2 hooks on that fact and requires the next one. The placeholders
/// in braces let a test change article 2 ([`Article2`]).
const LAW: &str = r#"
$id: regeling_fictief
regulatory_layer: UITVOERINGSBELEID
publication_date: '2026-01-01'
valid_from: '2026-01-01'
url: https://example.org/regeling
articles:
  - number: '1'
    text: Komt een aanvraag binnen, dan vraagt het bestuur advies.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {submission: AANVRAAG}
      requires:
        - fact: advies_gevraagd
          parameters: [bsn]
          when: $vragen
      execution:
        parameters:
          - {name: bsn, type: string}
        output:
          - {name: vragen, type: boolean}
        actions:
          - {output: vragen, value: true}
  - number: '2'
    text: Op een gevraagd advies legt de dienst de ontvangst vast.
    machine_readable:
      hooks:
        - hook_point: {point}
          applies_to: {applies_to}
      requires:
        - fact: {own}
          parameters: [bsn]
          when: $vastleggen
      execution:
{extra}        parameters:
          - {name: bsn, type: {bsn_type}}
        output:
          - {name: vastleggen, type: boolean}
        actions:
          - {output: vastleggen, value: true}
"#;

const FACT: &str = "regeling_fictief#1#advies_gevraagd";

/// The law with article 2 as given; `None` keeps the well-formed default.
#[derive(Default)]
struct Article2<'a> {
    point: Option<&'a str>,
    applies_to: Option<&'a str>,
    own: Option<&'a str>,
    extra: Option<&'a str>,
    bsn_type: Option<&'a str>,
    schema: Option<&'a str>,
}

fn law(a: &Article2<'_>) -> String {
    let applies_to = format!("{{fact: {FACT}}}");
    let mut yaml = LAW
        .replace("{point}", a.point.unwrap_or("post_actions"))
        .replace("{applies_to}", a.applies_to.unwrap_or(&applies_to))
        .replace("{own}", a.own.unwrap_or("verzoek_ontvangen"))
        .replace("{extra}", a.extra.unwrap_or(""))
        .replace("{bsn_type}", a.bsn_type.unwrap_or("string"));
    if let Some(version) = a.schema {
        yaml = format!(
            "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-{version}/schema/{version}/schema.json\n{yaml}"
        );
    }
    yaml
}

fn refused(a: &Article2<'_>, says: &str) {
    let e = LawExecutionService::new().load_law(&law(a)).unwrap_err();
    assert!(e.to_string().contains(says), "{e}");
}

#[test]
fn a_hook_on_a_fact_is_indexed_and_not_fired_by_the_engine() {
    let mut service = LawExecutionService::new();
    service.load_law(&law(&Article2::default())).unwrap();
    let hooks = service.resolver().find_fact_hooks(FACT);
    assert_eq!(hooks.len(), 1);
    assert_eq!(hooks[0].law_id(), "regeling_fictief");
    assert_eq!(hooks[0].article_number(), "2");
    assert!(
        service
            .resolver()
            .find_fact_hooks("regeling_fictief#1#iets_anders")
            .is_empty()
    );
    // Executing the article that requires the fact runs no hook: the fact is
    // recorded by a cell, not by the engine.
    let params = [("bsn".to_string(), Value::from("999990019"))]
        .into_iter()
        .collect();
    let result = service
        .evaluate_law_output("regeling_fictief", "vragen", params, "2026-03-02")
        .unwrap();
    assert!(!result.outputs.contains_key("vastleggen"), "{result:?}");
}

#[test]
fn a_hook_on_a_fact_needs_schema_v0_8_27() {
    refused(
        &Article2 {
            schema: Some("v0.8.26"),
            ..Article2::default()
        },
        "schema v0.8.27 introduced",
    );
}

#[test]
fn a_hook_on_a_fact_names_the_fact_alone() {
    refused(
        &Article2 {
            applies_to: Some(&format!("{{fact: {FACT}, submission: AANVRAAG}}")),
            ..Article2::default()
        },
        "names the fact alone",
    );
}

#[test]
fn a_hook_on_a_fact_fires_after_it() {
    refused(
        &Article2 {
            point: Some("pre_actions"),
            ..Article2::default()
        },
        "a fact has no actions to run before",
    );
}

#[test]
fn a_hook_on_a_fact_requires_a_fact_when() {
    let yaml = law(&Article2::default()).replace(
        "          parameters: [bsn]\n          when: $vastleggen\n",
        "          parameters: [bsn]\n",
    );
    let e = LawExecutionService::new().load_law(&yaml).unwrap_err();
    assert!(e.to_string().contains("leave no trace"), "{e}");
}

#[test]
fn a_hook_on_its_own_fact_is_refused() {
    refused(
        &Article2 {
            applies_to: Some("{fact: regeling_fictief#2#verzoek_ontvangen}"),
            ..Article2::default()
        },
        "each instance would require the next",
    );
}

#[test]
fn a_hook_on_a_fact_takes_no_decision() {
    refused(
        &Article2 {
            extra: Some("        produces:\n          - type: BESCHIKKING\n"),
            ..Article2::default()
        },
        "takes no decision because a fact was recorded",
    );
}

fn warnings_for(yaml: &str) -> Vec<String> {
    let law = ArticleBasedLaw::from_yaml_str(yaml).unwrap();
    hook_coupling_warnings(&[&law])
        .into_iter()
        .map(|w| w.message)
        .collect()
}

#[test]
fn a_well_coupled_hook_on_a_fact_gives_no_warning() {
    assert!(warnings_for(&law(&Article2::default())).is_empty());
}

#[test]
fn a_hook_on_a_fact_the_article_does_not_require_is_warned_about() {
    let w = warnings_for(&law(&Article2 {
        applies_to: Some("{fact: regeling_fictief#1#iets_anders}"),
        ..Article2::default()
    }));
    assert!(w.iter().any(|m| m.contains("does not require")), "{w:?}");
}

#[test]
fn a_parameter_the_fact_holds_with_another_type_is_warned_about() {
    let w = warnings_for(&law(&Article2 {
        bsn_type: Some("number"),
        ..Article2::default()
    }));
    assert!(w.iter().any(|m| m.contains("with another type")), "{w:?}");
}

#[test]
fn a_parameter_nothing_holds_is_warned_about() {
    // `kenmerk` is held by the fact article 2 requires itself, so whoever
    // records that fact supplies it; `ras` nothing holds.
    let yaml = law(&Article2::default())
        .replace(
            "          - {name: bsn, type: string}\n        output:\n          - {name: vastleggen",
            "          - {name: bsn, type: string}\n          - {name: kenmerk, type: string}\n          - {name: ras, type: string}\n        output:\n          - {name: vastleggen",
        )
        .replace(
            "          parameters: [bsn]\n          when: $vastleggen",
            "          parameters: [bsn, kenmerk]\n          when: $vastleggen",
        );
    let w = warnings_for(&yaml);
    assert!(
        w.iter()
            .any(|m| m.contains("'ras'") && m.contains("does not hold")),
        "{w:?}"
    );
    assert!(!w.iter().any(|m| m.contains("'kenmerk'")), "{w:?}");
}

/// Each hook article comes back once: two versions of a law declare the
/// same hook, and an article of another law with the same number is
/// another hook.
#[test]
fn a_hook_on_a_fact_is_found_once_per_article() {
    let mut service = LawExecutionService::new();
    let first = law(&Article2::default());
    service.load_law(&first).unwrap();
    service
        .load_law(&first.replace("valid_from: '2026-01-01'", "valid_from: '2026-06-01'"))
        .unwrap();
    let other = first
        .replace("$id: regeling_fictief", "$id: regeling_ander")
        .replace("fact: verzoek_ontvangen", "fact: verzoek_elders_ontvangen");
    service.load_law(&other).unwrap();
    let found: Vec<(String, String)> = service
        .resolver()
        .find_fact_hooks(FACT)
        .into_iter()
        .map(|h| (h.law_id().to_string(), h.article_number().to_string()))
        .collect();
    assert_eq!(
        found,
        [
            ("regeling_fictief".to_string(), "2".to_string()),
            ("regeling_ander".to_string(), "2".to_string()),
        ]
    );
}

/// The resolver refuses a hook that names a fact and something else even
/// when the law reaches it without the loader's checks.
#[test]
fn the_resolver_refuses_a_fact_hook_that_names_more() {
    let yaml = law(&Article2 {
        applies_to: Some(&format!("{{fact: {FACT}, legal_character: BESCHIKKING}}")),
        ..Article2::default()
    });
    let law: ArticleBasedLaw = serde_yaml_ng::from_str(&yaml).unwrap();
    let e = RuleResolver::new().load_law(law).unwrap_err();
    assert!(e.to_string().contains("names the fact alone"), "{e}");
}
