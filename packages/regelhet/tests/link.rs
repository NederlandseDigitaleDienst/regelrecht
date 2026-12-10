//! Two servers of one case, each running one cell and linked with the other
//! (RFC-062, `crate::link`): the municipality on one, the inspection service
//! on the other, each with its own store in memory and its own key, made
//! here. The questions between them go over the loopback, signed.
//!
//! The decision two linked servers take is the decision one server takes
//! that runs both cells, with the same explanation; a server whose peer does
//! not answer records nothing; and a question that does not verify, or that
//! the asked cell has no ground for, is refused without an answer.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use common::*;
use http_body_util::BodyExt;
use regelrecht_regelhet::config::Config;
use regelrecht_regelhet::link::jose::SigningKey;
use regelrecht_regelhet::link::settings::{KeySource, LinkSettings, PeerSetting};
use regelrecht_regelhet::link::{QUESTIONS_PATH, UNGROUNDED, UNVERIFIED};
use serde_json::{Value, json};
use tower::ServiceExt;

/// The configuration of the server of `own`, signing with `key`, linked
/// with the server of `peer` at `url`, whose key is `peer_key`.
fn linked(own: &str, key: &SigningKey, peer: &str, url: &str, peer_key: &SigningKey) -> Config {
    let mut config = config();
    config.own_cell = Some(own.to_string());
    config.link = LinkSettings {
        peers: vec![PeerSetting {
            cell: peer.to_string(),
            url: url.to_string(),
            grant_hash: None,
            key: Some(serde_json::to_string(peer_key.public_jwk()).unwrap()),
        }],
        key: Some(KeySource::Pem(key.to_pkcs8_pem().unwrap())),
    };
    config
}

/// The municipality and the inspection service, each on a server of its
/// own, served on the loopback; the keys are those of the municipality and
/// of the inspection service. The handle stops the inspection service.
struct Pair {
    gemeente: Router,
    keuringsdienst: Router,
    gemeente_key: SigningKey,
    keuringsdienst_stops: tokio::task::JoinHandle<()>,
}

async fn pair() -> Pair {
    let (g_listener, g_url) = loopback().await;
    let (k_listener, k_url) = loopback().await;
    let gemeente_key = SigningKey::generate().unwrap();
    let keuringsdienst_key = SigningKey::generate().unwrap();
    let gemeente = build(&linked(
        GEMEENTE,
        &gemeente_key,
        KEURINGSDIENST,
        &k_url,
        &keuringsdienst_key,
    ))
    .await;
    let keuringsdienst = build(&linked(
        KEURINGSDIENST,
        &keuringsdienst_key,
        GEMEENTE,
        &g_url,
        &gemeente_key,
    ))
    .await;
    let served = gemeente.clone();
    tokio::spawn(async move { axum::serve(g_listener, served).await.unwrap() });
    let served = keuringsdienst.clone();
    let keuringsdienst_stops =
        tokio::spawn(async move { axum::serve(k_listener, served).await.unwrap() });
    Pair {
        gemeente,
        keuringsdienst,
        gemeente_key,
        keuringsdienst_stops,
    }
}

/// `v` with every record id replaced by its place in the order they first
/// appear, so two runs that made other ids compare.
fn without_ids(v: &Value) -> Value {
    let mut text = v.to_string();
    let mut order: Vec<String> = Vec::new();
    let mut ids: Vec<(usize, String)> = Vec::new();
    for id in ids_in(v) {
        if let Some(at) = text.find(&id) {
            ids.push((at, id));
        }
    }
    ids.sort();
    for (_, id) in ids {
        if !order.contains(&id) {
            order.push(id);
        }
    }
    for (n, id) in order.iter().enumerate() {
        text = text.replace(id, &format!("record-{n}"));
    }
    serde_json::from_str(&text).unwrap()
}

/// What the municipality's reader sees awaited.
async fn waiting_for(app: &Router) -> Value {
    let (status, werk) = employee(app, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/backoffice/open-werk")
        .await;
    assert_eq!(status, StatusCode::OK, "{werk}");
    werk["waiting_for"].clone()
}

/// Anna applies at the municipality, the inspection service records the
/// inspection in its own chronicle, and the municipality decides: the
/// decision, on one server that runs both cells.
async fn on_one_server() -> (Value, Value) {
    let app = server().await;
    let application = anna_applies(&app).await;
    inspection_entered(&app, application["id"].as_str().unwrap()).await;
    let decision = decide(&app, granting(&application)).await;
    let why = why(&app, &decision).await;
    (decision, why)
}

/// Why the decision `decision` came out so, as a reader of the executor
/// sees it.
async fn why(app: &Router, decision: &Value) -> Value {
    let id = decision["id"].as_str().unwrap();
    let (status, why) = employee(app, "lezer-1", "regelhet-lezer")
        .await
        .get(&format!("/api/backoffice/waarom/{id}"))
        .await;
    assert_eq!(status, StatusCode::OK, "{why}");
    why
}

#[tokio::test(flavor = "multi_thread")]
async fn two_linked_servers_decide_as_one_server_with_the_same_explanation() {
    let Pair {
        gemeente,
        keuringsdienst,
        ..
    } = pair().await;

    // Anna applies at the municipality, which now waits for the inspection
    // service; it asks that server whether the inspection is recorded.
    let application = anna_applies(&gemeente).await;
    let id = application["id"].as_str().unwrap();
    let awaited = waiting_for(&gemeente).await;
    assert_eq!(awaited[0]["fact"], json!(INSPECTION), "{awaited}");
    assert_eq!(awaited[0]["cell"], json!(KEURINGSDIENST), "{awaited}");

    let before = head(&gemeente).await;
    // An employee of the inspection service records the inspection on its
    // own server, for the municipality's application, which that server
    // has never held: it learns of the request by asking the municipality.
    let (status, inspection) = employee(&keuringsdienst, "keurder-1", "regelhet-behandelaar")
        .await
        .post(
            "/api/backoffice/vastleggingen",
            json!({
                "cel": KEURINGSDIENST,
                "feit": INSPECTION,
                "velden": { "geschikt": true },
                "verwijst_naar": id,
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{inspection}");
    assert_eq!(
        head(&gemeente).await,
        before,
        "the municipality recorded nothing"
    );

    // The municipality waits no more, and decides, asking the inspection
    // service for the outcome of its inspection.
    assert_eq!(waiting_for(&gemeente).await, json!([]));
    let linked = decide(&gemeente, granting(&application)).await;
    let linked_why = why(&gemeente, &linked).await;

    let (single, single_why) = on_one_server().await;
    assert_eq!(without_ids(&linked), without_ids(&single));
    assert_eq!(without_ids(&linked_why), without_ids(&single_why));
    assert!(
        linked_why.to_string().contains(KEURINGSDIENST),
        "the explanation names the inspection service: {linked_why}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_decision_waits_for_a_peer_that_does_not_answer_and_records_nothing() {
    let Pair {
        gemeente,
        keuringsdienst_stops,
        ..
    } = pair().await;
    let application = anna_applies(&gemeente).await;
    let before = head(&gemeente).await;

    keuringsdienst_stops.abort();
    assert!(keuringsdienst_stops.await.unwrap_err().is_cancelled());
    let (status, refused) = employee(&gemeente, "gemeente-1", "regelhet-beslisser")
        .await
        .post("/api/backoffice/besluiten", granting(&application))
        .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{refused}");
    assert!(
        refused["fout"].as_str().unwrap().contains(KEURINGSDIENST),
        "{refused}"
    );
    assert_eq!(head(&gemeente).await, before);
}

/// The seconds since the Unix epoch.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// A question of the municipality to the inspection service, as claims.
fn question(jti: &str, vraag: &Value) -> Value {
    let iat = now();
    json!({
        "iss": GEMEENTE, "aud": KEURINGSDIENST, "jti": jti,
        "iat": iat, "exp": iat + 60, "vraag": vraag,
    })
}

/// The question `claims`, signed with `key`, put to `app`: the status and
/// the body.
async fn ask(app: &Router, key: &SigningKey, claims: &Value) -> (StatusCode, String) {
    let request = Request::post(QUESTIONS_PATH)
        .header("content-type", "application/jose")
        .body(Body::from(key.sign(claims).unwrap()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

/// That `body` is the refusal `text`, with nothing of an answer.
fn only(body: &str, text: &str) {
    assert_eq!(
        serde_json::from_str::<Value>(body).unwrap(),
        json!({ "fout": text })
    );
}

fn advice(rekendatum: &str) -> Value {
    json!({
        "soort": "antwoord",
        "naam": "keuring_goedgekeurd",
        "parameters": { "bsn_aanvrager": ANNA },
        "rekendatum": rekendatum,
        "bekend_op": rekendatum,
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_that_does_not_verify_is_refused_without_an_answer() {
    let Pair {
        keuringsdienst,
        gemeente_key,
        ..
    } = pair().await;
    let k = &keuringsdienst;
    let vraag = advice("2026-03-02");

    // Signed with another key than the municipality's.
    let stranger = SigningKey::generate().unwrap();
    let (status, body) = ask(k, &stranger, &question("1", &vraag)).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    only(&body, UNVERIFIED);

    // Expired.
    let mut late = question("2", &vraag);
    // Made fifty seconds ago, so `iat` still passes, and expired since.
    late["iat"] = json!(now() - 50);
    late["exp"] = json!(now() - 1);
    let (status, body) = ask(k, &gemeente_key, &late).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    only(&body, UNVERIFIED);

    // Asked twice: the second time is refused.
    let once = question("3", &vraag);
    let (status, _) = ask(k, &gemeente_key, &once).await;
    assert_eq!(status, StatusCode::OK);
    let (status, body) = ask(k, &gemeente_key, &once).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    only(&body, UNVERIFIED);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_question_without_a_ground_is_refused_for_each_kind() {
    let Pair {
        keuringsdienst,
        gemeente_key,
        ..
    } = pair().await;
    let k = &keuringsdienst;

    // An answer for an execution on a day no policy of the municipality
    // binds the term to it.
    let (status, body) = ask(k, &gemeente_key, &question("1", &advice("2025-06-01"))).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    only(&body, UNGROUNDED);

    // A fact recorded for a record of another cell than the one asking.
    let other = json!({
        "soort": "vastgelegd",
        "feiten": [{ "feit": INSPECTION, "cel": KEURINGSDIENST, "record": "r-1" }],
    });
    let (status, body) = ask(k, &gemeente_key, &question("2", &other)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    only(&body, UNGROUNDED);

    // What is required of the municipality, on a day no regelwerk in force
    // requires a fact of it.
    set_clock(k, "2025-06-01").await;
    let required = json!({ "soort": "vereist" });
    let (status, body) = ask(k, &gemeente_key, &question("3", &required)).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    only(&body, UNGROUNDED);
}

#[tokio::test]
async fn a_server_without_a_link_answers_no_questions() {
    let app = server().await;
    let key = SigningKey::generate().unwrap();
    let (status, _) = ask(&app, &key, &question("1", &advice("2026-03-02"))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
