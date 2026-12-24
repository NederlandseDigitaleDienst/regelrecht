//! The variants of a kind of act sit under `act_kinds` (schema v0.10.0,
//! RFC-062). An entry `kind: <KIND>` declares a kind and may list its
//! `variants`; an entry `extends: <name>` is an extension: it only adds
//! `variants` to that kind, and the article that lists them is their
//! ground. It names a kind of the own regelwerk short and another
//! regelwerk's kind in full, `<law>#<KIND>`. `act_variants`, which
//! a draft of v0.10.0 had, is gone.
//!
//! The regelwerken here are fictional and written for the engine.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use regelrecht_engine::LawExecutionService;
use regelrecht_engine::act_name_errors;
use regelrecht_engine::article::{ArticleBasedLaw, LawLoad};

const V0_10_0: &str = "https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json";

/// A general law that declares the kind BESLUIT with the variant
/// TOEKENNING.
fn general_law() -> String {
    format!(
        r#"$schema: {V0_10_0}
$id: wet_soorten_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Een besluit kan een toekenning zijn.
    machine_readable:
      act_kinds:
        - kind: BESLUIT
          variants: [TOEKENNING]
"#
    )
}

/// A special law whose article 3 holds the entry `entry` under `act_kinds`,
/// and whose article 4 takes a decision of the general law's kind.
fn special_law(entry: &str) -> String {
    format!(
        r#"$schema: {V0_10_0}
$id: wet_uitbreiding_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '3'
    text: Een besluit kan ook een afwijzing zijn.
    machine_readable:
      act_kinds:
{entry}
  - number: '4'
    text: Het college beslist.
    machine_readable:
      execution:
        acts:
          - kind: wet_soorten_fictief#BESLUIT
            outputs: [beslist]
        output:
          - {{name: beslist, type: boolean}}
        actions:
          - {{output: beslist, value: true}}
"#
    )
}

/// An extension of the general law's BESLUIT with the variant AFWIJZING.
const EXTENSION: &str =
    "        - extends: wet_soorten_fictief#BESLUIT\n          variants: [AFWIJZING]";

/// Load the general law and the special law with `entry`; the error of
/// the first that does not load.
fn load(entry: &str) -> Result<LawExecutionService, String> {
    let mut service = LawExecutionService::new();
    for text in [general_law(), special_law(entry)] {
        service.load_law(&text).map_err(|e| e.to_string())?;
    }
    Ok(service)
}

fn refused(entry: &str, says: &[&str]) {
    let error = load(entry).err().expect("the entry is refused");
    for part in says {
        assert!(error.contains(part), "{part}: {error}");
    }
}

/// A variant an extension adds is grounded on the article that lists it,
/// whether a regelwerk names it from its own law or in full.
#[test]
fn an_extension_adds_a_variant_grounded_on_its_article() {
    let service = load(EXTENSION).unwrap();
    let resolver = service.resolver();
    assert_eq!(
        resolver.variant_articles(
            "wet_soorten_fictief#BESLUIT",
            "AFWIJZING",
            Some("wet_uitbreiding_fictief"),
            None,
        ),
        ["wet_uitbreiding_fictief#3"]
    );
    assert_eq!(
        resolver.variant_articles(
            "wet_soorten_fictief#BESLUIT",
            "wet_uitbreiding_fictief#AFWIJZING",
            None,
            None,
        ),
        ["wet_uitbreiding_fictief#3"]
    );
    // The variant the kind's own law declares stays grounded there.
    assert_eq!(
        resolver.variant_articles("BESLUIT", "TOEKENNING", Some("wet_soorten_fictief"), None),
        ["wet_soorten_fictief#1"]
    );
}

/// An extension says nothing about the kind but its variants: the fields
/// and who performs it are the owner's.
#[test]
fn an_extension_gives_no_fields() {
    refused(
        &format!("{EXTENSION}\n          fields:\n            - {{name: dag, type: date}}"),
        &["wet_soorten_fictief#BESLUIT", "`fields`"],
    );
}

#[test]
fn an_extension_gives_no_competent_authority() {
    refused(
        &format!("{EXTENSION}\n          competent_authority: {{name: Onderzoeksdienst}}"),
        &["wet_soorten_fictief#BESLUIT", "`competent_authority`"],
    );
}

#[test]
fn an_extension_lists_variants() {
    refused(
        "        - extends: wet_soorten_fictief#BESLUIT",
        &["wet_soorten_fictief#BESLUIT", "without `variants`"],
    );
}

/// `kind` declares a kind, so it takes a short name; a full name there is
/// refused.
#[test]
fn a_full_name_in_kind_is_refused() {
    refused(
        "        - kind: wet_soorten_fictief#BESLUIT\n          variants: [AFWIJZING]",
        &["wet_soorten_fictief#BESLUIT", "`kind` declares a kind"],
    );
}

/// An extension of a kind the regelwerk declares itself names it short; the
/// full name of its own kind is refused.
#[test]
fn a_full_name_of_the_own_kind_is_refused() {
    refused(
        "        - extends: wet_uitbreiding_fictief#BESLUIT\n          variants: [AFWIJZING]",
        &["wet_uitbreiding_fictief#BESLUIT", "`extends: BESLUIT`"],
    );
}

#[test]
fn a_variant_listed_twice_is_refused() {
    refused(
        "        - extends: wet_soorten_fictief#BESLUIT\n          variants: [AFWIJZING, AFWIJZING]",
        &["wet_soorten_fictief#BESLUIT", "AFWIJZING twice"],
    );
}

/// `act_variants`, which a draft of v0.10.0 had, is no key of v0.10.0.
#[test]
fn act_variants_on_v0_10_0_is_refused() {
    let entry = "        - kind: BESLUIT\n      act_variants:\n        - {kind: BESLUIT, variant: AFWIJZING}";
    refused(entry, &["act_variants"]);
}

fn errors(texts: &[String]) -> Vec<String> {
    let laws: Vec<ArticleBasedLaw> = texts
        .iter()
        .map(|t| ArticleBasedLaw::from_yaml_str(t).unwrap())
        .collect();
    let refs: Vec<&ArticleBasedLaw> = laws.iter().collect();
    act_name_errors(&refs)
        .iter()
        .map(ToString::to_string)
        .collect()
}

/// The check of the set (`just validate`) takes an extension as declaring
/// the variant, and refuses an extension of a kind its owner does not
/// declare.
#[test]
fn the_check_of_the_set_holds_an_extension_against_its_owner() {
    assert_eq!(
        errors(&[general_law(), special_law(EXTENSION)]),
        Vec::<String>::new()
    );

    let undeclared = special_law(
        "        - extends: wet_soorten_fictief#HOREN\n          variants: [MONDELING]",
    );
    let found = errors(&[general_law(), undeclared]);
    assert!(
        found.iter().any(|e| e.contains("wet_soorten_fictief#HOREN")
            && e.contains("wet_soorten_fictief does not declare")),
        "{found:?}"
    );
}

/// A regelwerk that declares its own BESLUIT with a variant TOEKENNING, of
/// the same names as the general law's.
const OWN_BESLUIT: &str = r#"
$id: wet_eigen_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '2'
    text: Ook hier wordt toegekend.
    machine_readable:
      act_kinds:
        - kind: BESLUIT
          variants: [TOEKENNING]
"#;

/// The ground of a variant is the declaration under the act's own kind, by
/// the kind's full name: a TOEKENNING another regelwerk declares under its
/// own BESLUIT does not ground a TOEKENNING of the general law's BESLUIT.
#[test]
fn a_variant_is_grounded_under_its_kind_by_the_full_name() {
    let mut service = LawExecutionService::new();
    service.load_law(&general_law()).unwrap();
    service
        .load_law(&format!("$schema: {V0_10_0}{OWN_BESLUIT}"))
        .unwrap();
    let resolver = service.resolver();
    assert_eq!(
        resolver.variant_articles(
            "wet_soorten_fictief#BESLUIT",
            "TOEKENNING",
            Some("wet_eigen_fictief"),
            None,
        ),
        ["wet_soorten_fictief#1"]
    );
    assert_eq!(
        resolver.variant_articles("BESLUIT", "TOEKENNING", Some("wet_eigen_fictief"), None),
        ["wet_eigen_fictief#2"]
    );
}
