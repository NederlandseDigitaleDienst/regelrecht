//! The executor's own data, which the role `gegevensbeheerder` keeps where
//! the UI spec gives it a table to keep (`edit`): the panel's route, who
//! records such a fact, and that a change is a record of its own beside
//! the ones before. Without `edit` the role reads and no more.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::http::{Method, StatusCode};
use common::*;
use serde_json::{Value, json};

const ROUTE: &str = "/api/backoffice/gegevens";
const RECORD: &str = "/api/backoffice/vastleggingen";
const DATA_MANAGER: &str = "regelhet-gegevensbeheerder";
/// A fact the executor records that stands in here for a register: keyed
/// on `aanvraag`, with a text that changes.
const FACT: &str =
    "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#12#verzoek_tot_aanvulling_verzonden";
/// Another fact of the executor, which the UI spec does not keep.
const OTHER: &str = "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#13#bericht_doorgestuurd";

/// The element that keeps `FACT`, keyed on `keys`.
fn element(keys: &str) -> String {
    format!(
        "{{id: REGISTER, role: gegevensbeheerder, basis: {{policy: [{{article: '12'}}]}}, \
         table: {{rows: {{fact: '{FACT}'}}, label: Register, \
         columns: [{{name: aanvraag, label: Aanvraag}}, {{name: ontbrekende_gegevens}}]}}, \
         edit: {{latest_per: [{keys}], add: true}}}}"
    )
}

fn row(aanvraag: &str, text: &str) -> Value {
    json!({
        "cel": GEMEENTE,
        "feit": FACT,
        "velden": {
            "bsn_aanvrager": ANNA,
            "aanvraag": aanvraag,
            "ontbrekende_gegevens": text,
            "aanvullen_uiterlijk": "2026-10-27",
        },
    })
}

#[tokio::test]
async fn without_edit_there_is_no_panel_and_the_role_only_reads() {
    let app = server().await;
    let manager = employee(&app, "gb-1", DATA_MANAGER).await;
    assert_eq!(manager.get(ROUTE).await.0, StatusCode::NOT_FOUND);
    let (status, ik) = manager.get("/api/ik").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ik["niveau"], json!("lezer"));
    assert_eq!(ik["cellen"][0]["gegevens_beheren"], json!(false));
    // It reads, as a reader does.
    let (status, _) = manager
        .get(&format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"))
        .await;
    assert_eq!(status, StatusCode::OK);
    // It records nothing.
    assert_eq!(
        manager.post(RECORD, row("A-1", "Een pasfoto.")).await.0,
        StatusCode::FORBIDDEN
    );
    // And the test login offers no such account.
    let (_, personas) = anonymous(&app).get("/auth/testpersonen").await;
    assert!(!personas.to_string().contains(DATA_MANAGER), "{personas}");
}

#[tokio::test]
async fn a_data_manager_changes_a_row_by_recording_it_anew_and_the_chronicle_keeps_both() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_with_element(dir.path(), &element("aanvraag"))).await;

    // The test login offers a data manager, with that role alone.
    let (_, personas) = anonymous(&app).get("/auth/testpersonen").await;
    let persona = personas
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["rollen"] == json!([DATA_MANAGER]))
        .cloned()
        .expect("a data manager among the test accounts");
    assert_eq!(persona["niveau"], json!("gegevensbeheerder"));
    assert_eq!(persona["cel"], json!(GEMEENTE));

    let manager = employee(&app, "gb-1", DATA_MANAGER).await;
    let (_, ik) = manager.get("/api/ik").await;
    assert_eq!(ik["cellen"][0]["gegevens_beheren"], json!(true));
    assert_eq!(ik["cellen"][0]["behandelen"], json!(false));

    // The panel: the table, its keys and grounds, no rows yet.
    let (status, data) = manager.get(ROUTE).await;
    assert_eq!(status, StatusCode::OK, "{data}");
    let table = &data["gegevens"][0];
    assert_eq!(table["beheer"]["feit"], json!(FACT));
    assert_eq!(table["beheer"]["sleutels"], json!(["aanvraag"]));
    assert_eq!(table["beheer"]["toevoegen"], json!(true));
    assert_eq!(
        table["beheer"]["grondslag"],
        json!(["beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#12"])
    );
    assert_eq!(table["tabel"]["label"], json!("Register"));
    assert_eq!(table["rijen"], json!([]));

    // The forms mark the fact as the panel's.
    let (_, forms) = manager.get("/api/formulier").await;
    let acts = forms["eigen"]["handelingen"].as_array().unwrap();
    let marked = |feit: &str| {
        acts.iter()
            .find(|h| h["feit"] == feit)
            .map(|h| h["gegevensbeheer"].clone())
    };
    assert_eq!(marked(FACT), Some(json!(true)));
    assert_eq!(marked(OTHER), Some(Value::Null));

    // Add a row, with a key; the same key again answers the same.
    let (status, first) = manager
        .call(
            Method::POST,
            RECORD,
            Some(row("A-1", "Een pasfoto.")),
            Some("rij-1"),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let (status, again) = manager
        .call(
            Method::POST,
            RECORD,
            Some(row("A-1", "Een pasfoto.")),
            Some("rij-1"),
        )
        .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(again["id"], first["id"]);
    manager.post(RECORD, row("A-2", "Een handtekening.")).await;

    // Change the first row: a record of its own.
    set_clock(&app, "2026-10-20").await;
    let (status, change) = manager
        .post(RECORD, row("A-1", "Een recente pasfoto."))
        .await;
    assert_eq!(status, StatusCode::OK, "{change}");

    let (_, data) = manager.get(ROUTE).await;
    let rows = data["gegevens"][0]["rijen"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{data}");
    assert_eq!(rows[0]["stuk"], change["id"]);
    assert_eq!(rows[0]["op"], json!("2026-10-20"));
    assert_eq!(rows[0]["eerder"], json!(1));
    assert_eq!(
        rows[0]["waarden"],
        json!({"aanvraag": "A-1", "ontbrekende_gegevens": "Een recente pasfoto."})
    );
    assert_eq!(rows[0]["velden"]["bsn_aanvrager"], json!(ANNA));
    assert_eq!(rows[1]["waarden"]["aanvraag"], json!("A-2"));

    // The chronicle holds the record before the change too.
    let (_, chronicle) = manager
        .get(&format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"))
        .await;
    let ids = ids_in(&chronicle["grammen"]);
    assert!(ids.contains(first["id"].as_str().unwrap()));
    assert!(ids.contains(change["id"].as_str().unwrap()));

    // An admin may too.
    let (status, _) = admin(&app)
        .await
        .post(RECORD, row("A-3", "Een adres."))
        .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = admin(&app).await.get(ROUTE).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_data_manager_records_only_its_data_and_nobody_else_records_that() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_with_element(dir.path(), &element("aanvraag"))).await;
    let manager = employee(&app, "gb-1", DATA_MANAGER).await;
    let before = head(&app).await;

    // Not another fact, not about another record, not for another cell.
    let other = json!({
        "cel": GEMEENTE,
        "feit": OTHER,
        "velden": {"bsn_aanvrager": ANNA, "bericht": "x", "berichtsoort": "x", "inhoud": "x", "hash": "x"},
    });
    let mut about = row("A-1", "Een pasfoto.");
    about["verwijst_naar"] = json!("iets");
    let mut elsewhere = row("A-1", "Een pasfoto.");
    elsewhere["cel"] = json!(GGD);
    for body in [other, about, elsewhere] {
        assert_eq!(
            manager.post(RECORD, body.clone()).await.0,
            StatusCode::FORBIDDEN,
            "{body}"
        );
    }
    // It takes no decision.
    let (status, _) = manager
        .post(
            "/api/backoffice/besluiten",
            json!({"op": "x", "bevindingen": {}}),
        )
        .await;
    assert!(
        status == StatusCode::FORBIDDEN || status == StatusCode::NOT_FOUND,
        "{status}"
    );

    // A reader, a handler and a decider neither read the panel nor record
    // the data.
    for role in [
        "regelhet-lezer",
        "regelhet-behandelaar",
        "regelhet-beslisser",
    ] {
        let who = employee(&app, role, role).await;
        assert_eq!(who.get(ROUTE).await.0, StatusCode::FORBIDDEN, "{role}");
        assert_eq!(
            who.post(RECORD, row("A-1", "Een pasfoto.")).await.0,
            StatusCode::FORBIDDEN,
            "{role}"
        );
        let (_, ik) = who.get("/api/ik").await;
        assert_eq!(ik["cellen"][0]["gegevens_beheren"], json!(false), "{role}");
    }
    assert_eq!(head(&app).await, before, "nothing was recorded");

    // The fields are checked as for any fact.
    let mut wrong = row("A-1", "Een pasfoto.");
    wrong["velden"]["aanvullen_uiterlijk"] = json!("geen datum");
    let (status, _) = manager.post(RECORD, wrong).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn a_key_that_is_no_field_of_the_fact_stops_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = case_with_element(dir.path(), &element("lidnummer"));
    let mut config = config(regelrecht_regelhet::config::Mode::Test);
    config.manifest = manifest;
    let e =
        regelrecht_regelhet::app::build_with(&config, regelrecht_regelhet::login::Login::TestLogin)
            .await
            .expect_err("the server does not start");
    let e = e.to_string();
    assert!(e.contains("lidnummer"), "{e}");
}
