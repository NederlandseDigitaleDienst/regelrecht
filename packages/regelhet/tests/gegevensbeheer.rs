//! The executor's own data, which the role `gegevensbeheerder` keeps where
//! the UI spec gives it a table to keep (`edit`): the panel's route, who
//! records such a fact, and that a change is a record of its own beside
//! the ones before. Without `edit` the role reads and no more.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "wilgendaal/mod.rs"]
mod common;

use axum::Router;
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

/// The GGD's advice, a record of another cell: it stands in for a register
/// another party keeps. Its day of examination is the value looked up.
const LOOKUP: &str = "fact: 'beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#5#geneeskundig_advies_uitgebracht', \
     match: {bsn_aanvrager: bsn_aanvrager}";

/// The element that keeps `FACT` keyed on `aanvraag`, with `columns` after
/// its own and `edit` beside its keys.
fn element_with(columns: &str, edit: &str) -> String {
    format!(
        "{{id: REGISTER, role: gegevensbeheerder, \
         table: {{rows: {{fact: '{FACT}'}}, \
         columns: [{{name: aanvraag}}, {{name: aanvullen_uiterlijk}}{columns}]}}, \
         edit: {{latest_per: [aanvraag], add: true{edit}}}}}"
    )
}

/// The GGD records its advice on `bsn` on the day of the clock, as an admin
/// enters it for that party.
async fn ggd_records(app: &Router, bsn: &str, examined: &str) -> Value {
    let mut body = advice(bsn);
    body["velden"]["datum_onderzoek"] = json!(examined);
    let (status, record) = admin(app)
        .await
        .post("/api/backoffice/beheer/vastleggingen", body)
        .await;
    assert_eq!(status, StatusCode::OK, "{record}");
    record
}

fn row_of(bsn: &str, aanvraag: &str, fields: Value) -> Value {
    let mut body = json!({
        "cel": GEMEENTE,
        "feit": FACT,
        "velden": {"bsn_aanvrager": bsn, "aanvraag": aanvraag, "ontbrekende_gegevens": "Een pasfoto."},
    });
    for (k, v) in fields.as_object().unwrap() {
        body["velden"][k] = v.clone();
    }
    body
}

#[tokio::test]
async fn a_column_is_looked_up_in_another_cell_and_names_the_record_it_comes_from() {
    let dir = tempfile::tempdir().unwrap();
    let column = format!(
        ", {{name: onderzoek, label: Onderzoek, lookup: {{{LOOKUP}, value: datum_onderzoek}}}}"
    );
    // Beside the table that is kept, a plain table of the same records with the same column.
    let plain = format!(
        "{{id: OVERZICHT, table: {{rows: {{fact: '{FACT}'}}, columns: [{{name: aanvraag}}{column}]}}}}"
    );
    let elements = format!("{}\n  - {plain}", element_with(&column, ""));
    let app = server_on(&case_with_element(dir.path(), &elements)).await;
    let manager = employee(&app, "gb-1", DATA_MANAGER).await;

    ggd_records(&app, ANNA, "2026-10-01").await;
    set_clock(&app, "2026-10-20").await;
    let last = ggd_records(&app, ANNA, "2026-10-16").await;
    let day = json!({"aanvullen_uiterlijk": "2026-10-27"});
    let (status, r) = manager.post(RECORD, row_of(ANNA, "A-1", day.clone())).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    manager.post(RECORD, row_of(BRAM, "A-2", day)).await;

    let (status, data) = manager.get(ROUTE).await;
    assert_eq!(status, StatusCode::OK, "{data}");
    let table = &data["gegevens"][0];
    // The screen gets the lookup with the column, to show it read-only.
    assert_eq!(
        table["tabel"]["kolommen"][2]["lookup"]["value"],
        json!("datum_onderzoek")
    );
    let rows = table["rijen"].as_array().unwrap();
    // The last advice on Anna, with the cell, the fact, the record and its day.
    assert_eq!(rows[0]["waarden"]["onderzoek"], json!("2026-10-16"));
    assert_eq!(
        rows[0]["opgezocht"]["onderzoek"],
        json!({"cel": GGD, "wat": ADVICE, "stuk": last["id"], "op": "2026-10-20"})
    );
    assert!(data["cel_namen"][GGD].is_string(), "{data}");
    // The value is no field of the row's own record.
    assert!(rows[0]["velden"].get("onderzoek").is_none());
    // No advice on Bram: an empty cell, and no record named.
    assert_eq!(rows[1]["waarden"]["onderzoek"], Value::Null);
    assert!(rows[1].get("opgezocht").is_none(), "{data}");

    // A plain table beside a submission shows the same column, for every employee.
    // The table that is kept (`edit`) stands in the panel Gegevens alone: it is
    // about no one submission, so no screen of a submission gets it.
    let aanvraag = anna_applies(&app).await;
    let reader = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, tables) = reader
        .get(&format!(
            "/api/backoffice/tabellen/{}",
            aanvraag["id"].as_str().unwrap()
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{tables}");
    let register = tables["tabellen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["tabel"]["naam"] == json!("OVERZICHT"))
        .expect("the plain table");
    let names: Vec<&str> = tables["tabellen"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["tabel"]["naam"].as_str())
        .collect();
    assert!(!names.contains(&"REGISTER"), "{names:?}");
    let (_, forms) = reader.get("/api/formulier").await;
    assert_eq!(forms["beheertabellen"], json!(["REGISTER"]));
    let anna = register["rijen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["waarden"]["aanvraag"] == json!("A-1"))
        .expect("the row about Anna");
    assert_eq!(anna["opgezocht"]["onderzoek"]["stuk"], last["id"]);
    assert_eq!(anna["opgezocht"]["onderzoek"]["cel"], json!(GGD));
}

#[tokio::test]
async fn a_readonly_field_stays_and_a_derived_field_is_filled_by_the_server() {
    let dir = tempfile::tempdir().unwrap();
    let edit = format!(
        ", readonly: [bsn_aanvrager], derived: {{aanvullen_uiterlijk: {{{LOOKUP}, value: datum_onderzoek}}}}"
    );
    let app = server_on(&case_with_element(dir.path(), &element_with("", &edit))).await;
    let manager = employee(&app, "gb-1", DATA_MANAGER).await;
    let advice = ggd_records(&app, ANNA, "2026-10-16").await;

    // The panel says which fields stay and which are looked up.
    let (_, data) = manager.get(ROUTE).await;
    let beheer = &data["gegevens"][0]["beheer"];
    assert_eq!(beheer["alleen_lezen"], json!(["bsn_aanvrager"]));
    assert_eq!(
        beheer["afgeleid"]["aanvullen_uiterlijk"]["value"],
        json!("datum_onderzoek")
    );

    // While the form is typed: the value, and the record it comes from.
    const DERIVED: &str = "/api/backoffice/gegevens/afgeleid";
    let (status, found) = manager
        .post(
            DERIVED,
            json!({"tabel": "REGISTER", "velden": {"bsn_aanvrager": ANNA}}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{found}");
    assert_eq!(
        found["afgeleid"]["aanvullen_uiterlijk"],
        json!({
            "waarde": "2026-10-16",
            "herkomst": {"cel": GGD, "wat": ADVICE, "stuk": advice["id"], "op": advice["recorded_on"]},
        })
    );
    assert!(found["cel_namen"][GGD].is_string(), "{found}");
    let (_, none) = manager
        .post(
            DERIVED,
            json!({"tabel": "REGISTER", "velden": {"bsn_aanvrager": BRAM}}),
        )
        .await;
    assert_eq!(none["afgeleid"]["aanvullen_uiterlijk"], Value::Null);
    // Only who keeps the data asks, and only of a table the UI spec keeps.
    let handler = employee(&app, "bh-1", "regelhet-behandelaar").await;
    let body = json!({"tabel": "REGISTER", "velden": {"bsn_aanvrager": ANNA}});
    assert_eq!(handler.post(DERIVED, body).await.0, StatusCode::FORBIDDEN);
    let (status, _) = manager
        .post(DERIVED, json!({"tabel": "ANDERS", "velden": {}}))
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let before = head(&app).await;

    // A new row without the derived field: the server fills it.
    let (status, first) = manager.post(RECORD, row_of(ANNA, "A-1", json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["fields"]["aanvullen_uiterlijk"], json!("2026-10-16"));
    assert_eq!(head(&app).await, before + 1);

    // The same value given is no objection; another value is refused.
    let same =
        json!({"aanvullen_uiterlijk": "2026-10-16", "ontbrekende_gegevens": "Een handtekening."});
    let (status, r) = manager.post(RECORD, row_of(ANNA, "A-1", same)).await;
    assert_eq!(status, StatusCode::OK, "{r}");
    let other = json!({"aanvullen_uiterlijk": "2026-11-01"});
    let (status, e) = manager.post(RECORD, row_of(ANNA, "A-1", other)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{e}");
    assert!(e.to_string().contains("aanvullen_uiterlijk"), "{e}");

    // No record to look it up in: refused, in words.
    let (status, e) = manager.post(RECORD, row_of(BRAM, "A-2", json!({}))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{e}");
    assert!(e.to_string().contains("no record"), "{e}");

    // A change may not move the row to someone else: the field is read-only.
    let after = head(&app).await;
    ggd_records(&app, BRAM, "2026-10-16").await;
    let (status, e) = manager.post(RECORD, row_of(BRAM, "A-1", json!({}))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{e}");
    assert!(e.to_string().contains("bsn_aanvrager"), "{e}");
    assert_eq!(head(&app).await, after + 1, "only the GGD recorded");
    // A new row gives the field freely.
    let (status, r) = manager.post(RECORD, row_of(BRAM, "A-2", json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{r}");
}

#[tokio::test]
async fn a_lookup_the_law_does_not_hold_stops_the_server() {
    let column = |lookup: &str| element_with(&format!(", {{name: x, lookup: {{{lookup}}}}}"), "");
    let derived = |field: &str, lookup: &str| {
        element_with("", &format!(", derived: {{{field}: {{{lookup}}}}}"))
    };
    let refused = [
        // A fact no article requires.
        (
            column(
                "fact: 'beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#5#bestaat_niet', match: {bsn_aanvrager: bsn_aanvrager}, value: datum_onderzoek",
            ),
            "bestaat_niet",
        ),
        // A fact the law holds, but under an article another cell decides
        // under: the executor has no ground to read it, and a lookup reads
        // every cell's chronicle.
        (
            column(
                "fact: 'algemene_wet_bestuursrecht#8:79#afschrift_van_de_uitspraak', match: {uitspraak_datum: aanvraag}, value: uitspraak_strekt_tot",
            ),
            "no ground",
        ),
        // A field of the record, a value and a field of the row that are none.
        (
            column(&format!(
                "{}, value: datum_onderzoek",
                LOOKUP.replace("{bsn_aanvrager:", "{lidnummer:")
            )),
            "lidnummer",
        ),
        (column(&format!("{LOOKUP}, value: naam_lid")), "naam_lid"),
        (
            column(&format!(
                "{}, value: datum_onderzoek",
                LOOKUP.replace(": bsn_aanvrager}", ": lid}")
            )),
            "'lid'",
        ),
        // A list that is none.
        (
            column(&format!(
                "{LOOKUP}, each: datum_onderzoek, value: datum_onderzoek"
            )),
            "each",
        ),
        // The same for a derived field, and a derived or read-only field the fact lacks.
        (
            derived("aanvullen_uiterlijk", &format!("{LOOKUP}, value: naam_lid")),
            "naam_lid",
        ),
        (
            derived("naam_lid", &format!("{LOOKUP}, value: datum_onderzoek")),
            "naam_lid",
        ),
        (element_with("", ", readonly: [naam_lid]"), "naam_lid"),
    ];
    for (element, why) in refused {
        let dir = tempfile::tempdir().unwrap();
        let mut config = config(regelrecht_regelhet::config::Mode::Test);
        config.manifest = case_with_element(dir.path(), &element);
        let e = regelrecht_regelhet::app::build_with(
            &config,
            regelrecht_regelhet::login::Login::TestLogin,
        )
        .await
        .expect_err(&element)
        .to_string();
        assert!(e.contains(why), "{element}: {e}");
    }
}

/// An element whose rows are proposals: a message forwarded stands in for
/// what a tool of the executor proposes, and `FACT` is what confirming one
/// records, keyed on `aanvraag`. `edit` comes beside `confirm_from`.
fn proposals(edit: &str) -> String {
    format!(
        "{{id: VOORSTELLEN, role: gegevensbeheerder, \
         table: {{rows: {{fact: '{OTHER}'}}, columns: [{{name: bericht, link: {{url: hash, title: berichtsoort}}}}, {{name: inhoud}}]}}, \
         edit: {{confirm_from: {{records: '{FACT}', \
           fields: {{bsn_aanvrager: bsn_aanvrager, aanvraag: bericht, ontbrekende_gegevens: inhoud}}, \
           document: {{url: hash, label: berichtsoort}}, label: Match, latest_per: [aanvraag]}}, \
           derived: {{aanvullen_uiterlijk: {{{LOOKUP}, value: datum_onderzoek}}}}{edit}}}}}"
    )
}

/// The case under `root` with `element`, and the regelwerk of `FACT` on the
/// schema from which any fact may refer to a record (v0.8.17): the record
/// that confirms a proposal is about that proposal.
fn case_that_refers(root: &std::path::Path, element: &str) -> std::path::PathBuf {
    let manifest = case_with_element(root, element);
    let law = walk(root)
        .into_iter()
        .find(|p| {
            // The regelwerk itself, not the scenarios beside it.
            p.extension().is_some_and(|e| e == "yaml")
                && p.to_string_lossy()
                    .contains("/beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal/")
        })
        .expect("the regelwerk of the fact");
    let text = std::fs::read_to_string(&law).unwrap();
    assert!(text.contains("v0.8.9"), "the fixture moved on; drop this");
    std::fs::write(
        &law,
        text.replacen(
            "schema-v0.8.9/schema/v0.8.9",
            "schema-v0.8.17/schema/v0.8.17",
            1,
        ),
    )
    .unwrap();
    manifest
}

/// Every file under `dir`.
fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

/// A handler records a proposal about `bsn`, with `url` as its document.
async fn propose(app: &Router, bsn: &str, key: &str, url: &str) -> Value {
    let handler = employee(app, "bh-1", "regelhet-behandelaar").await;
    let (status, record) = handler
        .post(
            RECORD,
            json!({"cel": GEMEENTE, "feit": OTHER, "velden": {
                "bsn_aanvrager": bsn, "bericht": key, "berichtsoort": "Besluit van 1 maart",
                "inhoud": "Een pasfoto.", "hash": url,
            }}),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{record}");
    record
}

fn confirming(proposal: &Value) -> Value {
    json!({"cel": GEMEENTE, "feit": FACT, "bevestigt": proposal["id"]})
}

#[tokio::test]
async fn a_data_manager_confirms_a_proposal_and_the_record_names_where_it_comes_from() {
    let dir = tempfile::tempdir().unwrap();
    let app = server_on(&case_that_refers(dir.path(), &proposals(""))).await;
    let manager = employee(&app, "gb-1", DATA_MANAGER).await;
    ggd_records(&app, ANNA, "2026-10-16").await;
    let first = propose(&app, ANNA, "A-1", "https://voorbeeld.example/besluit-1").await;

    // The panel: the proposal, not confirmed, with what confirming records.
    let (status, data) = manager.get(ROUTE).await;
    assert_eq!(status, StatusCode::OK, "{data}");
    let table = &data["gegevens"][0];
    assert_eq!(table["beheer"]["feit"], json!(FACT));
    assert_eq!(table["beheer"]["bevestigen"]["voorstel"], json!(OTHER));
    assert_eq!(table["beheer"]["bevestigen"]["knop"], json!("Match"));
    assert_eq!(table["beheer"]["wijzigen"], json!(false));
    let row = &table["rijen"][0];
    assert_eq!(row["stuk"], first["id"]);
    assert_eq!(row["bevestigd"], Value::Null);
    // The column that links to the document carries its address, from a field that is no column.
    assert_eq!(
        row["links"],
        json!({"bericht": {"url": "https://voorbeeld.example/besluit-1", "title": "Besluit van 1 maart"}})
    );
    assert_eq!(
        table["tabel"]["kolommen"][0]["link"],
        json!({"url": "hash", "title": "berichtsoort"})
    );
    assert_eq!(
        row["te_bevestigen"],
        json!({
            "velden": {
                "bsn_aanvrager": ANNA, "aanvraag": "A-1", "ontbrekende_gegevens": "Een pasfoto.",
                "aanvullen_uiterlijk": "2026-10-16",
            },
            "document": {"url": "https://voorbeeld.example/besluit-1", "label": "Besluit van 1 maart"},
        })
    );

    // Only who keeps the data confirms; the request gives no values of its own.
    let handler = employee(&app, "bh-1", "regelhet-behandelaar").await;
    assert_eq!(
        handler.post(RECORD, confirming(&first)).await.0,
        StatusCode::FORBIDDEN
    );
    let before = head(&app).await;
    let mut with_fields = confirming(&first);
    with_fields["velden"] = json!({"ontbrekende_gegevens": "Iets anders."});
    let mut about = confirming(&first);
    about["verwijst_naar"] = first["id"].clone();
    // A proposal that does not exist, and a fact that is not kept by confirming.
    let missing = json!({"cel": GEMEENTE, "feit": FACT, "bevestigt": "bestaat-niet"});
    for body in [with_fields, missing] {
        let (status, answer) = manager.post(RECORD, body.clone()).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}: {answer}");
    }
    assert_eq!(manager.post(RECORD, about).await.0, StatusCode::FORBIDDEN);
    // Without `add` no row comes in by hand.
    let (status, answer) = manager.post(RECORD, row_of(ANNA, "A-9", json!({}))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
    assert_eq!(head(&app).await, before, "nothing was recorded");

    // Confirm: the values of the proposal, the derived field, about the proposal.
    set_clock(&app, "2026-10-20").await;
    let (status, record) = manager.post(RECORD, confirming(&first)).await;
    assert_eq!(status, StatusCode::OK, "{record}");
    assert_eq!(record["refers_to"], first["id"]);
    assert_eq!(
        record["fields"],
        json!({
            "bsn_aanvrager": ANNA, "aanvraag": "A-1", "ontbrekende_gegevens": "Een pasfoto.",
            "aanvullen_uiterlijk": "2026-10-16",
        })
    );
    // The chronicle holds it, with the proposal it refers to.
    let (_, chronicle) = manager
        .get(&format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"))
        .await;
    let kept = chronicle["grammen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["id"] == record["id"])
        .expect("the record in the chronicle");
    assert_eq!(kept["refers_to"], first["id"]);

    // The row is confirmed: by which record, when and by whom.
    let (_, data) = manager.get(ROUTE).await;
    let row = &data["gegevens"][0]["rijen"][0];
    assert_eq!(row["stuk"], first["id"]);
    assert_eq!(
        row["bevestigd"],
        json!({"stuk": record["id"], "op": "2026-10-20", "door": "gb-1"})
    );
    assert!(row.get("te_bevestigen").is_none(), "{row}");
    // Confirmed, the row still links to the document of its proposal.
    assert_eq!(
        row["links"]["bericht"]["url"],
        json!("https://voorbeeld.example/besluit-1")
    );

    // Not a second time, and without `change` not by hand either.
    let (status, answer) = manager.post(RECORD, confirming(&first)).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{answer}");
    assert!(answer.to_string().contains("confirmed already"), "{answer}");
    let (status, _) = manager.post(RECORD, row_of(ANNA, "A-1", json!({}))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[tokio::test]
async fn beside_confirming_a_row_is_changed_and_added_where_the_ui_spec_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let edit = ", change: true, add: true, readonly: [bsn_aanvrager]";
    let app = server_on(&case_that_refers(dir.path(), &proposals(edit))).await;
    let manager = employee(&app, "gb-1", DATA_MANAGER).await;
    ggd_records(&app, ANNA, "2026-10-16").await;
    let first = propose(&app, ANNA, "A-1", "geen webadres").await;
    let (_, data) = manager.get(ROUTE).await;
    assert_eq!(data["gegevens"][0]["beheer"].get("wijzigen"), None);
    // What is no web address is no link, in the panel and in the column.
    assert!(data["gegevens"][0]["rijen"][0].get("links").is_none());
    let document = &data["gegevens"][0]["rijen"][0]["te_bevestigen"]["document"];
    assert_eq!(document["url"], Value::Null);
    assert_eq!(document["label"], json!("Besluit van 1 maart"));

    let (status, _) = manager.post(RECORD, confirming(&first)).await;
    assert_eq!(status, StatusCode::OK);
    // A change of the confirmed row; the table shows it under the proposal's column.
    let mut change = row_of(ANNA, "A-1", json!({}));
    change["velden"]["ontbrekende_gegevens"] = json!("Een recente pasfoto.");
    let (status, changed) = manager.post(RECORD, change).await;
    assert_eq!(status, StatusCode::OK, "{changed}");
    // The field it keeps stays.
    let (status, _) = manager.post(RECORD, row_of(BRAM, "A-1", json!({}))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    // A row without a proposal.
    let (status, added) = manager.post(RECORD, row_of(ANNA, "A-2", json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{added}");

    let (_, data) = manager.get(ROUTE).await;
    let rows = data["gegevens"][0]["rijen"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{data}");
    assert_eq!(rows[0]["waarden"]["inhoud"], json!("Een recente pasfoto."));
    assert_eq!(rows[0]["bevestigd"]["stuk"], changed["id"]);
    assert_eq!(rows[0]["eerder"], json!(1));
    assert_eq!(rows[1]["stuk"], added["id"]);
    assert_eq!(rows[1]["waarden"]["bericht"], json!("A-2"));
}

#[tokio::test]
async fn a_confirm_from_that_does_not_fit_the_law_stops_the_server() {
    let refused = [
        // A field of the fact kept, a field of the proposal, a document field, that is none.
        (
            "aanvraag: bericht, lidnummer: inhoud",
            "hash",
            FACT,
            "lidnummer",
        ),
        (
            "aanvraag: bericht, ontbrekende_gegevens: tekst",
            "hash",
            FACT,
            "tekst",
        ),
        ("aanvraag: bericht", "bron_url", FACT, "bron_url"),
        // A fact the executor does not record.
        ("aanvraag: bericht", "hash", ADVICE, "does not record"),
    ];
    // A fact kept whose regelwerk lets no such record refer to its proposal.
    let old = [("aanvraag: bericht", "hash", FACT, "v0.8.17", false)];
    let refused = refused.map(|(a, b, c, d)| (a, b, c, d, true));
    for (fields, url, records, names, refers) in refused.into_iter().chain(old) {
        let dir = tempfile::tempdir().unwrap();
        let element = format!(
            "{{id: VOORSTELLEN, role: gegevensbeheerder, table: {{rows: {{fact: '{OTHER}'}}}}, \
             edit: {{confirm_from: {{records: '{records}', fields: {{{fields}}}, \
             document: {{url: {url}}}, latest_per: [aanvraag]}}}}}}"
        );
        let mut config = config(regelrecht_regelhet::config::Mode::Test);
        config.manifest = if refers {
            case_that_refers(dir.path(), &element)
        } else {
            case_with_element(dir.path(), &element)
        };
        let e = regelrecht_regelhet::app::build_with(
            &config,
            regelrecht_regelhet::login::Login::TestLogin,
        )
        .await
        .expect_err("the server does not start");
        assert!(e.to_string().contains(names), "{fields}: {e}");
    }
}

#[tokio::test]
async fn a_column_that_links_to_a_field_the_row_does_not_hold_stops_the_server() {
    for (link, names) in [
        ("{url: bron_url}", "bron_url"),
        ("{url: hash, title: omschrijving}", "omschrijving"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let element = format!(
            "{{id: OVERZICHT, table: {{rows: {{fact: '{OTHER}'}}, columns: [{{name: bericht, link: {link}}}]}}}}"
        );
        let mut config = config(regelrecht_regelhet::config::Mode::Test);
        config.manifest = case_with_element(dir.path(), &element);
        let e = regelrecht_regelhet::app::build_with(
            &config,
            regelrecht_regelhet::login::Login::TestLogin,
        )
        .await
        .expect_err("the server does not start");
        assert!(e.to_string().contains(names), "{link}: {e}");
    }
    // A table beside a submission carries the address per row as well.
    let dir = tempfile::tempdir().unwrap();
    let element = format!(
        "{{id: OVERZICHT, table: {{rows: {{fact: '{OTHER}'}}, columns: [{{name: bericht, link: {{url: hash}}}}]}}}}"
    );
    let app = server_on(&case_with_element(dir.path(), &element)).await;
    propose(&app, ANNA, "A-1", "https://voorbeeld.example/besluit-1").await;
    let aanvraag = anna_applies(&app).await;
    let reader = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, tables) = reader
        .get(&format!(
            "/api/backoffice/tabellen/{}",
            aanvraag["id"].as_str().unwrap()
        ))
        .await;
    assert_eq!(status, StatusCode::OK, "{tables}");
    let table = tables["tabellen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["tabel"]["naam"] == json!("OVERZICHT"))
        .expect("the table");
    assert_eq!(
        table["rijen"][0]["links"],
        json!({"bericht": {"url": "https://voorbeeld.example/besluit-1"}})
    );
}
