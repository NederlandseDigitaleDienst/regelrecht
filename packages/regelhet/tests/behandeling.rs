//! What the back office keeps beside the chronicle where the UI spec asks
//! for it: notes beside a submission, which no law makes happen, no decision
//! rests on and no citizen sees.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::json;

#[tokio::test]
async fn without_the_key_there_are_no_notes() {
    let app = server().await;
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (_, vormen) = lezer.get("/api/formulier").await;
    assert_eq!(vormen["notities"], json!(false));
    assert_eq!(
        lezer.get("/api/backoffice/notities").await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn an_employee_keeps_a_note_beside_a_submission_and_no_citizen_sees_it() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_with_element(
        dir.path(),
        "{id: BEHANDELING, notes: true}",
    ))
    .await;
    let aanvraag = anna_applies(&app).await;
    let op = aanvraag["id"].as_str().unwrap();
    let before = head(&app).await;

    let lezer = login(&app, "lezer-1", &["regelhet-lezer"], json!({})).await;
    let (_, vormen) = lezer.get("/api/formulier").await;
    assert_eq!(vormen["notities"], json!(true));
    let (status, notitie) = lezer
        .post(
            "/api/backoffice/notities",
            json!({ "over": op, "tekst": "  Aanvrager gebeld over het adres.  " }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{notitie}");
    assert_eq!(notitie["tekst"], json!("Aanvrager gebeld over het adres."));
    assert_eq!(notitie["soort"], json!("notitie"));
    assert_eq!(notitie["over"], json!(op));
    assert_eq!(notitie["eigen"], json!(true));
    // Written on the day of the case's clock, and when by the wall clock.
    assert_eq!(notitie["dag"], json!("2026-10-13"));
    assert!(
        notitie["geschreven"].as_str().unwrap().ends_with('Z'),
        "{notitie}"
    );
    // A note is no record: the chronicle did not change.
    assert_eq!(head(&app).await, before);

    // Another employee reads it, as written by someone else.
    let beslisser = employee(&app, "beslisser-1", "regelhet-beslisser").await;
    let (status, alle) = beslisser.get("/api/backoffice/notities").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(alle["notities"].as_array().unwrap().len(), 1);
    assert_eq!(alle["notities"][0]["eigen"], json!(false));

    // An empty note, another kind, or a record outside the chronicle is refused.
    for (body, expected) in [
        (
            json!({ "over": op, "tekst": "   " }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!({ "over": op, "tekst": "x", "soort": "besluit" }),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            json!({ "over": "onbekend", "tekst": "x" }),
            StatusCode::NOT_FOUND,
        ),
    ] {
        assert_eq!(
            lezer.post("/api/backoffice/notities", body.clone()).await.0,
            expected,
            "{body}"
        );
    }
    // The citizen reaches neither the notes nor a way to write one.
    let anna = citizen(&app, "anna", ANNA).await;
    assert_eq!(
        anna.get("/api/backoffice/notities").await.0,
        StatusCode::FORBIDDEN
    );
    let (_, dossier) = anna.get("/api/dossier").await;
    assert!(
        !dossier.to_string().contains("Aanvrager gebeld"),
        "{dossier}"
    );
}
