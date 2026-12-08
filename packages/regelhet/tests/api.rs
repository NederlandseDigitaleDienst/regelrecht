//! The process of the crate's fictional case through the HTTP API, with the
//! test login: an application by a citizen, the executor's decision, and
//! what each account may and may not see and do on the way.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use common::*;
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;

#[tokio::test]
async fn every_answer_carries_the_security_headers() {
    let app = server().await;
    for path in ["/health", "/api/casus", "/api/bestaat-niet"] {
        let request = Request::get(path).body(Body::empty()).unwrap();
        let response = app.clone().oneshot(request).await.unwrap();
        let headers = response.headers();
        for name in [
            header::CONTENT_SECURITY_POLICY,
            header::X_FRAME_OPTIONS,
            header::X_CONTENT_TYPE_OPTIONS,
            header::STRICT_TRANSPORT_SECURITY,
        ] {
            assert!(headers.contains_key(&name), "{path} lacks {name}");
        }
    }
}

#[tokio::test]
async fn health_is_open_and_the_rest_needs_a_login() {
    let app = server().await;
    let nobody = anonymous(&app);
    let request = Request::get("/health").body(Body::empty()).unwrap();
    assert_eq!(
        app.clone().oneshot(request).await.unwrap().status(),
        StatusCode::OK
    );
    for path in [
        "/api/casus",
        "/api/formulier",
        "/api/klok",
        "/api/dossier",
        "/api/backoffice/werkvoorraad",
        &format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"),
    ] {
        assert_eq!(nobody.get(path).await.0, StatusCode::UNAUTHORIZED, "{path}");
    }
    assert_eq!(
        nobody.post("/api/indieningen", application()).await.0,
        StatusCode::UNAUTHORIZED
    );
    // A login without a role of this server gets nothing either.
    let stranger = login(&app, "x", &["editor-reader"], json!({})).await;
    assert_eq!(stranger.get("/api/casus").await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_appearance_is_open_and_names_the_accent_colour_and_title() {
    let plain = server().await;
    assert_eq!(
        anonymous(&plain).get("/api/uiterlijk").await,
        (
            StatusCode::OK,
            // `organisatie` is #2051's own: null outside an organisation.
            json!({ "accentkleur": null, "organisatie": null, "titel": "Fictieve kaart" })
        )
    );
    let mut c = config();
    c.accent = Some("paars".parse().unwrap());
    c.title = Some("Een kaart in de gemeente".parse().unwrap());
    let themed = build(&c).await;
    assert_eq!(
        anonymous(&themed).get("/api/uiterlijk").await,
        (
            StatusCode::OK,
            json!({ "accentkleur": "paars", "organisatie": null, "titel": "Een kaart in de gemeente" })
        )
    );
}

#[tokio::test]
async fn case_forms_and_clock_for_citizens_and_employees() {
    let app = server().await;
    for who in [
        citizen(&app, "anna", ANNA).await,
        employee(&app, "lezer-1", "regelhet-lezer").await,
    ] {
        let (status, casus) = who.get("/api/casus").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(casus["id"], json!("fictieve_kaart"));
        assert_eq!(casus["vandaag"], json!("2026-03-02"));
        let (status, vormen) = who.get("/api/formulier").await;
        assert_eq!(status, StatusCode::OK, "{vormen}");
        let aanvraag = &vormen["indieningen"][AANVRAAG];
        assert_eq!(aanvraag["soort"], json!("AANVRAAG"), "{vormen}");
        // The UI spec has the login fill the citizen number.
        assert_eq!(
            aanvraag["systeem"]["bsn_aanvrager"]["soort"],
            json!("inloggen"),
            "{aanvraag}"
        );
        let (status, klok) = who.get("/api/klok").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            klok,
            json!({ "datum": "2026-03-02", "modus": "test", "bestuurbaar": true })
        );
    }
}

#[tokio::test]
async fn an_application_is_decided_and_lands_in_the_dossier_and_out_of_the_work_queue() {
    let app = server().await;
    let aanvraag = anna_applies(&app).await;
    assert_eq!(aanvraag["kind"], json!("AANVRAAG"));
    assert_eq!(aanvraag["recorded_on"], json!("2026-03-02"));
    // The citizen number comes from the login.
    assert_eq!(aanvraag["fields"]["bsn_aanvrager"], json!(ANNA));
    let op = aanvraag["id"].as_str().unwrap().to_string();
    assert_eq!(head(&app).await, 1);

    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, werk) = lezer.get("/api/backoffice/werkvoorraad").await;
    assert_eq!(status, StatusCode::OK, "{werk}");
    assert!(werk.to_string().contains(&op), "{werk}");

    set_clock(&app, "2026-03-09").await;
    let beslisser = employee(&app, "gemeente-1", "regelhet-beslisser").await;
    let (status, besluit) = beslisser
        .call(
            Method::POST,
            "/api/backoffice/besluiten",
            Some(json!({ "op": op, "bevindingen": findings() })),
            Some("besluit-1"),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{besluit}");
    assert_eq!(
        besluit["besluit"]["outputs"]["kaart_verstrekt"],
        json!(true)
    );
    assert_eq!(besluit["besluit"]["recorded_on"], json!("2026-03-09"));
    assert_eq!(head(&app).await, 2);
    let (_, werk) = lezer.get("/api/backoffice/werkvoorraad").await;
    assert!(!werk.to_string().contains(&op), "{werk}");

    // Anna's dossier: her application and the decision on it, and what the
    // kern says of them.
    let (status, dossier) = citizen(&app, "anna", ANNA).await.get("/api/dossier").await;
    assert_eq!(status, StatusCode::OK, "{dossier}");
    assert_eq!(dossier["grammen"].as_array().unwrap().len(), 2, "{dossier}");
    assert!(dossier["stand"].is_object(), "{dossier}");
    let keys: Vec<&String> = dossier.as_object().unwrap().keys().collect();
    // `door_het_systeem`, `vervolg` and `verzoeken` are #2051's own.
    assert_eq!(
        keys,
        [
            "door_het_systeem",
            "grammen",
            "stand",
            "vervolg",
            "verzoeken"
        ]
    );
    // Bram has applied for nothing: his dossier is empty.
    let (status, dossier) = citizen(&app, "bram", BRAM).await.get("/api/dossier").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(dossier["grammen"], json!([]));
}

#[tokio::test]
async fn a_citizen_acts_only_for_themself() {
    let app = server().await;
    let aanvraag = anna_applies(&app).await;
    let op = aanvraag["id"].as_str().unwrap();
    let bram = citizen(&app, "bram", BRAM).await;

    // The citizen number is not taken from the request.
    let mut forged = application();
    forged["velden"]["bsn_aanvrager"] = json!(ANNA);
    let (status, fout) = bram.post("/api/indieningen", forged).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}");
    assert!(!fout.to_string().contains(ANNA), "{fout}");

    // A reference to a record of another's dossier is as unknown as one
    // that does not exist.
    let mut referring = application();
    referring["op"] = json!(op);
    let (status, fout) = bram.post("/api/indieningen", referring.clone()).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{fout}");
    referring["op"] = json!("no-such-record");
    let (status, other) = bram.post("/api/indieningen", referring).await;
    assert_eq!((status, &other), (StatusCode::NOT_FOUND, &fout));
    assert_eq!(head(&app).await, 1);

    // The back office is closed to a citizen.
    for path in [
        format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"),
        "/api/backoffice/werkvoorraad".to_string(),
    ] {
        assert_eq!(bram.get(&path).await.0, StatusCode::FORBIDDEN, "{path}");
    }
    let (status, _) = bram
        .post(
            "/api/backoffice/besluiten",
            json!({ "op": op, "bevindingen": findings() }),
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // A citizen whose account has no citizen number cannot submit.
    let nameless = login(&app, "c", &["regelhet-burger"], json!({})).await;
    assert_eq!(
        nameless.post("/api/indieningen", application()).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(nameless.get("/api/dossier").await.0, StatusCode::FORBIDDEN);
    // An employee is no citizen.
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    assert_eq!(lezer.get("/api/dossier").await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn an_employee_acts_only_for_the_executor_and_at_their_level() {
    let app = server().await;
    let aanvraag = anna_applies(&app).await;
    let decision = granting(&aanvraag);

    // A reader reads the executor's chronicle, and no external party's;
    // nor does the admin.
    let lezer = employee(&app, "lezer-2", "regelhet-lezer").await;
    let (status, _) = lezer
        .get(&format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"))
        .await;
    assert_eq!(status, StatusCode::OK);
    for who in [&lezer, &admin(&app).await] {
        let (status, _) = who
            .get(&format!("/api/backoffice/cellen/{KEURINGSDIENST}/kroniek"))
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    // A reader and a handler may read the application but not decide on it.
    for level in ["regelhet-lezer", "regelhet-behandelaar"] {
        let (status, _) = employee(&app, "medewerker-1", level)
            .await
            .post("/api/backoffice/besluiten", decision.clone())
            .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{level}");
    }
    assert_eq!(head(&app).await, 1);

    // Only an admin sets the clock.
    let beslisser = employee(&app, "gemeente-1", "regelhet-beslisser").await;
    let (status, _) = beslisser
        .call(
            Method::PUT,
            "/api/backoffice/klok",
            Some(json!({ "datum": "2026-03-09" })),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::FORBIDDEN);

    // A decision after a record that does not exist is refused as unknown.
    let mut after_unknown = decision.clone();
    after_unknown["na"] = json!("no-such-record");
    let (status, fout) = beslisser
        .post("/api/backoffice/besluiten", after_unknown)
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{fout}");

    // The decider of the executor decides.
    let (status, besluit) = beslisser.post("/api/backoffice/besluiten", decision).await;
    assert_eq!(status, StatusCode::OK, "{besluit}");
}

#[tokio::test]
async fn the_forms_name_no_record_the_caller_may_not_see() {
    let app = server().await;
    let aanvraag = anna_applies(&app).await;
    let id = aanvraag["id"].as_str().unwrap();
    let own = |forms: &Value| forms["eigen_velden"].get(id).is_some();
    let (_, forms) = citizen(&app, "anna", ANNA)
        .await
        .get("/api/formulier")
        .await;
    assert!(own(&forms), "{forms}");
    let (_, forms) = citizen(&app, "bram", BRAM)
        .await
        .get("/api/formulier")
        .await;
    assert!(!own(&forms), "{forms}");
    assert!(!forms.to_string().contains(id), "{forms}");
    // An employee sees the executor's records.
    let (_, forms) = employee(&app, "gemeente-3", "regelhet-lezer")
        .await
        .get("/api/formulier")
        .await;
    assert!(own(&forms), "{forms}");
}

#[tokio::test]
async fn a_retry_under_the_same_key_answers_the_same_and_records_nothing() {
    let app = server().await;
    let anna = citizen(&app, "anna", ANNA).await;
    let submit = |key: Option<&'static str>| {
        anna.call(Method::POST, "/api/indieningen", Some(application()), key)
    };
    let first = submit(Some("k-1")).await;
    assert_eq!(first.0, StatusCode::OK, "{}", first.1);
    let again = submit(Some("k-1")).await;
    assert_eq!(again, first);
    assert_eq!(head(&app).await, 1);
    // The same key from another account is refused, not answered with
    // Anna's application.
    let (status, fout) = citizen(&app, "bram", BRAM)
        .await
        .call(
            Method::POST,
            "/api/indieningen",
            Some(application()),
            Some("k-1"),
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT, "{fout}");
    assert!(!fout.to_string().contains(ANNA), "{fout}");
    // Without a key, every request counts.
    for _ in 0..2 {
        assert_eq!(submit(None).await.0, StatusCode::OK);
    }
    assert_eq!(head(&app).await, 3);
    assert_eq!(submit(Some("met spatie")).await.0, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn an_unknown_cell_is_not_found() {
    let app = server().await;
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (status, _) = lezer.get("/api/backoffice/cellen/elders/kroniek").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_account_form_of_the_test_login_takes_no_bsn_outside_the_test_range() {
    let app = server().await;
    // 123456782 passes the eleven test but is no BSN of the test range.
    let body =
        json!({ "sub": "x", "rollen": ["regelhet-burger"], "claims": { "bsn": "123456782" } });
    let (status, fout) = anonymous(&app).post("/auth/testlogin", body).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{fout}");
    assert!(fout.to_string().contains("testreeks"), "{fout}");
    // A BSN of the test range still logs in through the account form.
    let body = json!({ "sub": "x", "rollen": ["regelhet-burger"], "claims": { "bsn": ANNA } });
    assert_eq!(
        anonymous(&app).post("/auth/testlogin", body).await.0,
        StatusCode::OK
    );
}

#[tokio::test]
async fn the_test_login_cookie_is_secure_behind_an_https_base_url() {
    let cookie = |app: Router| async move {
        let body = json!({ "sub": "admin-1", "rollen": ["regelhet-admin"] });
        let request = Request::post("/auth/testlogin")
            .header("content-type", "application/json")
            .body(Body::from(body.to_string()))
            .unwrap();
        let response = app.oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        response.headers()[header::SET_COOKIE]
            .to_str()
            .unwrap()
            .to_owned()
    };
    // On a developer's machine over plain HTTP the cookie must work.
    assert!(!cookie(server().await).await.contains("Secure"));
    let mut c = config();
    c.https = true;
    assert!(cookie(build(&c).await).await.contains("Secure"));
}

#[tokio::test]
async fn me_says_what_the_account_may_do_and_nothing_of_other_cells() {
    let app = server().await;
    let (status, ik) = citizen(&app, "anna", ANNA).await.get("/api/ik").await;
    assert_eq!(status, StatusCode::OK, "{ik}");
    assert_eq!(ik["burger"], json!(true));
    assert_eq!(ik["identiteit"], json!(ANNA));
    assert_eq!(ik["niveau"], Value::Null);
    assert_eq!(ik["cellen"], json!([]));
    assert_eq!(ik["klok_zetten"], json!(false));

    let (status, ik) = employee(&app, "gemeente-2", "regelhet-beslisser")
        .await
        .get("/api/ik")
        .await;
    assert_eq!(status, StatusCode::OK, "{ik}");
    assert_eq!(ik["burger"], json!(false));
    assert_eq!(ik["identiteit"], Value::Null);
    assert_eq!(ik["niveau"], json!("beslisser"));
    // The executor only: nobody works for an external party here.
    assert_eq!(
        ik["cellen"],
        // `gegevens_beheren` is #2051's own.
        json!([{ "cel": GEMEENTE, "cel_naam": "Fictieve gemeente", "lezen": true,
                 "behandelen": true, "beslissen": true, "gegevens_beheren": false }])
    );

    let (_, ik) = admin(&app).await.get("/api/ik").await;
    assert_eq!(ik["klok_zetten"], json!(true));

    // A role of the old cell model alone is no role of this server.
    let cell_only = login(
        &app,
        "x",
        &["regelhet-cel-fictieve_keuringsdienst"],
        json!({}),
    )
    .await;
    assert_eq!(cell_only.get("/api/ik").await.0, StatusCode::FORBIDDEN);
    // A handler handles and does not decide; a reader does neither.
    let (status, ik) = employee(&app, "y", "regelhet-behandelaar")
        .await
        .get("/api/ik")
        .await;
    assert_eq!(status, StatusCode::OK, "{ik}");
    assert_eq!(ik["niveau"], json!("behandelaar"));
    assert_eq!(ik["cellen"][0]["behandelen"], json!(true));
    assert_eq!(ik["cellen"][0]["beslissen"], json!(false));
    let (_, ik) = employee(&app, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/ik")
        .await;
    assert_eq!(ik["cellen"][0]["behandelen"], json!(false));
    assert_eq!(ik["cellen"][0]["beslissen"], json!(false));
}

#[tokio::test]
async fn the_test_personas_follow_from_the_case() {
    let app = server().await;
    let (status, personas) = anonymous(&app).get("/auth/testpersonen").await;
    assert_eq!(status, StatusCode::OK, "{personas}");
    let personas = personas.as_array().unwrap();
    let citizens: Vec<&Value> = personas.iter().filter(|p| p["soort"] == "burger").collect();
    assert_eq!(citizens.len(), 2);
    assert_eq!(citizens[0]["claims"], json!({ "bsn": ANNA }));
    // Each citizen has a made-up name beside the number.
    let names: Vec<&Value> = citizens.iter().map(|p| &p["naam"]).collect();
    assert_eq!(names, [&json!("Anna Voorbeeld"), &json!("Bram Proef")]);
    // A handler and a decider of the executor and one admin; each holds a
    // step of the ladder and nothing else.
    let staff: Vec<&Value> = personas
        .iter()
        .filter(|p| p["soort"] == "medewerker")
        .collect();
    assert_eq!(staff.len(), 2);
    assert!(staff.iter().all(|p| p["cel"] == GEMEENTE), "{staff:?}");
    let handler = staff.iter().find(|p| p["niveau"] == "behandelaar").unwrap();
    assert_eq!(handler["rollen"], json!(["regelhet-behandelaar"]));
    let decider = staff.iter().find(|p| p["niveau"] == "beslisser").unwrap();
    assert_eq!(decider["rollen"], json!(["regelhet-beslisser"]));
    let admin = personas.iter().find(|p| p["soort"] == "beheerder").unwrap();
    assert_eq!(admin["rollen"], json!(["regelhet-admin"]));
    // Each persona logs in as the test login takes it.
    for p in personas {
        let body = json!({ "sub": p["sub"], "rollen": p["rollen"], "claims": p.get("claims").cloned().unwrap_or(json!({})) });
        let (status, _) = anonymous(&app).post("/auth/testlogin", body).await;
        assert_eq!(status, StatusCode::OK, "{p}");
    }
}

#[tokio::test]
async fn the_application_form_shows_where_each_field_comes_from_and_its_value() {
    let app = server().await;
    let anna = digid(&app, ANNA, "Anna Voorbeeld").await;
    let (status, vormen) = anna.get("/api/formulier").await;
    assert_eq!(status, StatusCode::OK, "{vormen}");
    let systeem = &vormen["indieningen"][AANVRAAG]["systeem"];
    assert_eq!(
        systeem["bsn_aanvrager"],
        json!({ "soort": "inloggen", "waarde": ANNA }),
        "{systeem}"
    );
    assert_eq!(
        systeem["naam_aanvrager"],
        json!({ "soort": "inloggen", "inlog": "naam", "waarde": "Anna Voorbeeld" }),
        "{systeem}"
    );
    // The citizen fills in what the system does not.
    for veld in ["adres_aanvrager", "woont_in_gemeente"] {
        assert!(systeem.get(veld).is_none(), "{veld}: {systeem}");
    }
    assert_eq!(
        vormen["teksten"]["adres_aanvrager"]["label"],
        json!("Adres")
    );
    // An employee sees how the form fills, not a citizen's values.
    let lezer = employee(&app, "lezer-1", "regelhet-lezer").await;
    let (_, vormen) = lezer.get("/api/formulier").await;
    assert_eq!(
        vormen["indieningen"][AANVRAAG]["systeem"]["bsn_aanvrager"],
        json!({ "soort": "inloggen" })
    );
}

/// The server fills what the UI spec has the system fill and refuses a
/// request that sends such a field.
#[tokio::test]
async fn the_server_fills_the_system_fields_and_refuses_them_from_a_request() {
    let app = server().await;
    let anna = digid(&app, ANNA, "Anna Voorbeeld").await;
    let mut body = application();
    body["velden"]["naam_aanvrager"] = json!("Iemand Anders");
    let (status, fout) = anna.post("/api/indieningen", body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}");
    assert!(
        fout["fout"]
            .as_str()
            .unwrap()
            .contains("filled by the system"),
        "{fout}"
    );
    // Who submits is the server's to say, not the request's.
    let mut body = application();
    body["indiener"] = json!({ "inlog": {}, "inlogmiddel": "DigiD" });
    let (status, fout) = anna.post("/api/indieningen", body).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}");
    assert_eq!(head(&app).await, 0);

    let (status, aanvraag) = anna.post("/api/indieningen", application()).await;
    assert_eq!(status, StatusCode::OK, "{aanvraag}");
    assert_eq!(aanvraag["fields"]["bsn_aanvrager"], json!(ANNA));
    assert_eq!(
        aanvraag["fields"]["naam_aanvrager"],
        json!("Anna Voorbeeld")
    );
}

/// The preview of the form says what the rule of a check gives on what the
/// form holds now, and records nothing.
#[tokio::test]
async fn the_form_preview_computes_the_checks_and_records_nothing() {
    let app = server().await;
    let anna = digid(&app, ANNA, "Anna Voorbeeld").await;
    let (status, preview) = anna
        .post(
            "/api/formulier/systeem",
            json!({ "artikel": AANVRAAG, "velden": {} }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{preview}");
    assert_eq!(
        preview["controles"]["adres_aanvrager"]["waarde"],
        json!(false),
        "{preview}"
    );
    assert_eq!(head(&app).await, 0);
}

#[tokio::test]
async fn the_frontend_is_served_beside_the_api_and_a_wrong_api_path_stays_a_404() {
    // Removed when the test ends, also when it fails.
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().to_path_buf();
    // One build per surface, in a directory of its name; test mode serves
    // both sides, so the combined build.
    let all = dir.join("all");
    std::fs::create_dir_all(all.join("assets")).unwrap();
    std::fs::write(all.join("index.html"), "<!doctype html><title>app</title>").unwrap();
    std::fs::write(all.join("assets/app.js"), "console.log(1)").unwrap();
    std::fs::create_dir_all(dir.join("burger")).unwrap();
    std::fs::write(dir.join("burger/index.html"), "<title>burger</title>").unwrap();
    let mut c = config();
    c.frontend = dir.clone();
    let app = build(&c).await;
    let body = |path: &'static str| {
        let app = app.clone();
        async move {
            let response = app
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
                .await
                .unwrap();
            let status = response.status();
            let bytes = response.into_body().collect().await.unwrap().to_bytes();
            (status, String::from_utf8_lossy(&bytes).into_owned())
        }
    };
    let (status, page) = body("/").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("<title>app</title>"));
    // A deep link opens the app.
    let (status, page) = body("/backoffice/werkvoorraad").await;
    assert_eq!(status, StatusCode::OK);
    assert!(page.contains("<title>app</title>"));
    assert_eq!(body("/assets/app.js").await.1, "console.log(1)");
    // The page is checked on every load, so a browser never keeps a page
    // that names scripts a new build removed; such a script is a 404, not
    // the page in its place.
    let response = app
        .clone()
        .oneshot(Request::get("/burger").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(
        response.headers().get(header::CACHE_CONTROL).unwrap(),
        "no-cache"
    );
    assert_eq!(body("/assets/weg-a1b2c3.js").await.0, StatusCode::NOT_FOUND);
    let (status, fout) = body("/api/bestaat-niet").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(fout.contains("fout"), "{fout}");
    assert_eq!(body("/auth/bestaat-niet").await.0, StatusCode::NOT_FOUND);

    // An instance for citizens serves the citizens' build, and a path of
    // the back office is a 404 of the API there, not a page.
    c.surface = regelrecht_regelhet::surface::Surface::Citizen;
    let citizens = build(&c).await;
    let response = citizens
        .clone()
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    assert!(String::from_utf8_lossy(&bytes).contains("<title>burger</title>"));
    let response = citizens
        .oneshot(
            Request::get(format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
