//! Facts the law requires for a record (`requires[].when`, RFC-060 and
//! RFC-061), through the API: what the back office lists as open work and
//! as awaited, what the admin panel lists for an external party, who records
//! each fact, and in whose chronicle it lands. The fixture's law asks the
//! inspection service for an inspection when an application comes in, and
//! has the municipality order a granted card (its system) and then hand it
//! over (a person).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

const ORDERED: &str = "fictieve_kaartwet#5#kaart_besteld";
const HANDED_OVER: &str = "fictieve_kaartwet#5#kaart_overhandigd";

/// The records of Anna's dossier that the cell `cell` recorded.
async fn recorded_by(app: &axum::Router, cell: &str) -> Vec<Value> {
    let (status, dossier) = citizen(app, "anna", ANNA).await.get("/api/dossier").await;
    assert_eq!(status, StatusCode::OK, "{dossier}");
    dossier["grammen"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["recording_actor"] == cell)
        .cloned()
        .collect()
}

/// The facts in `list` (an `open_work` or `waiting_for`), by name.
fn facts(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|o| o["feit"].as_str().or_else(|| o["fact"].as_str()).unwrap())
        .collect()
}

#[tokio::test]
async fn a_fact_another_cell_must_record_is_awaited_and_entered_in_its_own_chronicle() {
    let app = server().await;
    let application = anna_applies(&app).await;
    let op = application["id"].as_str().unwrap();

    // The executor waits for the inspection; it has no work of its own yet.
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, werk) = lezer.get("/api/backoffice/open-werk").await;
    assert_eq!(status, StatusCode::OK, "{werk}");
    assert_eq!(werk["open_work"], json!([]), "{werk}");
    assert_eq!(facts(&werk["waiting_for"]), [INSPECTION], "{werk}");
    assert_eq!(werk["waiting_for"][0]["record"], json!(op));
    assert_eq!(werk["waiting_for"][0]["cell"], json!(KEURINGSDIENST));

    // The admin panel lists it as the inspection service's open work, with
    // what the fact takes from the application.
    let beheerder = admin(&app).await;
    let (status, panel) = beheerder.get("/api/backoffice/beheer/partijen").await;
    assert_eq!(status, StatusCode::OK, "{panel}");
    let party = &panel["partijen"][0];
    assert_eq!(party["cel"], json!(KEURINGSDIENST), "{panel}");
    assert_eq!(facts(&party["open_work"]), [INSPECTION], "{panel}");
    assert_eq!(party["open_work"][0]["record"], json!(op));
    assert_eq!(party["open_work"][0]["given"]["bsn_aanvrager"], json!(ANNA));

    // The admin enters the inspection for the application. It lands in the
    // inspection service's chronicle; the municipality's stays as it was.
    let before = head(&app).await;
    inspection_entered(&app, op).await;
    assert_eq!(head(&app).await, before);
    assert_eq!(recorded_by(&app, KEURINGSDIENST).await.len(), 1);

    // Nothing is awaited any more, on either side.
    let (_, werk) = lezer.get("/api/backoffice/open-werk").await;
    assert_eq!(werk["waiting_for"], json!([]), "{werk}");
    let (_, panel) = beheerder.get("/api/backoffice/beheer/partijen").await;
    assert_eq!(panel["partijen"][0]["open_work"], json!([]), "{panel}");
}

#[tokio::test]
async fn the_system_records_its_fact_and_a_person_then_records_the_next() {
    let app = server().await;
    let application = anna_applies(&app).await;
    let besluit = decide(&app, granting(&application)).await;
    let besluit_id = besluit["id"].as_str().unwrap();

    // The order of the card the system recorded with the decision, kept as
    // made by the article that declares the fact.
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (_, kroniek) = lezer
        .get(&format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"))
        .await;
    let ordered = kroniek["grammen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["fact"] == "kaart_besteld")
        .expect("the system ordered the card");
    assert_eq!(ordered["refers_to"], json!(besluit_id));
    let ordered_id = ordered["id"].as_str().unwrap();
    assert_eq!(
        kroniek["door_het_systeem"],
        json!({ ordered_id: "fictieve_kaartwet#5" })
    );

    // Handing it over is a person's work now, after the order.
    let (_, werk) = lezer.get("/api/backoffice/open-werk").await;
    assert_eq!(facts(&werk["open_work"]), [HANDED_OVER], "{werk}");
    assert_ne!(facts(&werk["open_work"]), [ORDERED]);
    assert_eq!(werk["open_work"][0]["record"], json!(besluit_id));

    // A reader may not record it; a handler may.
    let fact = json!({
        "cel": GEMEENTE,
        "feit": HANDED_OVER,
        "velden": {},
        "verwijst_naar": besluit_id,
    });
    let (status, _) = lezer
        .post("/api/backoffice/vastleggingen", fact.clone())
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let behandelaar = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let (status, gram) = behandelaar
        .post("/api/backoffice/vastleggingen", fact)
        .await;
    assert_eq!(status, StatusCode::OK, "{gram}");
    assert_eq!(gram["refers_to"], json!(besluit_id), "{gram}");
    let (_, werk) = lezer.get("/api/backoffice/open-werk").await;
    assert_eq!(werk["open_work"], json!([]), "{werk}");
}

#[tokio::test]
async fn an_employee_records_no_fact_for_another_cell_and_the_panel_none_for_the_executor() {
    let app = server().await;
    let application = anna_applies(&app).await;
    let op = application["id"].as_str().unwrap();
    let fact = json!({
        "cel": KEURINGSDIENST,
        "feit": INSPECTION,
        "velden": { "geschikt": true },
        "verwijst_naar": op,
    });
    let behandelaar = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let (status, _) = behandelaar
        .post("/api/backoffice/vastleggingen", fact)
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (status, _) = admin(&app)
        .await
        .post(
            "/api/backoffice/beheer/vastleggingen",
            json!({ "cel": GEMEENTE, "feit": HANDED_OVER, "velden": {} }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // The admin panel is the admin's: an employee below does not reach it.
    let (status, _) = behandelaar.get("/api/backoffice/beheer/partijen").await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_admin_panel_reaches_no_submission_or_decision_of_the_executor() {
    let app = server().await;
    let application = anna_applies(&app).await;
    let besluit = decide(&app, granting(&application)).await;
    let beheerder = admin(&app).await;
    for (path, body) in [
        ("/api/backoffice/beheer/besluiten", granting(&application)),
        (
            "/api/backoffice/beheer/voorvertoning",
            granting(&application),
        ),
        (
            "/api/backoffice/beheer/toezendingen",
            json!({ "besluit": besluit["id"] }),
        ),
    ] {
        let (status, answer) = beheerder.post(path, body).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{path}: {answer}");
    }
    // And the back office sends no copy of a record that is not its own.
    let behandelaar = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let (status, _) = behandelaar
        .post(
            "/api/backoffice/toezendingen",
            json!({ "besluit": "onbekend" }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_fact_of_the_executor_refers_to_no_record_the_executor_has_not_seen() {
    let app = server().await;
    let application = anna_applies(&app).await;
    let inspection = inspection_entered(&app, application["id"].as_str().unwrap()).await;
    let behandelaar = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let before = head(&app).await;
    for refers_to in [inspection["id"].clone(), json!("onbekend")] {
        let (status, body) = behandelaar
            .post(
                "/api/backoffice/vastleggingen",
                json!({
                    "cel": GEMEENTE,
                    "feit": HANDED_OVER,
                    "velden": {},
                    "verwijst_naar": refers_to,
                }),
            )
            .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    }
    assert_eq!(head(&app).await, before);
}
