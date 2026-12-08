//! The tests of `regelrecht-regelhet check` on this branch's Wilgendaal case, for what main's
//! tests on the fictional fixture (`check.rs`) do not reach
//! yet: the parts of #2051 that have not landed on main.
//!
//! `regelrecht-regelhet check`: a case that starts passes with what it is
//! about, and one the server would refuse at start fails with the reason,
//! from the library and from the binary itself.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

#[path = "wilgendaal/mod.rs"]
mod common;

use common::copy_case;

use regelrecht_regelhet::check::{CheckError, check};

/// The check of `templates` (the text of the templates of the crate's case
/// with `change` applied): the reasons it refuses them.
async fn templates_refused(change: impl Fn(&str) -> String) -> Vec<String> {
    let dir = tempfile::tempdir().unwrap();
    let manifest = copy_case(dir.path());
    let file = dir.path().join("packages/regelhet/berichten.yaml");
    let text = std::fs::read_to_string(&file).unwrap();
    let changed = change(&text);
    assert_ne!(text, changed, "the change does not apply to the templates");
    std::fs::write(&file, changed).unwrap();
    match check(&manifest, None).await {
        Err(CheckError::Templates(why)) => why,
        other => panic!("expected the templates refused, got {other:?}"),
    }
}

#[tokio::test]
async fn a_decision_made_known_without_a_template_fails_the_check() {
    let why = templates_refused(|t| {
        t.replace(
            "besluit: algemene_wet_bestuursrecht#7:11",
            "feit: algemene_wet_bestuursrecht#7:11#geen_feit",
        )
    })
    .await;
    assert!(
        why.iter().any(
            |w| w.contains("algemene_wet_bestuursrecht#7:11 is made known")
                && w.contains("no template")
        ),
        "{why:?}"
    );
}

#[tokio::test]
async fn an_output_the_message_must_show_without_a_place_fails_the_check() {
    let why = templates_refused(|t| {
        t.replacen(
            "      - {toont: namens_bestuursorgaan, nldd: nldd-text, tekst: 'Namens {namens_bestuursorgaan}'}\n",
            "",
            1,
        )
    })
    .await;
    assert!(
        why.iter().any(|w| w
            .contains("'namens_bestuursorgaan' (algemene_wet_bestuursrecht#10:10) has no place")),
        "{why:?}"
    );
}

#[tokio::test]
async fn a_place_for_an_output_the_law_does_not_have_fails_the_check() {
    let why = templates_refused(|t| {
        t.replacen(
            "toont: wettelijk_voorschrift,",
            "toont: wettelijk_voorschrift_zo_mogelijk,",
            1,
        )
    })
    .await;
    assert!(
        why.iter()
            .any(|w| w.contains("places 'wettelijk_voorschrift_zo_mogelijk'")),
        "{why:?}"
    );
}

/// The legal remedy is an output like any other: Awb 3:45 gives it as a hook
/// on the stage BEKENDMAKING, so a template without a place for it fails by
/// the general rule, not by a rule about its name.
#[tokio::test]
async fn an_output_of_a_hook_on_the_announcement_without_a_place_fails_the_check() {
    let why = templates_refused(|t| {
        t.replacen(
            "- toont: rechtsmiddel\n",
            "- toont: wettelijk_voorschrift\n",
            1,
        )
    })
    .await;
    assert!(
        why.iter()
            .any(|w| w.contains("'rechtsmiddel' (algemene_wet_bestuursrecht#3:45) has no place")),
        "{why:?}"
    );
}
