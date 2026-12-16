//! The corpus choice in the create-traject form: the repo list and the
//! read-only check. Neither needs a database; GitHub is a wiremock server.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::{Extension, Json};
use serde_json::{Value, json};
use uuid::Uuid;
use wiremock::matchers::{header as has_header, method, path, path_regex, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use regelrecht_editor_api::accounts::AccountRecord;
use regelrecht_editor_api::corpus_choice::{self, CorpusCheckRequest};
use regelrecht_editor_api::github_oauth::{GithubOAuth, seal_token_cookie_for_tests};
use regelrecht_editor_api::state::AppState;

use common::{app_state, app_state_with_github, github_settings};

const OWNER: &str = "example-org";
const REPO: &str = "regelrecht-corpus-example";
const REPO_PATH: &str = "/repos/example-org/regelrecht-corpus-example";
const SERVICE_TOKEN_VAR: &str = "CORPUS_AUTH_EXAMPLE_ORG_REGELRECHT_CORPUS_EXAMPLE_TOKEN";

const VALID_LAW: &str = "$id: wet_een
regulatory_layer: WET
publication_date: '2025-01-01'
valid_from: '2025-01-01'
articles:
  - number: '1'
    text: Een artikel.
";

fn account() -> AccountRecord {
    AccountRecord {
        id: Uuid::from_u128(7),
        person_sub: "sub-alice".to_string(),
        email: "alice@test.local".to_string(),
        name: "Alice".to_string(),
    }
}

fn oauth_for(server: &MockServer, required: bool) -> GithubOAuth {
    let mut oauth = GithubOAuth::for_tests(required);
    oauth.api_base = server.uri();
    oauth
}

fn linked(oauth: &GithubOAuth, token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::COOKIE,
        HeaderValue::from_str(&seal_token_cookie_for_tests(oauth, account().id, token)).unwrap(),
    );
    headers
}

async fn body_json(response: Response) -> (StatusCode, HeaderMap, Value) {
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, headers, serde_json::from_slice(&bytes).unwrap())
}

async fn options(state: &AppState, headers: HeaderMap) -> (StatusCode, HeaderMap, Value) {
    let response = corpus_choice::repo_options(State(state.clone()), Extension(account()), headers)
        .await
        .unwrap();
    body_json(response).await
}

fn check_req(base_branch: Option<&str>, repo_path: Option<&str>) -> CorpusCheckRequest {
    CorpusCheckRequest {
        repo_owner: OWNER.to_string(),
        repo_name: REPO.to_string(),
        base_branch: base_branch.map(str::to_string),
        repo_path: repo_path.map(str::to_string),
    }
}

async fn check(state: &AppState, headers: HeaderMap, req: CorpusCheckRequest) -> Value {
    let response = corpus_choice::check(
        State(state.clone()),
        Extension(account()),
        headers,
        Json(req),
    )
    .await
    .unwrap();
    let (status, headers, body) = body_json(response).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
    body
}

async fn mount_repo(server: &MockServer, token: &str, push: bool) {
    Mock::given(method("GET"))
        .and(path(REPO_PATH))
        .and(has_header(
            "authorization",
            format!("Bearer {token}").as_str(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "default_branch": "main",
            "private": true,
            "permissions": { "push": push, "pull": true },
        })))
        .mount(server)
        .await;
}

async fn mount_branches(server: &MockServer, names: &[&str]) {
    let body: Vec<Value> = names.iter().map(|n| json!({ "name": n })).collect();
    Mock::given(method("GET"))
        .and(path(format!("{REPO_PATH}/branches")))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

async fn mount_tree(server: &MockServer, files: &[&str]) {
    mount_tree_sized(server, files, 100).await;
}

async fn mount_tree_sized(server: &MockServer, files: &[&str], size: u64) {
    let tree: Vec<Value> = files
        .iter()
        .map(|p| json!({ "path": p, "type": "blob", "sha": format!("sha-{p}"), "size": size }))
        .collect();
    Mock::given(method("GET"))
        .and(path(format!("{REPO_PATH}/git/trees/main")))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "sha": "t", "truncated": false, "tree": tree })),
        )
        .mount(server)
        .await;
}

/// The repository at `main` as GitHub's tarball endpoint serves it, asked
/// for exactly `times` times.
async fn mount_archive(server: &MockServer, files: &[(&str, &str)], times: u64) {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut tar = tar::Builder::new(gz);
    for (file, text) in files {
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        tar.append_data(
            &mut header,
            format!("example-org-regelrecht-corpus-example-abc1234/{file}"),
            text.as_bytes(),
        )
        .unwrap();
    }
    let bytes = tar.into_inner().unwrap().finish().unwrap();
    Mock::given(method("GET"))
        .and(path(format!("{REPO_PATH}/tarball/main")))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(bytes))
        .expect(times)
        .mount(server)
        .await;
}

/// The check reads no file one by one.
async fn forbid_contents(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path_regex(format!("^{REPO_PATH}/contents/.*")))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(server)
        .await;
}

// ---------------------------------------------------------------------------
// The repo list
// ---------------------------------------------------------------------------

#[tokio::test]
async fn the_list_without_a_link_says_so_and_asks_github_nothing() {
    let server = MockServer::start().await;
    let state = app_state(None, Some(oauth_for(&server, true)));

    let (status, headers, body) = options(&state, HeaderMap::new()).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers.get(header::CACHE_CONTROL).unwrap(), "no-store");
    assert_eq!(body["link"], "missing");
    assert_eq!(body["repos"], json!([]));
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn the_list_without_oauth_is_unconfigured() {
    let state = app_state(None, None);
    let (_, _, body) = options(&state, HeaderMap::new()).await;
    assert_eq!(body["link"], "unconfigured");
}

#[tokio::test]
async fn the_list_uses_the_own_token_even_when_writes_do_not() {
    let server = MockServer::start().await;
    // Not required: writes would not use the user's token, the list still does.
    let oauth = oauth_for(&server, false);
    let state = app_state(None, Some(oauth.clone()));
    let repo = |owner: &str, name: &str, topics: &[&str]| {
        json!({
            "name": name, "owner": { "login": owner }, "private": true,
            "archived": false, "default_branch": "main", "description": null,
            "topics": topics, "permissions": { "push": true }
        })
    };
    Mock::given(method("GET"))
        .and(path("/user/repos"))
        .and(query_param("page", "1"))
        .and(has_header("authorization", "Bearer user-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            repo("example-org", "website", &[]),
            repo("MinBZK", "regelrecht-corpus", &[]),
            repo("example-org", "gemeente-corpus", &[]),
        ])))
        .expect(1)
        .mount(&server)
        .await;

    let (_, _, body) = options(&state, linked(&oauth, "user-token")).await;

    assert_eq!(body["link"], "linked");
    assert_eq!(body["complete"], true);
    let names: Vec<&str> = body["repos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["name"].as_str().unwrap())
        .collect();
    // Likely corpus first; the central corpus is not a repo option.
    assert_eq!(names, vec!["gemeente-corpus", "website"]);
    assert_eq!(body["repos"][0]["likely_corpus"], true);
}

#[tokio::test]
async fn a_failing_list_is_reported_apart_from_an_empty_one() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    Mock::given(method("GET"))
        .and(path("/user/repos"))
        .respond_with(ResponseTemplate::new(502))
        .mount(&server)
        .await;

    let (status, _, body) = options(&state, linked(&oauth, "user-token")).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["repos"], json!([]));
    assert_eq!(body["complete"], false);
    assert!(body["error"].is_string());
}

#[tokio::test]
async fn a_revoked_token_lists_as_expired() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    Mock::given(method("GET"))
        .and(path("/user/repos"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;

    let (_, _, body) = options(&state, linked(&oauth, "old")).await;
    assert_eq!(body["link"], "expired");
}

// ---------------------------------------------------------------------------
// The check
// ---------------------------------------------------------------------------

#[tokio::test]
async fn without_a_link_the_check_answers_200_never_428() {
    let server = MockServer::start().await;
    let state = app_state(None, Some(oauth_for(&server, true)));

    let body = check(&state, HeaderMap::new(), check_req(None, None)).await;

    assert_eq!(body["status"], "needs_link");
    assert_eq!(body["expired"], false);
    assert_eq!(body["repo_owner"], OWNER);
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn without_a_service_token_or_user_tokens_the_check_blocks() {
    let server = MockServer::start().await;
    let state = app_state(None, Some(oauth_for(&server, false)));

    let body = check(&state, HeaderMap::new(), check_req(None, None)).await;

    assert_eq!(body["status"], "blocked");
    assert!(
        body["message"]
            .as_str()
            .unwrap()
            .contains(SERVICE_TOKEN_VAR)
    );
}

#[tokio::test]
async fn the_check_counts_regelwerken_and_lists_what_cannot_be_executed() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    mount_repo(&server, "user-token", true).await;
    mount_branches(&server, &["develop", "main"]).await;
    mount_tree(
        &server,
        &[
            "README.md",
            "regulation/nl/wet/wet_een/2025-01-01.yaml",
            "regulation/nl/wet/wet_een/2026-01-01.yaml",
            "regulation/nl/wet/wet_twee/2025-01-01.yaml",
        ],
    )
    .await;
    mount_archive(
        &server,
        &[
            ("README.md", "# Voorbeeld"),
            ("regulation/nl/wet/wet_een/2025-01-01.yaml", VALID_LAW),
            ("regulation/nl/wet/wet_een/2026-01-01.yaml", VALID_LAW),
            ("regulation/nl/wet/wet_twee/2025-01-01.yaml", "geen: [yaml"),
        ],
        1,
    )
    .await;
    forbid_contents(&server).await;

    let body = check(
        &state,
        linked(&oauth, "user-token"),
        check_req(None, Some("regulation/nl")),
    )
    .await;

    assert_eq!(body["status"], "ready", "{body}");
    assert_eq!(body["checked_branch"], "main");
    assert_eq!(
        body["base_branch"],
        Value::Null,
        "the echo of a request without a branch"
    );
    assert_eq!(body["branches"], json!(["develop", "main"]));
    assert_eq!(body["regelwerken"], 2);
    assert_eq!(body["versions"], 3);
    assert_eq!(body["checked"], 3);
    assert_eq!(body["complete"], true);
    let failures = body["failures"].as_array().unwrap();
    assert_eq!(failures.len(), 1);
    assert_eq!(
        failures[0]["path"],
        "regulation/nl/wet/wet_twee/2025-01-01.yaml"
    );
    assert!(body.get("suggested_path").is_none());
}

#[tokio::test]
async fn an_archive_that_cannot_be_downloaded_leaves_the_check_incomplete() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    mount_repo(&server, "user-token", true).await;
    mount_branches(&server, &["main"]).await;
    mount_tree(
        &server,
        &[
            "wet/wet_een/2025-01-01.yaml",
            "wet/wet_twee/2025-01-01.yaml",
        ],
    )
    .await;
    Mock::given(method("GET"))
        .and(path(format!("{REPO_PATH}/tarball/main")))
        .respond_with(ResponseTemplate::new(500))
        .expect(1)
        .mount(&server)
        .await;

    let body = check(&state, linked(&oauth, "user-token"), check_req(None, None)).await;

    assert_eq!(body["status"], "ready");
    assert_eq!(body["versions"], 2);
    assert_eq!(body["checked"], 0);
    assert_eq!(body["complete"], false);
    assert_eq!(body["failures"], json!([]));
}

#[tokio::test]
async fn a_repository_over_the_cap_is_counted_from_the_tree_without_a_download() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    mount_repo(&server, "user-token", true).await;
    mount_branches(&server, &["main"]).await;
    mount_tree_sized(
        &server,
        &[
            "wet/wet_een/2025-01-01.yaml",
            "wet/wet_twee/2025-01-01.yaml",
        ],
        40 * 1024 * 1024,
    )
    .await;
    mount_archive(&server, &[], 0).await;
    forbid_contents(&server).await;

    let body = check(&state, linked(&oauth, "user-token"), check_req(None, None)).await;

    assert_eq!(body["status"], "ready");
    assert_eq!(body["regelwerken"], 2);
    assert_eq!(body["versions"], 2);
    assert_eq!(body["checked"], 0);
    assert_eq!(body["complete"], false);
}

#[tokio::test]
async fn nothing_under_the_subpath_offers_the_path_that_has_regelwerken() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    mount_repo(&server, "user-token", true).await;
    mount_branches(&server, &["main"]).await;
    mount_tree(&server, &["corpus/wet/wet_een/2025-01-01.yaml"]).await;

    let body = check(
        &state,
        linked(&oauth, "user-token"),
        check_req(None, Some("regulation/nl")),
    )
    .await;

    assert_eq!(body["status"], "ready");
    assert_eq!(body["versions"], 0);
    assert_eq!(body["suggested_path"], "corpus");
}

#[tokio::test]
async fn a_repo_without_commits_is_reported_empty_and_nothing_is_written() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    mount_repo(&server, "user-token", true).await;
    mount_branches(&server, &[]).await;
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(201))
        .expect(0)
        .mount(&server)
        .await;

    let body = check(&state, linked(&oauth, "user-token"), check_req(None, None)).await;

    assert_eq!(body["status"], "empty");
    assert_eq!(body["default_branch"], "main");
    assert_eq!(body["setup_link"], "linked");
}

#[tokio::test]
async fn an_empty_repo_with_another_base_branch_is_blocked() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    mount_repo(&server, "user-token", true).await;
    mount_branches(&server, &[]).await;

    let body = check(
        &state,
        linked(&oauth, "user-token"),
        check_req(Some("develop"), None),
    )
    .await;

    assert_eq!(body["status"], "blocked");
    assert_eq!(
        body["message"],
        "Deze repository is nog leeg. Bij het inrichten krijgt ze haar standaardbranch 'main'; \
         kies die als basis."
    );
}

#[tokio::test]
async fn an_empty_repo_checked_with_a_service_token_says_a_link_is_missing() {
    let server = MockServer::start().await;
    let state = app_state_with_github(
        None,
        Some(oauth_for(&server, false)),
        github_settings(&server.uri(), &[(SERVICE_TOKEN_VAR, "service-token")]),
    );
    mount_repo(&server, "service-token", true).await;
    mount_branches(&server, &[]).await;

    let body = check(&state, HeaderMap::new(), check_req(None, None)).await;

    assert_eq!(body["status"], "empty");
    assert_eq!(body["setup_link"], "missing");
}

#[tokio::test]
async fn no_push_access_blocks() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    mount_repo(&server, "user-token", false).await;

    let body = check(&state, linked(&oauth, "user-token"), check_req(None, None)).await;

    assert_eq!(body["status"], "blocked");
    assert!(body["message"].as_str().unwrap().contains("schrijftoegang"));
}

#[tokio::test]
async fn a_missing_repo_blocks() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    Mock::given(method("GET"))
        .and(path(REPO_PATH))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;

    let body = check(&state, linked(&oauth, "user-token"), check_req(None, None)).await;
    assert_eq!(body["status"], "blocked");
}

#[tokio::test]
async fn a_missing_branch_blocks() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    mount_repo(&server, "user-token", true).await;
    mount_branches(&server, &["main"]).await;

    let body = check(
        &state,
        linked(&oauth, "user-token"),
        check_req(Some("bestaat-niet"), None),
    )
    .await;

    assert_eq!(body["status"], "blocked");
    assert_eq!(body["base_branch"], "bestaat-niet");
}

#[tokio::test]
async fn github_not_answering_is_unavailable_not_blocked() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    mount_repo(&server, "user-token", true).await;
    Mock::given(method("GET"))
        .and(path_regex(r"/branches$"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;

    let body = check(&state, linked(&oauth, "user-token"), check_req(None, None)).await;
    assert_eq!(body["status"], "unavailable");
}

#[tokio::test]
async fn a_configured_service_token_wins_and_the_user_token_stays_out() {
    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state_with_github(
        None,
        Some(oauth.clone()),
        github_settings(&server.uri(), &[(SERVICE_TOKEN_VAR, "service-token")]),
    );
    mount_repo(&server, "service-token", true).await;
    mount_branches(&server, &["main"]).await;
    mount_tree(&server, &[]).await;

    let body = check(&state, linked(&oauth, "user-token"), check_req(None, None)).await;

    assert_eq!(body["status"], "ready");
    let requests = server.received_requests().await.unwrap();
    assert!(requests.iter().all(|r| {
        r.headers.get("authorization").and_then(|v| v.to_str().ok()) == Some("Bearer service-token")
    }));
}

#[tokio::test]
async fn the_central_repo_cannot_be_checked_as_a_user_repo() {
    let server = MockServer::start().await;
    let state = app_state(None, Some(oauth_for(&server, true)));
    let err = corpus_choice::check(
        State(state),
        Extension(account()),
        HeaderMap::new(),
        Json(CorpusCheckRequest {
            repo_owner: "MinBZK".to_string(),
            repo_name: "regelrecht-corpus".to_string(),
            base_branch: None,
            repo_path: None,
        }),
    )
    .await
    .unwrap_err();
    assert_eq!(err.status, StatusCode::BAD_REQUEST);
}

// ---------------------------------------------------------------------------
// Logs
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The log of every test in this file. A subscriber set for one thread
/// misses events whose callsites another test thread registered first, so
/// the capture is global.
fn captured_logs() -> &'static Captured {
    static CAPTURED: std::sync::OnceLock<Captured> = std::sync::OnceLock::new();
    CAPTURED.get_or_init(|| {
        let captured = Captured::default();
        let writer = captured.clone();
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::INFO)
            .with_writer(move || writer.clone())
            .init();
        captured
    })
}

#[tokio::test]
async fn failures_are_logged_without_the_repository_name() {
    let captured = captured_logs();

    let server = MockServer::start().await;
    let oauth = oauth_for(&server, true);
    let state = app_state(None, Some(oauth.clone()));
    mount_repo(&server, "user-token", true).await;
    mount_branches(&server, &["main"]).await;
    mount_tree(&server, &["wet/wet_een/2025-01-01.yaml"]).await;
    Mock::given(method("GET"))
        .and(path(format!("{REPO_PATH}/tarball/main")))
        .respond_with(ResponseTemplate::new(500).set_body_string(format!("{OWNER}/{REPO} failed")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/user/repos"))
        .respond_with(ResponseTemplate::new(500).set_body_string(format!("{OWNER}/{REPO} failed")))
        .mount(&server)
        .await;

    let body = check(&state, linked(&oauth, "user-token"), check_req(None, None)).await;
    assert_eq!(body["complete"], false);
    let (_, _, list) = options(&state, linked(&oauth, "user-token")).await;
    assert_eq!(list["complete"], false);

    let logs = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    assert!(logs.contains("api 500"), "the failures were logged: {logs}");
    assert!(
        !logs.contains(REPO),
        "a repository name reached the logs: {logs}"
    );
}
