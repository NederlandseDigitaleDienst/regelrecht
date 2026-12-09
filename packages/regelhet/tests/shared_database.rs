//! Two instances on one Postgres database, one for citizens and one for the
//! back office, as separate processes run them: what one records the other
//! reads, without the two talking to each other.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::StatusCode;
use regelrecht_regelhet::config::StoreChoice;
use regelrecht_regelhet::surface::Surface;
use regelrecht_shared::postgres::test_utils::TestDatabase;
use serde_json::json;

use common::*;

#[tokio::test]
async fn the_citizens_and_the_back_office_share_the_chronicles_and_the_clock() {
    let database = TestDatabase::create().await;
    let on = |surface| {
        let mut c = config_on(surface);
        c.store = StoreChoice::postgres(database.url());
        c
    };
    // Both start at once on the new database: one migrates, the other
    // waits for it.
    let (for_citizens, for_backoffice) = (on(Surface::Citizen), on(Surface::Backoffice));
    let (citizens, backoffice) = tokio::join!(build(&for_citizens), build(&for_backoffice));

    // Anna applies at the citizens' instance; the back office sees it.
    let aanvraag = anna_applies(&citizens).await;
    let op = aanvraag["id"].as_str().unwrap();
    assert_eq!(head(&backoffice).await, 1);
    let lezer = employee(&backoffice, "lezer-1", "regelhet-lezer").await;
    let (status, werk) = lezer.get("/api/backoffice/werkvoorraad").await;
    assert_eq!(status, StatusCode::OK, "{werk}");
    assert!(werk.to_string().contains(op), "{werk}");

    // The admin sets the clock at the back office; the citizens' instance
    // tells the same day.
    set_clock(&backoffice, "2026-03-09").await;
    let (status, klok) = citizen(&citizens, "anna", ANNA)
        .await
        .get("/api/klok")
        .await;
    assert_eq!(status, StatusCode::OK, "{klok}");
    assert_eq!(klok["datum"], json!("2026-03-09"), "{klok}");

    // The decision taken at the back office lands in Anna's dossier at the
    // citizens' instance.
    let besluit = decide(&backoffice, granting(&aanvraag)).await;
    assert_eq!(besluit["recorded_on"], json!("2026-03-09"));
    let (status, dossier) = citizen(&citizens, "anna", ANNA)
        .await
        .get("/api/dossier")
        .await;
    assert_eq!(status, StatusCode::OK, "{dossier}");
    assert!(
        dossier
            .to_string()
            .contains(besluit["id"].as_str().unwrap()),
        "{dossier}"
    );
}
