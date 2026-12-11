//! What the integration tests of the HTTP API share: a server in test mode
//! with the test login on the crate's fictional case (`tests/fixture`), an
//! account's session on it, and the requests of its process.

#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use std::path::{Path, PathBuf};

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use regelrecht_regelhet::app;
use regelrecht_regelhet::base_path::BasePath;
use regelrecht_regelhet::config::{Config, DEFAULT_PORT, StoreChoice};
use regelrecht_regelhet::link::settings::LinkSettings;
use regelrecht_regelhet::service::HeavyWork;
use regelrecht_regelhet::surface::Surface;
use serde_json::{Value, json};
use tower::ServiceExt;

/// The manifest of the crate's fictional case.
pub const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixture/bron.yaml");
/// The cell of the fixture that runs the process.
pub const GEMEENTE: &str = "fictieve_gemeente";
/// The other cell of the fixture, an external party.
pub const KEURINGSDIENST: &str = "fictieve_keuringsdienst";
/// The article of the fixture's application.
pub const AANVRAAG: &str = "fictieve_kaartwet#1";

/// Made-up citizen numbers of the BSN test range.
pub const ANNA: &str = "999990032";
pub const BRAM: &str = "999990020";

/// The configuration on `surface`, on the store in memory, on the fixture.
pub fn config_on(surface: Surface) -> Config {
    Config {
        surface,
        store: StoreChoice::Memory,
        manifest: PathBuf::from(FIXTURE),
        case: None,
        frontend: PathBuf::from("/nonexistent/frontend"),
        port: DEFAULT_PORT,
        base_path: BasePath::default(),
        subject_claim: None,
        accent: None,
        title: None,
        heavy: HeavyWork::default(),
        own_cell: None,
        link: LinkSettings::default(),
        clock_of: None,
    }
}

/// The configuration on both surfaces, as `just regelhet` runs.
pub fn config() -> Config {
    config_on(Surface::All)
}

/// A listener on a free port of the loopback, and its base URL, for a
/// server that has to know its own address before it is built.
pub async fn loopback() -> (tokio::net::TcpListener, String) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    (listener, base)
}

/// `app` served on a free port of the loopback; the answer is its base URL.
pub async fn serve_on_loopback(app: Router) -> String {
    let (listener, base) = loopback().await;
    tokio::spawn(async move { axum::serve(listener, app).await });
    base
}

/// The server on `config`.
pub async fn build(config: &Config) -> Router {
    app::build(config).await.unwrap()
}

/// The server on both surfaces, on the fixture.
pub async fn server() -> Router {
    build(&config()).await
}

/// One account's session on the server.
pub struct As<'a> {
    pub app: &'a Router,
    pub cookie: Option<String>,
}

impl As<'_> {
    /// `method` on `path` with `body` and, if given, an idempotency key: the
    /// status and the JSON answer.
    pub async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        key: Option<&str>,
    ) -> (StatusCode, Value) {
        let mut request = Request::builder().method(method).uri(path);
        if let Some(cookie) = &self.cookie {
            request = request.header("cookie", cookie);
        }
        if let Some(key) = key {
            request = request.header("Idempotency-Key", key);
        }
        let request = match body {
            Some(body) => request
                .header("content-type", "application/json")
                .body(Body::from(body.to_string())),
            None => request.body(Body::empty()),
        }
        .unwrap();
        let response = self.app.clone().oneshot(request).await.unwrap();
        let status = response.status();
        let bytes = response.into_body().collect().await.unwrap().to_bytes();
        let value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, value)
    }

    pub async fn get(&self, path: &str) -> (StatusCode, Value) {
        self.call(Method::GET, path, None, None).await
    }

    pub async fn post(&self, path: &str, body: Value) -> (StatusCode, Value) {
        self.call(Method::POST, path, Some(body), None).await
    }
}

pub fn anonymous(app: &Router) -> As<'_> {
    As { app, cookie: None }
}

/// Log in with the test login as `sub`, with `roles` and `claims`.
pub async fn login<'a>(app: &'a Router, sub: &str, roles: &[&str], claims: Value) -> As<'a> {
    login_with(
        app,
        json!({ "sub": sub, "rollen": roles, "claims": claims }),
    )
    .await
}

/// Log in through the simulated DigiD as the citizen `naam` with `bsn`.
pub async fn digid<'a>(app: &'a Router, bsn: &str, naam: &str) -> As<'a> {
    login_with(app, json!({ "bsn": bsn, "naam": naam })).await
}

/// Log in with the test login with `body`, which must succeed.
async fn login_with(app: &Router, body: Value) -> As<'_> {
    let request = Request::post("/auth/testlogin")
        .header("content-type", "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let cookie = response
        .headers()
        .get("set-cookie")
        .expect("a test login sets the session cookie")
        .to_str()
        .unwrap();
    assert!(
        cookie.starts_with("regelhet_") && cookie.contains("_session="),
        "{cookie}"
    );
    let cookie = cookie.split(';').next().unwrap().to_string();
    As {
        app,
        cookie: Some(cookie),
    }
}

/// A citizen with the number `bsn`, through the account form.
pub async fn citizen<'a>(app: &'a Router, sub: &str, bsn: &str) -> As<'a> {
    login(app, sub, &["regelhet-burger"], json!({ "bsn": bsn })).await
}

/// An employee of the executor at `level`: a step of the ladder is all
/// the roles an employee holds.
pub async fn employee<'a>(app: &'a Router, sub: &str, level: &str) -> As<'a> {
    login(app, sub, &[level], json!({})).await
}

pub async fn admin(app: &Router) -> As<'_> {
    login(app, "admin-1", &["regelhet-admin"], json!({})).await
}

pub async fn set_clock(app: &Router, day: &str) {
    let (status, klok) = admin(app)
        .await
        .call(
            Method::PUT,
            "/api/backoffice/klok",
            Some(json!({ "datum": day })),
            None,
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{klok}");
    assert_eq!(klok["datum"], json!(day));
}

/// The head of the executor's chronicle, as a reader sees it.
pub async fn head(app: &Router) -> u64 {
    let reader = employee(app, "lezer-1", "regelhet-lezer").await;
    let (status, kroniek) = reader
        .get(&format!("/api/backoffice/cellen/{GEMEENTE}/kroniek"))
        .await;
    assert_eq!(status, StatusCode::OK, "{kroniek}");
    kroniek["kop"].as_u64().unwrap()
}

/// An application as a citizen sends it: only what the citizen fills in.
/// The UI spec has the system fill the citizen number and the name, and the
/// server refuses those from a request.
pub fn application() -> Value {
    json!({
        "velden": {
            "woont_in_gemeente": true,
            "adres_aanvrager": "Voorbeeldlaan 2",
        }
    })
}

/// The findings of a decision: the fixture's law asks none.
pub fn findings() -> Value {
    json!({})
}

/// Anna applies; the answer is her application.
pub async fn anna_applies(app: &Router) -> Value {
    let (status, aanvraag) = citizen(app, "anna", ANNA)
        .await
        .post("/api/indieningen", application())
        .await;
    assert_eq!(status, StatusCode::OK, "{aanvraag}");
    aanvraag
}

/// The decision on the application `aanvraag`.
pub fn granting(aanvraag: &Value) -> Value {
    json!({ "op": aanvraag["id"], "bevindingen": findings() })
}

/// The executor's decider decides with `body`; the answer is the decision.
pub async fn decide(app: &Router, body: Value) -> Value {
    let (status, besluit) = employee(app, "gemeente-1", "regelhet-beslisser")
        .await
        .post("/api/backoffice/besluiten", body)
        .await;
    assert_eq!(status, StatusCode::OK, "{besluit}");
    besluit["besluit"].clone()
}

/// The fact of the fixture an external party records for an application.
pub const INSPECTION: &str = "fictieve_kaartwet#4#keuring_uitgevoerd";

/// The admin enters the inspection of the application `application` in the
/// admin panel; the answer is the record, in the inspection service's
/// chronicle.
pub async fn inspection_entered(app: &Router, application: &str) -> Value {
    let (status, inspection) = admin(app)
        .await
        .post(
            "/api/backoffice/beheer/vastleggingen",
            json!({
                "cel": KEURINGSDIENST,
                "feit": INSPECTION,
                "velden": { "geschikt": true },
                "verwijst_naar": application,
            }),
        )
        .await;
    assert_eq!(status, StatusCode::OK, "{inspection}");
    inspection
}

/// Every record id anywhere in `v`, also inside a longer string: the
/// chronicles give out ids as UUIDs.
pub fn record_ids(v: &Value, into: &mut std::collections::BTreeSet<String>) {
    match v {
        Value::String(s) => {
            let chars: Vec<char> = s.chars().collect();
            for window in chars.windows(36) {
                let uuid = window.iter().enumerate().all(|(i, c)| {
                    if [8, 13, 18, 23].contains(&i) {
                        *c == '-'
                    } else {
                        c.is_ascii_hexdigit()
                    }
                });
                if uuid {
                    into.insert(window.iter().collect());
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|x| record_ids(x, into)),
        Value::Object(map) => map.iter().for_each(|(k, x)| {
            record_ids(&Value::String(k.clone()), into);
            record_ids(x, into);
        }),
        Value::Null | Value::Bool(_) | Value::Number(_) => {}
    }
}

pub fn ids_in(v: &Value) -> std::collections::BTreeSet<String> {
    let mut ids = std::collections::BTreeSet::new();
    record_ids(v, &mut ids);
    ids
}

/// The root of the repository, where the fixture's manifest points.
pub fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A copy of the fixture's case under `root`, with the manifest at the top as
/// in a manifest repository: the manifest's own text, with its directories
/// copied beside it. Returns the path of the manifest.
pub fn copy_case(root: &Path) -> PathBuf {
    let text = std::fs::read_to_string(FIXTURE).unwrap();
    let manifest: serde_yaml_ng::Value = serde_yaml_ng::from_str(&text).unwrap();
    // Every file the manifest names at its top (the UI spec, the message
    // spec and whatever it names later), and each of its directories.
    let mut paths: Vec<String> = manifest
        .as_mapping()
        .unwrap()
        .iter()
        .filter(|(key, _)| key.as_str() != Some("repo_root"))
        .filter_map(|(_, value)| value.as_str().map(str::to_string))
        .collect();
    for (_, to) in manifest["directories"].as_mapping().unwrap() {
        paths.push(to.as_str().unwrap().to_string());
    }
    for path in &paths {
        let from = repo_root().join(path);
        if from.is_dir() {
            copy_dir(&from, &root.join(path));
        } else {
            std::fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
            std::fs::copy(&from, root.join(path)).unwrap();
        }
    }
    let target = root.join("bron.yaml");
    std::fs::write(
        &target,
        text.replace("repo_root: ../../../..", "repo_root: ."),
    )
    .unwrap();
    target
}

/// The fixture's case copied under `root`, with `element` (the YAML of one
/// element, without its dash) added to the end of the elements of its UI
/// spec. Returns the path of the manifest.
pub fn case_with_element(root: &Path, element: &str) -> PathBuf {
    let manifest = copy_case(root);
    let ui_spec = root.join("packages/regelhet/tests/fixture/ui_spec.yaml");
    let mut text = std::fs::read_to_string(&ui_spec).unwrap();
    text.push_str(&format!("  - {element}\n"));
    std::fs::write(&ui_spec, text).unwrap();
    manifest
}

/// A server on the case of `manifest`.
pub async fn server_on(manifest: &Path) -> Router {
    let mut config = config();
    config.manifest = manifest.to_path_buf();
    build(&config).await
}
