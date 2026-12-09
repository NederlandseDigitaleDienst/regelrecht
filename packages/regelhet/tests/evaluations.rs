//! What the screens ask the engine to evaluate without recording anything:
//! a preview of a decision, why a decision came out so, what a submission
//! gives under its own article, and the tables beside it. And the reset of
//! the test environment.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

#[tokio::test]
async fn a_preview_takes_the_decision_on_a_copy_and_records_nothing() {
    let app = server().await;
    let aanvraag = anna_applies(&app).await;
    let before = head(&app).await;

    // A reader may not prepare a decision; a handler may.
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, _) = lezer
        .post("/api/backoffice/voorvertoning", granting(&aanvraag))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let behandelaar = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let (status, preview) = behandelaar
        .post("/api/backoffice/voorvertoning", granting(&aanvraag))
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert!(preview.to_string().contains("kaart_verstrekt"), "{preview}");
    let why = |p: &serde_json::Value| p["voorlopig"].get("waarom").cloned();
    assert!(why(&preview).is_none_or(|w| w.is_null()), "{preview}");
    // With why, on request.
    let (status, with_why) = behandelaar
        .post(
            "/api/backoffice/voorvertoning?waarom=true",
            granting(&aanvraag),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{with_why}");
    assert!(why(&with_why).is_some_and(|w| w.is_object()), "{with_why}");
    assert_eq!(head(&app).await, before);

    // A preview of a submission that is not the executor's is a 404.
    let (status, _) = behandelaar
        .post(
            "/api/backoffice/voorvertoning",
            json!({ "op": "onbekend", "bevindingen": {} }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn why_a_decision_came_out_so_is_read_by_the_back_office_and_the_citizen_it_concerns() {
    let app = server().await;
    let aanvraag = anna_applies(&app).await;
    let besluit = decide(&app, granting(&aanvraag)).await;
    let id = besluit["id"].as_str().unwrap();

    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, waarom) = lezer.get(&format!("/api/backoffice/waarom/{id}")).await;
    assert_eq!(status, StatusCode::OK, "{waarom}");
    assert!(waarom.is_object(), "{waarom}");
    let (status, own) = citizen(&app, "anna", ANNA)
        .await
        .get(&format!("/api/dossier/waarom/{id}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{own}");
    let (status, _) = citizen(&app, "bram", BRAM)
        .await
        .get(&format!("/api/dossier/waarom/{id}"))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // Of a submission there is no why.
    let op = aanvraag["id"].as_str().unwrap();
    let (status, _) = lezer.get("/api/backoffice/waarom/onbekend").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = lezer.get(&format!("/api/backoffice/waarom/{op}")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn the_outcomes_and_tables_of_a_submission_are_the_executors_and_the_applicants() {
    let app = server().await;
    let aanvraag = anna_applies(&app).await;
    let op = aanvraag["id"].as_str().unwrap();
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, uitkomsten) = lezer.get(&format!("/api/backoffice/uitkomsten/{op}")).await;
    assert_eq!(status, StatusCode::OK, "{uitkomsten}");
    let (status, own) = citizen(&app, "anna", ANNA)
        .await
        .get(&format!("/api/dossier/uitkomsten/{op}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{own}");
    assert_eq!(own, uitkomsten);
    let (status, _) = citizen(&app, "bram", BRAM)
        .await
        .get(&format!("/api/dossier/uitkomsten/{op}"))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // The fixture's UI spec has no tables: the answer says so.
    let (status, tabellen) = lezer.get(&format!("/api/backoffice/tabellen/{op}")).await;
    assert_eq!(status, StatusCode::OK, "{tabellen}");
    assert_eq!(tabellen["tabellen"], json!([]), "{tabellen}");
    let (status, _) = lezer.get("/api/backoffice/tabellen/onbekend").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn an_admin_empties_the_test_environment_and_the_clock_stands_on_the_start() {
    let app = server().await;
    anna_applies(&app).await;
    set_clock(&app, "2026-03-09").await;
    assert_eq!(head(&app).await, 1);

    let (status, _) = employee(&app, "beslisser-1", "regelhet-beslisser")
        .await
        .post("/api/backoffice/testomgeving/leegmaken", json!({}))
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(head(&app).await, 1);

    let (status, klok) = admin(&app)
        .await
        .post("/api/backoffice/testomgeving/leegmaken", json!({}))
        .await;
    assert_eq!(status, StatusCode::OK, "{klok}");
    assert_eq!(head(&app).await, 0);
    // Back on the case's `speeldatum`.
    assert_eq!(klok["datum"], json!("2026-03-02"), "{klok}");
    let (_, dossier) = citizen(&app, "anna", ANNA).await.get("/api/dossier").await;
    assert_eq!(dossier["grammen"], json!([]));
}
