//! A member whose own GitHub account has no rights on the traject's repo: the
//! refused save, and `GET /api/trajects/{ref}/repo-access`.
//!
//! GitHub is played by wiremock, which answers every request without a stub
//! with 404: what GitHub does for each path under a repo the token cannot
//! see.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{
    add_central_seed, app_state_with_github, github_settings, insert_traject, seed_account,
    session_for, traject_ref,
};

use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use pretty_assertions::assert_eq;
use sqlx::PgPool;
use uuid::Uuid;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use regelrecht_editor_api::accounts::AccountRecord;
use regelrecht_editor_api::corpus_handlers::save_law;
use regelrecht_editor_api::error::{ErrorCode, HandlerError};
use regelrecht_editor_api::github_oauth::{self, GithubOAuth};
use regelrecht_editor_api::state::AppState;
use regelrecht_editor_api::traject_repo_access::{
    RepoAccessStatus, TrajectRepoAccess, get_traject_repo_access,
};

use regelrecht_pipeline::test_utils::TestDb;

const LAW_ID: &str = "wet_voorbeeld_toegang";
const OWN_REPO: &str = "example-org/example-traject-repo";
const OWN_BRANCH: &str = "traject-voorbeeld";
/// The login `seal_token_cookie_for_tests` seals into the link cookie.
const LINKED_LOGIN: &str = "test-user";
const SERVICE_AUTH_REF: &str = "example-service-ref";
const SERVICE_TOKEN_VAR: &str = "CORPUS_AUTH_EXAMPLE_SERVICE_REF_TOKEN";

/// A traject with a GitHub writable-own source on [`OWN_REPO`] and a local
/// seed that plays the central corpus.
async fn seeded_traject(
    pool: &PgPool,
    owner_id: Uuid,
    seed_dir: &std::path::Path,
    auth_ref: &str,
) -> Uuid {
    let (gh_owner, gh_repo) = OWN_REPO.split_once('/').unwrap();
    let traject_id = insert_traject(pool, owner_id).await;
    sqlx::query(
        "INSERT INTO traject_corpus_sources
         (traject_id, source_id, name, source_type,
          gh_owner, gh_repo, gh_branch, gh_base_branch,
          priority, auth_ref, is_writable_own)
         VALUES ($1, 'traject-own-test', 'Eigen repo', 'github'::corpus_source_type,
                 $2, $3, $4, 'main',
                 0, $5, TRUE)",
    )
    .bind(traject_id)
    .bind(gh_owner)
    .bind(gh_repo)
    .bind(OWN_BRANCH)
    .bind(auth_ref)
    .execute(pool)
    .await
    .unwrap();
    add_central_seed(pool, traject_id, seed_dir).await;
    traject_id
}

fn write_central_law(central_dir: &std::path::Path) {
    let law_dir = central_dir.join("wet").join(LAW_ID);
    std::fs::create_dir_all(&law_dir).unwrap();
    std::fs::write(
        law_dir.join("2025-01-01.yaml"),
        format!("$id: {LAW_ID}\nname: Seed-versie\n"),
    )
    .unwrap();
}

struct Fixture {
    state: AppState,
    account: AccountRecord,
    sub: String,
    tref: String,
    oauth: GithubOAuth,
    _db: TestDb,
    _central: tempfile::TempDir,
}

impl Fixture {
    async fn new(server: &MockServer, user_token_mode: bool, server_token: bool) -> Self {
        let db = TestDb::new().await;
        let central = tempfile::tempdir().unwrap();
        write_central_law(central.path());

        let oauth = GithubOAuth::for_tests(user_token_mode);
        let tokens: &[(&str, &str)] = if server_token {
            &[(SERVICE_TOKEN_VAR, "service-token")]
        } else {
            &[]
        };
        let state = app_state_with_github(
            Some(db.pool.clone()),
            Some(oauth.clone()),
            github_settings(&server.uri(), tokens),
        );
        let (owner_id, sub) = seed_account(&db.pool, "alice@test.local").await;
        let account = AccountRecord {
            id: owner_id,
            person_sub: sub.clone(),
            email: "alice@test.local".to_string(),
            name: "Test User".to_string(),
        };
        let auth_ref = if server_token {
            SERVICE_AUTH_REF
        } else {
            "example-unset-token-ref"
        };
        let traject_id = seeded_traject(&db.pool, owner_id, central.path(), auth_ref).await;
        Self {
            state,
            account,
            sub,
            tref: traject_ref(traject_id),
            oauth,
            _db: db,
            _central: central,
        }
    }

    fn linked_headers(&self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::COOKIE,
            HeaderValue::from_str(&github_oauth::seal_token_cookie_for_tests(
                &self.oauth,
                self.account.id,
                "user-token",
            ))
            .unwrap(),
        );
        headers
    }

    async fn save(&self, headers: HeaderMap) -> Result<axum::response::Response, HandlerError> {
        save_law(
            State(self.state.clone()),
            Extension(self.account.clone()),
            session_for(&self.sub).await,
            Path((self.tref.clone(), LAW_ID.to_string())),
            headers,
            format!("$id: {LAW_ID}\nname: Bewerkt\n"),
        )
        .await
    }

    async fn repo_access(&self, headers: HeaderMap) -> TrajectRepoAccess {
        get_traject_repo_access(
            State(self.state.clone()),
            session_for(&self.sub).await,
            Extension(self.account.clone()),
            Path(self.tref.clone()),
            headers,
        )
        .await
        .expect("the access check answers with a status, not an error")
        .0
    }
}

async fn mount_repo_lookup(server: &MockServer, response: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(format!("/repos/{OWN_REPO}")))
        .and(header("authorization", "Bearer user-token"))
        .respond_with(response)
        .mount(server)
        .await;
}

async fn mount_branch_exists(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path(format!(
            "/repos/{OWN_REPO}/git/ref/heads/{OWN_BRANCH}"
        )))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "ref": format!("refs/heads/{OWN_BRANCH}"),
            "object": { "sha": "branch-sha" },
        })))
        .mount(server)
        .await;
}

fn repo_with_push(push: bool) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(serde_json::json!({
        "full_name": OWN_REPO,
        "default_branch": "main",
        "private": true,
        "permissions": { "push": push, "pull": true },
    }))
}

async fn received_writes(server: &MockServer) -> Vec<String> {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| matches!(r.method.as_str(), "PUT" | "POST" | "DELETE"))
        .map(|r| format!("{} {}", r.method, r.url.path()))
        .collect()
}

fn assert_names_the_repo(err: &HandlerError) {
    assert_eq!(
        err.status,
        StatusCode::FORBIDDEN,
        "expected a 403, got: {} {}",
        err.status,
        err.message
    );
    assert_eq!(err.code, Some(ErrorCode::RepoAccessDenied));
    assert_eq!(
        err.message,
        format!(
            "Je gekoppelde GitHub-account heeft geen schrijftoegang tot {OWN_REPO}. Vraag de \
             eigenaar van het traject of een beheerder van de repository om dat account \
             schrijftoegang te geven. Tot die tijd kun je in dit traject niet opslaan. Is de \
             toegang net gegeven, probeer het dan over een minuut opnieuw."
        )
    );
}

/// Status, `X-Error-Code` and body of a save through `router()`, which unlike
/// a direct `save_law` call passes the layer that names the refused account.
async fn save_through_the_router(fixture: &Fixture) -> (StatusCode, Option<String>, String) {
    use axum::body::Body;
    use axum::http::Request;
    use axum::routing::get;
    use regelrecht_auth::handlers::{
        SESSION_KEY_AUTHENTICATED, SESSION_KEY_EMAIL, SESSION_KEY_EMAIL_VERIFIED, SESSION_KEY_NAME,
        SESSION_KEY_SUB,
    };
    use tower::ServiceExt;
    use tower_sessions::{Session, SessionManagerLayer};
    use tower_sessions_memory_store::MemoryStore;

    let (sub, email, name) = (
        fixture.sub.clone(),
        fixture.account.email.clone(),
        fixture.account.name.clone(),
    );
    let app = regelrecht_editor_api::router(fixture.state.clone())
        .route(
            "/test-seed",
            get(move |session: Session| async move {
                session
                    .insert(SESSION_KEY_AUTHENTICATED, true)
                    .await
                    .unwrap();
                session.insert(SESSION_KEY_SUB, sub).await.unwrap();
                session.insert(SESSION_KEY_EMAIL, email).await.unwrap();
                session
                    .insert(SESSION_KEY_EMAIL_VERIFIED, true)
                    .await
                    .unwrap();
                session.insert(SESSION_KEY_NAME, name).await.unwrap();
            }),
        )
        .layer(SessionManagerLayer::new(MemoryStore::default()));

    let seeded = app
        .clone()
        .oneshot(Request::get("/test-seed").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(seeded.status(), StatusCode::OK, "the seed route failed");
    let set_cookie = seeded
        .headers()
        .get("set-cookie")
        .expect("a session cookie");
    let session_cookie = set_cookie.to_str().unwrap();
    let session_cookie = session_cookie.split(';').next().unwrap_or(session_cookie);
    let link_cookie =
        github_oauth::seal_token_cookie_for_tests(&fixture.oauth, fixture.account.id, "user-token");

    let response = app
        .oneshot(
            Request::put(format!(
                "/api/trajects/{}/corpus/laws/{LAW_ID}",
                fixture.tref
            ))
            .header("cookie", format!("{session_cookie}; {link_cookie}"))
            .body(Body::from(format!("$id: {LAW_ID}\nname: Bewerkt\n")))
            .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let code = response
        .headers()
        .get("x-error-code")
        .map(|code| code.to_str().unwrap().to_string());
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    (status, code, String::from_utf8(body.to_vec()).unwrap())
}

#[tokio::test]
async fn a_refused_save_through_the_router_names_the_linked_login() {
    let server = MockServer::start().await;
    let fixture = Fixture::new(&server, true, false).await;

    let (status, code, body) = save_through_the_router(&fixture).await;

    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(code.as_deref(), Some("repo_access_denied"), "{body}");
    assert!(
        body.starts_with(&format!(
            "Je GitHub-account {LINKED_LOGIN} heeft geen schrijftoegang tot {OWN_REPO}."
        )),
        "{body}"
    );
}

/// With `If-Match` the first call to GitHub is the precondition read.
#[tokio::test]
async fn save_with_a_precondition_on_an_invisible_repo_names_the_repo() {
    let server = MockServer::start().await;
    let fixture = Fixture::new(&server, true, false).await;

    let mut headers = fixture.linked_headers();
    headers.insert(
        axum::http::header::IF_MATCH,
        HeaderValue::from_static("\"any-etag\""),
    );
    let err = fixture
        .save(headers)
        .await
        .expect_err("a save on an invisible repo must fail");

    assert_names_the_repo(&err);
    assert_eq!(
        received_writes(&server).await,
        Vec::<String>::new(),
        "the save stops at the read"
    );
}

/// Without `If-Match` the first call is the bootstrap of the traject branch.
#[tokio::test]
async fn blind_save_on_an_invisible_repo_names_the_repo() {
    let server = MockServer::start().await;
    let fixture = Fixture::new(&server, true, false).await;

    let err = fixture
        .save(fixture.linked_headers())
        .await
        .expect_err("a save on an invisible repo must fail");

    assert_names_the_repo(&err);
}

#[tokio::test]
async fn save_without_push_rights_names_the_repo() {
    let server = MockServer::start().await;
    mount_repo_lookup(&server, repo_with_push(false)).await;
    mount_branch_exists(&server).await;
    let fixture = Fixture::new(&server, true, false).await;

    let err = fixture
        .save(fixture.linked_headers())
        .await
        .expect_err("a save without push rights must fail");

    assert_names_the_repo(&err);
    assert_eq!(
        received_writes(&server).await,
        vec![format!(
            "PUT /repos/{OWN_REPO}/contents/wet/{LAW_ID}/2025-01-01.yaml"
        )],
        "the refusal comes from the PUT itself"
    );
}

#[tokio::test]
async fn save_without_a_link_still_asks_to_connect() {
    let server = MockServer::start().await;
    let fixture = Fixture::new(&server, true, false).await;

    let err = fixture
        .save(HeaderMap::new())
        .await
        .expect_err("a save without a link must fail");

    assert_eq!(err.status, StatusCode::PRECONDITION_REQUIRED);
}

#[tokio::test]
async fn repo_access_is_ok_when_the_linked_account_may_push() {
    let server = MockServer::start().await;
    mount_repo_lookup(&server, repo_with_push(true)).await;
    let fixture = Fixture::new(&server, true, false).await;

    let access = fixture.repo_access(fixture.linked_headers()).await;

    assert_eq!(access.status, RepoAccessStatus::Ok);
    assert_eq!(access.repo.as_deref(), Some(OWN_REPO));
    assert_eq!(access.github_login.as_deref(), Some(LINKED_LOGIN));
}

#[tokio::test]
async fn repo_access_is_no_access_when_the_repo_is_invisible() {
    let server = MockServer::start().await;
    let fixture = Fixture::new(&server, true, false).await;

    let access = fixture.repo_access(fixture.linked_headers()).await;

    assert_eq!(access.status, RepoAccessStatus::NoAccess);
    assert_eq!(access.repo.as_deref(), Some(OWN_REPO));
    assert_eq!(access.github_login.as_deref(), Some(LINKED_LOGIN));
}

#[tokio::test]
async fn repo_access_is_no_access_without_push_rights() {
    let server = MockServer::start().await;
    mount_repo_lookup(&server, repo_with_push(false)).await;
    let fixture = Fixture::new(&server, true, false).await;

    let access = fixture.repo_access(fixture.linked_headers()).await;

    assert_eq!(access.status, RepoAccessStatus::NoAccess);
}

#[tokio::test]
async fn repo_access_is_unknown_when_github_does_not_answer() {
    let server = MockServer::start().await;
    mount_repo_lookup(&server, ResponseTemplate::new(502)).await;
    let fixture = Fixture::new(&server, true, false).await;

    let access = fixture.repo_access(fixture.linked_headers()).await;

    assert_eq!(access.status, RepoAccessStatus::Unknown);
    assert_eq!(access.github_login.as_deref(), Some(LINKED_LOGIN));
}

#[tokio::test]
async fn repo_access_is_unknown_on_a_rate_limit() {
    let server = MockServer::start().await;
    mount_repo_lookup(
        &server,
        ResponseTemplate::new(403)
            .insert_header("x-ratelimit-remaining", "0")
            .set_body_string("API rate limit exceeded"),
    )
    .await;
    let fixture = Fixture::new(&server, true, false).await;

    let access = fixture.repo_access(fixture.linked_headers()).await;

    assert_eq!(access.status, RepoAccessStatus::Unknown);
}

#[tokio::test]
async fn repo_access_is_not_linked_without_a_github_link() {
    let server = MockServer::start().await;
    let fixture = Fixture::new(&server, true, false).await;

    let access = fixture.repo_access(HeaderMap::new()).await;

    assert_eq!(access.status, RepoAccessStatus::NotLinked);
    assert_eq!(access.repo.as_deref(), Some(OWN_REPO));
    assert_eq!(access.github_login, None);
}

#[tokio::test]
async fn repo_access_is_not_applicable_for_a_repo_with_a_server_token() {
    let server = MockServer::start().await;
    // A backend with a server token checks its branch when the traject is
    // built.
    mount_branch_exists(&server).await;
    let fixture = Fixture::new(&server, true, true).await;

    let access = fixture.repo_access(fixture.linked_headers()).await;

    assert_eq!(access.status, RepoAccessStatus::NotApplicable);
    assert_eq!(access.github_login, None);
}

#[tokio::test]
async fn repo_access_is_not_applicable_outside_user_token_mode() {
    let server = MockServer::start().await;
    let fixture = Fixture::new(&server, false, false).await;

    let access = fixture.repo_access(fixture.linked_headers()).await;

    assert_eq!(access.status, RepoAccessStatus::NotApplicable);
}
