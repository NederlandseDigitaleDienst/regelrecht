//! `regelrecht-regelhet check`: a case that starts passes with what it is
//! about, and one the server would refuse at start fails with the reason,
//! from the library and from the binary itself.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::path::Path;
use std::process::Command;

use common::copy_case;

use regelrecht_regelhet::app::StartupError;
use regelrecht_regelhet::case::CaseError;
use regelrecht_regelhet::check::{CheckError, check};
use regelrecht_regelhet::config::DEFAULT_MANIFEST;

const BINARY: &str = env!("CARGO_BIN_EXE_regelrecht-regelhet");

/// The manifest of the crate's fictional test source.
const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixture/bron.yaml");

#[tokio::test]
async fn the_parking_card_starts_and_says_what_it_is() {
    let summary = check(Path::new(DEFAULT_MANIFEST), None).await.unwrap();
    assert_eq!(summary.id, "gehandicaptenparkeerkaart");
    assert_eq!(summary.executor, "gemeente_wilgendaal");
    assert_eq!(summary.cells[0], "gemeente_wilgendaal");
    assert!(summary.cells.contains(&"ggd_wilgendaal".to_string()));
    let shown = summary.to_string();
    assert!(
        shown.contains("case:       gehandicaptenparkeerkaart"),
        "{shown}"
    );
}

#[tokio::test]
async fn a_case_in_a_directory_with_spaces_and_accents_starts() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("casus van de gemeente é");
    let manifest = copy_case(&root);
    let summary = check(&manifest, None).await.unwrap();
    assert_eq!(summary.id, "fictieve_kaart");
    assert_eq!(summary.executor, "fictieve_gemeente");
}

#[tokio::test]
async fn a_manifest_that_is_not_there_does_not_read() {
    let err = check(Path::new("/nonexistent/bron.yaml"), None)
        .await
        .unwrap_err();
    assert!(matches!(err, CheckError::Case(_)), "{err:?}");
    assert!(
        err.to_string().contains("the manifest does not read"),
        "{err}"
    );
}

#[tokio::test]
async fn a_case_file_that_is_no_yaml_does_not_load() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = copy_case(dir.path());
    let case = dir
        .path()
        .join("packages/regelhet/tests/fixture/casussen/fictieve_kaart.yaml");
    std::fs::write(&case, "casus: [niet afgesloten\n").unwrap();
    let err = check(&manifest, None).await.unwrap_err();
    assert!(
        matches!(
            err,
            CheckError::Case(CaseError::Source(_) | CaseError::Cases(_))
        ),
        "{err:?}"
    );
}

#[tokio::test]
async fn of_several_cases_the_one_named_is_checked() {
    let dir = tempfile::tempdir().unwrap();
    let several = copy_case(dir.path());
    let cases = dir.path().join("packages/regelhet/tests/fixture/casussen");
    let first = std::fs::read_to_string(cases.join("fictieve_kaart.yaml")).unwrap();
    std::fs::write(
        cases.join("tweede_kaart.yaml"),
        first.replace("titel: Fictieve kaart", "titel: Tweede kaart"),
    )
    .unwrap();
    let err = check(&several, None).await.unwrap_err();
    assert!(
        matches!(err, CheckError::Case(CaseError::NoChoice(_))),
        "{err:?}"
    );
    let summary = check(&several, Some("tweede_kaart")).await.unwrap();
    assert_eq!(summary.id, "tweede_kaart");
    let err = check(&several, Some("derde_kaart")).await.unwrap_err();
    assert!(
        matches!(err, CheckError::Case(CaseError::UnknownCase { .. })),
        "{err:?}"
    );
}

#[tokio::test]
async fn a_ui_spec_the_server_refuses_fails_the_check() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = copy_case(dir.path());
    let spec = dir
        .path()
        .join("packages/regelhet/tests/fixture/ui_spec.yaml");
    let text = std::fs::read_to_string(&spec).unwrap();
    let prefilled = text.replacen("fill: {by: system, login: naam}", "fill: {from: naam}", 1);
    assert_ne!(
        text, prefilled,
        "the UI spec no longer fills the name from the login"
    );
    std::fs::write(&spec, prefilled).unwrap();
    let err = check(&manifest, None).await.unwrap_err();
    assert!(
        matches!(err, CheckError::Startup(StartupError::Service(_))),
        "{err:?}"
    );
}

#[test]
fn the_binary_exits_0_on_a_case_that_starts_and_1_on_one_that_does_not() {
    let ok = Command::new(BINARY)
        .args(["check", FIXTURE])
        .output()
        .unwrap();
    assert_eq!(ok.status.code(), Some(0), "{ok:?}");
    let stdout = String::from_utf8(ok.stdout).unwrap();
    assert!(stdout.contains("ok: "), "{stdout}");
    assert!(stdout.contains("fictieve_kaart"), "{stdout}");

    let missing = Command::new(BINARY)
        .args(["check", "/nonexistent/bron.yaml"])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(1), "{missing:?}");
    let stderr = String::from_utf8(missing.stderr).unwrap();
    assert!(stderr.contains("the manifest does not read"), "{stderr}");
}

#[test]
fn the_binary_exits_2_on_a_check_without_a_manifest() {
    let out = Command::new(BINARY).arg("check").output().unwrap();
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(String::from_utf8(out.stderr).unwrap().contains("usage:"));
}
