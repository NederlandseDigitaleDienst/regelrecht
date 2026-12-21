//! `unedited_copy` on a traject repository read and written over the GitHub
//! API with the member's own token. The content rules are in
//! `promote_law_test.rs`; here: files the branch inherited from its base are
//! left alone, and the commits go out per file with the versions last.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{
    add_central_seed, app_state_with_github, contents_file_json, github_settings, insert_traject,
    seed_account, session_for, traject_ref,
};

use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header::COOKIE};
use pretty_assertions::assert_eq;
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

use regelrecht_editor_api::accounts::AccountRecord;
use regelrecht_editor_api::github_oauth::{self, GithubOAuth};
use regelrecht_editor_api::unedited_copy;

use regelrecht_pipeline::test_utils::TestDb;

const LAW_ID: &str = "wet_voorbeeld_kopie";
const REPO: &str = "/repos/example-org/example-traject-repo";
const VERSION: &str = "2025-01-01.yaml";
const SCENARIO: &str = "scenarios/basis.feature";

fn body_of(file: &str) -> String {
    if file == VERSION {
        format!("$id: {LAW_ID}\nname: Voorbeeld\n")
    } else {
        "Feature: basis\n".to_string()
    }
}

/// Answer `GET {REPO}/{at}`, for the member's token only.
async fn answer(server: &MockServer, at: &str, body: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path(format!("{REPO}{at}")))
        .and(header("authorization", "Bearer user-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

/// A branch that holds the copy; `version_status` is what GitHub calls the
/// difference between the branch's version and the base's.
///
/// Only a DELETE that names the version which was read succeeds, unless
/// `edited_meanwhile`: then the branch holds another version by that time.
async fn mount_branch(server: &MockServer, version_status: &str, edited_meanwhile: bool) {
    let dir = format!("wet/{LAW_ID}");
    answer(
        server,
        "",
        json!({ "full_name": "example-org/example-traject-repo" }),
    )
    .await;
    answer(
        server,
        "/git/trees/traject-voorbeeld",
        json!({
            "sha": "tree",
            "truncated": false,
            "tree": [{ "path": format!("{dir}/{VERSION}"), "type": "blob", "sha": "blob" }],
        }),
    )
    .await;
    answer(
        server,
        "/git/ref/heads/traject-voorbeeld",
        json!({ "ref": "refs/heads/traject-voorbeeld", "object": { "sha": "branch" } }),
    )
    .await;
    answer(
        server,
        "/compare/main...traject-voorbeeld",
        json!({ "files": [
            { "filename": format!("{dir}/{VERSION}"), "status": version_status },
            { "filename": format!("{dir}/{SCENARIO}"), "status": "added" },
        ] }),
    )
    .await;
    answer(
        server,
        &format!("/contents/{dir}"),
        json!([
            { "name": VERSION, "path": format!("{dir}/{VERSION}"), "sha": "s", "type": "file" },
            { "name": "scenarios", "path": format!("{dir}/scenarios"), "sha": "s", "type": "dir" },
        ]),
    )
    .await;
    answer(
        server,
        &format!("/contents/{dir}/scenarios"),
        json!([{ "name": "basis.feature", "path": format!("{dir}/{SCENARIO}"), "sha": "s", "type": "file" }]),
    )
    .await;
    for file in [VERSION, SCENARIO] {
        let at = format!("{dir}/{file}");
        let name = file.rsplit('/').next().unwrap();
        if edited_meanwhile {
            // The status and the check before the delete read the copy; what
            // is read after the refused delete is the edit.
            Mock::given(method("GET"))
                .and(path(format!("{REPO}/contents/{at}")))
                .respond_with(ResponseTemplate::new(200).set_body_json(contents_file_json(
                    name,
                    &at,
                    &body_of(file),
                )))
                .up_to_n_times(2)
                .mount(server)
                .await;
            let mut edited = contents_file_json(name, &at, "bewerkt");
            edited["sha"] = json!("sha-edited");
            answer(server, &format!("/contents/{at}"), edited).await;
            continue;
        }
        answer(
            server,
            &format!("/contents/{at}"),
            contents_file_json(name, &at, &body_of(file)),
        )
        .await;
    }
    for name in [VERSION, "basis.feature"] {
        let sha = if edited_meanwhile {
            "sha-edited".to_string()
        } else {
            format!("sha-{name}")
        };
        Mock::given(method("DELETE"))
            .and(path_regex(format!("{name}$")))
            .and(header("authorization", "Bearer user-token"))
            .and(body_partial_json(json!({ "sha": sha })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "content": null })))
            .mount(server)
            .await;
    }
    Mock::given(method("DELETE"))
        .respond_with(ResponseTemplate::new(409).set_body_json(json!({ "message": "moved" })))
        .mount(server)
        .await;
}

/// Ask for the status and remove, on a branch as [`mount_branch`] makes it.
/// Returns both answers and the files asked to be deleted over the API, in
/// order.
async fn status_and_remove(
    version_status: &str,
    edited_meanwhile: bool,
) -> (bool, StatusCode, Vec<String>) {
    let server = MockServer::start().await;
    mount_branch(&server, version_status, edited_meanwhile).await;
    let db = TestDb::new().await;
    let central = tempfile::tempdir().unwrap();
    for file in [VERSION, SCENARIO] {
        let at = central.path().join("wet").join(LAW_ID).join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, body_of(file)).unwrap();
    }

    let (owner, sub) = seed_account(&db.pool, "alice@test.local").await;
    let traject_id = insert_traject(&db.pool, owner).await;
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
    add_central_seed(&db.pool, traject_id, central.path()).await;

    let oauth = GithubOAuth::for_tests(true);
    let state = app_state_with_github(
        Some(db.pool.clone()),
        Some(oauth.clone()),
        github_settings(&server.uri(), &[]),
    );
    let account = AccountRecord {
        id: owner,
        person_sub: sub.clone(),
        email: "alice@test.local".to_string(),
        name: "Test User".to_string(),
    };
    let mut headers = HeaderMap::new();
    let cookie = github_oauth::seal_token_cookie_for_tests(&oauth, owner, "user-token");
    headers.insert(COOKIE, HeaderValue::from_str(&cookie).unwrap());
    let law = || Path((traject_ref(traject_id), LAW_ID.to_string()));

    let status = unedited_copy::status(
        State(state.clone()),
        Extension(account.clone()),
        session_for(&sub).await,
        law(),
        headers.clone(),
    )
    .await
    .expect("the status is readable");
    let removed = unedited_copy::remove(
        State(state),
        Extension(account),
        session_for(&sub).await,
        law(),
        headers,
    )
    .await
    .unwrap_or_else(|e| e.status);

    let deleted = server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|r| r.method.as_str() == "DELETE")
        .map(|r| {
            r.url
                .path()
                .trim_start_matches(&format!("{REPO}/contents/wet/{LAW_ID}/"))
                .to_string()
        })
        .collect();
    (status.0.unedited, removed, deleted)
}

#[tokio::test]
async fn a_copy_added_on_the_branch_is_deleted_with_the_versions_last() {
    assert_eq!(
        status_and_remove("added", false).await,
        (
            true,
            StatusCode::NO_CONTENT,
            vec![SCENARIO.to_string(), VERSION.to_string()]
        )
    );
}

#[tokio::test]
async fn a_file_the_base_has_too_is_never_deleted() {
    assert_eq!(
        status_and_remove("modified", false).await,
        (false, StatusCode::CONFLICT, vec![])
    );
}

#[tokio::test]
async fn an_edit_that_lands_after_the_check_is_kept() {
    // The one DELETE names the version that was read, and GitHub refuses it.
    assert_eq!(
        status_and_remove("added", true).await,
        (true, StatusCode::CONFLICT, vec![SCENARIO.to_string()])
    );
}
