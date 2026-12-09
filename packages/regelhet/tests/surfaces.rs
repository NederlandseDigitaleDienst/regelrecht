//! Citizens and employees each on an instance of their own: which routes
//! each surface registers, which roles and sessions it admits, and which
//! test accounts it offers.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::collections::BTreeSet;

use axum::Router;
use axum::http::{Method, StatusCode};
use common::*;
use regelrecht_regelhet::surface::Surface;
use serde_json::{Value, json};

/// Which group a route belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Group {
    /// Both surfaces: health, the login, the case, the forms, the clock, `ik`.
    Shared,
    /// The citizen's own routes.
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
    (Group::Citizen, "GET", "/auth/simulatie"),
    (Group::Citizen, "GET", "/api/dossier"),
    (Group::Citizen, "GET", "/api/dossier/waarom/x"),
    (Group::Citizen, "GET", "/api/dossier/uitkomsten/x"),
    (Group::Citizen, "GET", "/api/dossier/tijdlijn/x"),
    (Group::Citizen, "POST", "/api/indieningen"),
    (Group::Citizen, "POST", "/api/formulier/systeem"),
    (
        Group::Backoffice,
        "GET",
        "/api/backoffice/cellen/fictieve_gemeente/kroniek",
    ),
    (Group::Backoffice, "GET", "/api/backoffice/werkvoorraad"),
    (Group::Backoffice, "GET", "/api/backoffice/open-werk"),
    (Group::Backoffice, "GET", "/api/backoffice/waarom/x"),
    (Group::Backoffice, "GET", "/api/backoffice/uitkomsten/x"),
    (Group::Backoffice, "GET", "/api/backoffice/tabellen/x"),
    (Group::Backoffice, "GET", "/api/backoffice/tijdlijn/x"),
    (Group::Backoffice, "POST", "/api/backoffice/voorvertoning"),
    (Group::Backoffice, "POST", "/api/backoffice/vastleggingen"),
    (Group::Backoffice, "POST", "/api/backoffice/toezendingen"),
    (Group::Backoffice, "POST", "/api/backoffice/besluiten"),
    (Group::Backoffice, "PUT", "/api/backoffice/klok"),
    (
        Group::Backoffice,
        "POST",
        "/api/backoffice/testomgeving/leegmaken",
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

/// Whether `surface` registers the routes of `group`.
fn registers(surface: Surface, group: Group) -> bool {
    match group {
        Group::Shared => true,
        Group::Citizen => surface.serves_citizens(),
        Group::Backoffice => surface.serves_employees(),
    }
}

/// A server on `surface`, on the fixture.
async fn on(surface: Surface) -> Router {
    build(&config_on(surface)).await
}

#[tokio::test]
async fn each_surface_registers_its_own_routes_and_no_route_of_the_other_side() {
    for surface in Surface::ALL {
        let app = on(surface).await;
        let nobody = anonymous(&app);
        for (group, method, path) in ROUTES {
            let method: Method = method.parse().unwrap();
            let (status, _) = nobody.call(method, path, None, None).await;
            if registers(surface, *group) {
                assert_ne!(status, StatusCode::NOT_FOUND, "{surface}: {path}");
            } else {
                assert_eq!(status, StatusCode::NOT_FOUND, "{surface}: {path}");
            }
        }
    }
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
    assert!(declared.len() >= 4, "{declared:?}");
    // The table names a path with its parameters filled in.
    let fill = |path: &str| path.replace("{cel}", GEMEENTE).replace("{id}", "x");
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
        .get(&format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"))
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    let backoffice = on(Surface::Backoffice).await;
    let admin = admin(&backoffice).await;
    let (status, _) = admin.post("/api/indieningen", application()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(admin.get("/api/dossier").await.0, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_citizens_instance_never_gives_a_session_an_employees_role() {
    let citizens = on(Surface::Citizen).await;
    let both = login(
        &citizens,
        "beide-1",
        &["regelhet-burger", "regelhet-beslisser"],
        json!({ "bsn": ANNA }),
    )
    .await;
    let (status, ik) = both.get("/api/ik").await;
    assert_eq!(status, StatusCode::OK, "{ik}");
    assert_eq!(ik["burger"], json!(true));
    assert_eq!(ik["niveau"], Value::Null);
    assert_eq!(ik["cellen"], json!([]));
    assert_eq!(ik["klok_zetten"], json!(false));
    // An employee's account is nobody here.
    let employee = employee(&citizens, "lezer-1", "regelhet-lezer").await;
    assert_eq!(employee.get("/api/ik").await.0, StatusCode::FORBIDDEN);
    assert_eq!(employee.get("/api/casus").await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn the_back_office_refuses_a_session_with_only_the_citizens_role() {
    let backoffice = on(Surface::Backoffice).await;
    let anna = citizen(&backoffice, "anna", ANNA).await;
    for path in ["/api/ik", "/api/casus", "/api/formulier", "/api/klok"] {
        assert_eq!(anna.get(path).await.0, StatusCode::FORBIDDEN, "{path}");
    }
    // An account with both is an employee here, and no citizen.
    let both = login(
        &backoffice,
        "beide-1",
        &["regelhet-burger", "regelhet-lezer"],
        json!({ "bsn": ANNA }),
    )
    .await;
    let (status, ik) = both.get("/api/ik").await;
    assert_eq!(status, StatusCode::OK, "{ik}");
    assert_eq!(ik["burger"], json!(false));
    assert_eq!(ik["identiteit"], Value::Null);
    assert_eq!(ik["niveau"], json!("lezer"));
}

#[tokio::test]
async fn the_test_login_offers_each_side_its_own_accounts() {
    let kinds = |app: Router| async move {
        let (status, personas) = anonymous(&app).get("/auth/testpersonen").await;
        assert_eq!(status, StatusCode::OK, "{personas}");
        personas
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["soort"].as_str().unwrap().to_string())
            .collect::<BTreeSet<String>>()
    };
    let set = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<BTreeSet<_>>();
    assert_eq!(kinds(on(Surface::Citizen).await).await, set(&["burger"]));
    assert_eq!(
        kinds(on(Surface::Backoffice).await).await,
        set(&["medewerker", "beheerder"])
    );
    assert_eq!(
        kinds(on(Surface::All).await).await,
        set(&["burger", "medewerker", "beheerder"])
    );
}

#[tokio::test]
async fn the_simulated_digid_logs_in_a_citizen_by_number_and_name() {
    for surface in [Surface::Citizen, Surface::All] {
        let app = on(surface).await;
        let bram = digid(&app, BRAM, "Bram Proef").await;
        let (status, ik) = bram.get("/api/ik").await;
        assert_eq!(status, StatusCode::OK, "{surface}: {ik}");
        assert_eq!(ik["burger"], json!(true));
        assert_eq!(ik["identiteit"], json!(BRAM));
        assert_eq!(ik["naam"], json!("Bram Proef"));
        assert_eq!(ik["niveau"], Value::Null);
        assert_eq!(ik["cellen"], json!([]));
        assert_eq!(bram.get("/api/dossier").await.0, StatusCode::OK);
    }
}

#[tokio::test]
async fn the_simulated_digid_gives_no_role_but_the_citizens() {
    for surface in [Surface::Citizen, Surface::All] {
        let app = on(surface).await;
        // Roles or claims beside a number and a name fit no shape of the login.
        for extra in [
            json!({ "rollen": ["regelhet-admin"] }),
            json!({ "claims": { "bsn": ANNA } }),
            json!({ "sub": "beheerder" }),
        ] {
            let mut body = json!({ "bsn": BRAM, "naam": "Bram Proef" });
            body.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            let (status, _) = anonymous(&app).post("/auth/testlogin", body.clone()).await;
            assert!(status.is_client_error(), "{surface}: {body} gave {status}");
        }
    }
    // The back office serves no citizens and takes no DigiD login.
    let backoffice = on(Surface::Backoffice).await;
    let (status, _) = anonymous(&backoffice)
        .post(
            "/auth/testlogin",
            json!({ "bsn": BRAM, "naam": "Bram Proef" }),
        )
        .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn logging_out_of_the_test_login_ends_the_session_and_goes_to_the_start() {
    for surface in [Surface::Citizen, Surface::Backoffice, Surface::All] {
        let app = on(surface).await;
        let who = if surface.serves_citizens() {
            digid(&app, ANNA, "Anna Voorbeeld").await
        } else {
            employee(&app, "lezer-1", "regelhet-lezer").await
        };
        assert_eq!(who.get("/api/ik").await.0, StatusCode::OK, "{surface}");
        let request = axum::http::Request::get("/auth/logout")
            .header("cookie", who.cookie.as_deref().unwrap())
            .body(axum::body::Body::empty())
            .unwrap();
        let response = tower::ServiceExt::oneshot(app.clone(), request)
            .await
            .unwrap();
        assert!(response.status().is_redirection(), "{surface}");
        // To the start of this origin, not to `//`, which a browser reads as a host.
        assert_eq!(response.headers()["location"], "/", "{surface}");
        assert_eq!(
            who.get("/api/ik").await.0,
            StatusCode::UNAUTHORIZED,
            "{surface}"
        );
    }
}

#[tokio::test]
async fn the_simulated_digid_refuses_a_number_it_cannot_take() {
    let app = on(Surface::Citizen).await;
    for (bsn, naam, says) in [
        ("12345", "Bram Proef", "negen cijfers"),
        ("999990033", "Bram Proef", "elfproef"),
        ("123456782", "Bram Proef", "testreeks"),
        (BRAM, "   ", "naam"),
        (BRAM, "Bram\nProef", "letters"),
    ] {
        let (status, fout) = anonymous(&app)
            .post("/auth/testlogin", json!({ "bsn": bsn, "naam": naam }))
            .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{bsn}: {fout}");
        assert!(
            fout["fout"].as_str().unwrap().contains(says),
            "{bsn}: {fout}"
        );
    }
}
