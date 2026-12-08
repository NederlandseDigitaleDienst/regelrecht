//! What the UI spec says of an application before it is recorded: one
//! application at a time per applicant (`single_open`), and the shape of a
//! field's value (`format`). The server holds the screen's route and the
//! route for paper to both, and does not start on a UI spec that names a
//! field the law does not ask so.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "wilgendaal/mod.rs"]
mod common;

use std::path::{Path, PathBuf};

use axum::Router;
use axum::http::StatusCode;
use common::*;
use regelrecht_regelhet::app;
use regelrecht_regelhet::config::Mode;
use regelrecht_regelhet::login::Login;
use serde_json::{Value, json};

const PAPER: &str = "/api/backoffice/indieningen";

/// An application with the address `address`.
fn application_at(address: &str) -> Value {
    let mut a = application();
    a["velden"]["adres_aanvrager"] = json!(address);
    a
}

/// The application of `bsn` as an employee types it over from paper.
fn on_paper(bsn: &str, velden: &Value) -> Value {
    json!({ "aanvrager": bsn, "ontvangen": "2026-10-13", "velden": velden })
}

/// The decider grants the application `op` of `bsn`, after the advice it
/// waits for.
async fn decide(app: &Router, bsn: &str, op: &Value) {
    set_clock(app, "2026-10-16").await;
    ggd_advises(app, bsn).await;
    set_clock(app, "2026-10-20").await;
    let (status, besluit) = employee(app, "gemeente-1", "regelhet-beslisser")
        .await
        .post(
            "/api/backoffice/besluiten",
            json!({ "op": op, "bevindingen": findings() }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{besluit}");
}

/// Why the server does not start on the case with `element` added.
async fn refusal_at_start(element: &str) -> String {
    let dir = tempfile::tempdir().unwrap();
    let mut config = config(Mode::Test);
    config.manifest = case_with_element(dir.path(), element);
    app::build_with(&config, Login::TestLogin)
        .await
        .err()
        .map(|e| format!("{e:#}"))
        .expect("the server does not start")
}

#[tokio::test]
async fn an_applicant_has_one_application_at_a_time_on_the_screen_and_on_paper() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_with_element(
        dir.path(),
        "{id: REGELS, single_open: true, paper_intake: true}",
    ))
    .await;
    let anna = citizen(&app, "anna", ANNA).await;
    let (_, vormen) = anna.get("/api/formulier").await;
    assert_eq!(vormen["een_lopend"], json!({ "na_besluit": "allow" }));

    let eerste = anna_applies(&app).await;
    let before = head(&app).await;
    // A second one is refused while the first waits, by either route, and
    // the refusal names the one that stands in the way.
    let (status, fout) = anna
        .post("/api/indieningen", application_at("Elders 1"))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}");
    assert!(
        fout.to_string().contains("already has an application")
            && fout.to_string().contains(eerste["id"].as_str().unwrap()),
        "{fout}"
    );
    let handler = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let (status, fout) = handler
        .post(PAPER, on_paper(ANNA, &application()["velden"]))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}");
    assert_eq!(head(&app).await, before);

    // Another applicant is in nobody's way, on paper as on the screen.
    let (status, bram) = handler
        .post(PAPER, on_paper(BRAM, &application()["velden"]))
        .await;
    assert_eq!(status, StatusCode::OK, "{bram}");
    let (status, fout) = citizen(&app, "bram", BRAM)
        .await
        .post("/api/indieningen", application())
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}");

    // Once the first is decided on, Anna may apply again: `after_decision`
    // is `allow` unless the UI spec says otherwise.
    decide(&app, ANNA, &eerste["id"]).await;
    let (status, tweede) = anna.post("/api/indieningen", application()).await;
    assert_eq!(status, StatusCode::OK, "{tweede}");
}

#[tokio::test]
async fn one_application_per_period_also_after_the_decision_where_the_ui_spec_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_with_element(
        dir.path(),
        "{id: REGELS, single_open: {per: [adres_aanvrager], after_decision: refuse, \
         message: 'U hebt al een aanvraag voor {adres_aanvrager}.'}}",
    ))
    .await;
    let anna = citizen(&app, "anna", ANNA).await;
    let (_, vormen) = anna.get("/api/formulier").await;
    assert_eq!(
        vormen["een_lopend"],
        json!({
            "per": ["adres_aanvrager"],
            "na_besluit": "refuse",
            "melding": "U hebt al een aanvraag voor {adres_aanvrager}.",
        })
    );

    let eerste = anna_applies(&app).await;
    // The same value in the field of `per` is the same period; another
    // value is another, and so is another applicant with the same value.
    let (status, fout) = anna.post("/api/indieningen", application()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}");
    assert!(
        fout.to_string().contains("with the same adres_aanvrager"),
        "{fout}"
    );
    let (status, ander) = anna
        .post("/api/indieningen", application_at("Elders 1"))
        .await;
    assert_eq!(status, StatusCode::OK, "{ander}");
    let (status, bram) = citizen(&app, "bram", BRAM)
        .await
        .post("/api/indieningen", application())
        .await;
    assert_eq!(status, StatusCode::OK, "{bram}");

    // Decided on, it still stands in the way.
    decide(&app, ANNA, &eerste["id"]).await;
    let (status, fout) = anna.post("/api/indieningen", application()).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}");
}

#[tokio::test]
async fn a_period_or_a_shape_on_a_field_the_law_does_not_ask_so_stops_the_server() {
    let e = refusal_at_start("{id: REGELS, single_open: {per: [geen_veld]}}").await;
    assert!(
        e.contains("'geen_veld' (`per` of `single_open`)") && e.contains("holds no such field"),
        "{e}"
    );
    let e = refusal_at_start("{id: VORM, fields: [{name: geen_veld, format: iban}]}").await;
    assert!(
        e.contains("'geen_veld' (`format: iban`): no submission of the case holds such a field"),
        "{e}"
    );
    // A yes or no of the law is no text, however the screen draws it.
    let e =
        refusal_at_start("{id: VORM, fields: [{name: kaart_als_passagier, format: email}]}").await;
    assert!(e.contains("something other than a text"), "{e}");
}

/// The crate's case copied under `root`, with the address of the
/// application asked as one text of the shape `format` instead of in parts.
fn case_with_address_of_shape(root: &Path, format: &str) -> PathBuf {
    let manifest = copy_case(root);
    let ui_spec = root.join("packages/regelhet/ui_spec.yaml");
    let text = std::fs::read_to_string(&ui_spec).unwrap();
    let mut out = String::new();
    let (mut in_address, mut in_parts) = (false, false);
    for line in text.lines() {
        let field = line.starts_with("      - name:") || line.starts_with("  - ");
        if in_parts && (line.starts_with("          ") || line.trim().is_empty()) {
            continue;
        }
        in_parts = false;
        if in_address && line == "        parts:" {
            out.push_str(&format!("        format: {format}\n"));
            (in_address, in_parts) = (false, true);
            continue;
        }
        if field {
            in_address = line == "      - name: adres_aanvrager";
        }
        out.push_str(line);
        out.push('\n');
    }
    assert!(out.contains(&format!("        format: {format}\n")));
    std::fs::write(&ui_spec, out).unwrap();
    manifest
}

#[tokio::test]
async fn a_field_holds_a_value_of_its_shape_on_the_screen_and_on_paper() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = case_with_address_of_shape(dir.path(), "iban");
    let ui_spec = dir.path().join("packages/regelhet/ui_spec.yaml");
    let mut text = std::fs::read_to_string(&ui_spec).unwrap();
    text.push_str("  - {id: PAPIER, paper_intake: true}\n");
    std::fs::write(&ui_spec, text).unwrap();
    let app = server_on(&manifest).await;
    let anna = citizen(&app, "anna", ANNA).await;
    let (_, vormen) = anna.get("/api/formulier").await;
    assert_eq!(vormen["veldvorm"], json!({ "adres_aanvrager": "iban" }));

    let handler = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let before = head(&app).await;
    for fout in ["Voorbeeldlaan 2", "NL91ABNA0417164301", "NL91 ABNA 0417"] {
        let (status, why) = anna.post("/api/indieningen", application_at(fout)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}: {why}");
        assert!(
            why.to_string().contains("'adres_aanvrager' is no IBAN"),
            "{why}"
        );
        let (status, why) = handler
            .post(PAPER, on_paper(BRAM, &application_at(fout)["velden"]))
            .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}: {why}");
    }
    let mut number = application();
    number["velden"]["adres_aanvrager"] = json!(12);
    let (status, why) = anna.post("/api/indieningen", number).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{why}");
    assert_eq!(head(&app).await, before);

    // Spaces and small letters are fine; the record holds the number bare.
    let (status, aanvraag) = anna
        .post("/api/indieningen", application_at("nl91 abna 0417 1643 00"))
        .await;
    assert_eq!(status, StatusCode::OK, "{aanvraag}");
    assert_eq!(
        aanvraag["fields"]["adres_aanvrager"],
        json!("NL91ABNA0417164300")
    );
    let (status, aanvraag) = handler
        .post(
            PAPER,
            on_paper(BRAM, &application_at("NL91 ABNA 0417 1643 00")["velden"]),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{aanvraag}");
    assert_eq!(
        aanvraag["fields"]["adres_aanvrager"],
        json!("NL91ABNA0417164300")
    );
}

#[tokio::test]
async fn an_e_mail_address_of_another_shape_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_with_address_of_shape(dir.path(), "email")).await;
    let anna = citizen(&app, "anna", ANNA).await;
    for fout in ["Voorbeeldlaan 2", "anna@voorbeeld", "anna@@voorbeeld.nl"] {
        let (status, why) = anna.post("/api/indieningen", application_at(fout)).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}: {why}");
        assert!(why.to_string().contains("no e-mail address"), "{why}");
    }
    let (status, aanvraag) = anna
        .post("/api/indieningen", application_at(" anna@voorbeeld.nl "))
        .await;
    assert_eq!(status, StatusCode::OK, "{aanvraag}");
    assert_eq!(
        aanvraag["fields"]["adres_aanvrager"],
        json!("anna@voorbeeld.nl")
    );
}
