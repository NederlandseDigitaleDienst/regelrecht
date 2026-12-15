// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use chrono::{DateTime, Duration, Utc};
use serde_json::json;

use regelrecht_pipeline::models::{JobStatus, JobType};
use regelrecht_pipeline::provider_pause::{
    CurrentPauses, Pause, PauseRecorder, WaitReason, clear_pause, no_budget_expiry, record_pause,
};
use regelrecht_pipeline::test_utils::TestDb;

// Fictional provider names: nothing here depends on which providers exist.
const CAPPED: &str = "capped";

const NO_BUDGET: Pause = Pause::NoBudget {
    expires_in: std::time::Duration::from_secs(600),
};

/// One row of `enrich_provider_pauses`.
#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
struct Row {
    hourly_cap: i32,
    paused_until: DateTime<Utc>,
    recorded_at: DateTime<Utc>,
}

async fn row(db: &TestDb, provider: &str) -> Option<Row> {
    sqlx::query_as(
        "SELECT hourly_cap, paused_until, recorded_at FROM enrich_provider_pauses \
         WHERE provider = $1",
    )
    .bind(provider)
    .fetch_optional(&db.pool)
    .await
    .unwrap()
}

/// A cap of `cap` that was reached, in an hour that ends a while from now.
fn reached(cap: u32) -> Pause {
    Pause::HourlyCap {
        cap,
        until: hour_end(),
    }
}

/// A fixed moment well ahead, on a whole second so it survives the database.
fn hour_end() -> DateTime<Utc> {
    DateTime::from_timestamp(Utc::now().timestamp() + 1800, 0).unwrap()
}

fn pending_wait(pauses: &CurrentPauses, provider: Option<&str>) -> Option<WaitReason> {
    pauses
        .wait_of(JobType::Enrich, JobStatus::Pending, provider)
        .map(|wait| wait.reason)
}

#[tokio::test]
async fn a_reached_cap_is_recorded_until_the_end_of_its_hour() {
    let db = TestDb::new().await;
    let pause = reached(3);

    record_pause(&db.pool, CAPPED, pause).await.unwrap();

    let recorded = row(&db, CAPPED).await.expect("the pause");
    assert_eq!(recorded.hourly_cap, 3);
    assert_eq!(
        Pause::HourlyCap {
            cap: 3,
            until: recorded.paused_until
        },
        pause
    );
    let pauses = CurrentPauses::load(&db.pool).await.unwrap();
    let wait = pauses
        .wait_of(JobType::Enrich, JobStatus::Pending, Some(CAPPED))
        .expect("the provider is paused");
    assert_eq!(wait.reason, WaitReason::HourlyLimit);
    assert_eq!(wait.until, Some(recorded.paused_until));
}

#[tokio::test]
async fn recording_a_pause_twice_leaves_one_row() {
    let db = TestDb::new().await;

    record_pause(&db.pool, CAPPED, reached(3)).await.unwrap();
    // A second worker, or the same one after a restart.
    record_pause(&db.pool, CAPPED, reached(3)).await.unwrap();

    let (rows,): (i64,) = sqlx::query_as("SELECT count(*) FROM enrich_provider_pauses")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(rows, 1);
}

#[tokio::test]
async fn a_pause_without_a_budget_expires_as_long_after_its_last_write_as_it_says() {
    let db = TestDb::new().await;
    // What a worker with a job timeout of 20 minutes and a poll every minute
    // at most asks for: it writes at a poll only, and runs its jobs inline.
    let expires_in = no_budget_expiry(
        std::time::Duration::from_secs(20 * 60),
        std::time::Duration::from_secs(60),
    );
    let before = Utc::now();

    record_pause(&db.pool, CAPPED, Pause::NoBudget { expires_in })
        .await
        .unwrap();

    let after = Utc::now();
    let recorded = row(&db, CAPPED).await.expect("the pause");
    assert_eq!(recorded.hourly_cap, 0);
    // A second of slack for a database clock that is not the test's.
    let slack = Duration::seconds(1);
    let expires_in = Duration::from_std(expires_in).unwrap();
    assert!(recorded.paused_until >= before + expires_in - slack);
    assert!(recorded.paused_until <= after + expires_in + slack);
    // Still on record when the job the worker started right after is done.
    assert!(recorded.paused_until > after + Duration::minutes(21));

    // The editor is told there is no budget, and no end: the expiry is the
    // row's, not the pause's.
    let pauses = CurrentPauses::load(&db.pool).await.unwrap();
    assert_eq!(pauses.pause_of(CAPPED), Some(WaitReason::NoBudget));
    let wait = pauses
        .wait_of(JobType::Enrich, JobStatus::Pending, Some(CAPPED))
        .expect("the provider is paused");
    assert_eq!(wait.reason, WaitReason::NoBudget);
    assert_eq!(wait.until, None);
}

#[tokio::test]
async fn a_pause_that_has_expired_no_longer_counts() {
    let db = TestDb::new().await;
    // The worker is gone and never cleared its rows: one for a reached cap,
    // one for a provider without a budget.
    record_pause(&db.pool, CAPPED, reached(3)).await.unwrap();
    record_pause(&db.pool, "budgetless", NO_BUDGET)
        .await
        .unwrap();
    let pauses = CurrentPauses::load(&db.pool).await.unwrap();
    assert!(pauses.is_paused(CAPPED) && pauses.is_paused("budgetless"));

    sqlx::query("UPDATE enrich_provider_pauses SET paused_until = now() - interval '1 second'")
        .execute(&db.pool)
        .await
        .unwrap();

    let pauses = CurrentPauses::load(&db.pool).await.unwrap();
    assert!(!pauses.is_paused(CAPPED));
    assert!(!pauses.is_paused("budgetless"));
    assert_eq!(pending_wait(&pauses, Some(CAPPED)), None);
}

#[tokio::test]
async fn the_recorder_writes_a_decision_once_until_it_changes() {
    let db = TestDb::new().await;
    let mut recorder = PauseRecorder::new(CAPPED);
    let start = Utc::now();
    let pause = reached(3);

    recorder.sync(&db.pool, Some(pause), start).await;
    let first = row(&db, CAPPED).await.expect("the pause");

    // The next poll decides the same: nothing is written, `recorded_at` included.
    recorder
        .sync(&db.pool, Some(pause), start + Duration::seconds(30))
        .await;
    assert_eq!(row(&db, CAPPED).await, Some(first.clone()));

    // The night window opens and the cap grows: still paused, on another cap.
    recorder
        .sync(&db.pool, Some(reached(9)), start + Duration::seconds(60))
        .await;
    let grown = row(&db, CAPPED).await.expect("the pause");
    assert_eq!(grown.hourly_cap, 9);
    assert!(grown.recorded_at > first.recorded_at);

    recorder
        .sync(&db.pool, None, start + Duration::seconds(90))
        .await;
    assert_eq!(row(&db, CAPPED).await, None);

    // Clearing what is already clear does not fail.
    clear_pause(&db.pool, CAPPED).await.unwrap();
}

#[tokio::test]
async fn the_recorder_writes_an_unchanged_pause_again_after_five_minutes() {
    let db = TestDb::new().await;
    let mut recorder = PauseRecorder::new(CAPPED);
    let start = Utc::now();
    recorder.sync(&db.pool, Some(NO_BUDGET), start).await;
    let first = row(&db, CAPPED).await.expect("the pause");

    recorder
        .sync(&db.pool, Some(NO_BUDGET), start + Duration::minutes(5))
        .await;

    // Written again, which also moves the expiry of a pause without a budget.
    let again = row(&db, CAPPED).await.expect("the pause");
    assert!(again.recorded_at > first.recorded_at);
    assert!(again.paused_until > first.paused_until);
}

#[tokio::test]
async fn a_new_recorder_clears_the_pause_an_earlier_worker_left() {
    let db = TestDb::new().await;
    let now = Utc::now();
    // A worker that ran without a budget, then was restarted with one.
    PauseRecorder::new(CAPPED)
        .sync(&db.pool, Some(NO_BUDGET), now)
        .await;
    assert!(row(&db, CAPPED).await.is_some());

    PauseRecorder::new(CAPPED).sync(&db.pool, None, now).await;

    assert_eq!(row(&db, CAPPED).await, None);
}

/// A rolling deploy, or a second deployment without a budget: the worker that
/// holds the provider back writes after the one that claims its jobs cleared.
#[tokio::test]
async fn a_pause_written_after_another_worker_cleared_is_cleared_again() {
    let db = TestDb::new().await;
    let start = Utc::now();
    let mut old = PauseRecorder::new(CAPPED);
    let mut new = PauseRecorder::new(CAPPED);
    let minutes = |n: i64| start + Duration::minutes(n);
    old.sync(&db.pool, Some(NO_BUDGET), start).await;
    new.sync(&db.pool, None, minutes(1)).await;
    assert_eq!(row(&db, CAPPED).await, None);

    // The old worker writes its pause once more before it goes away.
    old.sync(&db.pool, Some(NO_BUDGET), minutes(5)).await;
    assert!(row(&db, CAPPED).await.is_some());

    // The new worker has not changed its mind. Within five minutes of its
    // last delete it trusts that one; after that it deletes again.
    new.sync(&db.pool, None, minutes(5)).await;
    assert!(row(&db, CAPPED).await.is_some());
    new.sync(&db.pool, None, minutes(6)).await;
    assert_eq!(row(&db, CAPPED).await, None);
}

#[tokio::test]
async fn only_a_pending_enrichment_on_the_paused_provider_waits() {
    let db = TestDb::new().await;
    record_pause(&db.pool, CAPPED, reached(3)).await.unwrap();
    let pauses = CurrentPauses::load(&db.pool).await.unwrap();

    assert_eq!(
        pending_wait(&pauses, Some(CAPPED)),
        Some(WaitReason::HourlyLimit)
    );
    assert_eq!(pending_wait(&pauses, Some("other")), None);
    // Without a provider the job runs on a worker's default, unknown here.
    assert_eq!(pending_wait(&pauses, None), None);
    assert!(
        pauses
            .wait_of(JobType::Enrich, JobStatus::Processing, Some(CAPPED))
            .is_none()
    );
    assert!(
        pauses
            .wait_of(JobType::DocumentConvert, JobStatus::Pending, Some(CAPPED))
            .is_none()
    );
}

#[tokio::test]
async fn a_wait_names_the_providers_that_are_not_paused() {
    let db = TestDb::new().await;
    record_pause(&db.pool, "claude", reached(3)).await.unwrap();
    let pauses = CurrentPauses::load(&db.pool).await.unwrap();

    let wait = pauses
        .wait_of(JobType::Enrich, JobStatus::Pending, Some("claude"))
        .expect("claude is paused");
    assert_eq!(
        serde_json::to_value(&wait).unwrap(),
        json!({
            "reason": "hourly_limit",
            "provider": "claude",
            "until": wait.until,
            "alternatives": ["opencode"],
        })
    );

    // With every provider paused there is nothing to move to.
    record_pause(&db.pool, "opencode", reached(3))
        .await
        .unwrap();
    let pauses = CurrentPauses::load(&db.pool).await.unwrap();
    let wait = pauses
        .wait_of(JobType::Enrich, JobStatus::Pending, Some("claude"))
        .expect("claude is paused");
    assert!(wait.alternatives.is_empty());
}

#[tokio::test]
async fn pauses_that_cannot_be_read_are_none() {
    let db = TestDb::new().await;
    record_pause(&db.pool, CAPPED, reached(3)).await.unwrap();
    // The read fails, as it would on a database that is behind on migrations.
    sqlx::query("ALTER TABLE enrich_provider_pauses RENAME TO moved_away")
        .execute(&db.pool)
        .await
        .unwrap();

    assert!(CurrentPauses::load(&db.pool).await.is_err());
    let pauses = CurrentPauses::load_or_none(&db.pool).await;

    assert!(!pauses.is_paused(CAPPED));
}
