//! Several instances in one process, as the host of the PoC runs them
//! (`src/bin/regelhet-poc/instances.rs`, compiled in here): the municipality
//! and the inspection service of the fixture, each under a path of its own,
//! linked over the loopback at the port the process listens on. The keys are
//! made at the start; nothing is configured but the list.
//!
//! With a third cell that runs in both instances, as the court does in the
//! parking card, each instance still shows its forms and its work list: it
//! computes the open work of its own cell alone, and never has the third
//! cell ask a cell elsewhere.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;
// The module of the binary, which an integration test cannot import.
#[allow(dead_code)]
#[path = "../src/bin/regelhet-poc/instances.rs"]
mod instances;

use std::path::Path;

use axum::Router;
use axum::extract::Request;
use axum::http::StatusCode;
use common::*;
use instances::Instances;
use serde_json::{Value, json};
use tower::ServiceExt;

/// The process on the loopback with the municipality under `/gemeente` and
/// the inspection service under `/keuring`, following the municipality's
/// clock, on the case of `manifest`.
async fn process_on(manifest: &Path) -> Router {
    let (listener, _) = loopback().await;
    let mut base = config();
    base.port = listener.local_addr().unwrap().port();
    let manifest = manifest.display();
    let text = format!(
        "instanties:\n  - pad: /gemeente/\n    manifest: {manifest}\n  - pad: /keuring/\n    manifest: {manifest}\n    cel: {KEURINGSDIENST}\n    klok_van: {GEMEENTE}\n"
    );
    let app = Instances::from_yaml(&text, Path::new("/"), &base)
        .unwrap()
        .build()
        .await
        .unwrap();
    let served = app.clone();
    tokio::spawn(async move { axum::serve(listener, served).await.unwrap() });
    app
}

/// [`process_on`] the fixture.
async fn process() -> Router {
    process_on(Path::new(FIXTURE)).await
}

/// `from` copied into `to`, directory by directory.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A copy of the fixture in `dir` with a third cell, a fictitious court
/// that no regelwerk asks anything of; the answer is its manifest.
fn with_a_third_cell(dir: &Path) -> std::path::PathBuf {
    let fixture = Path::new(FIXTURE).parent().unwrap();
    copy_dir(fixture, &dir.join("fixture"));
    let case = dir.join("fixture/casussen/fictieve_kaart.yaml");
    let mut text = std::fs::read_to_string(&case).unwrap();
    text.push_str("  - cel: fictieve_rechtbank\n    cel_naam: Fictieve rechtbank\n");
    std::fs::write(&case, text).unwrap();
    let court = dir.join("fixture/cells/fictieve_rechtbank");
    std::fs::create_dir_all(&court).unwrap();
    std::fs::write(court.join("cel.yaml"), "---\nname: Fictieve rechtbank\n").unwrap();
    let manifest = dir.join("bron.yaml");
    std::fs::write(
        &manifest,
        "repo_root: .\nui_spec: fixture/ui_spec.yaml\ndirectories:\n  casussen: fixture/casussen\n  regulation: fixture/regulation\n  cells: fixture/cells\n",
    )
    .unwrap();
    manifest
}

/// `app` as the helpers see one server: every path under `prefix`.
fn under(app: &Router, prefix: &'static str) -> Router {
    let app = app.clone();
    Router::new().fallback(move |mut request: Request| {
        let app = app.clone();
        async move {
            let path = request
                .uri()
                .path_and_query()
                .map_or("/", |p| p.as_str())
                .to_string();
            *request.uri_mut() = format!("{prefix}{path}").parse().unwrap();
            app.oneshot(request).await.unwrap()
        }
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn the_instances_of_one_case_ask_each_other_over_the_loopback() {
    let app = process().await;
    let gemeente = under(&app, "/gemeente");
    let keuring = under(&app, "/keuring");
    set_clock(&gemeente, "2026-04-01").await;

    // The inspection service asks the municipality its day, over HTTP.
    let (status, klok) = employee(&keuring, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/klok")
        .await;
    assert_eq!(status, StatusCode::OK, "{klok}");
    assert_eq!(klok["datum"], json!("2026-04-01"));
    assert_eq!(klok["volgt"]["cel"], json!(GEMEENTE));

    // Its screens work for its own cell: the case names it as the cell.
    let (status, casus) = employee(&keuring, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/casus")
        .await;
    assert_eq!(status, StatusCode::OK, "{casus}");
    assert_eq!(casus["cel"], json!(KEURINGSDIENST), "{casus}");

    // Its work list loads; before any application there is nothing to do.
    let (status, werk) = employee(&keuring, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/backoffice/open-werk")
        .await;
    assert_eq!(status, StatusCode::OK, "{werk}");
    assert_eq!(werk["open_work"], json!([]), "{werk}");

    // The municipality's own clock is its own.
    let (status, klok) = employee(&gemeente, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/klok")
        .await;
    assert_eq!(status, StatusCode::OK, "{klok}");
    assert_eq!(klok["bestuurbaar"], json!(true));
}

#[tokio::test(flavor = "multi_thread")]
async fn the_process_answers_its_probe_once_and_leads_the_root_to_the_first() {
    let app = process().await;
    let response = app
        .clone()
        .oneshot(
            Request::get("/health")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let response = app
        .oneshot(Request::get("/").body(axum::body::Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(response.headers()["location"], "/gemeente");
}

#[tokio::test(flavor = "multi_thread")]
async fn with_a_third_cell_each_instance_shows_its_forms_and_its_work() {
    let dir = tempfile::tempdir().unwrap();
    let app = process_on(&with_a_third_cell(dir.path())).await;
    let gemeente = under(&app, "/gemeente");
    let keuring = under(&app, "/keuring");

    for (side, name) in [(&gemeente, "gemeente"), (&keuring, "keuring")] {
        let (status, forms) = citizen(side, "anna", ANNA)
            .await
            .get("/api/formulier")
            .await;
        assert_eq!(status, StatusCode::OK, "{name}: {forms}");
        assert!(forms["andere_cellen"].is_array(), "{name}: {forms}");
    }

    let application = anna_applies(&gemeente).await;
    let id = application["id"].as_str().unwrap();
    let (status, werk) = employee(&keuring, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/backoffice/open-werk")
        .await;
    assert_eq!(status, StatusCode::OK, "{werk}");
    assert_eq!(werk["open_work"][0]["record"], json!(id), "{werk}");
    assert_eq!(werk["open_work"][0]["from"], json!(GEMEENTE), "{werk}");

    let (status, werk) = employee(&gemeente, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/backoffice/open-werk")
        .await;
    assert_eq!(status, StatusCode::OK, "{werk}");
    assert!(werk["open_work"].is_array(), "{werk}");

    // The admin panel shows the court, whose open work this server does not
    // compute: `null`, not an empty list.
    let (status, panel) = admin(&gemeente)
        .await
        .get("/api/backoffice/beheer/partijen")
        .await;
    assert_eq!(status, StatusCode::OK, "{panel}");
    let court = panel["partijen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["cel"] == "fictieve_rechtbank")
        .expect("the court is a party");
    assert_eq!(court["open_work"], Value::Null, "{panel}");
}
