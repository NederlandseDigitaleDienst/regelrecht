//! A full name `<law>#<NAME>` is held to the regelwerk it names when that
//! regelwerk is loaded (schema v0.10.0, RFC-062): a kind of act, a variant
//! or an article that regelwerk does not have refuses the regelwerk that
//! writes it. A name of a regelwerk that is not loaded yet loads; when that
//! regelwerk loads later, the writer is checked again.
//!
//! A fictional general law declares the kinds and the variants; a
//! fictional special law and a fictional reduction name them in full. Each
//! test misspells one name in one place.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use regelrecht_engine::LawExecutionService;

const V0_10_0: &str = "$schema: https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json";

const GENERAL: &str = r#"
$id: wet_algemeen_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: soorten
    text: Na een aanvraag volgt een besluit, en na het besluit een bekendmaking.
    machine_readable:
      act_kinds:
        - kind: AANVRAAG
        - kind: BESLUIT
          variants: [TOEKENNING, AFWIJZING]
        - kind: BEKENDMAKING
      procedure_transitions:
        - {from: {kind: AANVRAAG}, to: {kind: BESLUIT}}
        - {from: {kind: BESLUIT}, to: {kind: BEKENDMAKING}}
"#;

/// Every place a special law names a kind, a variant or an article of the
/// general law: an item, the kind an entry extends, a hook's `applies_to`
/// with `refers_to` and `leads_to`, and a transition's `from` and `to`.
const SPECIAL: &str = r#"
$id: wet_bijzonder_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: De vergunning wordt verleend.
    machine_readable:
      act_kinds:
        - extends: wet_algemeen_fictief#BESLUIT
          variants: [ONTHEFFING]
      execution:
        acts:
          - {kind: wet_algemeen_fictief#AANVRAAG}
          - {kind: wet_algemeen_fictief#BESLUIT, variant: wet_algemeen_fictief#TOEKENNING, outputs: [verleend]}
        output:
          - {name: verleend, type: boolean}
        actions:
          - {output: verleend, value: true}
  - number: '2'
    text: Bij de bekendmaking van de vergunning geldt een eis.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to:
            kind: wet_algemeen_fictief#BEKENDMAKING
            refers_to: {kind: wet_algemeen_fictief#BESLUIT, article: wet_bijzonder_fictief#1}
        - hook_point: post_actions
          applies_to:
            kind: wet_algemeen_fictief#AANVRAAG
            leads_to: {kind: wet_algemeen_fictief#BESLUIT, variant: wet_algemeen_fictief#TOEKENNING}
      execution:
        output:
          - {name: eis, type: boolean}
        actions:
          - {output: eis, value: true}
  - number: '3'
    text: Na een afwijzing volgt een bekendmaking.
    machine_readable:
      procedure_transitions:
        - from: {kind: wet_algemeen_fictief#BESLUIT, variant: wet_algemeen_fictief#AFWIJZING}
          to: {kind: wet_algemeen_fictief#BEKENDMAKING}
"#;

/// A reduction with one aggregate per application, and a step on the
/// decision taken on it.
const REDUCTION: &str = r#"
$id: reductie_bijzonder_fictief
regulatory_layer: REDUCTIE
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: aanvraag
    text: t
    machine_readable:
      projection:
        per: {kind: wet_algemeen_fictief#AANVRAAG, article: wet_bijzonder_fictief#1}
        state:
          - {name: besluit, type: string, nullable: true}
        steps:
          - record: {kind: wet_algemeen_fictief#BESLUIT, article: wet_bijzonder_fictief#1}
            actions:
              - {output: besluit, value: $record.id}
"#;

/// Load the general law, unless `general` is false, then the special law
/// with `from` replaced by `to`, then the reduction.
fn load(general: bool, from: &str, to: &str) -> Result<(), String> {
    let mut service = LawExecutionService::new();
    if general {
        service.load_law(&format!("{V0_10_0}{GENERAL}")).unwrap();
    }
    let special = SPECIAL.replacen(from, to, 1);
    let reduction = REDUCTION.replacen(from, to, 1);
    assert!(
        from.is_empty() || special != SPECIAL || reduction != REDUCTION,
        "the fixtures hold no {from}"
    );
    service
        .load_law(&format!("{V0_10_0}{special}"))
        .map_err(|e| e.to_string())?;
    service
        .load_law(&format!("{V0_10_0}{reduction}"))
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Misspell `from` as `to`, and expect the load to fail with `message`.
fn refused(from: &str, to: &str, message: &str) {
    let error = load(true, from, to).unwrap_err();
    assert!(error.contains(message), "{error}");
}

#[test]
fn every_full_name_spelled_right_loads() {
    load(true, "", "").unwrap();
}

#[test]
fn a_full_name_of_a_kind_in_an_item_is_checked() {
    refused(
        "{kind: wet_algemeen_fictief#AANVRAAG}",
        "{kind: wet_algemeen_fictief#AANVRAGG}",
        "article 1: names the kind of act wet_algemeen_fictief#AANVRAGG, which \
         wet_algemeen_fictief does not declare",
    );
}

#[test]
fn a_full_name_of_a_variant_in_an_item_is_checked() {
    refused(
        "variant: wet_algemeen_fictief#TOEKENNING, outputs",
        "variant: wet_algemeen_fictief#TOEKENING, outputs",
        "article 1: names the variant wet_algemeen_fictief#TOEKENING of \
         wet_algemeen_fictief#BESLUIT, which wet_algemeen_fictief does not declare",
    );
}

#[test]
fn a_full_name_of_the_kind_an_entry_extends_is_checked() {
    refused(
        "extends: wet_algemeen_fictief#BESLUIT",
        "extends: wet_algemeen_fictief#BESLUTI",
        "names the kind of act wet_algemeen_fictief#BESLUTI",
    );
}

#[test]
fn a_full_name_of_a_kind_in_applies_to_is_checked() {
    refused(
        "kind: wet_algemeen_fictief#BEKENDMAKING\n",
        "kind: wet_algemeen_fictief#BEKENDMAKNG\n",
        "article 2: names the kind of act wet_algemeen_fictief#BEKENDMAKNG",
    );
}

#[test]
fn a_full_name_under_refers_to_is_checked() {
    refused(
        "refers_to: {kind: wet_algemeen_fictief#BESLUIT",
        "refers_to: {kind: wet_algemeen_fictief#BESLUTI",
        "article 2: names the kind of act wet_algemeen_fictief#BESLUTI",
    );
}

#[test]
fn a_full_name_of_a_variant_under_leads_to_is_checked() {
    refused(
        "variant: wet_algemeen_fictief#TOEKENNING}",
        "variant: wet_algemeen_fictief#TOEKENING}",
        "article 2: names the variant wet_algemeen_fictief#TOEKENING",
    );
}

#[test]
fn a_full_article_in_an_address_is_checked() {
    refused(
        "article: wet_bijzonder_fictief#1}\n        - hook_point",
        "article: wet_bijzonder_fictief#9}\n        - hook_point",
        "article 2: names the article wet_bijzonder_fictief#9, which wet_bijzonder_fictief \
         does not have",
    );
}

#[test]
fn a_full_name_of_a_kind_in_a_transition_is_checked() {
    refused(
        "from: {kind: wet_algemeen_fictief#BESLUIT,",
        "from: {kind: wet_algemeen_fictief#BESLUTI,",
        "article 3: names the kind of act wet_algemeen_fictief#BESLUTI",
    );
    refused(
        "to: {kind: wet_algemeen_fictief#BEKENDMAKING}",
        "to: {kind: wet_algemeen_fictief#BEKENDMAKNG}",
        "article 3: names the kind of act wet_algemeen_fictief#BEKENDMAKNG",
    );
}

/// A variant in a transition is a condition, which nothing compares before
/// issue #2303; the check at load is what makes a typo there visible.
#[test]
fn a_full_name_of_a_variant_in_a_transition_is_checked() {
    refused(
        "variant: wet_algemeen_fictief#AFWIJZING}",
        "variant: wet_algemeen_fictief#AFWIJZNG}",
        "article 3: names the variant wet_algemeen_fictief#AFWIJZNG",
    );
}

#[test]
fn a_full_name_in_the_per_of_a_reduction_is_checked() {
    refused(
        "per: {kind: wet_algemeen_fictief#AANVRAAG",
        "per: {kind: wet_algemeen_fictief#AANVRAGG",
        "law 'reductie_bijzonder_fictief' article aanvraag: names the kind of act \
         wet_algemeen_fictief#AANVRAGG",
    );
}

#[test]
fn a_full_name_in_the_record_of_a_step_is_checked() {
    refused(
        "record: {kind: wet_algemeen_fictief#BESLUIT",
        "record: {kind: wet_algemeen_fictief#BESLUTI",
        "law 'reductie_bijzonder_fictief' article aanvraag: names the kind of act \
         wet_algemeen_fictief#BESLUTI",
    );
}

/// The regelwerk a full name names may load later, so a name of one that
/// is not loaded loads as before.
#[test]
fn a_full_name_of_a_regelwerk_not_loaded_is_not_checked() {
    load(
        false,
        "leads_to: {kind: wet_algemeen_fictief#BESLUIT, variant: wet_algemeen_fictief#TOEKENNING}",
        "leads_to: {kind: wet_algemeen_fictief#BESLUTI, variant: wet_algemeen_fictief#TOEKENING}",
    )
    .unwrap();
}

/// Whether a typo is found does not depend on the order of loading: when
/// the regelwerk a full name names loads after the one that writes it, the
/// writer is checked again and the named regelwerk does not load. The error
/// is the writer's, but the check of the consumers can only refuse the
/// regelwerk that arrives: it cannot mark a regelwerk loaded before as
/// invalid or unload it. So the writer stays loaded and the named regelwerk
/// is the one refused, with a message that names the writer and its typo.
#[test]
fn a_full_name_is_checked_in_either_order_of_loading() {
    let special = format!(
        "{V0_10_0}{}",
        SPECIAL.replacen(
            "variant: wet_algemeen_fictief#TOEKENNING}",
            "variant: wet_algemeen_fictief#TOEKENING}",
            1
        )
    );
    let general = format!("{V0_10_0}{GENERAL}");
    let message = "law 'wet_bijzonder_fictief' article 2: names the variant \
                   wet_algemeen_fictief#TOEKENING";

    let mut general_first = LawExecutionService::new();
    general_first.load_law(&general).unwrap();
    let error = general_first.load_law(&special).unwrap_err().to_string();
    assert!(error.contains(message), "{error}");

    let mut special_first = LawExecutionService::new();
    special_first.load_law(&special).unwrap();
    let error = special_first.load_law(&general).unwrap_err().to_string();
    assert!(
        error.contains("law 'wet_algemeen_fictief' cannot load") && error.contains(message),
        "{error}"
    );
    let loaded = |id: &str| special_first.resolver().get_law(id).is_some();
    assert!(loaded("wet_bijzonder_fictief"));
    assert!(!loaded("wet_algemeen_fictief"));
}

/// A writer is held to the version of the named regelwerk in force on its
/// own `valid_from`: a later version that drops the variant does not
/// refuse a writer that starts before it.
#[test]
fn a_full_name_is_held_to_the_version_in_force_when_the_writer_starts() {
    let later = format!(
        "{V0_10_0}{}",
        GENERAL
            .replace("valid_from: '2026-01-01'", "valid_from: '2027-01-01'")
            .replace("variants: [TOEKENNING, AFWIJZING]", "variants: [AFWIJZING]")
    );
    let mut service = LawExecutionService::new();
    service.load_law(&format!("{V0_10_0}{GENERAL}")).unwrap();
    service.load_law(&format!("{V0_10_0}{SPECIAL}")).unwrap();
    service.load_law(&later).unwrap();
}
