//! The tests of the surfaces on this branch's Wilgendaal case, for what main's
//! tests on the fictional fixture (`surfaces.rs`) do not reach
//! yet: the parts of #2051 that have not landed on main.
//!
//! Citizens and employees each on an instance of their own: which routes
//! each surface registers, which roles and sessions it admits, which test
//! accounts it offers, and that two instances on one database run one
//! process, with one chronicle and one clock.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "wilgendaal/mod.rs"]
mod common;

use std::collections::BTreeSet;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use regelrecht_regelhet::app;
use regelrecht_regelhet::config::{Config, Fsc4bChoice, Mode, StoreChoice};
use regelrecht_regelhet::login::Login;
use regelrecht_regelhet::surface::Surface;
use regelrecht_regelhet::vlam::VlamConfig;
use regelrecht_shared::postgres::test_utils::TestDatabase;
use serde_json::json;

/// Which group a route belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Group {
    /// Both surfaces: health, the login, the case, the forms, the clock, `ik`.
    Shared,
    /// The citizen's own routes, and FSC voor Burgers.
    Citizen,
    /// The back office.
    Backoffice,
}

/// Every route of the server, with its group, by hand: a route added to the
/// API belongs here too. `every_back_office_route_of_the_api_is_in_the_table`
/// holds that for the back office, the group that must never reach the
/// instance for citizens.
const ROUTES: &[(Group, &str, &str)] = &[
    (Group::Shared, "GET", "/health"),
    (Group::Shared, "GET", "/auth/status"),
    (Group::Shared, "GET", "/auth/testpersonen"),
    (Group::Shared, "POST", "/auth/testlogin"),
    (Group::Shared, "GET", "/auth/logout"),
    (Group::Shared, "GET", "/api/casus"),
    (Group::Shared, "GET", "/api/formulier"),
    (Group::Shared, "GET", "/api/klok"),
    (Group::Shared, "GET", "/api/ik"),
    (Group::Citizen, "GET", "/api/dossier"),
    (Group::Citizen, "GET", "/api/dossier/waarom/x"),
    (Group::Citizen, "GET", "/api/dossier/tijdlijn/x"),
    (Group::Citizen, "GET", "/api/dossier/uitkomsten/x"),
    (Group::Citizen, "POST", "/api/indieningen"),
    (Group::Citizen, "POST", "/api/formulier/systeem"),
    (Group::Citizen, "GET", "/fsc4b/discovery"),
    (Group::Citizen, "POST", "/fsc4b/session/v1/challenge"),
    (Group::Citizen, "POST", "/fsc4b/burger/v1/indieningen"),
    (
        Group::Backoffice,
        "GET",
        "/api/backoffice/cellen/gemeente_wilgendaal/kroniek",
    ),
    (Group::Backoffice, "GET", "/api/backoffice/werkvoorraad"),
    (Group::Backoffice, "GET", "/api/backoffice/waarom/x"),
    (Group::Backoffice, "GET", "/api/backoffice/tijdlijn/x"),
    (Group::Backoffice, "GET", "/api/backoffice/uitkomsten/x"),
    (Group::Backoffice, "GET", "/api/backoffice/tabellen/x"),
    (Group::Backoffice, "POST", "/api/backoffice/voorvertoning"),
    (Group::Backoffice, "GET", "/api/backoffice/verzoeken"),
    (Group::Backoffice, "POST", "/api/backoffice/vastleggingen"),
    (Group::Backoffice, "GET", "/api/backoffice/vervolg"),
    (Group::Backoffice, "POST", "/api/backoffice/toezendingen"),
    (Group::Backoffice, "POST", "/api/backoffice/besluiten"),
    (Group::Backoffice, "PUT", "/api/backoffice/klok"),
    (
        Group::Backoffice,
        "POST",
        "/api/backoffice/testomgeving/leegmaken",
    ),
    (
        Group::Backoffice,
        "POST",
        "/api/backoffice/concepttoelichting",
    ),
    (Group::Backoffice, "GET", "/api/backoffice/notities"),
    (Group::Backoffice, "POST", "/api/backoffice/notities"),
    (Group::Backoffice, "POST", "/api/backoffice/indieningen"),
    (Group::Backoffice, "GET", "/api/backoffice/gegevens"),
    (
        Group::Backoffice,
        "POST",
        "/api/backoffice/gegevens/afgeleid",
    ),
    (Group::Backoffice, "GET", "/api/backoffice/beheer/partijen"),
    (
        Group::Backoffice,
        "POST",
        "/api/backoffice/beheer/vastleggingen",
    ),
    (
        Group::Backoffice,
        "POST",
        "/api/backoffice/beheer/voorvertoning",
    ),
    (
        Group::Backoffice,
        "POST",
        "/api/backoffice/beheer/besluiten",
    ),
    (
        Group::Backoffice,
        "POST",
        "/api/backoffice/beheer/toezendingen",
    ),
];

/// A server in test mode on `surface`, with FSC voor Burgers on the demo
/// Stelsel where the surface serves citizens, Vlam configured, and a UI spec
/// that keeps notes, takes applications on paper and gives the role
/// `gegevensbeheerder` data to keep, so their routes are in the table too.
/// Nothing here calls Vlam.
async fn on(surface: Surface) -> Router {
    let mut c = config_on(Mode::Test, surface);
    // The server reads the case when it starts; the copy stays for the
    // test's run.
    let dir = Box::leak(Box::new(tempfile::tempdir().unwrap()));
    c.manifest = case_with_element(
        dir.path(),
        "{id: BEHANDELING, notes: true, paper_intake: true}\n  \
         - {id: REGISTER, role: gegevensbeheerder, \
         table: {rows: {fact: 'beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#12#verzoek_tot_aanvulling_verzonden'}}, \
         edit: {latest_per: [aanvraag]}}",
    );
    c.vlam = Some(VlamConfig {
        base_url: "http://vlam.invalid/v1".into(),
        api_key: "not-a-key".into(),
        model: "test-model".into(),
    });
    if surface.serves_citizens() {
        c.fsc4b = Fsc4bChoice::Demo {
            public_url: "http://localhost:7199".into(),
        };
    }
    app::build_with(&c, Login::TestLogin).await.unwrap()
}

#[test]
fn every_back_office_route_of_the_api_is_in_the_table() {
    // The router in api.rs names each route once, as a string literal, on
    // the line of `.route(` or, once rustfmt wraps the call, on the next.
    let api = include_str!("../src/api.rs");
    let declared: BTreeSet<&str> = api
        .split(".route(")
        .skip(1)
        .filter_map(|rest| rest.trim_start().strip_prefix('"'))
        .filter_map(|rest| rest.split('"').next())
        .filter(|path| path.starts_with("/api/backoffice/"))
        .collect();
    assert!(declared.len() >= 7, "{declared:?}");
    // The table names a path with its parameters filled in.
    let fill = |path: &str| {
        path.replace("{cel}", "gemeente_wilgendaal")
            .replace("{id}", "x")
    };
    let table: BTreeSet<String> = ROUTES
        .iter()
        .filter(|(group, _, _)| *group == Group::Backoffice)
        .map(|(_, _, path)| (*path).to_string())
        .collect();
    for path in declared {
        assert!(table.contains(&fill(path)), "{path} is not in ROUTES");
    }
}

#[tokio::test]
async fn a_route_of_the_other_side_is_a_404_also_with_a_session() {
    // On the instance for citizens even an account that carries every
    // role finds no route of the back office: not refused, not there.
    let citizens = on(Surface::Citizen).await;
    let everything = login(
        &citizens,
        "alles-1",
        &["regelhet-burger", "regelhet-admin"],
        json!({ "bsn": ANNA }),
    )
    .await;
    let (status, _) = everything
        .call(
            Method::PUT,
            "/api/backoffice/klok",
            Some(json!({ "datum": "2026-11-01" })),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = everything
        .get("/api/backoffice/cellen/gemeente_wilgendaal/kroniek")
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let backoffice = on(Surface::Backoffice).await;
    let admin = admin(&backoffice).await;
    let (status, _) = admin.post("/api/indieningen", application()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(admin.get("/api/dossier").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn emptied_on_the_back_office_the_citizens_instance_shows_it_at_once() {
    let database = TestDatabase::create().await;
    let (c, b) = pair(database.url());
    let citizens = app::build_with(&c, Login::TestLogin).await.unwrap();
    let backoffice = app::build_with(&b, Login::TestLogin).await.unwrap();
    let anna = citizen(&citizens, "anna", ANNA).await;
    let admin = admin(&backoffice).await;
    let (status, _) = anna.post("/api/indieningen", application()).await;
    assert_eq!(status, StatusCode::OK);
    set_clock(&backoffice, "2026-12-01").await;
    assert_eq!(anna.get("/api/klok").await.1["datum"], json!("2026-12-01"));
    let (status, klok) = admin
        .post("/api/backoffice/testomgeving/leegmaken", json!({}))
        .await;
    assert_eq!(status, StatusCode::OK, "{klok}");
    // The other instance, not restarted, reads the empty chronicles and the
    // clock on the case's start from the shared database.
    let (status, dossier) = anna.get("/api/dossier").await;
    assert_eq!(status, StatusCode::OK, "{dossier}");
    assert_eq!(dossier["grammen"], json!([]));
    assert_eq!(anna.get("/api/klok").await.1["datum"], json!("2026-10-13"));
}

/// Two configurations in test mode on the database at `url`: the instance
/// for citizens and the one for the back office, as two deployments run.
fn pair(url: &str) -> (Config, Config) {
    let store = StoreChoice::postgres(url);
    let mut citizens = config_on(Mode::Test, Surface::Citizen);
    citizens.store = store.clone();
    let mut backoffice = config_on(Mode::Test, Surface::Backoffice);
    backoffice.store = store;
    (citizens, backoffice)
}

/// The session cookie of `who`, under the name `name`.
fn cookie_as(who: &As<'_>, name: &str) -> String {
    let cookie = who.cookie.as_deref().unwrap();
    let (_, value) = cookie.split_once('=').unwrap();
    format!("{name}={value}")
}

#[tokio::test]
async fn a_session_of_one_side_is_no_session_on_the_other() {
    let database = TestDatabase::create().await;
    let (c, b) = pair(database.url());
    let citizens = app::build_with(&c, Login::TestLogin).await.unwrap();
    let backoffice = app::build_with(&b, Login::TestLogin).await.unwrap();

    let admin = admin(&backoffice).await;
    assert!(
        admin
            .cookie
            .as_deref()
            .unwrap()
            .starts_with("regelhet_backoffice_session=")
    );
    let anna = citizen(&citizens, "anna", ANNA).await;
    assert!(
        anna.cookie
            .as_deref()
            .unwrap()
            .starts_with("regelhet_burger_session=")
    );
    // Both sessions are in `wetsproces.sessions`; each is valid on its own
    // instance only, also under the other's cookie name.
    let stolen = As {
        app: &citizens,
        cookie: Some(cookie_as(&admin, "regelhet_burger_session")),
    };
    assert_eq!(stolen.get("/api/klok").await.0, StatusCode::UNAUTHORIZED);
    let stolen = As {
        app: &backoffice,
        cookie: Some(cookie_as(&anna, "regelhet_backoffice_session")),
    };
    assert_eq!(stolen.get("/api/klok").await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(admin.get("/api/klok").await.0, StatusCode::OK);
    assert_eq!(anna.get("/api/klok").await.0, StatusCode::OK);
}

#[tokio::test]
async fn a_submission_on_the_citizens_instance_is_decided_on_the_back_office() {
    let database = TestDatabase::create().await;
    let (c, b) = pair(database.url());
    let citizens = app::build_with(&c, Login::TestLogin).await.unwrap();
    let backoffice = app::build_with(&b, Login::TestLogin).await.unwrap();
    let anna = citizen(&citizens, "anna", ANNA).await;
    let admin = admin(&backoffice).await;
    let set_clock = |day: &'static str| {
        let admin = &admin;
        async move {
            let (status, klok) = admin
                .call(
                    Method::PUT,
                    "/api/backoffice/klok",
                    Some(json!({ "datum": day })),
                    None,
                )
                .await;
            assert_eq!(status, StatusCode::OK, "{klok}");
        }
    };

    // Anna applies on her own instance.
    let (status, aanvraag) = anna.post("/api/indieningen", application()).await;
    assert_eq!(status, StatusCode::OK, "{aanvraag}");
    assert_eq!(aanvraag["recorded_on"], json!("2026-10-13"));
    let op = aanvraag["id"].as_str().unwrap().to_string();

    // The back office sees it in the municipality's chronicle.
    let reader = employee(&backoffice, "lezer-1", "regelhet-lezer").await;
    let (status, kroniek) = reader
        .get(&format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"))
        .await;
    assert_eq!(status, StatusCode::OK, "{kroniek}");
    assert!(
        kroniek["grammen"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["id"] == json!(op)),
        "{kroniek}"
    );

    // The admin moves the clock on the back office; the citizens' instance
    // tells the same day, because the day lives in the shared store.
    set_clock("2026-10-16").await;
    assert_eq!(anna.get("/api/klok").await.1["datum"], json!("2026-10-16"));
    // The GGD's advice comes in through the admin panel, from the request
    // the application brought about.
    let advies = ggd_advises(&backoffice, ANNA).await;
    assert_eq!(advies["recorded_on"], json!("2026-10-16"));
    // The store keeps beside both records of that step, the GGD's and the
    // municipality's receipt, that the admin's account entered it through
    // the panel; beside the application, Anna's own login; and beside the
    // request and its receipt at the GGD, the article of the municipality's
    // policy that made them.
    const POLICY: &str = "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#9";
    let pool = sqlx::PgPool::connect(database.url()).await.unwrap();
    // Sorted on both sides: records of different steps can share a moment
    // closely enough that the order of `recorded_at` is not theirs.
    let mut rows: Vec<(String, Option<String>, Option<String>)> =
        sqlx::query_as("SELECT cell, recorded_by, recorded_via FROM wetsproces.grams")
            .fetch_all(&pool)
            .await
            .unwrap();
    rows.sort();
    let admin_sub = "admin-1".to_string();
    let mut expected = vec![
        (
            GEMEENTE.to_string(),
            Some("anna".to_string()),
            Some("testlogin".to_string()),
        ),
        (
            GEMEENTE.to_string(),
            Some(POLICY.to_string()),
            Some("beleid".to_string()),
        ),
        (
            GGD.to_string(),
            Some(POLICY.to_string()),
            Some("beleid".to_string()),
        ),
        (
            GEMEENTE.to_string(),
            Some(admin_sub.clone()),
            Some("beheerpaneel".to_string()),
        ),
        (
            GGD.to_string(),
            Some(admin_sub),
            Some("beheerpaneel".to_string()),
        ),
    ];
    expected.sort();
    assert_eq!(rows, expected);

    set_clock("2026-10-20").await;
    let decider = employee(&backoffice, "gemeente-1", "regelhet-beslisser").await;
    let (status, besluit) = decider
        .post(
            "/api/backoffice/besluiten",
            json!({ "op": op, "bevindingen": findings() }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{besluit}");
    let besluit_id = besluit["besluit"]["id"].as_str().unwrap().to_string();
    assert_eq!(besluit["besluit"]["recorded_on"], json!("2026-10-20"));

    // Anna sees the decision in her dossier on her own instance, and why.
    let (status, dossier) = anna.get("/api/dossier").await;
    assert_eq!(status, StatusCode::OK, "{dossier}");
    assert!(
        dossier["grammen"]
            .as_array()
            .unwrap()
            .iter()
            .any(|g| g["id"] == json!(besluit_id)),
        "{dossier}"
    );
    let (status, waarom) = anna.get(&format!("/api/dossier/waarom/{besluit_id}")).await;
    assert_eq!(status, StatusCode::OK, "{waarom}");
    assert!(waarom.is_object(), "{waarom}");
}
