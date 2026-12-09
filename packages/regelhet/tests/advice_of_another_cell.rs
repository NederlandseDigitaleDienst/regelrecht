//! The advice another cell records lands in that cell's chronicle alone: a
//! step records in one chronicle, and the executor asks the advising cell
//! what the advice says. Played on the parking card of this crate's own
//! manifest (`bron.yaml`), because its advice is the case that used to bring
//! a receipt in the executor's chronicle along.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::path::PathBuf;

use axum::http::StatusCode;
use common::*;
use regelrecht_regelhet::config::{Config, DEFAULT_MANIFEST};
use serde_json::{Value, json};

const EXECUTOR: &str = "gemeente_wilgendaal";
const ADVISER: &str = "ggd_wilgendaal";
const ADVICE: &str =
    "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#5#geneeskundig_advies_uitgebracht";

fn parking_card() -> Config {
    Config {
        manifest: PathBuf::from(DEFAULT_MANIFEST),
        ..config()
    }
}

/// The executor's chronicle, as a reader of the back office reads it.
async fn executor_chronicle(app: &axum::Router) -> Value {
    let reader = employee(app, "lezer-1", "regelhet-lezer").await;
    let (status, chronicle) = reader
        .get(&format!("/api/backoffice/cellen/{EXECUTOR}/kroniek"))
        .await;
    assert_eq!(status, StatusCode::OK, "{chronicle}");
    chronicle
}

/// The facts the executor waits for from another cell.
async fn awaited(app: &axum::Router) -> Vec<String> {
    let reader = employee(app, "lezer-1", "regelhet-lezer").await;
    let (status, work) = reader.get("/api/backoffice/open-werk").await;
    assert_eq!(status, StatusCode::OK, "{work}");
    work["waiting_for"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            w["fact"]
                .as_str()
                .or_else(|| w["feit"].as_str())
                .unwrap()
                .to_string()
        })
        .collect()
}

/// The ids of Bram's dossier that the cell `cell` recorded.
async fn recorded_by(app: &axum::Router, cell: &str) -> Vec<String> {
    let (status, dossier) = citizen(app, "bram", BRAM).await.get("/api/dossier").await;
    assert_eq!(status, StatusCode::OK, "{dossier}");
    dossier["grammen"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|g| g["recording_actor"] == cell)
        .map(|g| g["id"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn an_advice_entered_in_the_admin_panel_lands_in_the_advising_cells_chronicle_alone() {
    let app = build(&parking_card()).await;
    let (status, application) = citizen(&app, "bram", BRAM)
        .await
        .post(
            "/api/indieningen",
            json!({ "velden": {
                "kaart_als_bestuurder": true,
                "kaart_als_passagier": false,
                "adres_aanvrager": "Voorbeeldlaan 2",
            }}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{application}");
    let executor = executor_chronicle(&app).await;
    let adviser = recorded_by(&app, ADVISER).await;
    assert!(awaited(&app).await.iter().any(|f| f == ADVICE));

    let (status, advice) = admin(&app)
        .await
        .post(
            "/api/backoffice/beheer/vastleggingen",
            json!({
                "cel": ADVISER,
                "feit": ADVICE,
                "velden": {
                    "bsn_aanvrager": BRAM,
                    "datum_onderzoek": "2026-10-16",
                    "langdurige_loopbeperking": true,
                    "continu_afhankelijk_van_hulp_bestuurder": false,
                    "permanent_rolstoelgebonden": false,
                    "ernstige_beperkingen_andere_dan_loopbeperkingen": false,
                },
                "verwijst_naar": application["id"],
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{advice}");
    let id = advice["id"].as_str().unwrap().to_string();
    let after = recorded_by(&app, ADVISER).await;
    assert!(!adviser.contains(&id) && after.contains(&id), "{after:?}");
    assert_eq!(executor_chronicle(&app).await, executor);
    // The executor asks the GGD, which answers from its own chronicle: the
    // advice no longer waits.
    assert!(!awaited(&app).await.iter().any(|f| f == ADVICE));
}
