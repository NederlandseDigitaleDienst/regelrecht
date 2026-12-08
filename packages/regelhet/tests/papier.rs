//! An application that came in on paper, which an employee enters in the
//! back office on behalf of the applicant where the UI spec asks for it
//! (`paper_intake`): the same form and checks as on the screen, the
//! applicant's number from the employee instead of a login, and the day it
//! was received instead of today.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "wilgendaal/mod.rs"]
mod common;

use axum::http::StatusCode;
use common::*;
use serde_json::{Value, json};

const ROUTE: &str = "/api/backoffice/indieningen";

/// What the employee types from the paper form: who applies, their name,
/// the day it was received, and what the applicant filled in.
fn on_paper(bsn: &str, day: &str) -> Value {
    json!({
        "aanvrager": bsn,
        "naam": "  B. Jansen ",
        "ontvangen": day,
        "velden": application()["velden"],
    })
}

#[tokio::test]
async fn without_the_key_there_is_no_route_for_paper() {
    let app = server().await;
    let handler = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let (_, vormen) = handler.get("/api/formulier").await;
    assert_eq!(vormen["papieren_invoer"], Value::Null);
    assert_eq!(
        handler.post(ROUTE, on_paper(BRAM, "2026-10-12")).await.0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn a_handler_enters_an_application_received_on_paper_for_the_applicant() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_with_element(
        dir.path(),
        "{id: PAPIER, paper_intake: {field: aanvraag_ondertekend, value: true}}",
    ))
    .await;
    let handler = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let (_, vormen) = handler.get("/api/formulier").await;
    assert_eq!(
        vormen["papieren_invoer"],
        json!({ "kanaal": { "veld": "aanvraag_ondertekend", "waarde": true } })
    );

    // A reader may not, and neither may a citizen.
    let reader = employee(&app, "lezer-1", "regelhet-lezer").await;
    assert_eq!(
        reader.post(ROUTE, on_paper(BRAM, "2026-10-12")).await.0,
        StatusCode::FORBIDDEN
    );
    let anna = citizen(&app, "anna", ANNA).await;
    assert_eq!(
        anna.post(ROUTE, on_paper(BRAM, "2026-10-12")).await.0,
        StatusCode::FORBIDDEN
    );

    // What the system fills, the channel's field, a number the login would
    // not take and a day after today (2026-10-13) are refused; nothing is
    // recorded.
    let before = head(&app).await;
    let mut with_system = on_paper(BRAM, "2026-10-12");
    with_system["velden"]["bsn_aanvrager"] = json!(ANNA);
    let mut with_channel = on_paper(BRAM, "2026-10-12");
    with_channel["velden"]["aanvraag_ondertekend"] = json!(false);
    for body in [
        with_system,
        with_channel,
        on_paper("12345", "2026-10-12"),
        on_paper(BRAM, "2026-10-14"),
    ] {
        let (status, fout) = handler.post(ROUTE, body.clone()).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body} {fout}");
    }
    assert_eq!(head(&app).await, before);

    // Received a day before today, it counts from that day.
    let (status, aanvraag) = handler.post(ROUTE, on_paper(BRAM, "2026-10-12")).await;
    assert_eq!(status, StatusCode::OK, "{aanvraag}");
    assert_eq!(aanvraag["recorded_on"], json!("2026-10-12"));
    let fields = &aanvraag["fields"];
    assert_eq!(fields["bsn_aanvrager"], json!(BRAM));
    assert_eq!(fields["naam_aanvrager"], json!("B. Jansen"));
    assert_eq!(fields["dagtekening"], json!("2026-10-12"));
    assert_eq!(fields["aanvraag_ondertekend"], json!(true));
    assert_eq!(fields["adres_aanvrager"], json!("Voorbeeldlaan 2"));

    // It waits in the work queue, and stands in the applicant's dossier.
    let (_, werk) = handler.get("/api/backoffice/werkvoorraad").await;
    assert!(
        werk["open"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["stuk"]["id"] == aanvraag["id"]),
        "{werk}"
    );
    let bram = citizen(&app, "bram", BRAM).await;
    let (_, dossier) = bram.get("/api/dossier").await;
    assert!(
        dossier
            .to_string()
            .contains(aanvraag["id"].as_str().unwrap()),
        "{dossier}"
    );

    // The chronicle does not go back in time: once something is recorded
    // today, a day of receipt before it is refused.
    anna_applies(&app).await;
    let (status, _) = handler.post(ROUTE, on_paper(BRAM, "2026-10-12")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

/// Where the UI spec lets the employee type a field over from the paper form
/// (`typed`), what the employee gives for it goes in the application in the
/// place of what the system fills; left out or empty, the system fills it.
/// Every other field of the system is still refused.
#[tokio::test]
async fn a_handler_types_over_what_the_system_fills_only_where_the_ui_spec_says() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_with_element(
        dir.path(),
        "{id: PAPIER, paper_intake: {field: gevraagde_beschikking, \
         value: gehandicaptenparkeerkaart, typed: [aanvraag_ondertekend, dagtekening]}}",
    ))
    .await;
    let handler = employee(&app, "behandelaar-1", "regelhet-behandelaar").await;
    let (_, vormen) = handler.get("/api/formulier").await;
    assert_eq!(
        vormen["papieren_invoer"]["overtypt"],
        json!(["aanvraag_ondertekend", "dagtekening"])
    );
    let with = |typed: Value| {
        let mut body = on_paper(BRAM, "2026-10-12");
        for (field, value) in typed.as_object().unwrap() {
            body["velden"][field] = value.clone();
        }
        body
    };

    // Left out, and left empty: the system fills both as it does without the
    // key. No one logged in, so the policy does not hold it for signed.
    for body in [
        with(json!({})),
        with(json!({ "aanvraag_ondertekend": null, "dagtekening": " " })),
    ] {
        let (status, aanvraag) = handler.post(ROUTE, body).await;
        assert_eq!(status, StatusCode::OK, "{aanvraag}");
        assert_eq!(aanvraag["fields"]["aanvraag_ondertekend"], json!(false));
        assert_eq!(aanvraag["fields"]["dagtekening"], json!("2026-10-12"));
    }

    // Typed over: the signature on the paper form, and the date on it.
    let typed = json!({ "aanvraag_ondertekend": true, "dagtekening": "2026-10-09" });
    let (status, aanvraag) = handler.post(ROUTE, with(typed)).await;
    assert_eq!(status, StatusCode::OK, "{aanvraag}");
    let fields = &aanvraag["fields"];
    assert_eq!(fields["aanvraag_ondertekend"], json!(true));
    assert_eq!(fields["dagtekening"], json!("2026-10-09"));
    // It still counts from the day it was received, and the rest is the
    // system's.
    assert_eq!(aanvraag["recorded_on"], json!("2026-10-12"));
    assert_eq!(fields["bsn_aanvrager"], json!(BRAM));
    assert_eq!(
        fields["gevraagde_beschikking"],
        json!("gehandicaptenparkeerkaart")
    );

    // A field of the system the UI spec does not name, the login field and
    // the channel's field are refused as before, and so is a value that does
    // not fit the field; nothing is recorded.
    let before = head(&app).await;
    for typed in [
        json!({ "naam_aanvrager": "B. Jansen" }),
        json!({ "bsn_aanvrager": ANNA }),
        json!({ "gevraagde_beschikking": "iets anders" }),
        json!({ "dagtekening": "gisteren" }),
    ] {
        let (status, fout) = handler.post(ROUTE, with(typed.clone())).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{typed} {fout}");
    }
    assert_eq!(head(&app).await, before);

    // The screen's own route takes none of it: a citizen cannot give what
    // the system fills.
    let anna = citizen(&app, "anna", ANNA).await;
    let mut own = application();
    own["velden"]["aanvraag_ondertekend"] = json!(true);
    let (status, _) = anna.post("/api/indieningen", own).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}
