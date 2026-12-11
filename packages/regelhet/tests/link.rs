//! Two servers of one case, each running one cell and linked with the other
//! (`crate::link`): the municipality on one, the inspection service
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

/// The fact a granting decision requests of the inspection service
/// (article 6 of the fixture's law).
const REGISTERED: &str = "fictieve_kaartwet#6#kaart_geregistreerd";

/// The fact by which the municipality undoes a decision (article 7).
const UNDONE: &str = "fictieve_kaartwet#7#verstrekking_herroepen";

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
            screens: None,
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
    pair_where(false).await
}

/// [`pair`], with the inspection service's clock following the
/// municipality's when `clock_of_gemeente` (`REGELHET_KLOK_VAN`).
async fn pair_where(clock_of_gemeente: bool) -> Pair {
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
    let mut k_config = linked(
        KEURINGSDIENST,
        &keuringsdienst_key,
        GEMEENTE,
        &g_url,
        &gemeente_key,
    );
    if clock_of_gemeente {
        k_config.clock_of = Some(GEMEENTE.to_string());
    }
    let keuringsdienst = build(&k_config).await;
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
/// appear, and without the moments records were recorded at or the signed
/// answers a decision cites, so two runs that made other ids at other
/// moments, and signed or not, compare.
fn without_ids(v: &Value) -> Value {
    let mut v = v.clone();
    drop_keys(&mut v, &["recorded_at", "signed"]);
    let mut text = v.to_string();
    let mut order: Vec<String> = Vec::new();
    let mut ids: Vec<(usize, String)> = Vec::new();
    for id in ids_in(&v) {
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

/// `v` without the keys `keys` at any depth.
fn drop_keys(v: &mut Value, keys: &[&str]) {
    match v {
        Value::Object(map) => {
            for key in keys {
                map.remove(*key);
            }
            map.values_mut().for_each(|v| drop_keys(v, keys));
        }
        Value::Array(items) => items.iter_mut().for_each(|v| drop_keys(v, keys)),
        _ => {}
    }
}

/// The open work of the cell the server `app` works for, as its reader
/// sees it: what the law asks it to record (`open_work`) and what it
/// awaits (`waiting_for`).
async fn open_work(app: &Router) -> Value {
    let (status, werk) = employee(app, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/backoffice/open-werk")
        .await;
    assert_eq!(status, StatusCode::OK, "{werk}");
    werk
}

/// The chronicle of the inspection service on its own server, as its
/// reader sees it.
async fn inspection_chronicle(keuringsdienst: &Router) -> Value {
    let (status, kroniek) = employee(keuringsdienst, "lezer-1", "regelhet-lezer")
        .await
        .get(&format!("/api/backoffice/cellen/{KEURINGSDIENST}/kroniek"))
        .await;
    assert_eq!(status, StatusCode::OK, "{kroniek}");
    kroniek
}

/// An inspector of the inspection service records the inspection of the
/// application `id` on its own server: the status and the answer.
async fn inspector_records(keuringsdienst: &Router, id: &str) -> (StatusCode, Value) {
    employee(keuringsdienst, "keurder-1", "regelhet-behandelaar")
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
        .await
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

    // The decision cites the answer of the inspection service, with the
    // answer as that server signed it; on one server nothing is signed.
    let sources = linked["sources"].as_array().unwrap();
    let cited = sources
        .iter()
        .find(|s| s["answerer"] == json!(KEURINGSDIENST))
        .unwrap_or_else(|| panic!("the inspection service is cited: {linked}"));
    let jws = cited["signed"].as_str().unwrap();
    assert_eq!(jws.split('.').count(), 3, "a compact JWS: {jws}");
    assert!(cited["last_sequence"].as_u64().is_some(), "{cited}");
    // The source names the chronicle of the server elsewhere it read.
    assert_eq!(
        cited["chronicle"],
        json!(regelrecht_engine::CELL_CHRONICLE),
        "{cited}"
    );

    let (single, single_why) = on_one_server().await;
    assert!(
        single["sources"]
            .as_array()
            .unwrap()
            .iter()
            .all(|s| s.get("signed").is_none()),
        "{single}"
    );
    assert_eq!(without_ids(&linked), without_ids(&single));
    assert_eq!(without_ids(&linked_why), without_ids(&single_why));
    assert!(
        linked_why.to_string().contains(KEURINGSDIENST),
        "the explanation names the inspection service: {linked_why}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_inspection_service_works_its_requests_and_records_each_once() {
    let Pair {
        gemeente,
        keuringsdienst,
        ..
    } = pair().await;
    let application = anna_applies(&gemeente).await;
    let id = application["id"].as_str().unwrap();

    // The work list of the inspection service's server holds the request,
    // with what the application gives it, asked of the municipality: the
    // inspection service's store holds no record of the municipality.
    let werk = open_work(&keuringsdienst).await;
    assert_eq!(werk["cel"], json!(KEURINGSDIENST), "{werk}");
    let request = &werk["open_work"][0];
    assert_eq!(request["feit"], json!(INSPECTION), "{werk}");
    assert_eq!(request["record"], json!(id));
    assert_eq!(request["from"], json!(GEMEENTE));
    assert_eq!(request["given"]["bsn_aanvrager"], json!(ANNA));
    assert_eq!(werk["waiting_for"], json!([]), "{werk}");
    assert_eq!(
        inspection_chronicle(&keuringsdienst).await["grammen"],
        json!([])
    );

    // Recording it grows only the inspection service's chronicle, with the
    // application as `received`.
    let before = head(&gemeente).await;
    let (status, inspection) = inspector_records(&keuringsdienst, id).await;
    assert_eq!(status, StatusCode::OK, "{inspection}");
    assert_eq!(
        inspection["received"],
        json!({ "from": GEMEENTE, "id": id }),
        "{inspection}"
    );
    assert_eq!(head(&gemeente).await, before);
    let grams = inspection_chronicle(&keuringsdienst).await["grammen"].clone();
    assert_eq!(grams.as_array().unwrap().len(), 1, "{grams}");

    // Done once: the request leaves the work list, and a second time is
    // refused without a record.
    assert_eq!(open_work(&keuringsdienst).await["open_work"], json!([]));
    let (status, again) = inspector_records(&keuringsdienst, id).await;
    // The record is no longer one the cell may act on, so the kern refuses it.
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{again}");
    assert!(
        again["fout"].as_str().unwrap().contains("is no record"),
        "{again}"
    );
    let grams = inspection_chronicle(&keuringsdienst).await["grammen"].clone();
    assert_eq!(grams.as_array().unwrap().len(), 1, "{grams}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_lapses_when_its_record_is_undone() {
    let Pair {
        gemeente,
        keuringsdienst,
        ..
    } = pair().await;
    let application = anna_applies(&gemeente).await;
    let (status, inspection) =
        inspector_records(&keuringsdienst, application["id"].as_str().unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{inspection}");
    // The decision grants the card, and article 6 requests its registration
    // of the inspection service, for the decision.
    let decision = decide(&gemeente, granting(&application)).await;
    let id = decision["id"].as_str().unwrap();
    let werk = open_work(&keuringsdienst).await;
    assert_eq!(werk["open_work"][0]["feit"], json!(REGISTERED), "{werk}");
    assert_eq!(werk["open_work"][0]["record"], json!(id), "{werk}");

    // The municipality undoes the decision in its own chronicle (article
    // 7). Nothing goes to the inspection service.
    let (status, undone) = employee(&gemeente, "behandelaar-1", "regelhet-behandelaar")
        .await
        .post(
            "/api/backoffice/vastleggingen",
            json!({
                "cel": GEMEENTE,
                "feit": UNDONE,
                "velden": { "herroepen_op": "2026-03-02" },
                "verwijst_naar": id,
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{undone}");

    // The next question finds no request: the work list is empty, and
    // recording the registration for the decision is refused.
    assert_eq!(open_work(&keuringsdienst).await["open_work"], json!([]));
    let before = inspection_chronicle(&keuringsdienst).await["kop"].clone();
    let (status, refused) = employee(&keuringsdienst, "keurder-1", "regelhet-behandelaar")
        .await
        .post(
            "/api/backoffice/vastleggingen",
            json!({
                "cel": KEURINGSDIENST,
                "feit": REGISTERED,
                "velden": {},
                "verwijst_naar": id,
            }),
        )
        .await;
    // Refused because no request remains to act on, not for a missing field:
    // the same body is accepted while the request is open.
    assert_eq!(status, StatusCode::NOT_FOUND, "{refused}");
    assert_eq!(inspection_chronicle(&keuringsdienst).await["kop"], before);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_executor_fills_the_system_fields_of_its_own_fact() {
    let Pair {
        gemeente,
        keuringsdienst,
        ..
    } = pair().await;
    let application = anna_applies(&gemeente).await;
    let (status, _) = inspector_records(&keuringsdienst, application["id"].as_str().unwrap()).await;
    assert_eq!(status, StatusCode::OK);
    let decision = decide(&gemeente, granting(&application)).await;
    let id = decision["id"].as_str().unwrap();
    let keurder = employee(&keuringsdienst, "keurder-1", "regelhet-behandelaar").await;
    let registering = |velden: Value| {
        json!({
            "cel": KEURINGSDIENST,
            "feit": REGISTERED,
            "velden": velden,
            "verwijst_naar": id,
        })
    };
    // The day of registration is the system's to fill on the inspection
    // service's server, not the request's.
    let (status, fout) = keurder
        .post(
            "/api/backoffice/vastleggingen",
            registering(json!({ "geregistreerd_op": "2026-01-01" })),
        )
        .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{fout}");
    assert!(
        fout["fout"]
            .as_str()
            .unwrap()
            .contains("filled by the system"),
        "{fout}"
    );
    let (status, recorded) = keurder
        .post("/api/backoffice/vastleggingen", registering(json!({})))
        .await;
    assert_eq!(status, StatusCode::OK, "{recorded}");
    // The day comes from the clock; the day of the decision from the record
    // the request rests on.
    assert_eq!(
        recorded["fields"],
        json!({ "besluit_datum": "2026-03-02", "geregistreerd_op": "2026-03-02" }),
        "{recorded}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_whose_clock_follows_another_runs_on_its_day() {
    let Pair {
        gemeente,
        keuringsdienst,
        gemeente_key,
        ..
    } = pair_where(true).await;
    set_clock(&gemeente, "2026-04-01").await;

    let (status, klok) = employee(&keuringsdienst, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/klok")
        .await;
    assert_eq!(status, StatusCode::OK, "{klok}");
    assert_eq!(klok["datum"], json!("2026-04-01"));
    assert_eq!(klok["bestuurbaar"], json!(false));
    assert_eq!(klok["volgt"]["cel"], json!(GEMEENTE));
    // The day is set where it is kept, not here.
    let (status, _) = admin(&keuringsdienst)
        .await
        .call(
            axum::http::Method::PUT,
            "/api/backoffice/klok",
            Some(json!({ "datum": "2026-05-01" })),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // The inspection carries the municipality's day.
    let application = anna_applies(&gemeente).await;
    let (status, inspection) =
        inspector_records(&keuringsdienst, application["id"].as_str().unwrap()).await;
    assert_eq!(status, StatusCode::OK, "{inspection}");
    assert_eq!(
        inspection["recorded_on"],
        json!("2026-04-01"),
        "{inspection}"
    );

    // A server whose clock follows another gives its day to nobody, so two
    // servers cannot follow each other in a circle.
    let (status, body) = ask(
        &keuringsdienst,
        &gemeente_key,
        &question("klok-1", &json!({ "soort": "klok" })),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    only(&body, UNGROUNDED);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_admin_panel_names_a_linked_cell_and_a_failing_peer_is_named() {
    let Pair {
        gemeente,
        keuringsdienst_stops,
        ..
    } = pair().await;
    let (status, panel) = admin(&gemeente)
        .await
        .get("/api/backoffice/beheer/partijen")
        .await;
    assert_eq!(status, StatusCode::OK, "{panel}");
    assert_eq!(panel["partijen"], json!([]), "{panel}");
    assert_eq!(
        panel["gekoppeld"],
        json!([{ "cel": KEURINGSDIENST, "cel_naam": "Fictieve keuringsdienst", "voorkant": null }])
    );

    anna_applies(&gemeente).await;
    keuringsdienst_stops.abort();
    assert!(keuringsdienst_stops.await.unwrap_err().is_cancelled());
    let (status, werk) = employee(&gemeente, "lezer-1", "regelhet-lezer")
        .await
        .get("/api/backoffice/open-werk")
        .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{werk}");
    assert_eq!(
        werk["koppeling"],
        json!({ "cel": KEURINGSDIENST, "cel_naam": "Fictieve keuringsdienst" })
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

    // An answer that names no point to read the chronicle up to.
    let mut unbounded = advice("2026-03-02");
    unbounded.as_object_mut().unwrap().remove("bekend_op");
    let (status, body) = ask(k, &gemeente_key, &question("4", &unbounded)).await;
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
