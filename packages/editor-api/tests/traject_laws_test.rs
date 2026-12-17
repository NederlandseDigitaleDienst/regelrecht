//! Integration tests for the list of picked regelwerken per traject
//! (`traject_laws`): the handlers behind `/api/trajects/{ref}/laws`, and the
//! promote and enrich requests that put a regelwerk on the list.
//!
//! Local sources only, handlers called directly, as in `promote_law_test.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{
    add_central_seed, empty_state, insert_traject, local_traject, seed_account_record, session_for,
    traject_ref,
};

use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pretty_assertions::assert_eq;
use sqlx::PgPool;
use uuid::Uuid;

use regelrecht_editor_api::accounts::AccountRecord;
use regelrecht_editor_api::corpus_handlers::promote_corpus_law;
use regelrecht_editor_api::state::AppState;
use regelrecht_editor_api::task_requests::request_enrich;
use regelrecht_editor_api::traject_laws;

use regelrecht_pipeline::test_utils::TestDb;

const LAW_ID: &str = "wet_voorbeeld_lijst";

async fn list(
    state: &AppState,
    account: &AccountRecord,
    tref: &str,
) -> Result<Vec<String>, StatusCode> {
    traject_laws::list(
        State(state.clone()),
        Extension(account.clone()),
        Path(tref.to_string()),
    )
    .await
    .map(|json| json.0)
    .map_err(|e| e.status)
}

async fn add(
    state: &AppState,
    account: &AccountRecord,
    tref: &str,
    law_id: &str,
) -> Result<StatusCode, StatusCode> {
    traject_laws::add(
        State(state.clone()),
        Extension(account.clone()),
        Path((tref.to_string(), law_id.to_string())),
    )
    .await
    .map_err(|e| e.status)
}

async fn remove(
    state: &AppState,
    account: &AccountRecord,
    tref: &str,
    law_id: &str,
) -> Result<StatusCode, StatusCode> {
    traject_laws::remove(
        State(state.clone()),
        Extension(account.clone()),
        Path((tref.to_string(), law_id.to_string())),
    )
    .await
    .map_err(|e| e.status)
}

/// One version of a fictional regelwerk under `dir`.
fn write_law(dir: &std::path::Path, law_id: &str) {
    let law_dir = dir.join("wet").join(law_id);
    std::fs::create_dir_all(&law_dir).unwrap();
    std::fs::write(
        law_dir.join("2025-01-01.yaml"),
        format!("$id: {law_id}\nname: Voorbeeld\narticles:\n  - number: '1'\n    text: Tekst.\n"),
    )
    .unwrap();
}

async fn picks(pool: &PgPool, traject_id: Uuid) -> Vec<(String, Option<Uuid>)> {
    sqlx::query_as(
        "SELECT law_id, added_by FROM traject_laws WHERE traject_id = $1 ORDER BY law_id",
    )
    .bind(traject_id)
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn adding_twice_keeps_one_entry_and_answers_no_content() {
    let db = TestDb::new().await;
    let state = empty_state(db.pool.clone());
    let alice = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
    let tref = traject_ref(insert_traject(&db.pool, alice.id).await);

    assert_eq!(
        add(&state, &alice, &tref, LAW_ID).await,
        Ok(StatusCode::CREATED)
    );
    assert_eq!(
        add(&state, &alice, &tref, LAW_ID).await,
        Ok(StatusCode::NO_CONTENT)
    );
    assert_eq!(
        list(&state, &alice, &tref).await,
        Ok(vec![LAW_ID.to_string()])
    );
}

#[tokio::test]
async fn a_full_list_refuses_a_new_law_but_not_a_repeat() {
    let db = TestDb::new().await;
    let state = empty_state(db.pool.clone());
    let alice = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
    let traject_id = insert_traject(&db.pool, alice.id).await;
    let tref = traject_ref(traject_id);
    sqlx::query(
        "INSERT INTO traject_laws (traject_id, law_id) \
         SELECT $1, 'wet_' || n FROM generate_series(1, 1000) AS n",
    )
    .bind(traject_id)
    .execute(&db.pool)
    .await
    .unwrap();

    assert_eq!(
        add(&state, &alice, &tref, "wet_1").await,
        Ok(StatusCode::NO_CONTENT)
    );
    assert_eq!(
        add(&state, &alice, &tref, "wet_extra").await,
        Err(StatusCode::CONFLICT)
    );
}

#[tokio::test]
async fn the_list_is_shared_by_members_and_refused_to_others() {
    let db = TestDb::new().await;
    let state = empty_state(db.pool.clone());
    let alice = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
    let bob = seed_account_record(&db.pool, "bob@test.local", "Bob").await;
    let mallory = seed_account_record(&db.pool, "mallory@test.local", "Mallory").await;
    let traject_id = insert_traject(&db.pool, alice.id).await;
    sqlx::query(
        "INSERT INTO traject_members (traject_id, account_id, role) VALUES ($1, $2, 'contributor')",
    )
    .bind(traject_id)
    .bind(bob.id)
    .execute(&db.pool)
    .await
    .unwrap();
    let tref = traject_ref(traject_id);

    add(&state, &alice, &tref, LAW_ID).await.unwrap();
    assert_eq!(
        list(&state, &bob, &tref).await,
        Ok(vec![LAW_ID.to_string()])
    );

    assert_eq!(
        list(&state, &mallory, &tref).await,
        Err(StatusCode::FORBIDDEN)
    );
    assert_eq!(
        add(&state, &mallory, &tref, "wet_x").await,
        Err(StatusCode::FORBIDDEN)
    );
    assert_eq!(
        remove(&state, &mallory, &tref, LAW_ID).await,
        Err(StatusCode::FORBIDDEN)
    );
    assert_eq!(
        picks(&db.pool, traject_id).await,
        vec![(LAW_ID.to_string(), Some(alice.id))]
    );
}

#[tokio::test]
async fn a_malformed_law_id_is_refused() {
    let db = TestDb::new().await;
    let state = empty_state(db.pool.clone());
    let alice = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
    let tref = traject_ref(insert_traject(&db.pool, alice.id).await);

    assert_eq!(
        add(&state, &alice, &tref, "").await,
        Err(StatusCode::BAD_REQUEST)
    );
    assert_eq!(
        add(&state, &alice, &tref, &"x".repeat(257)).await,
        Err(StatusCode::BAD_REQUEST)
    );
}

#[tokio::test]
async fn removing_leaves_other_laws_and_other_trajects_alone() {
    let db = TestDb::new().await;
    let state = empty_state(db.pool.clone());
    let alice = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
    let traject_a = insert_traject(&db.pool, alice.id).await;
    let traject_b = insert_traject(&db.pool, alice.id).await;
    let (tref_a, tref_b) = (traject_ref(traject_a), traject_ref(traject_b));

    add(&state, &alice, &tref_a, LAW_ID).await.unwrap();
    add(&state, &alice, &tref_a, "wet_ander").await.unwrap();
    add(&state, &alice, &tref_b, LAW_ID).await.unwrap();

    assert_eq!(
        remove(&state, &alice, &tref_a, LAW_ID).await,
        Ok(StatusCode::NO_CONTENT)
    );
    // Removing what is not on the list is no error either.
    assert_eq!(
        remove(&state, &alice, &tref_a, LAW_ID).await,
        Ok(StatusCode::NO_CONTENT)
    );

    assert_eq!(
        list(&state, &alice, &tref_a).await,
        Ok(vec!["wet_ander".to_string()])
    );
    assert_eq!(
        list(&state, &alice, &tref_b).await,
        Ok(vec![LAW_ID.to_string()])
    );
}

#[tokio::test]
async fn deleting_a_traject_deletes_its_list() {
    let db = TestDb::new().await;
    let state = empty_state(db.pool.clone());
    let alice = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
    let traject_id = insert_traject(&db.pool, alice.id).await;
    add(&state, &alice, &traject_ref(traject_id), LAW_ID)
        .await
        .unwrap();

    sqlx::query("DELETE FROM trajects WHERE id = $1")
        .bind(traject_id)
        .execute(&db.pool)
        .await
        .unwrap();

    assert_eq!(picks(&db.pool, traject_id).await, vec![]);
}

#[tokio::test]
async fn promoting_a_law_puts_it_on_the_list() {
    let db = TestDb::new().await;
    let state = empty_state(db.pool.clone());
    let alice = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
    let own = tempfile::tempdir().unwrap();
    let central = tempfile::tempdir().unwrap();
    write_law(central.path(), LAW_ID);
    let traject_id = local_traject(&db.pool, alice.id, own.path()).await;
    add_central_seed(&db.pool, traject_id, central.path()).await;

    let response = promote_corpus_law(
        State(state.clone()),
        Extension(alice.clone()),
        session_for(&alice.person_sub).await,
        Path((traject_ref(traject_id), LAW_ID.to_string())),
        HeaderMap::new(),
    )
    .await
    .expect("promote must succeed");
    assert_eq!(response.0.copied_files, 1);

    assert_eq!(
        picks(&db.pool, traject_id).await,
        vec![(LAW_ID.to_string(), Some(alice.id))]
    );
}

#[tokio::test]
async fn requesting_an_enrichment_puts_the_law_on_the_list() {
    let db = TestDb::new().await;
    let state = empty_state(db.pool.clone());
    let alice = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
    let own = tempfile::tempdir().unwrap();
    write_law(own.path(), LAW_ID);
    let traject_id = local_traject(&db.pool, alice.id, own.path()).await;

    let (status, _) = request_enrich(
        State(state.clone()),
        session_for(&alice.person_sub).await,
        Extension(alice.clone()),
        Path((traject_ref(traject_id), LAW_ID.to_string())),
        HeaderMap::new(),
        None,
    )
    .await
    .unwrap_or_else(|e| panic!("enrich request must succeed, got {}", e.status));
    assert_eq!(status, StatusCode::ACCEPTED);

    assert_eq!(
        picks(&db.pool, traject_id).await,
        vec![(LAW_ID.to_string(), Some(alice.id))]
    );
}
