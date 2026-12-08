//! What the back office keeps beside the chronicle where the UI spec asks
//! for it: notes beside a submission, which no law makes happen, no decision
//! rests on and no citizen sees, and the two notes of the list Te beslissen
//! that put a submission before the decider and send it back.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "wilgendaal/mod.rs"]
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

#[tokio::test]
async fn a_submission_goes_before_the_decider_and_back_with_a_reason() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_with_element(
        dir.path(),
        "{id: BESLISLIJST, decide_list: {sample: 10}}",
    ))
    .await;
    let aanvraag = anna_applies(&app).await;
    let op = aanvraag["id"].as_str().unwrap();
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (_, vormen) = lezer.get("/api/formulier").await;
    assert_eq!(vormen["beslislijst"], json!({ "steekproef": 10 }));
    // Without `notes` there are no plain notes, only the two of the list.
    let (status, _) = lezer
        .post(
            "/api/backoffice/notities",
            json!({ "over": op, "tekst": "x" }),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // Anyone puts it before the decider, with or without advice.
    let (status, voor) = lezer
        .post(
            "/api/backoffice/notities",
            json!({ "over": op, "tekst": "", "soort": "voorgelegd" }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{voor}");
    assert_eq!(voor["soort"], json!("voorgelegd"));
    // Only a decider sends it back, and only with a reason.
    let terug = json!({ "over": op, "tekst": "Motivering ontbreekt.", "soort": "teruggestuurd" });
    assert_eq!(
        lezer
            .post("/api/backoffice/notities", terug.clone())
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let beslisser = employee(&app, "beslisser-1", "regelhet-beslisser").await;
    let zonder_reden = json!({ "over": op, "tekst": " ", "soort": "teruggestuurd" });
    assert_eq!(
        beslisser
            .post("/api/backoffice/notities", zonder_reden)
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let before = head(&app).await;
    let (status, _) = beslisser.post("/api/backoffice/notities", terug).await;
    assert_eq!(status, StatusCode::OK);
    // Neither touched the chronicle, and nothing was decided.
    assert_eq!(head(&app).await, before);
    let (_, alle) = beslisser.get("/api/backoffice/notities").await;
    let soorten: Vec<_> = alle["notities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["soort"].clone())
        .collect();
    assert_eq!(soorten, [json!("voorgelegd"), json!("teruggestuurd")]);
    let (_, werk) = beslisser.get("/api/backoffice/werkvoorraad").await;
    assert_eq!(werk["open"].as_array().unwrap().len(), 1, "{werk}");
}
