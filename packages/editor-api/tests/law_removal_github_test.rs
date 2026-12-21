//! `law_removal` on a traject repository read and written over the GitHub
//! API with the member's own token. The content rules are in
//! `promote_law_test.rs`; here: files the branch inherited from its base are
//! left alone, the commits go out per file with the versions last, and a text
//! that is in no other source may go as long as its last commit added it.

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
use wiremock::matchers::{body_partial_json, header, method, path, path_regex, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use regelrecht_editor_api::accounts::AccountRecord;
use regelrecht_editor_api::github_oauth::{self, GithubOAuth};
use regelrecht_editor_api::law_removal;

use regelrecht_pipeline::test_utils::TestDb;

const LAW_ID: &str = "wet_voorbeeld_kopie";
const REPO: &str = "/repos/example-org/example-traject-repo";
const VERSION: &str = "2025-01-01.yaml";
const SCENARIO: &str = "scenarios/basis.feature";

/// Answer `GET {REPO}/{at}`, for the member's token only.
async fn answer(server: &MockServer, at: &str, body: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path(format!("{REPO}{at}")))
        .and(header("authorization", "Bearer user-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

/// The traject's branch and what surrounds it.
#[derive(Clone, Copy)]
struct Branch {
    /// What GitHub calls the difference between the branch's version and the
    /// base's.
    version_status: &'static str,
    /// The branch holds another version by the time of the DELETE. Otherwise a
    /// DELETE that names the version which was read succeeds.
    edited_meanwhile: bool,
    /// The central corpus has the same files. Without it the branch holds the
    /// version only.
    in_central: bool,
    /// What the last commit on the version did to it.
    last_commit: &'static str,
    /// The version has a model.
    modelled: bool,
}

const COPY: Branch = Branch {
    version_status: "added",
    edited_meanwhile: false,
    in_central: true,
    last_commit: "added",
    modelled: false,
};

const FETCHED: Branch = Branch {
    in_central: false,
    ..COPY
};

impl Branch {
    fn files(self) -> &'static [&'static str] {
        if self.in_central {
            &[VERSION, SCENARIO]
        } else {
            &[VERSION]
        }
    }

    fn body_of(self, file: &str) -> String {
        if file == VERSION {
            let model = if self.modelled {
                "    machine_readable: {}\n"
            } else {
                ""
            };
            format!("$id: {LAW_ID}\nname: Voorbeeld\narticles:\n  - number: '1'\n{model}")
        } else {
            "Feature: basis\n".to_string()
        }
    }
}

async fn mount_branch(server: &MockServer, branch: Branch) {
    let Branch {
        version_status,
        edited_meanwhile,
        ..
    } = branch;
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
        json!(json!([
            { "name": VERSION, "path": format!("{dir}/{VERSION}"), "sha": "s", "type": "file" },
            { "name": "scenarios", "path": format!("{dir}/scenarios"), "sha": "s", "type": "dir" },
        ]).as_array().unwrap()[..branch.files().len()]),
    )
    .await;
    Mock::given(method("GET"))
        .and(path(format!("{REPO}/commits")))
        .and(query_param("sha", "traject-voorbeeld"))
        .and(query_param("path", format!("{dir}/{VERSION}")))
        .and(header("authorization", "Bearer user-token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([{ "sha": "last" }])))
        .mount(server)
        .await;
    answer(
        server,
        "/commits/last",
        json!({ "files": [{
            "filename": format!("{dir}/{VERSION}"),
            "status": branch.last_commit,
            "sha": format!("sha-{VERSION}"),
        }] }),
    )
    .await;
    answer(
        server,
        &format!("/contents/{dir}/scenarios"),
        json!([{ "name": "basis.feature", "path": format!("{dir}/{SCENARIO}"), "sha": "s", "type": "file" }]),
    )
    .await;
    for file in branch.files() {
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
                    &branch.body_of(file),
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
            contents_file_json(name, &at, &branch.body_of(file)),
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

/// Ask for the status and remove, on `branch`.
/// Returns both answers and the files asked to be deleted over the API, in
/// order.
async fn status_and_remove(branch: Branch) -> (bool, StatusCode, Vec<String>) {
    let server = MockServer::start().await;
    mount_branch(&server, branch).await;
    let db = TestDb::new().await;
    let central = tempfile::tempdir().unwrap();
    for file in branch.files().iter().filter(|_| branch.in_central) {
        let at = central.path().join("wet").join(LAW_ID).join(file);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, branch.body_of(file)).unwrap();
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

    let status = law_removal::status(
        State(state.clone()),
        Extension(account.clone()),
        session_for(&sub).await,
        law(),
        headers.clone(),
    )
    .await
    .expect("the status is readable");
    let removed = law_removal::remove(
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
    (status.0.removable, removed, deleted)
}

#[tokio::test]
async fn a_copy_added_on_the_branch_is_deleted_with_the_versions_last() {
    assert_eq!(
        status_and_remove(COPY).await,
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
        status_and_remove(Branch {
            version_status: "modified",
            ..COPY
        })
        .await,
        (false, StatusCode::CONFLICT, vec![])
    );
}

#[tokio::test]
async fn an_edit_that_lands_after_the_check_is_kept() {
    // The one DELETE names the version that was read, and GitHub refuses it.
    assert_eq!(
        status_and_remove(Branch {
            edited_meanwhile: true,
            ..COPY
        })
        .await,
        (true, StatusCode::CONFLICT, vec![SCENARIO.to_string()])
    );
}

#[tokio::test]
async fn a_text_from_no_other_source_goes_while_its_last_commit_added_it() {
    assert_eq!(
        status_and_remove(FETCHED).await,
        (true, StatusCode::NO_CONTENT, vec![VERSION.to_string()])
    );
}

#[tokio::test]
async fn a_text_from_no_other_source_stays_once_someone_worked_on_it() {
    for worked_on in [
        Branch {
            last_commit: "modified",
            ..FETCHED
        },
        Branch {
            modelled: true,
            ..FETCHED
        },
    ] {
        assert_eq!(
            status_and_remove(worked_on).await,
            (false, StatusCode::CONFLICT, vec![])
        );
    }
}
