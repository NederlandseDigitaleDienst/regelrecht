//! A traject reads a law from a GitHub source pinned to a tag, and a save
//! lands in the traject's own source. GitHub is played by wiremock and knows
//! only the tag, so a read of `gh_branch` finds nothing.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{
    TEST_EMAIL, TEST_NAME, app_state_with_github, contents_file_json, github_settings,
    local_traject, seed_account_record, session_for, traject_ref,
};

use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, header::ETAG, header::IF_MATCH};
use pretty_assertions::assert_eq;
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use regelrecht_editor_api::corpus_handlers::{get_traject_corpus_law, save_law};
use regelrecht_pipeline::test_utils::TestDb;

const REPO: &str = "/repos/example-org/regelrecht-corpus-example";
const COMMIT: &str = "1111111111111111111111111111111111111111";
const LAW_PATH: &str = "wet/wet_een/2025-01-01.yaml";
const LAW_BODY: &str = "$id: wet_een\nname: Stand van de tag\n";

async fn github() -> MockServer {
    let server = MockServer::start().await;
    let get = || Mock::given(method("GET")).and(header("authorization", "Bearer server-token"));
    get()
        .and(path(format!("{REPO}/commits/v1.0%2Bx")))
        .respond_with(ResponseTemplate::new(200).set_body_string(COMMIT))
        .mount(&server)
        .await;
    get()
        .and(path(format!("{REPO}/git/trees/{COMMIT}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "sha": "root",
            "truncated": false,
            "tree": [{ "path": LAW_PATH, "type": "blob", "sha": "blob" }],
        })))
        .mount(&server)
        .await;
    get()
        .and(path(format!("{REPO}/contents/{LAW_PATH}")))
        .and(query_param("ref", "v1.0+x"))
        .respond_with(ResponseTemplate::new(200).set_body_json(contents_file_json(
            "2025-01-01.yaml",
            LAW_PATH,
            LAW_BODY,
        )))
        .mount(&server)
        .await;
    server
}

#[tokio::test]
async fn a_traject_reads_a_pinned_source_and_saves_in_its_own() {
    let db = TestDb::new().await;
    let account = seed_account_record(&db.pool, TEST_EMAIL, TEST_NAME).await;
    let server = github().await;
    let state = app_state_with_github(
        Some(db.pool.clone()),
        None,
        github_settings(
            &server.uri(),
            &[("CORPUS_AUTH_PINNED_TOKEN", "server-token")],
        ),
    );
    let own = tempfile::tempdir().unwrap();
    let traject_id = local_traject(&db.pool, account.id, own.path()).await;
    sqlx::query(
        "INSERT INTO traject_corpus_sources
         (traject_id, source_id, name, source_type,
          gh_owner, gh_repo, gh_branch, gh_ref, priority, auth_ref, is_writable_own)
         VALUES ($1, 'pinned', 'Vastgezet', 'github'::corpus_source_type,
                 'example-org', 'regelrecht-corpus-example', 'main', 'v1.0+x',
                 2, 'pinned', FALSE)",
    )
    .bind(traject_id)
    .execute(&db.pool)
    .await
    .unwrap();
    let at = (traject_ref(traject_id), "wet_een".to_string());

    let (_, headers, body) = get_traject_corpus_law(
        State(state.clone()),
        Extension(account.clone()),
        session_for(&account.person_sub).await,
        Path(at.clone()),
        HeaderMap::new(),
    )
    .await
    .unwrap();
    assert_eq!(body, LAW_BODY);

    let (_, etag) = headers.iter().find(|(name, _)| name == ETAG).unwrap();
    let edited = "$id: wet_een\nname: Bewerkt\n";
    save_law(
        State(state),
        Extension(account.clone()),
        session_for(&account.person_sub).await,
        Path(at),
        HeaderMap::from_iter([(IF_MATCH, etag.parse().unwrap())]),
        edited.to_string(),
    )
    .await
    .unwrap();
    let saved = std::fs::read_to_string(own.path().join(LAW_PATH)).unwrap();
    assert_eq!(saved, edited);
}
