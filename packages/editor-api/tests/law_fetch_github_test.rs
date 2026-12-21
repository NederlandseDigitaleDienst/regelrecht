//! `law_fetch::finish_fetch` on a traject repository written over the GitHub
//! API, where the commit can fail after the text is there.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{
    app_state_with_github, github_settings, insert_traject, seed_account_record, session_for,
    traject_ref,
};

use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header::COOKIE};
use pretty_assertions::assert_eq;
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use regelrecht_editor_api::error::ErrorCode;
use regelrecht_editor_api::github_oauth::{self, GithubOAuth};
use regelrecht_editor_api::law_fetch::{FetchState, finish_fetch};
use regelrecht_pipeline::job_queue::claim_job;
use regelrecht_pipeline::law_convert::{GeneratedLaw, validate_law_yaml};
use regelrecht_pipeline::law_fetch;
use regelrecht_pipeline::models::JobType;
use regelrecht_pipeline::test_utils::TestDb;
use regelrecht_shared::SCHEMA_URL;

const REPO: &str = "/repos/example-org/example-traject-repo";
const LAW_ID: &str = "voorbeeldregeling";

fn law() -> GeneratedLaw {
    let yaml = format!(
        "$schema: {SCHEMA_URL}\n$id: {LAW_ID}\nregulatory_layer: WET\n\
         publication_date: '2025-01-01'\nvalid_from: '2025-01-01'\n\
         url: https://wetten.overheid.nl/BWBR0000001/2025-01-01\nbwb_id: BWBR0000001\n\
         name: Voorbeeldregeling\narticles:\n  - number: '1'\n    text: Voorbeeldtekst.\n    \
         url: https://wetten.overheid.nl/BWBR0000001/2025-01-01#Artikel1\n"
    );
    let meta = validate_law_yaml(&yaml).unwrap();
    GeneratedLaw { yaml, meta }
}

/// An empty branch, on which the first `failures` commits get `status`.
async fn repository(status: u16, failures: u64) -> MockServer {
    let server = MockServer::start().await;
    for (at, body) in [
        (
            "",
            json!({ "full_name": "example-org/example-traject-repo" }),
        ),
        (
            "/git/trees/traject-voorbeeld",
            json!({ "sha": "tree", "truncated": false, "tree": [] }),
        ),
        (
            "/git/ref/heads/traject-voorbeeld",
            json!({ "ref": "refs/heads/traject-voorbeeld", "object": { "sha": "branch" } }),
        ),
        ("/compare/main...traject-voorbeeld", json!({ "files": [] })),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("{REPO}{at}")))
            .and(header("authorization", "Bearer user-token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(&server)
            .await;
    }
    Mock::given(method("PUT"))
        .respond_with(ResponseTemplate::new(status).set_body_json(json!({ "message": "no" })))
        .up_to_n_times(failures)
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path(format!(
            "{REPO}/contents/regulation/nl/wet/{LAW_ID}/2025-01-01.yaml"
        )))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({
            "content": { "sha": "new" },
            "commit": { "sha": "commit" },
        })))
        .mount(&server)
        .await;
    server
}

/// Finish the same fetch twice, on a repository that refuses the first commit.
async fn finish_twice(
    status: u16,
    failures: u64,
) -> [Result<(StatusCode, FetchState), (StatusCode, Option<ErrorCode>)>; 2] {
    let server = repository(status, failures).await;
    let db = TestDb::new().await;
    let account = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
    let traject_id = insert_traject(&db.pool, account.id).await;
    sqlx::query(
        "INSERT INTO traject_corpus_sources
         (traject_id, source_id, name, source_type,
          gh_owner, gh_repo, gh_branch, gh_base_branch, priority, auth_ref, is_writable_own)
         VALUES ($1, 'traject-own-test', 'Eigen repo', 'github'::corpus_source_type,
                 'example-org', 'example-traject-repo', 'traject-voorbeeld', 'main',
                 0, 'example-unset-token-ref', TRUE)",
    )
    .bind(traject_id)
    .execute(&db.pool)
    .await
    .unwrap();
    let oauth = GithubOAuth::for_tests(true);
    let state = app_state_with_github(
        Some(db.pool.clone()),
        Some(oauth.clone()),
        github_settings(&server.uri(), &[]),
    );
    let mut headers = HeaderMap::new();
    let cookie = github_oauth::seal_token_cookie_for_tests(&oauth, account.id, "user-token");
    headers.insert(COOKIE, HeaderValue::from_str(&cookie).unwrap());

    let traject_ref = traject_ref(traject_id);
    let job = law_fetch::request(
        &db.pool,
        traject_id,
        &traject_ref,
        "BWBR0000001",
        account.id,
    )
    .await
    .unwrap()
    .unwrap();
    claim_job(&db.pool, Some(JobType::TrajectHarvest))
        .await
        .unwrap()
        .unwrap();
    law_fetch::finish(&db.pool, job, Ok(law())).await.unwrap();

    let finish = async || {
        finish_fetch(
            State(state.clone()),
            Extension(account.clone()),
            session_for(&account.person_sub).await,
            Path((traject_ref.clone(), job)),
            headers.clone(),
        )
        .await
        .map(|(status, body)| (status, body.0))
        .map_err(|e| (e.status, e.code))
    };
    [finish().await, finish().await]
}

fn done() -> (StatusCode, FetchState) {
    let law_id = LAW_ID.to_string();
    (StatusCode::CREATED, FetchState::Done { law_id })
}

#[tokio::test]
async fn another_commit_in_between_is_no_reason_to_call_the_law_present() {
    // The backend tries a refused commit once more by itself.
    assert_eq!(
        finish_twice(409, 2).await,
        [Err((StatusCode::CONFLICT, None)), Ok(done())]
    );
}

#[tokio::test]
async fn a_commit_that_failed_can_be_tried_again() {
    let [first, second] = finish_twice(500, 1).await;
    assert!(first.unwrap_err().0.is_server_error());
    assert_eq!(second, Ok(done()));
}
