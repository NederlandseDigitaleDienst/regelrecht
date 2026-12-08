//! A finding the UI spec has the screen of a decision ask on a condition on
//! the submission (`ask_when`): the form of the decision names it with its
//! condition, the preview and the decision take it as any finding, and a
//! condition the law gives no ground for stops the server.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "wilgendaal/mod.rs"]
mod common;

use axum::http::StatusCode;
use common::*;
use regelrecht_regelhet::app;
use regelrecht_regelhet::config::Mode;
use regelrecht_regelhet::login::Login;
use serde_json::{Value, json};

const DECISION: &str = "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#49";
/// A finding the policy leaves to the college, which the decision can do
/// without: the form of the decision does not ask it of itself.
const FINDING: &str = "aanvrager_heeft_geldige_gehandicaptenparkeerkaart_volgens_college";

/// An element that asks `finding` on the decision while `field` of the
/// application is true.
fn asked_when(finding: &str, field: &str) -> String {
    format!(
        "{{id: OORDEEL, fields: [{{name: {finding}, label: Heeft al een kaart, \
         ask_when: {{field: {field}, equals: true}}}}]}}"
    )
}

#[tokio::test]
async fn the_form_names_the_finding_and_the_preview_and_the_decision_take_it() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_with_element(
        dir.path(),
        &asked_when(FINDING, "kaart_als_bestuurder"),
    ))
    .await;
    let handler = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let (_, vormen) = handler.get("/api/formulier").await;
    let condition = json!({ "field": "kaart_als_bestuurder", "equals": true });
    assert_eq!(vormen["vraag_als"], json!({ FINDING: condition }));
    let form = &vormen["besluiten"][DECISION];
    let asked = form["op_voorwaarde"].as_array().unwrap();
    assert_eq!(asked.len(), 1, "{form}");
    assert_eq!(asked[0]["naam"], json!(FINDING));
    assert_eq!(asked[0]["type"], json!("boolean"));
    assert_eq!(asked[0]["als"], condition);
    // Not among what the form asks whatever the application holds.
    assert!(
        form["bevindingen"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["naam"] != FINDING),
        "{form}"
    );
    // The form of a decision that does not take the finding leaves it out.
    assert_eq!(
        vormen["besluiten"]["algemene_wet_bestuursrecht#7:11"]["op_voorwaarde"],
        json!([])
    );

    let aanvraag = anna_applies(&app).await;
    assert_eq!(aanvraag["fields"]["kaart_als_bestuurder"], json!(true));
    let mut given = findings();
    given[FINDING] = json!(false);
    let body = json!({ "op": aanvraag["id"], "bevindingen": given });

    // A handler previews with it, as when a decision is put before the
    // decider; the preview takes it and asks nothing more for it.
    let (status, preview) = handler
        .post("/api/backoffice/voorvertoning", body.clone())
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(
        preview["voorlopig"]["besluit"]["fields"][FINDING],
        json!(false),
        "{preview}"
    );
    let named = |list: &Value| {
        list.as_array()
            .unwrap()
            .iter()
            .any(|v| v["naam"] == FINDING)
    };
    assert!(!named(&preview["stil"]), "{preview}");
    assert!(!named(&preview["mogelijk"]), "{preview}");

    // The decision records it among its fields.
    let decider = employee(&app, "beslisser-1", "regelhet-beslisser").await;
    let (status, besluit) = decider.post("/api/backoffice/besluiten", body).await;
    assert_eq!(status, StatusCode::OK, "{besluit}");
    assert_eq!(besluit["besluit"]["fields"][FINDING], json!(false));
}

#[tokio::test]
async fn a_condition_the_law_gives_no_ground_for_stops_the_server() {
    for (finding, field, why) in [
        (
            FINDING,
            "kaart_als_fietser",
            "holds a field 'kaart_als_fietser'",
        ),
        (
            "aanvrager_is_aardig_volgens_college",
            "kaart_als_bestuurder",
            "takes it as a finding",
        ),
        (
            "geneeskundig_onderzoek_achterwege_gelaten",
            "kaart_als_bestuurder",
            "asks it already",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut config = config(Mode::Test);
        config.manifest = case_with_element(dir.path(), &asked_when(finding, field));
        let e = app::build_with(&config, Login::TestLogin)
            .await
            .err()
            .map(|e| format!("{e}: {e:?}"))
            .unwrap_or_default();
        assert!(e.contains("ask_when") && e.contains(why), "{finding}: {e}");
    }
}
