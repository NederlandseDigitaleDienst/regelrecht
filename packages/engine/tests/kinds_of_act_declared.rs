//! What schema v0.10.0 holds of the kinds of act a regelwerk declares
//! (RFC-062): one date of the act per kind, no field or parameter named
//! after a key `$act` reads, no top-level `procedure`, and each kind and each
//! variant of a kind declared once in a regelwerk.
//!
//! The regelwerk here is fictional and written for the engine.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use regelrecht_engine::LawExecutionService;

const V0_10_0: &str = "https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.10.0/schema/v0.10.0/schema.json";

/// A regelwerk that declares the kind ONDERZOEK with `fields`, and whose
/// article takes `parameter`. `top` goes before `articles`.
fn regelwerk(top: &str, fields: &str, parameter: &str) -> String {
    format!(
        r#"$schema: {V0_10_0}
$id: wet_onderzoek_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
{top}articles:
  - number: '1'
    text: Een onderzoek heeft plaatsgehad.
    machine_readable:
      act_kinds:
        - kind: ONDERZOEK
          fields:
{fields}
      execution:
        parameters:
          - {{name: {parameter}, type: string}}
        output:
          - {{name: klaar, type: boolean}}
        actions:
          - {{output: klaar, value: true}}
"#
    )
}

const ONE_DATE: &str = "            - {name: dag_van_onderzoek, type: date, act_date: true}";

fn load(text: &str) -> Result<(), String> {
    LawExecutionService::new()
        .load_law(text)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[test]
fn a_kind_with_one_date_of_the_act_loads() {
    load(&regelwerk("", ONE_DATE, "bsn")).unwrap();
}

/// The cell fills one date of the act; a second field marked `act_date`
/// would leave it to guess which.
#[test]
fn a_kind_has_one_date_of_the_act() {
    let two =
        format!("{ONE_DATE}\n            - {{name: dag_van_verslag, type: date, act_date: true}}");
    let error = load(&regelwerk("", &two, "bsn")).unwrap_err();
    assert!(
        error.contains("marks both 'dag_van_onderzoek' and 'dag_van_verslag' with `act_date`"),
        "{error}"
    );
}

/// `$act` reads `kind`, `variant`, `article`, `refers_to` and `act` as keys of
/// its own, beside the fields of the act; a field or parameter of such a name
/// would be hidden.
#[test]
fn a_field_or_parameter_is_not_named_after_a_key_of_act() {
    for name in ["kind", "variant", "article", "refers_to", "act"] {
        let field = format!("{ONE_DATE}\n            - {{name: {name}, type: string}}");
        let error = load(&regelwerk("", &field, "bsn")).unwrap_err();
        assert!(error.contains(&format!("has a field '{name}'")), "{error}");

        let error = load(&regelwerk("", ONE_DATE, name)).unwrap_err();
        assert!(
            error.contains(&format!("has a parameter '{name}'")),
            "{error}"
        );
    }
}

/// A stage list of an older version still steers a procedure, since the
/// resolver reads the stage lists of every version; on v0.10.0 the
/// transitions in the articles make up a procedure.
#[test]
fn a_regelwerk_on_v0_10_0_has_no_top_level_procedure() {
    let procedure = "procedure:\n  - id: onderzoek\n    applies_to: {legal_character: BESCHIKKING}\n    stages:\n      - name: ONDERZOEK\n";
    let error = load(&regelwerk(procedure, ONE_DATE, "bsn")).unwrap_err();
    assert!(error.contains("gives a top-level `procedure`"), "{error}");
}

// The names of acts a set refers to, held against what it declares
// (`act_name_errors`, run by `just validate` over the corpus).

use regelrecht_engine::act_name_errors;
use regelrecht_engine::article::{ArticleBasedLaw, LawLoad};

/// `PROCEDURE` with an article 3 that holds `act_kinds` as `entries`.
fn with_article_3(entries: &str) -> String {
    format!(
        "{PROCEDURE}  - number: '3'\n    text: Nog een soort handeling.\n    machine_readable:\n      act_kinds:\n{entries}"
    )
}

/// A kind is declared once, in the article that defines it: that entry
/// holds its fields and who performs it, so a second one in another
/// article would give the kind two declarations.
#[test]
fn a_kind_is_declared_once_in_a_regelwerk() {
    let twice = with_article_3("        - kind: HOREN\n");
    let error = load_set(&[&twice]).unwrap_err();
    assert!(
        error.contains(
            "law 'wet_procedure_fictief' article 3: declares the kind HOREN, which article 1 \
             declares already"
        ),
        "{error}"
    );
}

#[test]
fn a_kind_is_declared_once_in_an_article() {
    let twice = PROCEDURE.replace(
        "        - kind: HOREN\n",
        "        - kind: HOREN\n        - kind: HOREN\n",
    );
    let error = load_set(&[&twice]).unwrap_err();
    assert!(
        error.contains(
            "law 'wet_procedure_fictief' article 1: declares the kind HOREN, which this \
             article declares already"
        ),
        "{error}"
    );
}

/// The article that lists a variant is the ground of an act of that
/// variant, so a variant listed with its kind is not listed again under
/// `extends` of that kind.
#[test]
fn a_variant_is_listed_once_under_its_kind_and_extends() {
    let twice = with_article_3("        - extends: BESLUIT\n          variants: [TOEKENNING]\n");
    let error = load_set(&[&twice]).unwrap_err();
    assert!(
        error.contains(
            "law 'wet_procedure_fictief' article 3: lists the variant TOEKENNING of the kind \
             BESLUIT, which article 1 lists already"
        ),
        "{error}"
    );

    let other = with_article_3("        - extends: BESLUIT\n          variants: [AFWIJZING]\n");
    load_set(&[&other]).unwrap();
}

/// Two entries that extend a kind of another regelwerk list a variant once
/// between them, as two entries of the own kind do.
#[test]
fn a_variant_of_another_regelwerk_s_kind_is_listed_once() {
    let extending = |variants: &str| {
        format!(
            "\n$id: wet_uitbreiding_fictief\nregulatory_layer: WET\npublication_date: '2026-01-01'\nvalid_from: '2026-01-01'\narticles:\n  - number: '1'\n    text: Een verlenging.\n    machine_readable:\n      act_kinds:\n        - extends: wet_procedure_fictief#BESLUIT\n          variants: [VERLENGING]\n  - number: '2'\n    text: Nog een verlenging.\n    machine_readable:\n      act_kinds:\n        - extends: wet_procedure_fictief#BESLUIT\n          variants: [{variants}]\n"
        )
    };
    let error = load_set(&[PROCEDURE, &extending("VERLENGING")]).unwrap_err();
    assert!(
        error.contains(
            "law 'wet_uitbreiding_fictief' article 2: lists the variant VERLENGING of the kind \
             wet_procedure_fictief#BESLUIT, which article 1 lists already"
        ),
        "{error}"
    );
    load_set(&[PROCEDURE, &extending("INTREKKING")]).unwrap();
}

/// A procedural law: it declares BESLUIT and HOREN, the variant TOEKENNING,
/// gives BESLUIT the legal character BESCHIKKING, and hooks on HOREN.
const PROCEDURE: &str = r#"
$id: wet_procedure_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Een besluit, een toekenning en het horen.
    machine_readable:
      act_kinds:
        - kind: BESLUIT
          variants: [TOEKENNING]
        - kind: HOREN
          fields:
            - {name: dag_van_horen, type: date, act_date: true}
  - number: '2'
    text: Na het horen begint een termijn.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: HOREN}
      execution:
        output:
          - {name: termijn_begint, type: date}
        actions:
          - {output: termijn_begint, value: $act.dag_van_horen}
"#;

/// A law that decides: an item of BESLUIT with a legal character and a
/// variant, and a hook narrowed to that legal character. The kind and the
/// variant are those of the procedural law, so it names them in full.
const DECIDING: &str = r#"
$id: wet_besluit_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: Het college verleent de vergunning.
    machine_readable:
      execution:
        acts:
          - {kind: wet_procedure_fictief#BESLUIT, legal_character: BESCHIKKING, variant: wet_procedure_fictief#TOEKENNING, outputs: [verleend]}
        output:
          - {name: verleend, type: boolean}
        actions:
          - {output: verleend, value: true}
  - number: '2'
    text: Op een beschikking volgt een termijn.
    machine_readable:
      hooks:
        - hook_point: post_actions
          applies_to: {kind: wet_procedure_fictief#BESLUIT, legal_character: BESCHIKKING}
      execution:
        output:
          - {name: termijn, type: number}
        actions:
          - {output: termijn, value: 6}
"#;

fn on_v0_10_0(text: &str) -> ArticleBasedLaw {
    ArticleBasedLaw::from_yaml_str(&format!("$schema: {V0_10_0}{text}")).unwrap()
}

fn errors(texts: &[&str]) -> Vec<String> {
    let laws: Vec<ArticleBasedLaw> = texts.iter().map(|t| on_v0_10_0(t)).collect();
    let refs: Vec<&ArticleBasedLaw> = laws.iter().collect();
    act_name_errors(&refs)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_set_that_declares_every_name_it_uses_passes() {
    assert_eq!(errors(&[PROCEDURE, DECIDING]), Vec::<String>::new());
}

/// A hook on a misspelt kind loads and fires on nothing: the period it
/// gives never comes, and nothing says so.
#[test]
fn a_kind_no_regelwerk_declares_is_refused() {
    let misspelt = DECIDING.replace(
        "{kind: wet_procedure_fictief#BESLUIT, legal_character: BESCHIKKING}",
        "{kind: BESLUT, legal_character: BESCHIKKING}",
    );
    let found = errors(&[PROCEDURE, &misspelt]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("names the kind of act BESLUT, which wet_besluit_fictief does not declare, and no loaded regelwerk declares it"),
        "{found:?}"
    );
}

/// An item under `acts` and a transition name a kind as a hook does, and
/// the same check holds them.
#[test]
fn a_kind_no_regelwerk_declares_is_refused_in_an_item_and_a_transition() {
    let item = DECIDING.replace(
        "{kind: wet_procedure_fictief#BESLUIT, legal_character: BESCHIKKING, variant:",
        "{kind: BESLUT, legal_character: BESCHIKKING, variant:",
    );
    let found = errors(&[PROCEDURE, &item]);
    assert!(
        found.iter().any(|e| e.contains(
            "names the kind of act BESLUT, which wet_besluit_fictief does not declare, and no \
             loaded regelwerk declares it"
        )),
        "{found:?}"
    );

    let transition = PROCEDURE.replace(
        "      act_kinds:",
        "      procedure_transitions:\n        - {from: {kind: HOREN}, to: {kind: BESLUT}}\n      act_kinds:",
    );
    let found = errors(&[&transition, DECIDING]);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains(
            "names the kind of act BESLUT, which wet_procedure_fictief does not declare, and no \
             loaded regelwerk declares it"
        ),
        "{found:?}"
    );
}

#[test]
fn a_legal_character_no_act_gives_is_refused() {
    let misspelt = DECIDING.replace(
        "legal_character: BESCHIKKING}",
        "legal_character: BESCHIKING}",
    );
    let found = errors(&[PROCEDURE, &misspelt]);
    assert!(
        found
            .iter()
            .any(|e| e.contains("legal character BESCHIKING, which no act of the set gives")),
        "{found:?}"
    );
}

#[test]
fn a_variant_no_regelwerk_declares_is_refused() {
    let undeclared = DECIDING.replace(
        "variant: wet_procedure_fictief#TOEKENNING",
        "variant: VERLENING",
    );
    let found = errors(&[PROCEDURE, &undeclared]);
    assert!(
        found.iter().any(|e| e.contains(
            "names the variant VERLENING of wet_procedure_fictief#BESLUIT, which \
             wet_besluit_fictief does not declare, and no loaded regelwerk declares it"
        )),
        "{found:?}"
    );
}

/// A procedural law and a law that uses its kinds, both on schema
/// v0.10.0, loaded into an engine: the error of the first that does not
/// load.
fn load_set(texts: &[&str]) -> Result<(), String> {
    let mut service = LawExecutionService::new();
    for text in texts {
        service
            .load_law(&format!("$schema: {V0_10_0}{text}"))
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// A law that hooks on HOREN, which it does not declare itself.
fn hooks_on_short_horen() -> String {
    DECIDING
        .replace(
            "{kind: wet_procedure_fictief#BESLUIT, legal_character: BESCHIKKING}",
            "{kind: HOREN}",
        )
        .replace("wet_besluit_fictief", "wet_gebruiker_fictief")
}

/// A law that writes the kind and the variant of another in full loads, and
/// the check finds nothing in it.
#[test]
fn a_full_name_of_a_kind_another_regelwerk_declares_loads() {
    load_set(&[PROCEDURE, DECIDING]).unwrap();
    assert_eq!(errors(&[PROCEDURE, DECIDING]), Vec::<String>::new());
}

/// A regelwerk that declares a kind of the same short name as another breaks
/// no one else's references: a short name names the regelwerk's own kind,
/// and a kind of another is written in full.
#[test]
fn a_kind_of_the_same_short_name_breaks_no_other_reference() {
    let other = "\n$id: wet_ander_fictief\nregulatory_layer: WET\npublication_date: '2026-01-01'\nvalid_from: '2026-01-01'\narticles:\n  - number: '1'\n    text: Ook hier wordt gehoord.\n    machine_readable:\n      act_kinds:\n        - kind: HOREN\n";
    assert_eq!(errors(&[PROCEDURE, DECIDING, other]), Vec::<String>::new());
    load_set(&[PROCEDURE, other, DECIDING]).unwrap();
}

/// A short name of a kind only another regelwerk declares is refused, also
/// when exactly one does: a regelwerk added later that declares the same
/// name would otherwise change what it means. The loader and the check of
/// the set both refuse it, and say which full name to write and who
/// declares it.
#[test]
fn a_short_kind_only_another_regelwerk_declares_is_refused() {
    let user = hooks_on_short_horen();
    let expected = "names the kind of act HOREN, which wet_gebruiker_fictief does not declare \
                    itself: wet_procedure_fictief declares it. A name of another regelwerk is \
                    written in full, as `wet_procedure_fictief#HOREN`";

    let found = errors(&[PROCEDURE, &user]);
    assert!(found.iter().any(|e| e.contains(expected)), "{found:?}");

    let error = load_set(&[PROCEDURE, &user]).unwrap_err();
    assert!(error.contains(expected), "{error}");
    assert!(
        error.contains("law 'wet_gebruiker_fictief' article 2"),
        "{error}"
    );
}

/// A short name of a variant only another regelwerk declares is refused in
/// the same way, with the full name of the variant.
#[test]
fn a_short_variant_only_another_regelwerk_declares_is_refused() {
    let user = DECIDING.replace(
        "variant: wet_procedure_fictief#TOEKENNING",
        "variant: TOEKENNING",
    );
    let expected = "names the variant TOEKENNING of wet_procedure_fictief#BESLUIT, which \
                    wet_besluit_fictief does not declare itself: wet_procedure_fictief declares \
                    it. A name of another regelwerk is written in full, as \
                    `wet_procedure_fictief#TOEKENNING`";

    let found = errors(&[PROCEDURE, &user]);
    assert!(found.iter().any(|e| e.contains(expected)), "{found:?}");

    let error = load_set(&[PROCEDURE, &user]).unwrap_err();
    assert!(error.contains(expected), "{error}");
}

/// Where two other regelwerken declare the short name, the message names
/// both, with the full name for each.
#[test]
fn a_short_kind_two_other_regelwerken_declare_names_both() {
    let other = "\n$id: wet_ander_fictief\nregulatory_layer: WET\npublication_date: '2026-01-01'\nvalid_from: '2026-01-01'\narticles:\n  - number: '1'\n    text: Ook hier wordt gehoord.\n    machine_readable:\n      act_kinds:\n        - kind: HOREN\n";
    let user = hooks_on_short_horen();
    let named_both = |e: &str| {
        e.contains(
            "names the kind of act HOREN, which wet_gebruiker_fictief does not declare itself",
        ) && (e.contains("wet_ander_fictief and wet_procedure_fictief declare it")
            || e.contains("wet_procedure_fictief and wet_ander_fictief declare it"))
            && e.contains("`wet_ander_fictief#HOREN`")
            && e.contains("`wet_procedure_fictief#HOREN`")
    };

    let found = errors(&[PROCEDURE, other, &user]);
    assert!(found.iter().any(|e| named_both(e)), "{found:?}");

    let error = load_set(&[PROCEDURE, other, &user]).unwrap_err();
    assert!(named_both(&error), "{error}");
}

#[test]
fn a_full_name_whose_law_does_not_declare_the_kind_is_refused() {
    let full = DECIDING.replace(
        "{kind: wet_procedure_fictief#BESLUIT, legal_character: BESCHIKKING}",
        "{kind: wet_besluit_fictief#BESLUIT, legal_character: BESCHIKKING}",
    );
    let found = errors(&[PROCEDURE, &full]);
    assert!(
        found.iter().any(|e| e.contains(
            "wet_besluit_fictief#BESLUIT, which wet_besluit_fictief does not declare: \
             wet_procedure_fictief declares it; write `wet_procedure_fictief#BESLUIT`"
        )),
        "{found:?}"
    );
}

/// `$act.<field>` reads a field the act holds; a name its kind does not have
/// reads nothing.
#[test]
fn a_field_of_act_the_kind_does_not_have_is_refused() {
    let unknown = PROCEDURE.replace("$act.dag_van_horen", "$act.dag_van_hoorzitting");
    let found = errors(&[&unknown, DECIDING]);
    assert!(
        found
            .iter()
            .any(|e| e
                .contains("reads `$act.dag_van_hoorzitting`, which an act of HOREN does not hold")),
        "{found:?}"
    );
}

/// `$act.refers_to.<name>` reads a name some record of the set can hold: a
/// field of a kind, or a parameter or output of an article. A name nothing
/// holds is refused; one that is held somewhere passes, because which record
/// the act refers to depends on what the cell records.
#[test]
fn a_name_no_record_holds_is_refused() {
    let reads = |name: &str| {
        PROCEDURE.replace(
            "          - {name: termijn_begint, type: date}\n        actions:\n          \
             - {output: termijn_begint, value: $act.dag_van_horen}",
            &format!(
                "          - {{name: termijn_begint, type: date}}\n          \
                 - {{name: gelezen, type: boolean}}\n        actions:\n          \
                 - {{output: termijn_begint, value: $act.dag_van_horen}}\n          \
                 - {{output: gelezen, value: $act.refers_to.{name}}}"
            ),
        )
    };
    let held = reads("verleend");
    assert!(held.contains("{output: gelezen"), "{held}");
    assert_eq!(errors(&[&held, DECIDING]), Vec::<String>::new());
    // A key every record value carries is no name a record holds.
    assert_eq!(errors(&[&reads("article"), DECIDING]), Vec::<String>::new());
    // The record gives its article as `article` only, never as `basis`.
    let basis = errors(&[&reads("basis"), DECIDING]);
    assert!(
        basis.iter().any(|e| e.contains("$act.refers_to.basis")),
        "{basis:?}"
    );
    // The decision an announcement concerns carries its variant.
    assert_eq!(errors(&[&reads("variant"), DECIDING]), Vec::<String>::new());
    let misspelt = reads("verleent");
    let found = errors(&[&misspelt, DECIDING]);
    assert!(
        found.iter().any(|e| e.contains(
            "reads `$act.refers_to.verleent`, but no record of the set holds `verleent`"
        )),
        "{found:?}"
    );
}

/// An article that fills an open term of a hook reads the same `$act` as
/// the hook, without being a hook or performing an act itself; a name of the
/// record it refers to that no record can hold is refused there too.
#[test]
fn a_name_no_record_holds_is_refused_in_an_article_that_fills_an_open_term() {
    let filling = |name: &str| {
        format!(
            r#"
$id: wet_invulling_fictief
regulatory_layer: WET
publication_date: '2026-01-01'
valid_from: '2026-01-01'
articles:
  - number: '1'
    text: De termijn hangt af van het besluit.
    machine_readable:
      implements:
        - {{law: wet_besluit_fictief, article: '2', open_term: termijn_gegeven}}
      execution:
        output:
          - {{name: termijn_gegeven, type: boolean}}
        actions:
          - {{output: termijn_gegeven, value: $act.refers_to.{name}}}
"#
        )
    };
    let held = filling("verleend");
    assert_eq!(errors(&[PROCEDURE, DECIDING, &held]), Vec::<String>::new());
    let misspelt = filling("verleent");
    let found = errors(&[PROCEDURE, DECIDING, &misspelt]);
    assert!(
        found.iter().any(|e| e.contains(
            "reads `$act.refers_to.verleent`, but no record of the set holds `verleent`"
        )),
        "{found:?}"
    );
}

/// A regelwerk that declares its own BESLUIT with a variant of the same
/// name as one of `wet_procedure_fictief`'s BESLUIT.
const OWN_BESLUIT: &str = "\n$id: wet_eigen_fictief\nregulatory_layer: WET\npublication_date: '2026-01-01'\nvalid_from: '2026-01-01'\narticles:\n  - number: '1'\n    text: Ook hier wordt toegekend.\n    machine_readable:\n      act_kinds:\n        - kind: BESLUIT\n          variants: [TOEKENNING]\n";

/// Two regelwerken each declare a kind BESLUIT with a variant TOEKENNING.
/// The variant of the one is no variant of the other's kind: a variant is
/// held to its kind by the full name of that kind, not by its short part.
#[test]
fn a_variant_of_a_kind_of_the_same_short_name_is_no_variant_of_the_other() {
    assert_eq!(
        errors(&[PROCEDURE, OWN_BESLUIT, DECIDING]),
        Vec::<String>::new()
    );
    let crossed = DECIDING.replace(
        "variant: wet_procedure_fictief#TOEKENNING",
        "variant: wet_eigen_fictief#TOEKENNING",
    );
    let found = errors(&[PROCEDURE, OWN_BESLUIT, &crossed]);
    assert!(
        found.iter().any(|e| e.contains(
            "names the variant wet_eigen_fictief#TOEKENNING of wet_procedure_fictief#BESLUIT"
        )),
        "{found:?}"
    );
}

/// The same within one regelwerk: a short variant is the regelwerk's own
/// only when it declares it under the kind the item names. Declared under
/// its own BESLUIT, it is no variant of the BESLUIT of another regelwerk.
#[test]
fn a_short_variant_declared_under_the_own_kind_is_no_variant_of_another_kind() {
    let mixed = OWN_BESLUIT.to_string()
        + "  - number: '2'\n    text: Het college beslist.\n    machine_readable:\n      execution:\n        acts:\n          - {kind: wet_procedure_fictief#BESLUIT, variant: TOEKENNING, outputs: [verleend]}\n        output:\n          - {name: verleend, type: boolean}\n        actions:\n          - {output: verleend, value: true}\n";
    let error = load_set(&[PROCEDURE, &mixed]).unwrap_err();
    assert!(
        error.contains("names the variant TOEKENNING of wet_procedure_fictief#BESLUIT"),
        "{error}"
    );
}
