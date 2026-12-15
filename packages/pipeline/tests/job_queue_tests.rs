// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::time::Duration;

use pretty_assertions::assert_eq;
use serde_json::json;

use regelrecht_pipeline::PipelineError;
use regelrecht_pipeline::job_queue::{self, CreateJobRequest};
use regelrecht_pipeline::models::{JobStatus, JobType, Priority};
use regelrecht_pipeline::test_utils::TestDb;

#[tokio::test]
async fn test_create_and_get_job() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    let job = job_queue::create_job(&db.pool, req).await.unwrap();

    assert_eq!(job.job_type, JobType::Harvest);
    assert_eq!(job.law_id, "BWBR0001840");
    assert_eq!(job.status, JobStatus::Pending);
    assert_eq!(job.priority, 50);
    assert_eq!(job.attempts, 0);
    assert_eq!(job.max_attempts, 3);

    let fetched = job_queue::get_job(&db.pool, job.id).await.unwrap();
    assert_eq!(fetched.id, job.id);
}

#[tokio::test]
async fn test_create_job_with_payload() {
    let db = TestDb::new().await;

    let payload = json!({"url": "https://wetten.overheid.nl/BWBR0001840"});
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_payload(payload.clone());
    let job = job_queue::create_job(&db.pool, req).await.unwrap();

    assert_eq!(job.payload, Some(payload));
}

#[tokio::test]
async fn test_max_attempts_clamped_to_minimum_1() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_max_attempts(0);
    let job = job_queue::create_job(&db.pool, req).await.unwrap();
    assert_eq!(job.max_attempts, 1);

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001841").with_max_attempts(-5);
    let job = job_queue::create_job(&db.pool, req).await.unwrap();
    assert_eq!(job.max_attempts, 1);
}

#[tokio::test]
async fn test_claim_job_priority_ordering() {
    let db = TestDb::new().await;

    let low = CreateJobRequest::new(JobType::Harvest, "low").with_priority(Priority::new(10));
    let high = CreateJobRequest::new(JobType::Harvest, "high").with_priority(Priority::new(90));
    let medium = CreateJobRequest::new(JobType::Harvest, "medium").with_priority(Priority::new(50));

    job_queue::create_job(&db.pool, low).await.unwrap();
    job_queue::create_job(&db.pool, high).await.unwrap();
    job_queue::create_job(&db.pool, medium).await.unwrap();

    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.law_id, "high");
    assert_eq!(claimed.status, JobStatus::Processing);
    assert_eq!(claimed.attempts, 1);

    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.law_id, "medium");

    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.law_id, "low");

    let none = job_queue::claim_job(&db.pool, None).await.unwrap();
    assert!(none.is_none());
}

#[tokio::test]
async fn test_claim_job_by_type() {
    let db = TestDb::new().await;

    let harvest = CreateJobRequest::new(JobType::Harvest, "law1");
    let enrich = CreateJobRequest::new(JobType::Enrich, "law2");

    job_queue::create_job(&db.pool, harvest).await.unwrap();
    job_queue::create_job(&db.pool, enrich).await.unwrap();

    let claimed = job_queue::claim_job(&db.pool, Some(JobType::Enrich))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(claimed.law_id, "law2");
    assert_eq!(claimed.job_type, JobType::Enrich);

    let none = job_queue::claim_job(&db.pool, Some(JobType::Enrich))
        .await
        .unwrap();
    assert!(none.is_none());

    let claimed = job_queue::claim_job(&db.pool, Some(JobType::Harvest))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(claimed.law_id, "law1");
}

#[tokio::test]
async fn test_complete_job() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    let job = job_queue::create_job(&db.pool, req).await.unwrap();

    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.id, job.id);

    let result = json!({"articles": 15});
    let completed = job_queue::complete_job(&db.pool, job.id, Some(result.clone()))
        .await
        .unwrap();
    assert_eq!(completed.status, JobStatus::Completed);
    assert_eq!(completed.result, Some(result));
    assert!(completed.completed_at.is_some());
}

#[tokio::test]
async fn test_complete_job_not_processing() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    let job = job_queue::create_job(&db.pool, req).await.unwrap();

    let result = job_queue::complete_job(&db.pool, job.id, None).await;
    assert!(matches!(result, Err(PipelineError::JobNotProcessing(_))));
}

/// Backdate a job's scheduled_at so it becomes claimable immediately
/// (simulates the retry backoff having elapsed).
async fn make_due(pool: &sqlx::PgPool, job_id: uuid::Uuid) {
    sqlx::query("UPDATE jobs SET scheduled_at = now() - interval '1 second' WHERE id = $1")
        .bind(job_id)
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn test_fail_job_with_retry() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_max_attempts(3);
    let job = job_queue::create_job(&db.pool, req).await.unwrap();

    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.attempts, 1);
    let failed = job_queue::fail_job(&db.pool, job.id, Some(json!({"error": "timeout"})))
        .await
        .unwrap();
    assert_eq!(failed.status, JobStatus::Pending);

    // The retry backoff makes the job not immediately claimable.
    let none = job_queue::claim_job(&db.pool, None).await.unwrap();
    assert!(none.is_none(), "job must not be claimable during backoff");
    make_due(&db.pool, job.id).await;

    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.attempts, 2);
    let failed = job_queue::fail_job(&db.pool, job.id, Some(json!({"error": "timeout again"})))
        .await
        .unwrap();
    assert_eq!(failed.status, JobStatus::Pending);
    make_due(&db.pool, job.id).await;

    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.attempts, 3);
    let failed = job_queue::fail_job(&db.pool, job.id, Some(json!({"error": "gave up"})))
        .await
        .unwrap();
    assert_eq!(failed.status, JobStatus::Failed);
    assert!(failed.completed_at.is_some());
    assert!(
        failed.scheduled_at.is_none(),
        "permanently failed job must not carry a retry schedule"
    );

    let none = job_queue::claim_job(&db.pool, None).await.unwrap();
    assert!(none.is_none());
}

#[tokio::test]
async fn test_fail_job_terminal_fails_immediately_without_retry() {
    let db = TestDb::new().await;

    // max_attempts = 3, but a terminal failure must not reschedule even on the
    // first attempt (deterministic content failures should not burn retries).
    let req = CreateJobRequest::new(JobType::Enrich, "BWBR0001840").with_max_attempts(3);
    let job = job_queue::create_job(&db.pool, req).await.unwrap();

    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.attempts, 1, "still on the first attempt");

    let failed = job_queue::fail_job_terminal(
        &db.pool,
        job.id,
        Some(json!({"error": "LLM produced no machine_readable sections"})),
    )
    .await
    .unwrap();

    assert_eq!(
        failed.status,
        JobStatus::Failed,
        "terminal failure must mark Failed even with attempts < max_attempts"
    );
    assert!(failed.completed_at.is_some());
    assert!(
        failed.scheduled_at.is_none(),
        "terminally failed job must not carry a retry schedule"
    );

    let none = job_queue::claim_job(&db.pool, None).await.unwrap();
    assert!(
        none.is_none(),
        "terminally failed job must not be reclaimed"
    );
}

#[tokio::test]
async fn test_fail_job_terminal_requires_processing_state() {
    let db = TestDb::new().await;

    // A job that was never claimed is 'pending', not 'processing' — terminal
    // fail must reject it (mirrors fail_job's guard).
    let req = CreateJobRequest::new(JobType::Enrich, "BWBR0001840");
    let job = job_queue::create_job(&db.pool, req).await.unwrap();

    let err = job_queue::fail_job_terminal(&db.pool, job.id, None)
        .await
        .unwrap_err();
    assert!(matches!(err, PipelineError::JobNotProcessing(_)));
}

#[tokio::test]
async fn test_fail_job_sets_exponential_backoff_schedule() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_max_attempts(5);
    let job = job_queue::create_job(&db.pool, req).await.unwrap();
    assert!(
        job.scheduled_at.is_none(),
        "new job is claimable immediately"
    );

    // First failure: backoff = 30s * 2^0 = 30s.
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    let failed = job_queue::fail_job(&db.pool, job.id, None).await.unwrap();
    let now = chrono::Utc::now();
    let scheduled = failed.scheduled_at.expect("retrying job has scheduled_at");
    let delay = (scheduled - now).num_seconds();
    assert!(
        (20..=40).contains(&delay),
        "first retry should be ~30s out, got {delay}s"
    );

    // Second failure: backoff = 30s * 2^1 = 60s.
    make_due(&db.pool, job.id).await;
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    let failed = job_queue::fail_job(&db.pool, job.id, None).await.unwrap();
    let now = chrono::Utc::now();
    let delay = (failed.scheduled_at.unwrap() - now).num_seconds();
    assert!(
        (50..=70).contains(&delay),
        "second retry should be ~60s out, got {delay}s"
    );

    // SQL formula must match the Rust reference implementation.
    assert_eq!(job_queue::retry_backoff(1).as_secs(), 30);
    assert_eq!(job_queue::retry_backoff(2).as_secs(), 60);
}

#[tokio::test]
async fn test_claim_job_skips_future_scheduled_and_claims_due() {
    let db = TestDb::new().await;

    let future = CreateJobRequest::new(JobType::Harvest, "future")
        .with_priority(Priority::new(90))
        .with_initial_delay(Duration::from_secs(3600));
    let due = CreateJobRequest::new(JobType::Harvest, "due").with_priority(Priority::new(10));
    let future_job = job_queue::create_job(&db.pool, future).await.unwrap();
    job_queue::create_job(&db.pool, due).await.unwrap();

    assert!(
        future_job.scheduled_at.is_some(),
        "initial delay must set scheduled_at"
    );

    // Despite its higher priority, the future-scheduled job is skipped.
    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.law_id, "due");

    let none = job_queue::claim_job(&db.pool, None).await.unwrap();
    assert!(none.is_none(), "future job must not be claimable yet");

    // Once due, the job becomes claimable.
    make_due(&db.pool, future_job.id).await;
    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.law_id, "future");
}

#[tokio::test]
async fn test_list_jobs() {
    let db = TestDb::new().await;

    let req1 = CreateJobRequest::new(JobType::Harvest, "law1");
    let req2 = CreateJobRequest::new(JobType::Enrich, "law2");
    job_queue::create_job(&db.pool, req1).await.unwrap();
    job_queue::create_job(&db.pool, req2).await.unwrap();

    let all = job_queue::list_jobs(&db.pool, None).await.unwrap();
    assert_eq!(all.len(), 2);

    job_queue::claim_job(&db.pool, None).await.unwrap();

    let pending = job_queue::list_jobs(&db.pool, Some(JobStatus::Pending))
        .await
        .unwrap();
    assert_eq!(pending.len(), 1);

    let processing = job_queue::list_jobs(&db.pool, Some(JobStatus::Processing))
        .await
        .unwrap();
    assert_eq!(processing.len(), 1);
}

#[tokio::test]
async fn test_reap_orphaned_jobs_resets_to_pending() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_max_attempts(3);
    let job = job_queue::create_job(&db.pool, req).await.unwrap();

    // Claim the job so it becomes 'processing'
    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.id, job.id);
    assert_eq!(claimed.status, JobStatus::Processing);

    // Backdate started_at so reaper considers it orphaned
    sqlx::query(
        "UPDATE jobs SET started_at = now() - interval '2 hours', \
         heartbeat_at = now() - interval '2 hours' WHERE id = $1",
    )
    .bind(job.id)
    .execute(&db.pool)
    .await
    .unwrap();

    let reaped_jobs = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(60))
        .await
        .unwrap();
    assert_eq!(reaped_jobs.len(), 1);
    // De teruggegeven rij draagt de NIEUWE status en de payload mee.
    assert_eq!(reaped_jobs[0].id, job.id);
    assert_eq!(reaped_jobs[0].status, JobStatus::Pending);

    // Job should be back to pending (still has retries left: attempts=1, max=3)
    let reaped = job_queue::get_job(&db.pool, job.id).await.unwrap();
    assert_eq!(reaped.status, JobStatus::Pending);
    assert!(reaped.completed_at.is_none());
}

#[tokio::test]
async fn test_reap_spares_long_running_job_with_fresh_heartbeat() {
    // The bug this guards against: a run that was still working after the
    // orphan timeout got reset to pending, and its result was then refused.
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Enrich, "wet_op_de_zorgtoeslag").with_max_attempts(3);
    let job = job_queue::create_job(&db.pool, req).await.unwrap();
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    // Started two hours ago, but the worker beat just now.
    sqlx::query("UPDATE jobs SET started_at = now() - interval '2 hours' WHERE id = $1")
        .bind(job.id)
        .execute(&db.pool)
        .await
        .unwrap();
    let held = job_queue::get_job(&db.pool, job.id).await.unwrap();
    assert!(
        job_queue::heartbeat(&db.pool, held.id, held.started_at)
            .await
            .unwrap()
            .holds()
    );

    let reaped = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(60))
        .await
        .unwrap();
    assert!(reaped.is_empty());

    // So the worker can still complete it.
    job_queue::complete_job(&db.pool, job.id, None)
        .await
        .unwrap();
}

#[tokio::test]
async fn test_reap_takes_back_job_with_stale_heartbeat() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_max_attempts(3);
    let job = job_queue::create_job(&db.pool, req).await.unwrap();
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    // Started a while ago, and the worker went quiet.
    sqlx::query(
        "UPDATE jobs SET started_at = now() - interval '1 hour', \
         heartbeat_at = now() - interval '10 minutes' WHERE id = $1",
    )
    .bind(job.id)
    .execute(&db.pool)
    .await
    .unwrap();

    let reaped = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(300))
        .await
        .unwrap();
    assert_eq!(reaped.len(), 1);
    assert_eq!(reaped[0].status, JobStatus::Pending);
}

#[tokio::test]
async fn test_heartbeat_reports_job_no_longer_processing() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    let job = job_queue::create_job(&db.pool, req).await.unwrap();

    // Pending: nothing to beat for.
    assert!(
        !job_queue::heartbeat(&db.pool, job.id, None)
            .await
            .unwrap()
            .holds()
    );

    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert!(
        job_queue::heartbeat(&db.pool, claimed.id, claimed.started_at)
            .await
            .unwrap()
            .holds()
    );

    job_queue::complete_job(&db.pool, job.id, None)
        .await
        .unwrap();
    assert!(
        !job_queue::heartbeat(&db.pool, claimed.id, claimed.started_at)
            .await
            .unwrap()
            .holds()
    );
}

#[tokio::test]
async fn test_heartbeat_from_earlier_claim_does_not_land() {
    // The first worker died; the job was reset and claimed again. A beat
    // still carrying the first claim's token must not keep the second
    // claim alive.
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_max_attempts(3);
    job_queue::create_job(&db.pool, req).await.unwrap();
    let first = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    sqlx::query("UPDATE jobs SET status = 'pending' WHERE id = $1")
        .bind(first.id)
        .execute(&db.pool)
        .await
        .unwrap();
    let second = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(second.id, first.id);
    assert_ne!(second.started_at, first.started_at);

    assert!(
        !job_queue::heartbeat(&db.pool, first.id, first.started_at)
            .await
            .unwrap()
            .holds()
    );
    assert!(
        job_queue::heartbeat(&db.pool, second.id, second.started_at)
            .await
            .unwrap()
            .holds()
    );
}

/// Seconds since the job's last heartbeat, as the database sees it.
async fn heartbeat_age_secs(db: &TestDb, id: uuid::Uuid) -> f64 {
    let (age,): (f64,) = sqlx::query_as(
        "SELECT EXTRACT(EPOCH FROM (now() - heartbeat_at))::float8 FROM jobs WHERE id = $1",
    )
    .bind(id)
    .fetch_one(&db.pool)
    .await
    .unwrap();
    age
}

async fn age_heartbeat(db: &TestDb, id: uuid::Uuid) {
    sqlx::query("UPDATE jobs SET heartbeat_at = now() - interval '1 hour' WHERE id = $1")
        .bind(id)
        .execute(&db.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn test_job_heartbeat_beats_and_stops_on_drop() {
    let db = TestDb::new().await;
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    job_queue::create_job(&db.pool, req).await.unwrap();
    let job = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    age_heartbeat(&db, job.id).await;
    let guard = job_queue::JobHeartbeat::start_with(
        db.pool.clone(),
        &job,
        Duration::from_millis(50),
        Duration::from_secs(60),
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        heartbeat_age_secs(&db, job.id).await < 5.0,
        "the guard beats"
    );

    drop(guard);
    tokio::time::sleep(Duration::from_millis(100)).await;
    age_heartbeat(&db, job.id).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(
        heartbeat_age_secs(&db, job.id).await > 3000.0,
        "a dropped guard stops"
    );
}

#[tokio::test]
async fn test_job_heartbeat_stops_at_its_ceiling() {
    // A worker that is alive but stuck must not hold its job forever.
    let db = TestDb::new().await;
    let req = CreateJobRequest::new(JobType::Enrich, "wet_op_de_zorgtoeslag");
    let job = job_queue::create_job(&db.pool, req).await.unwrap();
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    sqlx::query("UPDATE jobs SET started_at = now() - interval '2 hours' WHERE id = $1")
        .bind(job.id)
        .execute(&db.pool)
        .await
        .unwrap();
    age_heartbeat(&db, job.id).await;
    let held = job_queue::get_job(&db.pool, job.id).await.unwrap();
    let _guard = job_queue::JobHeartbeat::start_with(
        db.pool.clone(),
        &held,
        Duration::from_millis(50),
        Duration::ZERO,
    );
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(heartbeat_age_secs(&db, job.id).await > 3000.0);

    let reaped = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(300))
        .await
        .unwrap();
    assert_eq!(reaped.len(), 1);
}

#[tokio::test]
async fn test_job_heartbeat_fires_its_token_when_a_stop_is_requested() {
    let db = TestDb::new().await;
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    job_queue::create_job(&db.pool, req).await.unwrap();
    let job = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    let guard = job_queue::JobHeartbeat::start_with(
        db.pool.clone(),
        &job,
        Duration::from_millis(50),
        Duration::from_secs(60),
    );
    let stop = guard.stop_requested();
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert!(!stop.is_cancelled(), "no stop asked, nothing fires");

    request_stop(&db, job.id).await;
    tokio::time::timeout(Duration::from_secs(5), stop.cancelled())
        .await
        .expect("the token handed out fires once a beat sees the stop");
}

async fn request_stop(db: &TestDb, job_id: uuid::Uuid) {
    sqlx::query("UPDATE jobs SET cancel_requested_at = now() WHERE id = $1")
        .bind(job_id)
        .execute(&db.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn test_a_failure_after_a_stop_ends_cancelled_without_a_retry() {
    let db = TestDb::new().await;
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_max_attempts(3);
    job_queue::create_job(&db.pool, req).await.unwrap();
    let job = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    request_stop(&db, job.id).await;

    let failed = job_queue::fail_job(&db.pool, job.id, Some(json!({ "error": "killed" })))
        .await
        .unwrap();
    assert_eq!(failed.status, JobStatus::Cancelled);
    assert!(failed.scheduled_at.is_none(), "no retry is scheduled");
    assert!(failed.completed_at.is_some());
}

#[tokio::test]
async fn test_a_terminal_failure_after_a_stop_ends_cancelled() {
    let db = TestDb::new().await;
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    job_queue::create_job(&db.pool, req).await.unwrap();
    let job = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    request_stop(&db, job.id).await;

    let failed = job_queue::fail_job_terminal(&db.pool, job.id, None)
        .await
        .unwrap();
    assert_eq!(failed.status, JobStatus::Cancelled);
}

#[tokio::test]
async fn test_the_reaper_ends_a_stopped_job_as_cancelled_whatever_its_attempts() {
    let db = TestDb::new().await;
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_max_attempts(3);
    job_queue::create_job(&db.pool, req).await.unwrap();
    let job = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    request_stop(&db, job.id).await;
    sqlx::query("UPDATE jobs SET started_at = now() - interval '1 hour' WHERE id = $1")
        .bind(job.id)
        .execute(&db.pool)
        .await
        .unwrap();
    age_heartbeat(&db, job.id).await;

    let reaped = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(300))
        .await
        .unwrap();
    assert_eq!(reaped.len(), 1);
    assert_eq!(reaped[0].status, JobStatus::Cancelled);
}

#[tokio::test]
async fn test_mark_cancelled_refuses_a_job_that_is_not_processing() {
    let db = TestDb::new().await;
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    let job = job_queue::create_job(&db.pool, req).await.unwrap();
    assert!(matches!(
        job_queue::mark_cancelled(&db.pool, job.id).await,
        Err(PipelineError::JobNotProcessing(_))
    ));
}

#[tokio::test]
async fn test_reap_uses_start_when_heartbeat_missing() {
    // A job claimed by a worker from before heartbeats has none.
    let db = TestDb::new().await;
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    let job = job_queue::create_job(&db.pool, req).await.unwrap();
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    sqlx::query("UPDATE jobs SET heartbeat_at = NULL WHERE id = $1")
        .bind(job.id)
        .execute(&db.pool)
        .await
        .unwrap();
    let reaped = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(300))
        .await
        .unwrap();
    assert!(reaped.is_empty(), "just started");

    sqlx::query("UPDATE jobs SET started_at = now() - interval '1 hour' WHERE id = $1")
        .bind(job.id)
        .execute(&db.pool)
        .await
        .unwrap();
    let reaped = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(300))
        .await
        .unwrap();
    assert_eq!(reaped.len(), 1, "started long ago and never beat");
}

#[tokio::test]
async fn test_reap_ignores_heartbeat_left_from_earlier_claim() {
    // Reset, then claimed again by a worker that does not beat: the stale
    // heartbeat from the first claim must not get the fresh run reaped.
    let db = TestDb::new().await;
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    let job = job_queue::create_job(&db.pool, req).await.unwrap();
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    sqlx::query(
        "UPDATE jobs SET started_at = now(), heartbeat_at = now() - interval '1 hour' WHERE id = $1",
    )
    .bind(job.id)
    .execute(&db.pool)
    .await
    .unwrap();
    let reaped = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(300))
        .await
        .unwrap();
    assert!(reaped.is_empty());
}

#[tokio::test]
async fn test_reap_orphaned_jobs_permanently_fails_exhausted() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_max_attempts(1);
    let job = job_queue::create_job(&db.pool, req).await.unwrap();

    // Claim (attempts becomes 1, which equals max_attempts=1)
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    // Backdate started_at
    sqlx::query(
        "UPDATE jobs SET started_at = now() - interval '2 hours', \
         heartbeat_at = now() - interval '2 hours' WHERE id = $1",
    )
    .bind(job.id)
    .execute(&db.pool)
    .await
    .unwrap();

    let reaped_jobs = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(60))
        .await
        .unwrap();
    assert_eq!(reaped_jobs.len(), 1);
    assert_eq!(reaped_jobs[0].status, JobStatus::Failed);

    // Job should be permanently failed (attempts=1 >= max_attempts=1)
    let reaped = job_queue::get_job(&db.pool, job.id).await.unwrap();
    assert_eq!(reaped.status, JobStatus::Failed);
    assert!(reaped.completed_at.is_some());
}

#[tokio::test]
async fn test_reap_orphaned_jobs_returns_zero_when_none_orphaned() {
    let db = TestDb::new().await;

    // No jobs at all
    let reaped_jobs = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(60))
        .await
        .unwrap();
    assert!(reaped_jobs.is_empty());

    // A processing job that is NOT yet timed out
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840");
    job_queue::create_job(&db.pool, req).await.unwrap();
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    let reaped_jobs = job_queue::reap_orphaned_jobs(&db.pool, Duration::from_secs(3600))
        .await
        .unwrap();
    assert!(reaped_jobs.is_empty());
}

#[tokio::test]
async fn test_create_harvest_job_if_not_exists_creates_new() {
    let db = TestDb::new().await;

    let payload = json!({"bwb_id": "BWBR0001840", "date": "2025-01-01"});
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840")
        .with_priority(Priority::new(30))
        .with_payload(payload);

    let result = job_queue::create_harvest_job_if_not_exists(&db.pool, req, "2025-01-01")
        .await
        .unwrap();
    assert!(result.is_some(), "should create job when none exists");

    let job = result.unwrap();
    assert_eq!(job.law_id, "BWBR0001840");
    assert_eq!(job.status, JobStatus::Pending);
}

#[tokio::test]
async fn test_create_harvest_job_if_not_exists_skips_duplicate() {
    let db = TestDb::new().await;

    let payload = json!({"bwb_id": "BWBR0001840", "date": "2025-01-01"});
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_payload(payload.clone());
    job_queue::create_job(&db.pool, req).await.unwrap();

    let req2 = CreateJobRequest::new(JobType::Harvest, "BWBR0001840")
        .with_priority(Priority::new(30))
        .with_payload(payload);
    let result = job_queue::create_harvest_job_if_not_exists(&db.pool, req2, "2025-01-01")
        .await
        .unwrap();
    assert!(result.is_none(), "should not create duplicate job");
}

#[tokio::test]
async fn test_create_harvest_job_if_not_exists_skips_dateless_job() {
    let db = TestDb::new().await;

    // Simulate admin-created job without a date (payload has no "date" key)
    let payload = json!({"bwb_id": "BWBR0001840"});
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_payload(payload);
    job_queue::create_job(&db.pool, req).await.unwrap();

    // Follow-up tries to create a dated job for the same law
    let follow_up = json!({"bwb_id": "BWBR0001840", "date": "2025-01-01"});
    let req2 = CreateJobRequest::new(JobType::Harvest, "BWBR0001840")
        .with_priority(Priority::new(30))
        .with_payload(follow_up);
    let result = job_queue::create_harvest_job_if_not_exists(&db.pool, req2, "2025-01-01")
        .await
        .unwrap();
    assert!(
        result.is_none(),
        "should skip when a dateless job already exists for the same law"
    );
}

#[tokio::test]
async fn test_create_harvest_job_if_not_exists_ignores_completed_job() {
    let db = TestDb::new().await;

    // A previous harvest of this law ran to completion (editor-style payload
    // without a date key).
    let payload = json!({"bwb_id": "BWBR0001840"});
    let req = CreateJobRequest::new(JobType::Harvest, "BWBR0001840").with_payload(payload.clone());
    job_queue::create_job(&db.pool, req).await.unwrap();
    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    job_queue::complete_job(&db.pool, claimed.id, None)
        .await
        .unwrap();

    // A re-harvest request (editor uses an empty date) must create a new job:
    // only pending/processing jobs may block, never completed ones.
    let req2 = CreateJobRequest::new(JobType::Harvest, "BWBR0001840")
        .with_priority(Priority::new(30))
        .with_payload(payload);
    let result = job_queue::create_harvest_job_if_not_exists(&db.pool, req2, "")
        .await
        .unwrap();
    assert!(
        result.is_some(),
        "completed harvest job must not block a re-harvest"
    );
    assert_eq!(result.unwrap().status, JobStatus::Pending);
}

#[tokio::test]
async fn test_concurrent_claim_safety() {
    let db = TestDb::new().await;

    let req = CreateJobRequest::new(JobType::Harvest, "contested");
    job_queue::create_job(&db.pool, req).await.unwrap();

    let (r1, r2) = tokio::join!(
        job_queue::claim_job(&db.pool, None),
        job_queue::claim_job(&db.pool, None)
    );

    let claimed_count = [r1.unwrap(), r2.unwrap()]
        .iter()
        .filter(|j| j.is_some())
        .count();

    assert_eq!(claimed_count, 1);
}

#[tokio::test]
async fn claim_enrich_job_skips_jobs_for_a_held_back_provider() {
    let db = TestDb::new().await;

    // Oldest first: a claude job, a job naming no provider (runs on the
    // worker's default, here claude), and an opencode job.
    let req =
        CreateJobRequest::new(JobType::Enrich, "c1").with_payload(json!({"provider": "claude"}));
    job_queue::create_job(&db.pool, req).await.unwrap();
    let req = CreateJobRequest::new(JobType::Enrich, "d1").with_payload(json!({}));
    job_queue::create_job(&db.pool, req).await.unwrap();
    let req =
        CreateJobRequest::new(JobType::Enrich, "o1").with_payload(json!({"provider": "opencode"}));
    job_queue::create_job(&db.pool, req).await.unwrap();

    // Claude held back: only the opencode job is claimable, although it is the newest.
    let job = job_queue::claim_enrich_job(&db.pool, Some("claude"), "claude")
        .await
        .unwrap()
        .expect("the opencode job");
    assert_eq!(job.law_id, "o1");
    let none = job_queue::claim_enrich_job(&db.pool, Some("claude"), "claude")
        .await
        .unwrap();
    assert!(
        none.is_none(),
        "the default-provider job runs on claude, so it waits too"
    );

    // Nothing held back: oldest first again.
    let job = job_queue::claim_enrich_job(&db.pool, None, "claude")
        .await
        .unwrap()
        .expect("the claude job");
    assert_eq!(job.law_id, "c1");
}

async fn create_enrich(db: &TestDb, law: &str, payload: serde_json::Value) -> uuid::Uuid {
    let req = CreateJobRequest::new(JobType::Enrich, law).with_payload(payload);
    job_queue::create_job(&db.pool, req).await.unwrap().id
}

async fn ran_this_hour(db: &TestDb, provider: &str) -> i64 {
    job_queue::count_enrich_jobs_started_this_hour(&db.pool, provider, WORKER_DEFAULT)
        .await
        .unwrap()
        .ran_this_hour
}

/// The `LLM_PROVIDER` of the worker in these tests.
const WORKER_DEFAULT: &str = "claude";

/// Claim the oldest pending enrich job the way a worker from before the run
/// starts did: `jobs` is updated, `enrich_run_starts` is not.
async fn claim_like_an_older_worker(db: &TestDb) -> uuid::Uuid {
    let (id,): (uuid::Uuid,) = sqlx::query_as(
        "UPDATE jobs SET status = 'processing', started_at = now(), heartbeat_at = now(), \
                attempts = attempts + 1 \
         WHERE id = (SELECT id FROM jobs WHERE status = 'pending' AND job_type = 'enrich' \
                     ORDER BY created_at LIMIT 1) \
         RETURNING id",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    id
}

async fn run_starts(db: &TestDb) -> i64 {
    let (n,): (i64,) = sqlx::query_as("SELECT count(*) FROM enrich_run_starts")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    n
}

#[tokio::test]
async fn test_count_enrich_jobs_started_this_hour() {
    let db = TestDb::new().await;

    // Two claude enrich jobs and one opencode enrich job (payload provider set,
    // as the admin enqueues them), plus a harvest job that must never count.
    for law in ["c1", "c2"] {
        create_enrich(&db, law, json!({"provider": "claude"})).await;
    }
    create_enrich(&db, "o1", json!({"provider": "opencode"})).await;
    job_queue::create_job(&db.pool, CreateJobRequest::new(JobType::Harvest, "h1"))
        .await
        .unwrap();
    // A pending (never claimed) claude job: it has no start, so it must not count.
    create_enrich(&db, "c3", json!({"provider": "claude"})).await;

    // Claim the three oldest enrich jobs (c1, c2, o1 by creation order) and
    // the harvest job; c3 stays pending.
    for _ in 0..3 {
        job_queue::claim_enrich_job(&db.pool, None, "claude")
            .await
            .unwrap()
            .unwrap();
    }
    job_queue::claim_job(&db.pool, Some(JobType::Harvest))
        .await
        .unwrap()
        .unwrap();

    // Only the two claimed claude jobs count; pending c3, opencode, and harvest excluded.
    let claude = job_queue::count_enrich_jobs_started_this_hour(&db.pool, "claude", WORKER_DEFAULT)
        .await
        .unwrap();
    assert_eq!(
        claude.ran_this_hour, 2,
        "two claude enrich jobs started this hour"
    );
    assert!(
        (0..=23).contains(&claude.local_hour),
        "local hour is 0..=23"
    );
    assert_eq!(
        ran_this_hour(&db, "opencode").await,
        1,
        "provider filter is per-provider"
    );

    // A run from a previous hour falls outside the current clock-hour bucket.
    // (2h back is always before the current bucket start, which is <=59min behind
    // now, so this assertion is not sensitive to where in the hour the test runs.)
    for table_and_key in [
        "enrich_run_starts SET started_at = now() - interval '2 hours' WHERE job_id",
        "jobs SET started_at = now() - interval '2 hours' WHERE id",
    ] {
        let sql = format!("UPDATE {table_and_key} = (SELECT id FROM jobs WHERE law_id = 'c1')");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&db.pool)
            .await
            .unwrap();
    }
    assert_eq!(
        ran_this_hour(&db, "claude").await,
        1,
        "backdated run excluded from this hour's count"
    );
}

/// A job that names no provider runs on the default of the worker that
/// claims it, and counts against that provider: the count and the skip in
/// `claim_enrich_job` read the same provider.
#[tokio::test]
async fn an_enrich_job_without_a_provider_counts_for_the_claiming_workers_default() {
    let db = TestDb::new().await;
    create_enrich(&db, "d1", json!({})).await;

    job_queue::claim_enrich_job(&db.pool, None, "claude")
        .await
        .unwrap()
        .expect("the job without a provider");

    assert_eq!(ran_this_hour(&db, "claude").await, 1);
    assert_eq!(ran_this_hour(&db, "opencode").await, 0);
}

/// A job that fails and is claimed again in the same hour is one run of the
/// hour, as it was when the count read `jobs`.
#[tokio::test]
async fn an_enrich_job_retried_within_the_hour_counts_once() {
    let db = TestDb::new().await;
    let job = create_enrich(&db, "c1", json!({"provider": "claude"})).await;

    for _ in 0..2 {
        job_queue::claim_enrich_job(&db.pool, None, "claude")
            .await
            .unwrap()
            .expect("the claude job");
        job_queue::fail_job(&db.pool, job, None).await.unwrap();
        // Due again at once, not after the retry backoff.
        sqlx::query("UPDATE jobs SET scheduled_at = NULL WHERE id = $1")
            .bind(job)
            .execute(&db.pool)
            .await
            .unwrap();
    }

    assert_eq!(ran_this_hour(&db, "claude").await, 1);
}

/// The run a job had on a provider stays in that provider's count when the
/// job moves on: its payload names the provider of the next attempt, and a
/// member can change that while the job waits for a retry.
#[tokio::test]
async fn a_run_stays_counted_after_its_job_moves_to_another_provider() {
    let db = TestDb::new().await;
    let job = create_enrich(&db, "c1", json!({"provider": "claude"})).await;
    job_queue::claim_enrich_job(&db.pool, None, "claude")
        .await
        .unwrap()
        .expect("the claude job");
    // The attempt fails; the job waits for its retry with attempts = 1 and
    // the start of this hour.
    let failed = job_queue::fail_job(&db.pool, job, None).await.unwrap();
    assert_eq!(failed.status, JobStatus::Pending);
    assert_eq!(failed.attempts, 1);

    // What the switch in the editor does to the payload.
    sqlx::query(
        "UPDATE jobs SET scheduled_at = NULL, \
                payload = jsonb_set(payload, '{provider}', '\"opencode\"') WHERE id = $1",
    )
    .bind(job)
    .execute(&db.pool)
    .await
    .unwrap();
    assert_eq!(
        ran_this_hour(&db, "claude").await,
        1,
        "the claude run of this hour happened, whatever the payload says now"
    );

    // Claimed again on the other provider: one run there, and still one here.
    let again = job_queue::claim_enrich_job(&db.pool, Some("claude"), "claude")
        .await
        .unwrap()
        .expect("the moved job");
    assert_eq!(again.id, job);
    assert_eq!(ran_this_hour(&db, "claude").await, 1);
    assert_eq!(ran_this_hour(&db, "opencode").await, 1);
}

/// During a rolling deploy a worker from before the run starts still claims.
/// Its runs are counted from `jobs`, as they were, next to the run starts of
/// the new workers, and a job both know counts once.
#[tokio::test]
async fn a_run_claimed_without_a_run_start_is_counted_from_the_job() {
    let db = TestDb::new().await;
    create_enrich(&db, "c1", json!({"provider": "claude"})).await;
    create_enrich(&db, "d1", json!({})).await;
    create_enrich(&db, "c2", json!({"provider": "claude"})).await;

    // The old worker takes the claude job and the one without a provider.
    claim_like_an_older_worker(&db).await;
    claim_like_an_older_worker(&db).await;
    assert_eq!(run_starts(&db).await, 0);
    assert_eq!(ran_this_hour(&db, "claude").await, 2);
    assert_eq!(
        ran_this_hour(&db, "opencode").await,
        0,
        "the job without a provider counts for the worker's default only"
    );

    // The new worker takes the third: a run start and a job row, one run.
    job_queue::claim_enrich_job(&db.pool, None, WORKER_DEFAULT)
        .await
        .unwrap()
        .expect("the last claude job");
    assert_eq!(run_starts(&db).await, 1);
    assert_eq!(ran_this_hour(&db, "claude").await, 3);
}

/// A run stays counted when its job is deleted, as the admin can do.
#[tokio::test]
async fn a_run_stays_counted_after_its_job_is_deleted() {
    let db = TestDb::new().await;
    let job = create_enrich(&db, "c1", json!({"provider": "claude"})).await;
    job_queue::claim_enrich_job(&db.pool, None, WORKER_DEFAULT)
        .await
        .unwrap()
        .expect("the claude job");

    sqlx::query("DELETE FROM jobs WHERE id = $1")
        .bind(job)
        .execute(&db.pool)
        .await
        .unwrap();

    assert_eq!(ran_this_hour(&db, "claude").await, 1);
}

#[tokio::test]
async fn pruning_removes_only_the_run_starts_older_than_two_days() {
    let db = TestDb::new().await;
    for (law, age) in [
        ("old", "49 hours"),
        ("recent", "47 hours"),
        ("now", "0 hours"),
    ] {
        let job = create_enrich(&db, law, json!({"provider": "claude"})).await;
        let sql = format!(
            "INSERT INTO enrich_run_starts (job_id, provider, started_at) \
             VALUES ($1, 'claude', now() - interval '{age}')"
        );
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .bind(job)
            .execute(&db.pool)
            .await
            .unwrap();
    }

    let pruned = job_queue::prune_enrich_run_starts(&db.pool).await.unwrap();

    assert_eq!(pruned, 1);
    let left: Vec<(String,)> = sqlx::query_as(
        "SELECT j.law_id FROM enrich_run_starts s JOIN jobs j ON j.id = s.job_id ORDER BY 1",
    )
    .fetch_all(&db.pool)
    .await
    .unwrap();
    let left: Vec<&str> = left.iter().map(|(law,)| law.as_str()).collect();
    assert_eq!(left, ["now", "recent"]);
    // Nothing left to prune.
    assert_eq!(
        job_queue::prune_enrich_run_starts(&db.pool).await.unwrap(),
        0
    );
}

/// In the night the clock goes back, the local hour from 02:00 to 03:00
/// happens twice. Each of the two is a clock hour of its own, with its own
/// count and its own end.
#[tokio::test]
async fn the_hour_bounds_hold_in_the_night_the_clock_goes_back() {
    let db = TestDb::new().await;
    let job = create_enrich(&db, "c1", json!({"provider": "claude"})).await;
    // 25 October 2026: 02:30 summer time is 00:30 UTC, 02:30 winter time 01:30 UTC.
    let utc = |time: &str| -> chrono::DateTime<chrono::Utc> {
        format!("2026-10-25T{time}:00Z").parse().unwrap()
    };
    sqlx::query(
        "INSERT INTO enrich_run_starts (job_id, provider, started_at) VALUES ($1, 'claude', $2)",
    )
    .bind(job)
    .bind(utc("00:10"))
    .execute(&db.pool)
    .await
    .unwrap();

    let first = job_queue::count_enrich_runs_in_hour(
        &db.pool,
        "claude",
        WORKER_DEFAULT,
        Some(utc("00:30")),
    )
    .await
    .unwrap();
    assert_eq!(first.ran_this_hour, 1);
    assert_eq!(first.local_hour, 2);
    assert_eq!(first.hour_ends_at, utc("01:00"));

    let second = job_queue::count_enrich_runs_in_hour(
        &db.pool,
        "claude",
        WORKER_DEFAULT,
        Some(utc("01:30")),
    )
    .await
    .unwrap();
    assert_eq!(second.ran_this_hour, 0, "the first 02:00 hour is over");
    assert_eq!(second.local_hour, 2);
    assert_eq!(second.hour_ends_at, utc("02:00"));
}

/// A new attempt starts without the progress of the one before it: until the
/// worker writes its first, that would show as what the job does now.
#[tokio::test]
async fn claiming_a_job_clears_the_progress_of_an_earlier_attempt() {
    let db = TestDb::new().await;
    for job_type in [JobType::Enrich, JobType::Harvest] {
        let req = CreateJobRequest::new(job_type, "test_law").with_max_attempts(3);
        let job = job_queue::create_job(&db.pool, req).await.unwrap();
        for attempt in 1..=2 {
            let claimed = match job_type {
                JobType::Enrich => job_queue::claim_enrich_job(&db.pool, None, "claude").await,
                _ => job_queue::claim_job(&db.pool, Some(job_type)).await,
            };
            let claimed = claimed.unwrap().expect("the job is due");
            assert_eq!((claimed.id, claimed.attempts), (job.id, attempt));
            assert_eq!(claimed.progress, None, "{job_type:?}, attempt {attempt}");

            let progress = json!({ "worker": { "last_call": "checks" } });
            job_queue::update_progress(&db.pool, job.id, progress)
                .await
                .unwrap();
            job_queue::fail_job(&db.pool, job.id, None).await.unwrap();
            make_due(&db.pool, job.id).await;
        }
    }
}
