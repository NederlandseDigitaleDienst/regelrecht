//! The messages to the citizen, on the parking card of Wilgendaal: the forms
//! carry the templates (`berichten.yaml`) and the house style of the
//! municipality (`berichtteksten.yaml`), and every record a message follows
//! from is bound to exactly one template: the acknowledgement of the
//! application, the invitation to complete it (Awb 4:5), the decision as a
//! grant and as a refusal, and the decision on the objection. Each kind
//! names the outcomes and fields its keys read, and each record has them.
//!
//! With `BERICHT_UIT` set, the test writes per record what a screen makes
//! the message from as JSON in a directory of that name, for an export.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use axum::Router;
use axum::http::StatusCode;
use common::{
    ANNA, GEMEENTE, admin, advice, anna_applies, citizen, employee, findings, ggd_advises, server,
    set_clock,
};
use serde_json::{Value, json};

const BABW: &str = "besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#49";
const HERSTEL: &str =
    "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#12#verzoek_tot_aanvulling_verzonden";

/// What a screen makes the message of `record` from, kept under `naam`.
async fn keep(app: &Router, naam: &str, record: &Value, uitkomsten: Option<&Value>) {
    let Ok(dir) = std::env::var("BERICHT_UIT") else {
        return;
    };
    let anna = citizen(app, "anna", ANNA).await;
    let (_, dossier) = anna.get("/api/dossier").await;
    let (_, forms) = anna.get("/api/formulier").await;
    let id = record["id"].as_str().unwrap();
    let (_, why) = anna.get(&format!("/api/dossier/waarom/{id}")).await;
    let dir = std::path::Path::new(&dir).join(naam);
    std::fs::create_dir_all(&dir).unwrap();
    for (bestand, waarde) in [
        ("dossier", dossier),
        ("formulier", forms),
        ("waarom", why),
        ("stuk", record.clone()),
        ("uitkomsten", uitkomsten.cloned().unwrap_or(Value::Null)),
    ] {
        std::fs::write(
            dir.join(format!("{bestand}.json")),
            serde_json::to_string_pretty(&waarde).unwrap(),
        )
        .unwrap();
    }
}

/// The template of `record` in `spec`, as the screen finds it: for a
/// decision by its article, for a submission by the article that establishes
/// it, for a fact by the fact.
fn soort<'s>(spec: &'s Value, record: &Value, rol: &str) -> Vec<&'s Value> {
    let basis = record["basis"].as_str().unwrap();
    let feit = record["fact"].as_str().map(|f| format!("{basis}#{f}"));
    spec["templates"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| match rol {
            "besluit" => t["besluit"] == basis,
            "indiening" => t["indiening"] == basis,
            _ => t["feit"].as_str() == feit.as_deref(),
        })
        .collect()
}

/// The names `{naam}` in `tekst`.
fn sleutels(tekst: &str) -> Vec<String> {
    tekst
        .split('{')
        .skip(1)
        .filter_map(|r| r.split_once('}').map(|(n, _)| n.to_string()))
        .collect()
}

/// Every output a part of `template` shows or names in its words is in the
/// record (its outputs or fields) or in `extra` (the submission it answers,
/// or what it gives): a place the template has is a value the record fills.
fn bronnen_aanwezig(template: &Value, record: &Value, extra: &[&Value]) {
    for deel in template["delen"].as_array().unwrap() {
        let mut namen: Vec<String> = match &deel["toont"] {
            Value::String(n) => vec![n.clone()],
            Value::Array(a) => a.iter().map(|n| n.as_str().unwrap().to_string()).collect(),
            // A part that shows only the chain names no output.
            Value::Null if deel["uit"] == "keten" => Vec::new(),
            other => panic!("toont {other}"),
        };
        match &deel["tekst"] {
            Value::String(t) => namen.extend(sleutels(t)),
            Value::Object(m) => {
                for t in m.values() {
                    namen.extend(sleutels(t.as_str().unwrap()));
                }
            }
            _ => {}
        }
        for naam in namen {
            // A key that reads another record (`feit`): see `feit_van`.
            if template["sleutels"][&naam].get("feit").is_some() {
                continue;
            }
            let heeft = |v: &Value| {
                v["outputs"].get(&naam).is_some()
                    || v["fields"].get(&naam).is_some()
                    || v.get(&naam).is_some()
            };
            assert!(
                heeft(record) || extra.iter().any(|e| heeft(e)),
                "{}: the template names '{naam}', which the record has not",
                template["id"]
            );
        }
    }
}

/// The field a key `sleutel` of `template` with the source `feit` reads for
/// `record`, among `grammen` (what the reader sees), as the screen finds it:
/// the fact of that name the same cell recorded about the submission the
/// record answers.
fn feit_van<'g>(
    template: &Value,
    sleutel: &str,
    record: &Value,
    grammen: &'g Value,
) -> Option<&'g Value> {
    let bron = &template["sleutels"][sleutel];
    let feit = bron["feit"].as_str().unwrap();
    let veld = bron["veld"].as_str().unwrap();
    grammen
        .as_array()
        .unwrap()
        .iter()
        .find(|g| {
            g["fact"]
                .as_str()
                .is_some_and(|f| format!("{}#{f}", g["basis"].as_str().unwrap()) == feit)
                && g["recording_actor"] == record["recording_actor"]
                && g["fields"]["aanvraag"] == record["refers_to"]
        })
        .and_then(|g| g["fields"].get(veld))
}

#[tokio::test]
async fn the_forms_carry_the_templates_with_the_house_style() {
    let app = server().await;
    let (status, forms) = citizen(&app, "anna", ANNA)
        .await
        .get("/api/formulier")
        .await;
    assert_eq!(status, StatusCode::OK, "{forms}");
    let spec = &forms["berichten"];
    let ids: Vec<&str> = spec["templates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap())
        .collect();
    assert_eq!(
        ids,
        [
            "beschikking",
            "duplicaat",
            "bedrijfsparkeervergunning",
            "beslissing_op_bezwaar",
            "ontvangstbevestiging",
            "herstelverzoek"
        ]
    );
    // The house style holds no legal phrase and no mandate: the law gives those.
    let huisstijl = spec["tekstlaag"].to_string();
    assert!(!huisstijl.contains("zes weken"), "{huisstijl}");
    assert!(spec["tekstlaag"]["afzender"].get("in_mandaat").is_none());
    assert_eq!(spec["tekstlaag"]["kanalen"]["papier"], "Op papier");
    // The message layer and the default message of before are gone.
    for weg in ["berichtsoorten", "standaardsoorten", "kanalen", "meldingen"] {
        assert!(spec.get(weg).is_none(), "{weg}");
    }
    assert!(forms.get("brieven").is_none());
    // Per form what the law says of each output: a message writes an amount or a date by it.
    let besluit = forms["indieningen"][BABW]["besluit"].as_str().unwrap();
    assert!(
        forms["besluiten"][besluit]["uitleg"]
            .as_object()
            .is_some_and(|u| !u.is_empty())
    );
}

#[tokio::test]
async fn each_record_a_message_follows_from_has_one_kind_and_what_its_keys_read() {
    let app = server().await;
    let anna = citizen(&app, "anna", ANNA).await;
    let (_, forms) = anna.get("/api/formulier").await;
    let spec = forms["berichten"].clone();

    // The application: its acknowledgement reads what follows from it under its own article.
    let aanvraag = anna_applies(&app).await;
    let id = aanvraag["id"].as_str().unwrap();
    let (status, uitkomsten) = anna.get(&format!("/api/dossier/uitkomsten/{id}")).await;
    assert_eq!(status, StatusCode::OK, "{uitkomsten}");
    let s = soort(&spec, &aanvraag, "indiening");
    assert_eq!(s.len(), 1);
    assert_eq!(s[0]["id"], "ontvangstbevestiging");
    bronnen_aanwezig(s[0], &aanvraag, &[&json!({ "outputs": uitkomsten })]);
    // The policy of the municipality sends it: the law asks none in a portal.
    let volgt_uit = s[0]["volgt_uit"].as_str().unwrap();
    assert_eq!(uitkomsten[volgt_uit], json!(true), "{uitkomsten}");
    keep(&app, "ontvangstbevestiging", &aanvraag, Some(&uitkomsten)).await;

    // The municipality asks to complete it (Awb 4:5): a fact about the application.
    let beslisser = employee(&app, "gemeente-1", "regelhet-beslisser").await;
    let (status, herstel) = beslisser
        .post(
            "/api/backoffice/vastleggingen",
            json!({
                "cel": GEMEENTE,
                "feit": HERSTEL,
                "velden": {
                    "bsn_aanvrager": ANNA,
                    "aanvraag": aanvraag["id"],
                    "ontbrekende_gegevens": "Een recente pasfoto ontbreekt.",
                    "aanvullen_uiterlijk": "2026-10-27",
                },
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{herstel}");
    let s = soort(&spec, &herstel, "vastlegging");
    assert_eq!(s.len(), 1, "{herstel}");
    assert_eq!(s[0]["id"], "herstelverzoek");
    bronnen_aanwezig(s[0], &herstel, &[&aanvraag]);
    // The citizen sees it in her dossier: it names her.
    let (_, dossier) = anna.get("/api/dossier").await;
    assert!(
        dossier["grammen"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["id"] == herstel["id"])
    );
    keep(&app, "herstelverzoek", &herstel, None).await;

    // The grant.
    set_clock(&app, "2026-10-16").await;
    ggd_advises(&app, ANNA).await;
    set_clock(&app, "2026-10-20").await;
    let (status, besluit) = beslisser
        .post(
            "/api/backoffice/besluiten",
            json!({ "op": aanvraag["id"], "bevindingen": findings() }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{besluit}");
    let besluit = besluit["besluit"].clone();
    assert_eq!(
        besluit["outputs"]["gehandicaptenparkeerkaart_verstrekt"],
        json!(true)
    );
    let s = soort(&spec, &besluit, "besluit");
    assert_eq!(s.len(), 1);
    // The decision carries what the hooks on its announcement give.
    assert_eq!(besluit["outputs"]["rechtsmiddel"], json!("BEZWAAR"));
    bronnen_aanwezig(s[0], &besluit, &[&aanvraag]);
    // A key that reads another record (`feit`): the citizen's dossier holds
    // the request to complete the application, which the municipality
    // recorded about the application this decision answers.
    let (_, dossier) = anna.get("/api/dossier").await;
    assert_eq!(
        feit_van(s[0], "aanvuldag", &besluit, &dossier["grammen"]),
        Some(&json!("2026-10-27")),
        "{}",
        dossier["grammen"]
    );
    keep(&app, "toekenning", &besluit, None).await;

    // The objection, and the decision on it: a new examination finds no
    // criterion, and the grant is revoked (Awb 7:11).
    set_clock(&app, "2026-10-21").await;
    let (status, bezwaar) = anna
        .post(
            "/api/indieningen",
            json!({
                "artikel": "algemene_wet_bestuursrecht#7:11",
                "op": besluit["id"],
                "velden": common::notice_of("ik vraag een kaart als passagier"),
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{bezwaar}");
    set_clock(&app, "2026-11-10").await;
    let mut advies = advice(ANNA);
    advies["velden"]["datum_onderzoek"] = json!("2026-11-10");
    advies["velden"]["langdurige_loopbeperking"] = json!(false);
    let (status, _) = admin(&app)
        .await
        .post("/api/backoffice/beheer/vastleggingen", advies)
        .await;
    assert_eq!(status, StatusCode::OK);
    set_clock(&app, "2026-11-20").await;
    let mut bevindingen = findings();
    bevindingen["langdurige_loopbeperking_volgens_college"] = json!(false);
    bevindingen["indiener_bezwaarschrift_is_belanghebbende"] = json!(true);
    bevindingen["indiener_bezwaarschrift_niet_in_verzuim"] = json!(true);
    let (status, beslissing) = beslisser
        .post(
            "/api/backoffice/besluiten",
            json!({ "op": bezwaar["id"], "bevindingen": bevindingen }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{beslissing}");
    let beslissing = beslissing["besluit"].clone();
    let s = soort(&spec, &beslissing, "besluit");
    assert_eq!(s.len(), 1);
    assert_eq!(s[0]["id"], "beslissing_op_bezwaar");
    // Awb 6:23 asks a statement of appeal only "indien" appeal lies, which
    // 8:1 with 8:4 and 8:5 decide; those are not modelled, so it states none.
    assert_eq!(beslissing["outputs"]["rechtsmiddel"], json!(null));
    assert!(beslissing["outputs"]["termijn_einddatum"].is_string());
    bronnen_aanwezig(s[0], &beslissing, &[&bezwaar]);
    assert_eq!(
        beslissing["outputs"]["bestreden_besluit_herroepen"],
        json!(true)
    );
    keep(&app, "beslissing-op-bezwaar", &beslissing, None).await;
}

#[tokio::test]
async fn a_refusal_has_the_same_kind_of_message_as_a_grant() {
    let app = server().await;
    let aanvraag = anna_applies(&app).await;
    set_clock(&app, "2026-10-16").await;
    let verzoek = common::open_request(&app, ANNA)
        .await
        .expect("an open request");
    let mut advies = advice(ANNA);
    advies["verzoek"] = verzoek["id"].clone();
    advies["velden"]["langdurige_loopbeperking"] = json!(false);
    if let Some(v) = advies["velden"].as_object_mut() {
        v.remove("bsn_aanvrager");
    }
    let (status, antwoord) = admin(&app)
        .await
        .post("/api/backoffice/beheer/vastleggingen", advies)
        .await;
    assert_eq!(status, StatusCode::OK, "{antwoord}");
    set_clock(&app, "2026-10-20").await;
    let mut bevindingen = findings();
    bevindingen["langdurige_loopbeperking_volgens_college"] = json!(false);
    let (status, besluit) = employee(&app, "gemeente-1", "regelhet-beslisser")
        .await
        .post(
            "/api/backoffice/besluiten",
            json!({ "op": aanvraag["id"], "bevindingen": bevindingen }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{besluit}");
    let besluit = besluit["besluit"].clone();
    assert_eq!(
        besluit["outputs"]["gehandicaptenparkeerkaart_verstrekt"],
        json!(false)
    );
    let (_, forms) = citizen(&app, "anna", ANNA)
        .await
        .get("/api/formulier")
        .await;
    let s = soort(&forms["berichten"], &besluit, "besluit");
    assert_eq!(s.len(), 1);
    assert_eq!(s[0]["id"], "beschikking");
    bronnen_aanwezig(s[0], &besluit, &[&aanvraag]);
    // No request to complete this application went out: the key that reads
    // one has no record to read, and its part falls away.
    let (_, dossier) = citizen(&app, "anna", ANNA).await.get("/api/dossier").await;
    assert_eq!(
        feit_van(s[0], "aanvuldag", &besluit, &dossier["grammen"]),
        None
    );
    keep(&app, "afwijzing", &besluit, None).await;
}

#[tokio::test]
async fn a_submission_gives_what_follows_from_it_only_to_its_own_citizen() {
    let app = server().await;
    let aanvraag = anna_applies(&app).await;
    let id = aanvraag["id"].as_str().unwrap();
    let (status, outcomes) = citizen(&app, "anna", ANNA)
        .await
        .get(&format!("/api/dossier/uitkomsten/{id}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{outcomes}");
    let (status, _) = citizen(&app, "bram", common::BRAM)
        .await
        .get(&format!("/api/dossier/uitkomsten/{id}"))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, backoffice) = employee(&app, "beslisser-1", "regelhet-beslisser")
        .await
        .get(&format!("/api/backoffice/uitkomsten/{id}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{backoffice}");
    assert_eq!(backoffice, outcomes);
}

const VERZONDEN: &str = "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#13#bericht_verzonden";
const DOORGESTUURD: &str =
    "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#13#bericht_doorgestuurd";

/// The hash of a frozen message, as the screen computes it: SHA-256 in hexadecimal.
fn hash(inhoud: &str) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(inhoud.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

#[tokio::test]
async fn a_message_sent_is_a_fact_with_its_content_frozen_and_a_forwarded_one_lands_with_the_court()
{
    let app = server().await;
    let anna = citizen(&app, "anna", ANNA).await;
    let (_, forms) = anna.get("/api/formulier").await;
    assert_eq!(forms["berichten"]["verzending"]["feit"], json!(VERZONDEN));
    assert_eq!(
        forms["berichten"]["verzending"]["doorsturen"],
        json!(DOORGESTUURD)
    );

    let aanvraag = anna_applies(&app).await;
    set_clock(&app, "2026-10-16").await;
    ggd_advises(&app, ANNA).await;
    set_clock(&app, "2026-10-20").await;
    let beslisser = employee(&app, "gemeente-1", "regelhet-beslisser").await;
    let (status, besluit) = beslisser
        .post(
            "/api/backoffice/besluiten",
            json!({ "op": aanvraag["id"], "bevindingen": findings() }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{besluit}");
    let besluit = besluit["besluit"].clone();

    // Sending: a fact in the chronicle of the municipality, with the message as it went.
    let verzend = |inhoud: &str, vervangt: Value| {
        json!({
            "cel": GEMEENTE,
            "feit": VERZONDEN,
            "velden": {
                "bsn_aanvrager": ANNA,
                "berichtsoort": "beschikking",
                "vastlegging": besluit["id"],
                "kanaal": "portaal",
                "verzonden_op": "2026-10-20",
                "inhoud": inhoud,
                "hash": hash(inhoud),
                "vervangt": vervangt,
            },
        })
    };
    let eerste_inhoud =
        r#"{"soort":"beschikking","onderwerp":"U krijgt een gehandicaptenparkeerkaart"}"#;
    let (status, eerste) = beslisser
        .post(
            "/api/backoffice/vastleggingen",
            verzend(eerste_inhoud, Value::Null),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{eerste}");
    assert_eq!(eerste["recording_actor"], json!(GEMEENTE));
    // The citizen reads it from her dossier, as it went.
    let (_, dossier) = anna.get("/api/dossier").await;
    let gelezen = dossier["grammen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == eerste["id"])
        .cloned()
        .expect("the message in the dossier");
    assert_eq!(gelezen["fields"]["inhoud"], json!(eerste_inhoud));
    assert_eq!(gelezen["fields"]["hash"], json!(hash(eerste_inhoud)));

    // A new message replaces it and names it; the first stays as it was.
    set_clock(&app, "2026-10-21").await;
    let tweede_inhoud = r#"{"soort":"beschikking","onderwerp":"U krijgt een gehandicaptenparkeerkaart (hersteld)"}"#;
    let (status, tweede) = beslisser
        .post(
            "/api/backoffice/vastleggingen",
            verzend(tweede_inhoud, eerste["id"].clone()),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{tweede}");
    let (_, dossier) = anna.get("/api/dossier").await;
    let grammen = dossier["grammen"].as_array().unwrap();
    let eerst = grammen.iter().find(|g| g["id"] == eerste["id"]).unwrap();
    assert_eq!(
        eerst["fields"]["inhoud"],
        json!(eerste_inhoud),
        "a message sent does not change"
    );
    let daarna = grammen.iter().find(|g| g["id"] == tweede["id"]).unwrap();
    assert_eq!(daarna["fields"]["vervangt"], eerste["id"]);

    // Forwarding: a fact of the municipality, and the court records the receipt in its own chronicle.
    let (status, door) = beslisser
        .post(
            "/api/backoffice/vastleggingen",
            json!({
                "cel": GEMEENTE,
                "feit": DOORGESTUURD,
                "velden": {
                    "bsn_aanvrager": ANNA,
                    "bericht": tweede["id"],
                    "berichtsoort": "beschikking",
                    "inhoud": tweede_inhoud,
                    "hash": hash(tweede_inhoud),
                },
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{door}");
    let (_, dossier) = anna.get("/api/dossier").await;
    let ontvangen = dossier["grammen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["fact"] == json!("doorgestuurd_bericht_ontvangen"))
        .cloned()
        .unwrap_or_else(|| panic!("the court's receipt in the dossier: {dossier}"));
    assert_eq!(ontvangen["recording_actor"], json!(common::RECHTBANK));
    assert_eq!(ontvangen["fields"]["inhoud"], json!(tweede_inhoud));
    assert_eq!(ontvangen["fields"]["hash"], json!(hash(tweede_inhoud)));
}
