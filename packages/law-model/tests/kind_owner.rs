//! Whose kind of act a short name is, as a regelwerk names it
//! (`ArticleBasedLaw::kind_owner`, schema v0.10.0, RFC-062).
//!
//! The regelwerken here are fictional.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use regelrecht_law_model::ArticleBasedLaw;

/// A regelwerk whose one article holds `act_kinds` with `entries`.
fn law(entries: &str) -> ArticleBasedLaw {
    serde_yaml_ng::from_str(&format!(
        r#"$id: wet_eigenaar_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Soorten handelingen.
    machine_readable:
      act_kinds:
{entries}"#
    ))
    .unwrap()
}

#[test]
fn a_full_name_gives_its_law_and_an_own_kind_this_regelwerk() {
    let law = law("        - kind: BESLUIT\n");
    assert_eq!(
        law.kind_owner("wet_ander_fictief#BESLUIT"),
        "wet_ander_fictief"
    );
    assert_eq!(law.kind_owner("BESLUIT"), "wet_eigenaar_fictief");
}

#[test]
fn a_short_name_of_one_extended_kind_is_that_kind() {
    let law = law("        - extends: wet_a_fictief#BESLUIT\n          variants: [TOEKENNING]\n");
    assert_eq!(law.kind_owner("BESLUIT"), "wet_a_fictief");
}

/// Two extended kinds of the same short name leave the short name without
/// one owner: it falls back to this regelwerk, rather than to whichever
/// entry comes first.
#[test]
fn a_short_name_of_two_extended_kinds_is_no_one_of_them() {
    let law = law(
        "        - extends: wet_a_fictief#BESLUIT\n          variants: [TOEKENNING]\n        - extends: wet_b_fictief#BESLUIT\n          variants: [TOEKENNING]\n",
    );
    assert_eq!(law.kind_owner("BESLUIT"), "wet_eigenaar_fictief");
}
