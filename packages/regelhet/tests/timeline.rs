//! The timeline of one application ([`regelrecht_regelhet::timeline`]):
//! its records in order, and what comes next, for the citizen and for the
//! back office, each within what they may see.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

/// The next steps of `timeline` as (kind, who, fact).
fn next(timeline: &Value) -> Vec<(String, String, Option<String>)> {
    timeline["volgende"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| {
            (
                n["soort"].as_str().unwrap().to_string(),
                n["wie"].as_str().unwrap().to_string(),
                n["feit"].as_str().map(str::to_string),
            )
        })
        .collect()
}

fn step(kind: &str, who: &str, fact: Option<&str>) -> (String, String, Option<String>) {
    (kind.into(), who.into(), fact.map(str::to_string))
}

#[tokio::test]
async fn an_application_waits_for_its_decision_and_for_the_fact_another_cell_records() {
    let app = server().await;
    let application = anna_applies(&app).await;
    let op = application["id"].as_str().unwrap();
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, tijdlijn) = lezer.get(&format!("/api/backoffice/tijdlijn/{op}")).await;
    assert_eq!(status, StatusCode::OK, "{tijdlijn}");
    assert_eq!(tijdlijn["stuk"], json!(op));
    assert_eq!(tijdlijn["grammen"].as_array().unwrap().len(), 1);
    assert_eq!(
        next(&tijdlijn),
        [
            step("besluit", "uitvoerder", None),
            step("feit", "externe_partij", Some(INSPECTION)),
        ]
    );
    assert_eq!(tijdlijn["volgende"][1]["cel"], json!(KEURINGSDIENST));

    // The citizen sees the same of their own application.
    let (status, own) = citizen(&app, "anna", ANNA)
        .await
        .get(&format!("/api/dossier/tijdlijn/{op}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{own}");
    assert_eq!(next(&own), next(&tijdlijn));
    // Bram does not reach Anna's.
    let (status, _) = citizen(&app, "bram", BRAM)
        .await
        .get(&format!("/api/dossier/tijdlijn/{op}"))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn after_a_grant_the_timeline_holds_what_the_system_did_and_names_the_next_act() {
    let app = server().await;
    let application = anna_applies(&app).await;
    let op = application["id"].as_str().unwrap();
    let besluit = decide(&app, granting(&application)).await;
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, tijdlijn) = lezer
        .get(&format!(
            "/api/backoffice/tijdlijn/{}",
            besluit["id"].as_str().unwrap()
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{tijdlijn}");
    // From any record of it, the timeline is that of the application.
    assert_eq!(tijdlijn["stuk"], json!(op));
    let grams = tijdlijn["grammen"].as_array().unwrap();
    assert_eq!(grams.len(), 3, "{tijdlijn}");
    let ordered = grams[2]["id"].as_str().unwrap();
    assert_eq!(
        tijdlijn["door_het_systeem"],
        json!({ ordered: "fictieve_kaartwet#5" })
    );
    // Decided, so no decision is next: handing over the card is, the
    // inspection the application still asks for, and the registration of
    // the granted card the decision asks of the inspection service.
    let mut steps = next(&tijdlijn);
    steps.sort();
    assert_eq!(
        steps,
        [
            step("feit", "externe_partij", Some(INSPECTION)),
            step(
                "feit",
                "externe_partij",
                Some("fictieve_kaartwet#6#kaart_geregistreerd")
            ),
            step(
                "feit",
                "uitvoerder",
                Some("fictieve_kaartwet#5#kaart_overhandigd")
            ),
        ]
    );
}

#[tokio::test]
async fn the_back_office_gets_no_timeline_of_a_record_it_has_not_seen() {
    let app = server().await;
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, _) = lezer.get("/api/backoffice/tijdlijn/onbekend").await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // A record that exists, in a chronicle the executor does not read.
    let application = anna_applies(&app).await;
    let inspection = inspection_entered(&app, application["id"].as_str().unwrap()).await;
    let (status, body) = lezer
        .get(&format!(
            "/api/backoffice/tijdlijn/{}",
            inspection["id"].as_str().unwrap()
        ))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
}
