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
const ACT: &str = "      act_kinds:\n        - kind: ONDERZOEK\n<acts>        acts:\n          - kind: ONDERZOEK\n            competent_authority: {name: Onderzoeksdienst}\n            parameters: [bsn]\n";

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

/// The acts of an article are one procedure, the procedure of that article,
/// so an article that lists two acts of one kind is refused, also when they
/// differ in variant and list no `outputs` (RFC-062). Two procedures in one
/// article are no longer possible.
#[test]
fn two_acts_of_one_kind_in_an_article_are_refused() {
    let twice = "      act_kinds:\n        - kind: ONDERZOEK\n          variants: [EERSTE, TWEEDE]\n<acts>        acts:\n          - {kind: ONDERZOEK, variant: EERSTE, competent_authority: {name: Onderzoeksdienst}}\n          - {kind: ONDERZOEK, variant: TWEEDE, competent_authority: {name: Onderzoeksdienst}}\n";
    let error = load("v0.10.0", twice).unwrap_err();
    assert!(
        error.contains("lists two acts of kind 'ONDERZOEK'; an article lists one act of a kind"),
        "{error}"
    );
}

/// `competent_authority` on a kind names an authority or a list of them; a
/// string would name nobody, as on a fact before v0.10.0 (RFC-051).
#[test]
fn a_competent_authority_as_a_string_is_refused() {
    let as_string = "      act_kinds:\n        - kind: ONDERZOEK\n          competent_authority: '#dienst'\n<acts>";
    let error = load("v0.10.0", as_string).unwrap_err();
    assert!(
        error.contains("fact 'ONDERZOEK' names its competent_authority as '#dienst'"),
        "{error}"
    );
}

/// An effect of an act may depend on a field of its kind, which has to be a
/// boolean: `when` names an outcome that holds or does not (RFC-062).
#[test]
fn an_effect_depends_on_a_boolean_field_of_its_kind() {
    let act = |field: &str| {
        format!(
            "      act_kinds:\n        - kind: ONDERZOEK\n          fields:\n            - {{name: dag, type: date}}\n            - {{name: vervalt, type: boolean}}\n<acts>        acts:\n          - kind: ONDERZOEK\n            competent_authority: {{name: Onderzoeksdienst}}\n            parameters: [bsn]\n            effects:\n              - revokes: $bsn\n                when: ${field}\n"
        )
    };
    load("v0.10.0", &act("vervalt")).unwrap();
    let error = load("v0.10.0", &act("dag")).unwrap_err();
    assert!(
        error.contains("depend on 'dag', which is not a boolean"),
        "{error}"
    );
}

/// On schema v0.10.0 `when` reads its boolean as a reference, `$x`, as
/// every value an article reads; the bare name of earlier versions is
/// refused.
#[test]
fn an_effect_condition_on_v0_10_0_is_a_reference() {
    let bare = "      act_kinds:\n        - kind: ONDERZOEK\n          fields:\n            - {name: vervalt, type: boolean}\n<acts>        acts:\n          - kind: ONDERZOEK\n            competent_authority: {name: Onderzoeksdienst}\n            parameters: [bsn]\n            effects:\n              - revokes: $bsn\n                when: vervalt\n";
    let error = load("v0.10.0", bare).unwrap_err();
    assert!(
        error.contains("from schema v0.10.0 `when` reads it as '$vervalt'"),
        "{error}"
    );
}

/// On schema v0.10.0 `revokes` is the keyword `refers_to` or a reference,
/// `$x`, to the parameter that holds the record; a bare parameter name is
/// refused.
#[test]
fn the_record_an_effect_revokes_on_v0_10_0_is_a_reference() {
    let revoking = |revokes: &str| {
        format!(
            "<acts>        acts:\n          - kind: BESLUIT\n            parameters: [bsn]\n            outputs: [klaar]\n            effects:\n              - revokes: {revokes}\n"
        )
    };
    let declared = |acts: String| format!("      act_kinds:\n        - kind: BESLUIT\n{acts}");
    load("v0.10.0", &declared(revoking("$bsn"))).unwrap();
    load("v0.10.0", &declared(revoking("refers_to"))).unwrap();
    let error = load("v0.10.0", &declared(revoking("bsn"))).unwrap_err();
    assert!(
        error.contains(
            "revokes 'bsn'; from schema v0.10.0 `revokes` is `refers_to` or a reference to \
             the parameter that holds the record, '$bsn'"
        ),
        "{error}"
    );
    let error = load("v0.10.0", &declared(revoking("$refers_to"))).unwrap_err();
    assert!(
        error.contains("is the keyword `refers_to`, without `$`"),
        "{error}"
    );
}
