//! The global corpus loads in the background after startup. Until it is in,
//! the global routes say so instead of answering as if there were no laws;
//! a failed load is tried again, and trajecten do not wait for any of it.
//!
//! Requests go through `router()`. GitHub is played by wiremock.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{app_state, contents_file_json, github_settings, seed_account_record};

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderMap, Method, Request, StatusCode};
use axum::{Extension, Json};
use pretty_assertions::assert_eq;
use regelrecht_corpus::CorpusRegistry;
use regelrecht_editor_api::corpus_load::load_after_startup;
use regelrecht_editor_api::router;
use regelrecht_editor_api::state::{AppState, CorpusState, GlobalCorpus};
use regelrecht_editor_api::trajects::{self, CreateTrajectRequest};
use regelrecht_pipeline::test_utils::TestDb;
use sqlx::PgPool;
use tower::ServiceExt;
use tower_sessions::SessionManagerLayer;
use tower_sessions_memory_store::MemoryStore;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CENTRAL: &str = "central-corpus";
const SECOND: &str = "second-corpus";
const LAW: &str = "wet_centraal";
const SECOND_LAW: &str = "wet_tweede_bron";
/// Short, so a test that waits for a retry stays fast.
const RETRY: Duration = Duration::from_millis(50);
/// Longer than any test: the answer never arrives in time.
const HANG: Duration = Duration::from_secs(60);

/// A registry of GitHub sources; a repo in `load_all` is marked as such.
fn registry(repos: &[&str], load_all: &[&str]) -> CorpusRegistry {
    let sources: String = repos
        .iter()
        .enumerate()
        .map(|(i, repo)| {
            format!(
                r#"
  - id: {repo}
    name: "{repo}"
    type: github
    github:
      owner: example-org
      repo: {repo}
      branch: main
      path: regulation/nl
    scopes: []
    priority: {priority}
    load_all: {load_all}
"#,
                priority = i + 1,
                load_all = load_all.contains(repo),
            )
        })
        .collect();
    CorpusRegistry::from_yaml(&format!("schema_version: \"1.0\"\nsources:{sources}")).unwrap()
}

/// A server that just started: the registry is read, no law is loaded.
fn starting_state(server: &MockServer, repos: &[&str], pool: Option<PgPool>) -> AppState {
    let github = github_settings(&server.uri(), &[]);
    state_with(CorpusState::loading(registry(repos, &[]), github), pool)
}

fn state_with(corpus: CorpusState, pool: Option<PgPool>) -> AppState {
    AppState {
        corpus: Arc::new(GlobalCorpus::new(corpus)),
        ..app_state(pool, None)
    }
}

fn law_path(law_id: &str) -> String {
    format!("regulation/nl/wet/{law_id}/2025-01-01.yaml")
}

fn tree_path(repo: &str) -> String {
    format!("/repos/example-org/{repo}/git/trees/main")
}

fn tree(law_id: &str) -> ResponseTemplate {
    tree_of(&[law_id])
}

fn tree_of(law_ids: &[&str]) -> ResponseTemplate {
    let files: Vec<_> = law_ids
        .iter()
        .map(|id| serde_json::json!({ "path": law_path(id), "type": "blob", "sha": format!("blob-{id}") }))
        .collect();
    ResponseTemplate::new(200).set_body_json(serde_json::json!({
        "sha": "tree",
        "truncated": false,
        "tree": files,
    }))
}

/// Answer the listings of `repo` with `response` from now on.
async fn replace_tree(server: &MockServer, repo: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(tree_path(repo)))
        .respond_with(response)
        .with_priority(1)
        .mount(server)
        .await;
}

async fn requests_to(server: &MockServer, path: &str) -> usize {
    let requests = server.received_requests().await.unwrap();
    requests.iter().filter(|r| r.url.path() == path).count()
}

async fn reload_status(app: &Router) -> StatusCode {
    send(app, Method::POST, "/api/corpus/reload").await.0
}

async fn mount_tree(server: &MockServer, repo: &str, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(tree_path(repo)))
        .respond_with(response)
        .mount(server)
        .await;
}

/// Answer the first `times` listings of `repo` with a 500.
async fn fail_tree(server: &MockServer, repo: &str, times: u64) {
    Mock::given(method("GET"))
        .and(path(tree_path(repo)))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(times)
        .with_priority(1)
        .mount(server)
        .await;
}

/// Answer a fetch of the body of `law_id` from `repo`.
async fn mount_body(server: &MockServer, repo: &str, law_id: &str) {
    Mock::given(method("GET"))
        .and(path(body_path(repo, law_id)))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(format!("$id: {law_id}\nname: Naam van {law_id}\n")),
        )
        .mount(server)
        .await;
}

/// Answer the first `times` fetches of the body of `law_id` with a 403.
async fn fail_body(server: &MockServer, repo: &str, law_id: &str, times: u64) {
    Mock::given(method("GET"))
        .and(path(body_path(repo, law_id)))
        .respond_with(ResponseTemplate::new(403))
        .up_to_n_times(times)
        .with_priority(1)
        .mount(server)
        .await;
}

fn body_path(repo: &str, law_id: &str) -> String {
    format!("/repos/example-org/{repo}/contents/{}", law_path(law_id))
}

fn holds_body(corpus: &CorpusState, law_id: &str) -> bool {
    corpus
        .source_map
        .get_law(law_id)
        .is_some_and(|law| law.is_loaded())
}

fn app(state: &AppState) -> Router {
    router(state.clone()).layer(SessionManagerLayer::new(MemoryStore::default()))
}

async fn send(app: &Router, method: Method, uri: &str) -> (StatusCode, HeaderMap, String) {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = axum::body::to_bytes(body, usize::MAX).await.unwrap();
    let text = String::from_utf8(bytes.to_vec()).unwrap();
    (parts.status, parts.headers, text)
}

async fn get(app: &Router, uri: &str) -> (StatusCode, HeaderMap, String) {
    send(app, Method::GET, uri).await
}

/// Wait until `condition` holds for the corpus, or fail the test.
async fn wait_for(state: &AppState, condition: impl Fn(&CorpusState) -> bool) {
    tokio::time::timeout(Duration::from_secs(20), async {
        while !condition(&state.corpus.snapshot()) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the corpus should reach the expected state");
}

/// Wait until GitHub has been asked something, so a load is under way.
async fn wait_for_request(server: &MockServer) {
    tokio::time::timeout(Duration::from_secs(20), async {
        while server.received_requests().await.unwrap().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the load should ask GitHub");
}

#[tokio::test]
async fn while_github_hangs_the_global_routes_say_the_corpus_is_loading() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW).set_delay(HANG)).await;
    let state = starting_state(&server, &[CENTRAL], None);
    state.readiness.start_serving();
    let app = app(&state);
    let load = tokio::spawn(load_after_startup(state.clone(), HashSet::new(), RETRY));
    wait_for_request(&server).await;

    let law = format!("/api/corpus/laws/{LAW}");
    for uri in [
        "/api/corpus/laws".to_string(),
        law.clone(),
        format!("{law}/versions"),
        format!("{law}/outputs"),
        format!("{law}/scenarios"),
        format!("{law}/scenarios/x.feature"),
        format!("{law}/annotations"),
    ] {
        let (status, headers, body) = get(&app, &uri).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{uri}: {body}");
        assert_eq!(headers["x-error-code"], "corpus_loading", "{uri}");
        assert_eq!(headers["retry-after"], "2", "{uri}");
        assert!(
            headers["content-type"]
                .to_str()
                .unwrap()
                .starts_with("text/plain"),
            "{uri}: the message stays plain text"
        );
    }

    // The sources are known, and say that their count means nothing yet.
    let (status, _, body) = get(&app, "/api/sources").await;
    assert_eq!(status, StatusCode::OK);
    let sources: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(sources[0]["id"], CENTRAL);
    assert_eq!(sources[0]["loading"], true);

    // The server itself is up.
    for uri in ["/health", "/health/ready"] {
        assert_eq!(get(&app, uri).await.0, StatusCode::OK, "{uri}");
    }

    // A manual reload does not run next to this load.
    let (status, _, _) = send(&app, Method::POST, "/api/corpus/reload").await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    load.abort();
}

#[tokio::test]
async fn a_failed_load_is_tried_again_and_a_listed_law_can_be_opened() {
    let server = MockServer::start().await;
    fail_tree(&server, CENTRAL, 2).await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    let body = format!("$id: {LAW}\nname: Centrale wet\n");
    Mock::given(method("GET"))
        .and(path(format!(
            "/repos/example-org/{CENTRAL}/contents/{}",
            law_path(LAW)
        )))
        .respond_with(ResponseTemplate::new(200).set_body_json(contents_file_json(
            "2025-01-01.yaml",
            &law_path(LAW),
            &body,
        )))
        .mount(&server)
        .await;
    let state = starting_state(&server, &[CENTRAL], None);
    let app = app(&state);
    let load = tokio::spawn(load_after_startup(state.clone(), HashSet::new(), RETRY));

    // The failed attempts show as such, and are not taken for an empty corpus.
    wait_for(&state, |c| !c.index_failures.is_empty()).await;
    wait_for(&state, |c| !c.loading).await;
    load.await.unwrap();

    let (status, _, list) = get(&app, "/api/corpus/laws").await;
    assert_eq!(status, StatusCode::OK);
    assert!(list.contains(LAW), "{list}");
    let (status, _, yaml) = get(&app, &format!("/api/corpus/laws/{LAW}")).await;
    assert_eq!((status, yaml), (StatusCode::OK, body));

    let (_, _, sources) = get(&app, "/api/sources").await;
    let sources: serde_json::Value = serde_json::from_str(&sources).unwrap();
    assert_eq!(sources[0]["loading"], false);
    assert_eq!(sources[0]["index_error"], serde_json::Value::Null);
}

#[tokio::test]
async fn a_failed_source_does_not_hide_the_others_and_is_tried_again() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    fail_tree(&server, SECOND, 1).await;
    mount_tree(&server, SECOND, tree(SECOND_LAW)).await;
    let state = starting_state(&server, &[CENTRAL, SECOND], None);
    // Long enough to look at the corpus before the retry.
    let load = tokio::spawn(load_after_startup(
        state.clone(),
        HashSet::new(),
        Duration::from_millis(500),
    ));

    wait_for(&state, |c| !c.loading).await;
    {
        let corpus = state.corpus.snapshot();
        assert!(corpus.source_map.get_law(LAW).is_some());
        assert!(corpus.source_map.get_law(SECOND_LAW).is_none());
        assert!(corpus.index_failures.contains_key(SECOND));
    }

    load.await.unwrap();
    let corpus = state.corpus.snapshot();
    assert!(corpus.source_map.get_law(LAW).is_some());
    assert!(corpus.source_map.get_law(SECOND_LAW).is_some());
    assert!(corpus.index_failures.is_empty());
}

#[tokio::test]
async fn a_manual_reload_that_finds_nothing_leaves_the_corpus_loading() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, ResponseTemplate::new(500)).await;
    let state = starting_state(&server, &[CENTRAL], None);
    let app = app(&state);

    let (status, _, _) = send(&app, Method::POST, "/api/corpus/reload").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);

    let (status, headers, _) = get(&app, "/api/corpus/laws").await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(headers["x-error-code"], "corpus_loading");
}

#[tokio::test]
async fn the_favourites_are_loaded_after_the_corpus_is_available() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    Mock::given(method("GET"))
        .and(path(format!(
            "/repos/example-org/{CENTRAL}/contents/{}",
            law_path(LAW)
        )))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(format!("$id: {LAW}\nname: Centrale wet\n"))
                .set_delay(Duration::from_millis(500)),
        )
        .mount(&server)
        .await;
    let state = starting_state(&server, &[CENTRAL], None);
    let favorites = HashSet::from([LAW.to_string()]);
    let load = tokio::spawn(load_after_startup(state.clone(), favorites, RETRY));

    wait_for(&state, |c| !c.loading).await;
    let is_loaded = |c: &CorpusState| c.source_map.get_law(LAW).unwrap().is_loaded();
    assert!(!is_loaded(&state.corpus.snapshot()));

    load.await.unwrap();
    assert!(is_loaded(&state.corpus.snapshot()));
}

#[tokio::test]
async fn a_traject_created_while_the_corpus_loads_gets_its_sources() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW).set_delay(HANG)).await;
    let db = TestDb::new().await;
    let state = starting_state(&server, &[CENTRAL], Some(db.pool.clone()));
    let alice = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
    let load = tokio::spawn(load_after_startup(state.clone(), HashSet::new(), RETRY));
    wait_for_request(&server).await;
    assert!(state.corpus.snapshot().loading);

    let (status, Json(traject)) = trajects::create(
        State(state.clone()),
        Extension(alice),
        HeaderMap::new(),
        Json(CreateTrajectRequest {
            name: "Tijdens het laden".to_string(),
            description: String::new(),
            scope: String::new(),
            central: true,
            repo_owner: None,
            repo_name: None,
            base_branch: None,
            existing_branch: None,
            repo_path: None,
        }),
    )
    .await
    .unwrap();
    assert_eq!(status, StatusCode::CREATED);

    let seeded: Vec<(String,)> = sqlx::query_as(
        "SELECT source_id FROM traject_corpus_sources
         WHERE traject_id = $1 AND NOT is_writable_own",
    )
    .bind(traject.id)
    .fetch_all(&db.pool)
    .await
    .unwrap();
    assert_eq!(seeded, vec![(CENTRAL.to_string(),)]);
    load.abort();
}

#[tokio::test]
async fn a_source_without_a_backend_is_left_out_until_it_has_one() {
    let server = MockServer::start().await;
    // With a token, setting up the backend checks the branch first.
    let branch_check = format!("/repos/example-org/{CENTRAL}/git/ref/heads/main");
    Mock::given(method("GET"))
        .and(path(branch_check.as_str()))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(branch_check.as_str()))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    mount_body(&server, CENTRAL, LAW).await;
    let github = github_settings(
        &server.uri(),
        &[("CORPUS_AUTH_CENTRAL_CORPUS_TOKEN", "example-token")],
    );
    // `load_all`, so its laws would be there without the backend too.
    let corpus = CorpusState::loading(registry(&[CENTRAL], &[CENTRAL]), github);
    let state = state_with(corpus, None);
    let load = tokio::spawn(load_after_startup(
        state.clone(),
        HashSet::new(),
        Duration::from_millis(500),
    ));

    wait_for(&state, |c| !c.index_failures.is_empty()).await;
    let failed = state.corpus.snapshot();
    assert!(failed.loading);
    assert!(failed.backends.is_empty());
    assert!(failed.source_map.is_empty());

    load.await.unwrap();
    let corpus = state.corpus.snapshot();
    assert!(!corpus.loading);
    assert!(corpus.backends.contains_key(CENTRAL));
    assert!(holds_body(&corpus, LAW));
}

#[tokio::test]
async fn a_failing_load_all_source_does_not_stop_another() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, ResponseTemplate::new(500)).await;
    mount_tree(&server, SECOND, tree(SECOND_LAW)).await;
    mount_body(&server, SECOND, SECOND_LAW).await;
    let repos = [CENTRAL, SECOND];
    let github = github_settings(&server.uri(), &[]);
    let state = state_with(CorpusState::loading(registry(&repos, &repos), github), None);

    load_after_startup(state.clone(), HashSet::new(), Duration::from_millis(1)).await;

    let corpus = state.corpus.snapshot();
    assert!(!corpus.loading);
    assert!(holds_body(&corpus, SECOND_LAW));
    let failed: Vec<&String> = corpus.index_failures.keys().collect();
    assert_eq!(failed, [CENTRAL]);

    // The first load, and the five retries.
    let listings = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.url.path() == tree_path(CENTRAL))
        .count();
    assert_eq!(listings, 1 + 5);
}

#[tokio::test]
async fn a_load_all_source_whose_files_cannot_be_fetched_is_not_an_empty_source() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    fail_body(&server, CENTRAL, LAW, 1).await;
    mount_body(&server, CENTRAL, LAW).await;
    let github = github_settings(&server.uri(), &[]);
    let corpus = CorpusState::loading(registry(&[CENTRAL], &[CENTRAL]), github);
    let state = state_with(corpus, None);
    let load = tokio::spawn(load_after_startup(
        state.clone(),
        HashSet::new(),
        Duration::from_millis(500),
    ));

    wait_for(&state, |c| c.index_failures.contains_key(CENTRAL)).await;
    assert!(state.corpus.snapshot().loading);

    load.await.unwrap();
    let corpus = state.corpus.snapshot();
    assert!(!corpus.loading);
    assert!(holds_body(&corpus, LAW));
}

#[tokio::test]
async fn a_favourite_that_cannot_be_fetched_is_tried_again() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    fail_body(&server, CENTRAL, LAW, 2).await;
    mount_body(&server, CENTRAL, LAW).await;
    let state = starting_state(&server, &[CENTRAL], None);

    // No source fails: only the body of the favourite does.
    load_after_startup(state.clone(), HashSet::from([LAW.to_string()]), RETRY).await;

    assert!(holds_body(&state.corpus.snapshot(), LAW));
}

#[tokio::test]
async fn a_reload_that_would_lose_laws_leaves_the_corpus_as_it_was() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    mount_tree(&server, SECOND, tree(SECOND_LAW)).await;
    let state = starting_state(&server, &[CENTRAL, SECOND], None);
    let app = app(&state);
    load_after_startup(state.clone(), HashSet::new(), RETRY).await;
    fail_tree(&server, CENTRAL, 1).await;

    let (status, _, _) = send(&app, Method::POST, "/api/corpus/reload").await;
    assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    let corpus = state.corpus.snapshot();
    assert!(corpus.source_map.get_law(LAW).is_some());
    assert!(corpus.source_map.get_law(SECOND_LAW).is_some());
    assert!(corpus.index_failures.is_empty());

    let (status, _, _) = send(&app, Method::POST, "/api/corpus/reload").await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_slow_read_holds_up_neither_a_reload_nor_the_registry() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    Mock::given(method("GET"))
        .and(path(body_path(CENTRAL, LAW)))
        .respond_with(ResponseTemplate::new(200).set_delay(HANG))
        .mount(&server)
        .await;
    let state = starting_state(&server, &[CENTRAL], None);
    let app = app(&state);
    load_after_startup(state.clone(), HashSet::new(), RETRY).await;

    let reader = app.clone();
    let read = tokio::spawn(async move { get(&reader, &format!("/api/corpus/laws/{LAW}")).await });
    tokio::time::timeout(Duration::from_secs(20), async {
        let body = body_path(CENTRAL, LAW);
        loop {
            let requests = server.received_requests().await.unwrap();
            if requests.iter().any(|r| r.url.path() == body) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the read should wait for GitHub");

    tokio::time::timeout(Duration::from_secs(10), async {
        let (status, _, _) = send(&app, Method::POST, "/api/corpus/reload").await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(get(&app, "/api/sources").await.0, StatusCode::OK);
    })
    .await
    .expect("a reload should not wait for a read");
    assert!(!read.is_finished());
    read.abort();
}

#[tokio::test]
async fn past_the_hourly_limit_a_law_route_says_so_and_a_reload_does_not_reset_it() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    // A failed read is not cached, so every open spends a fetch.
    Mock::given(method("GET"))
        .and(path(body_path(CENTRAL, LAW)))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;
    let state = starting_state(&server, &[CENTRAL], None);
    let app = app(&state);
    load_after_startup(state.clone(), HashSet::new(), RETRY).await;

    let law = format!("/api/corpus/laws/{LAW}");
    for _ in 0..1000 {
        assert_eq!(get(&app, &law).await.0, StatusCode::BAD_GATEWAY);
    }
    let (status, _, _) = send(&app, Method::POST, "/api/corpus/reload").await;
    assert_eq!(status, StatusCode::OK);

    let (status, headers, body) = get(&app, &law).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(headers["x-error-code"], "fetch_limit_reached");
    assert_eq!(headers.get("retry-after"), None);
    assert!(body.starts_with("Er worden nu te veel regelwerken opgevraagd"));
}

#[tokio::test]
async fn a_law_refused_for_a_conflict_is_not_kept_as_a_version() {
    let server = MockServer::start().await;
    // Both supply the law at the same priority, with another date.
    for (repo, date) in [(CENTRAL, "2024-01-01"), (SECOND, "2025-01-01")] {
        let file = format!("regulation/nl/wet/{LAW}/{date}.yaml");
        let listing = serde_json::json!({
            "sha": "tree",
            "truncated": false,
            "tree": [{ "path": file, "type": "blob", "sha": format!("blob-{repo}") }],
        });
        mount_tree(
            &server,
            repo,
            ResponseTemplate::new(200).set_body_json(listing),
        )
        .await;
        Mock::given(method("GET"))
            .and(path(format!("/repos/example-org/{repo}/contents/{file}")))
            .respond_with(
                ResponseTemplate::new(200).set_body_string(format!("$id: {LAW}\nname: {repo}\n")),
            )
            .mount(&server)
            .await;
    }
    let repos = [CENTRAL, SECOND];
    let sources = registry(&repos, &[SECOND])
        .sources()
        .iter()
        .cloned()
        .map(|mut source| {
            source.priority = 1;
            source
        })
        .collect();

    let loaded = CorpusRegistry::from_sources(sources)
        .load_bodies(
            &HashSet::from([LAW.to_string()]),
            &github_settings(&server.uri(), &[]),
            "2026-01-01",
        )
        .await;

    let versions = loaded.source_map.get_law_versions(LAW).unwrap();
    let from: Vec<&str> = versions.iter().map(|v| v.source_id.as_str()).collect();
    assert_eq!(from, [CENTRAL]);
    assert_eq!(
        loaded.source_map.get_law(LAW).unwrap().name.as_deref(),
        Some(CENTRAL)
    );
    // The refused law leaves the `load_all` source incomplete. Nothing failed
    // to be fetched.
    let failed: Vec<&str> = loaded
        .failures
        .iter()
        .map(|f| f.source_id.as_str())
        .collect();
    assert_eq!(failed, [SECOND]);
    assert!(loaded.unread.sources.is_empty());
    assert!(loaded.unread.laws.is_empty());
}

/// The source that supplies the current version of `law_id`.
fn supplier(state: &AppState, law_id: &str) -> Option<String> {
    let corpus = state.corpus.snapshot();
    let law = corpus.source_map.get_law(law_id)?;
    Some(law.source_id.clone())
}

/// [`SECOND`] under a `load_all` source, [`CENTRAL`], that has [`LAW`] and a
/// law whose file can never be fetched, so it stays incomplete.
async fn state_with_an_incomplete_source(server: &MockServer) -> AppState {
    mount_tree(server, CENTRAL, tree_of(&[LAW, "wet_kapot"])).await;
    mount_body(server, CENTRAL, LAW).await;
    fail_body(server, CENTRAL, "wet_kapot", 1000).await;
    let github = github_settings(&server.uri(), &[]);
    let registry = registry(&[CENTRAL, SECOND], &[CENTRAL]);
    state_with(CorpusState::loading(registry, github), None)
}

#[tokio::test]
async fn a_source_that_cannot_be_listed_is_not_replaced_by_a_lower_priority() {
    let server = MockServer::start().await;
    let state = state_with_an_incomplete_source(&server).await;
    mount_tree(&server, SECOND, tree(LAW)).await;
    mount_body(&server, SECOND, LAW).await;
    let app = app(&state);
    assert_eq!(reload_status(&app).await, StatusCode::OK);
    assert_eq!(supplier(&state, LAW).as_deref(), Some(CENTRAL));

    // The source already counted as failed, so this is not a new failure.
    replace_tree(&server, CENTRAL, ResponseTemplate::new(500)).await;
    assert_eq!(reload_status(&app).await, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(supplier(&state, LAW).as_deref(), Some(CENTRAL));
}

#[tokio::test]
async fn a_removal_is_an_update_while_another_law_of_that_source_fails() {
    let server = MockServer::start().await;
    let state = state_with_an_incomplete_source(&server).await;
    mount_tree(&server, SECOND, tree(SECOND_LAW)).await;
    let app = app(&state);
    assert_eq!(reload_status(&app).await, StatusCode::OK);

    replace_tree(&server, CENTRAL, tree("wet_kapot")).await;
    replace_tree(&server, SECOND, tree_of(&[SECOND_LAW, "wet_nieuw"])).await;
    assert_eq!(reload_status(&app).await, StatusCode::OK);
    assert_eq!(supplier(&state, LAW), None);
    assert_eq!(supplier(&state, "wet_nieuw").as_deref(), Some(SECOND));
}

#[tokio::test]
async fn a_move_is_an_update_while_an_unrelated_source_is_down() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    mount_tree(&server, SECOND, tree(SECOND_LAW)).await;
    mount_tree(&server, "down", ResponseTemplate::new(500)).await;
    mount_body(&server, CENTRAL, LAW).await;
    mount_body(&server, SECOND, LAW).await;
    let github = github_settings(&server.uri(), &[]);
    let registry = registry(&[CENTRAL, SECOND, "down"], &[CENTRAL]);
    let state = state_with(CorpusState::loading(registry, github), None);
    let app = app(&state);
    assert_eq!(reload_status(&app).await, StatusCode::OK);
    assert_eq!(supplier(&state, LAW).as_deref(), Some(CENTRAL));

    replace_tree(&server, CENTRAL, tree_of(&[])).await;
    replace_tree(&server, SECOND, tree_of(&[SECOND_LAW, LAW])).await;
    assert_eq!(reload_status(&app).await, StatusCode::OK);
    assert_eq!(supplier(&state, LAW).as_deref(), Some(SECOND));
}

#[tokio::test]
async fn a_reload_keeps_the_loaded_bodies_and_refuses_to_lose_one() {
    let server = MockServer::start().await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    mount_body(&server, CENTRAL, LAW).await;
    let state = starting_state(&server, &[CENTRAL], None);
    let app = app(&state);
    load_after_startup(state.clone(), HashSet::from([LAW.to_string()]), RETRY).await;

    // The favourites are not passed again: it fetches what was loaded.
    assert_eq!(reload_status(&app).await, StatusCode::OK);
    assert!(holds_body(&state.corpus.snapshot(), LAW));

    // The law is listed, but its body cannot be fetched.
    Mock::given(method("GET"))
        .and(path(body_path(CENTRAL, LAW)))
        .respond_with(ResponseTemplate::new(403))
        .up_to_n_times(1)
        .with_priority(1)
        .mount(&server)
        .await;
    assert_eq!(reload_status(&app).await, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(holds_body(&state.corpus.snapshot(), LAW));

    // Listing fails for the bodies, and works again for the paths.
    fail_tree(&server, CENTRAL, 1).await;
    assert_eq!(reload_status(&app).await, StatusCode::INTERNAL_SERVER_ERROR);
    assert!(holds_body(&state.corpus.snapshot(), LAW));

    assert_eq!(reload_status(&app).await, StatusCode::OK);
    assert!(holds_body(&state.corpus.snapshot(), LAW));
}

#[tokio::test]
async fn a_reload_keeps_the_backends_it_has() {
    let server = MockServer::start().await;
    let branch_check = format!("/repos/example-org/{CENTRAL}/git/ref/heads/main");
    Mock::given(method("GET"))
        .and(path(branch_check.as_str()))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    let github = github_settings(
        &server.uri(),
        &[("CORPUS_AUTH_CENTRAL_CORPUS_TOKEN", "example-token")],
    );
    let corpus = CorpusState::loading(registry(&[CENTRAL], &[]), github);
    let state = state_with(corpus, None);
    let app = app(&state);

    for _ in 0..2 {
        assert_eq!(reload_status(&app).await, StatusCode::OK);
    }
    assert_eq!(requests_to(&server, &branch_check).await, 1);
}

#[tokio::test]
async fn the_startup_load_stops_when_a_manual_reload_was_first() {
    let server = MockServer::start().await;
    fail_tree(&server, CENTRAL, 1).await;
    mount_tree(&server, CENTRAL, tree(LAW)).await;
    let state = starting_state(&server, &[CENTRAL], None);
    let app = app(&state);
    let load = tokio::spawn(load_after_startup(
        state.clone(),
        HashSet::new(),
        Duration::from_millis(500),
    ));
    wait_for(&state, |c| !c.index_failures.is_empty()).await;

    // The attempt publishes its failure just before it releases the lock.
    while reload_status(&app).await == StatusCode::TOO_MANY_REQUESTS {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(!state.corpus.snapshot().loading);
    let listings = requests_to(&server, &tree_path(CENTRAL)).await;

    load.await.unwrap();
    assert_eq!(requests_to(&server, &tree_path(CENTRAL)).await, listings);
}
