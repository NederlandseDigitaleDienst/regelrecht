//! DB-backed tests for stopping a document conversion through
//! `traject_runs::stop_traject_run`.
//!
//! What keeps a stop safe lives entirely in the SQL: the traject scoping,
//! which stops a member cancelling another traject's job by id, and the guard
//! that a job which already ended is left alone. Neither is visible from the
//! call site, so a refactor could drop either without any caller noticing -
//! hence these. The stop of an enrichment is tested in `traject_runs_tests`.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;
use uuid::Uuid;

use regelrecht_pipeline::job_queue::{self, CreateJobRequest};
use regelrecht_pipeline::models::{JobStatus, JobType};
use regelrecht_pipeline::test_utils::TestDb;
use regelrecht_pipeline::traject_runs::{StopOutcome, StopScope, stop_traject_run};

const TRAJECT_A: &str = "traject-a-aaaa0000";

/// The traject behind [`TRAJECT_A`]: its ref ends in the first eight hex
/// characters of this id.
fn traject_a() -> Uuid {
    Uuid::parse_str("aaaa0000-0000-4000-8000-000000000000").unwrap()
}

fn traject_b() -> Uuid {
    Uuid::parse_str("bbbb0000-0000-4000-8000-000000000000").unwrap()
}

/// A document-convert job with its source upload, the way the upload handler
/// enqueues one. Returns (job_id, upload_id).
async fn seed_convert_job(db: &TestDb, target_path: &str) -> (Uuid, Uuid) {
    let (upload_id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO document_uploads (traject_ref, filename, content_type, bytes) \
         VALUES ($1, 'bron.pdf', 'application/pdf', $2) RETURNING id",
    )
    .bind(TRAJECT_A)
    .bind(vec![1u8, 2, 3])
    .fetch_one(&db.pool)
    .await
    .expect("insert upload");

    let job = job_queue::create_job(
        &db.pool,
        CreateJobRequest::new(
            JobType::DocumentConvert,
            format!("doc:{TRAJECT_A}/{target_path}"),
        )
        .with_traject_ref(TRAJECT_A)
        .with_payload(json!({
            "upload_id": upload_id,
            "target_path": target_path,
            "traject_id": traject_a(),
            "traject_ref": TRAJECT_A,
            "deliver": "task",
        })),
    )
    .await
    .expect("create job");

    (job.id, upload_id)
}

async fn status(db: &TestDb, job_id: Uuid) -> JobStatus {
    job_queue::get_job(&db.pool, job_id)
        .await
        .expect("job")
        .status
}

async fn upload_exists(db: &TestDb, upload_id: Uuid) -> bool {
    let row: Option<(Uuid,)> = sqlx::query_as("SELECT id FROM document_uploads WHERE id = $1")
        .bind(upload_id)
        .fetch_optional(&db.pool)
        .await
        .expect("select upload");
    row.is_some()
}

#[tokio::test]
async fn cancels_a_pending_job_and_removes_its_source_upload() {
    let db = TestDb::new().await;
    let (job_id, upload_id) = seed_convert_job(&db, "verslag.md").await;
    let reserved = || async {
        regelrecht_pipeline::document_convert::reserved_target_paths(&db.pool, TRAJECT_A)
            .await
            .expect("reserved")
    };
    assert_eq!(
        reserved().await,
        ["verslag.md"],
        "a waiting job holds its name"
    );

    let outcome = stop_traject_run(&db.pool, traject_a(), job_id, StopScope::Any)
        .await
        .expect("stop");

    assert_eq!(outcome, StopOutcome::Cancelled);
    assert_eq!(status(&db, job_id).await, JobStatus::Cancelled);
    assert!(
        !upload_exists(&db, upload_id).await,
        "the now-orphaned upload is gone"
    );
    // The name is free again for a new upload.
    assert!(reserved().await.is_empty());
}

#[tokio::test]
async fn refuses_a_job_belonging_to_another_traject() {
    let db = TestDb::new().await;
    let (job_id, upload_id) = seed_convert_job(&db, "verslag.md").await;

    // Same job id, a traject the caller is a member of. Membership is checked in
    // the handler; this scoping is what makes that check mean anything.
    let outcome = stop_traject_run(&db.pool, traject_b(), job_id, StopScope::Any)
        .await
        .expect("stop");

    assert_eq!(outcome, StopOutcome::Done);
    assert_eq!(status(&db, job_id).await, JobStatus::Pending);
    assert!(upload_exists(&db, upload_id).await, "upload survives");
}

#[tokio::test]
async fn refuses_a_completed_job() {
    let db = TestDb::new().await;
    let (job_id, upload_id) = seed_convert_job(&db, "verslag.md").await;
    sqlx::query("UPDATE jobs SET status = 'completed' WHERE id = $1")
        .bind(job_id)
        .execute(&db.pool)
        .await
        .expect("complete job");

    let outcome = stop_traject_run(&db.pool, traject_a(), job_id, StopScope::Any)
        .await
        .expect("stop");

    // A completed conversion already wrote its .md; stopping it would be
    // cancelling something that already happened.
    assert_eq!(outcome, StopOutcome::Done);
    assert_eq!(status(&db, job_id).await, JobStatus::Completed);
    assert!(upload_exists(&db, upload_id).await, "upload survives");
}

#[tokio::test]
async fn a_processing_job_is_left_to_its_worker() {
    let db = TestDb::new().await;
    let (job_id, upload_id) = seed_convert_job(&db, "verslag.md").await;
    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.id, job_id);

    let outcome = stop_traject_run(&db.pool, traject_a(), job_id, StopScope::Any)
        .await
        .expect("stop");

    // The worker still holds it: it stops at its next heartbeat and removes
    // the upload itself.
    assert_eq!(outcome, StopOutcome::Stopping);
    assert_eq!(status(&db, job_id).await, JobStatus::Processing);
    assert!(upload_exists(&db, upload_id).await);
    assert_eq!(
        job_queue::heartbeat(&db.pool, job_id, claimed.started_at)
            .await
            .unwrap(),
        job_queue::Beat::StopRequested
    );

    // The worker ends it: cancelled, and the upload nothing will read goes.
    let payload =
        serde_json::from_value(claimed.payload.clone().expect("payload")).expect("payload");
    regelrecht_pipeline::worker::cancel_document_convert_job(&db.pool, &claimed, &payload)
        .await
        .expect("cancel");
    assert_eq!(status(&db, job_id).await, JobStatus::Cancelled);
    assert!(!upload_exists(&db, upload_id).await);
}

#[tokio::test]
async fn reports_no_match_for_an_unknown_job() {
    let db = TestDb::new().await;

    // The handler answers 204 either way - a double-click must not 500 or
    // report a second cancel that didn't happen.
    let outcome = stop_traject_run(&db.pool, traject_a(), Uuid::new_v4(), StopScope::Any)
        .await
        .expect("stop");

    assert_eq!(outcome, StopOutcome::Done);
}
