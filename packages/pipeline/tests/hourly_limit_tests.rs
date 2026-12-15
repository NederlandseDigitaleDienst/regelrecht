//! The hourly cap as the enrich worker applies it at each poll: when it
//! holds the capped provider back, and what it puts on record for the editor.

// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::json;

use regelrecht_pipeline::job_queue::{self, CreateJobRequest};
use regelrecht_pipeline::models::JobType;
use regelrecht_pipeline::provider_pause::{CurrentPauses, PauseRecorder};
use regelrecht_pipeline::test_utils::TestDb;
use regelrecht_pipeline::worker::{HeldBack, HourlyLimit, hold_back_on_hourly_limit};

const PROVIDER: &str = "claude";

/// No night multiplier, so the cap is the same at whatever hour the test runs.
fn limit(base: u32) -> HourlyLimit<'static> {
    HourlyLimit {
        base,
        night_multiplier: 1,
        default_provider: PROVIDER,
        no_budget_expiry: NO_BUDGET_EXPIRY,
    }
}

/// As a worker derives it from its job timeout and poll interval.
const NO_BUDGET_EXPIRY: std::time::Duration = std::time::Duration::from_secs(26 * 60);

/// Start one enrichment run on the provider in this hour.
async fn run_one(db: &TestDb, law: &str) {
    let request =
        CreateJobRequest::new(JobType::Enrich, law).with_payload(json!({ "provider": PROVIDER }));
    job_queue::create_job(&db.pool, request).await.unwrap();
    job_queue::claim_enrich_job(&db.pool, None, PROVIDER)
        .await
        .unwrap()
        .expect("the job just created");
}

async fn recorded_cap(db: &TestDb) -> Option<i32> {
    sqlx::query_scalar("SELECT hourly_cap FROM enrich_provider_pauses WHERE provider = $1")
        .bind(PROVIDER)
        .fetch_optional(&db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn a_provider_below_its_cap_is_not_held_back_and_has_no_recorded_pause() {
    let db = TestDb::new().await;
    let mut recorder = PauseRecorder::new(PROVIDER);
    run_one(&db, "law_a").await;

    let held_back = hold_back_on_hourly_limit(&db.pool, limit(2), &mut recorder).await;

    assert_eq!(held_back, None);
    assert_eq!(recorded_cap(&db).await, None);
}

#[tokio::test]
async fn a_provider_at_its_cap_is_held_back_until_the_hour_ends() {
    let db = TestDb::new().await;
    let mut recorder = PauseRecorder::new(PROVIDER);
    run_one(&db, "law_a").await;
    run_one(&db, "law_b").await;

    let held_back = hold_back_on_hourly_limit(&db.pool, limit(2), &mut recorder).await;

    let held_back = held_back.expect("two runs reach a cap of two");
    assert_eq!(held_back.cap, 2);
    assert_eq!(recorded_cap(&db).await, Some(2));
    // What the editor reads ends where the count's hour ends.
    let hour = job_queue::count_enrich_jobs_started_this_hour(&db.pool, PROVIDER, PROVIDER)
        .await
        .unwrap();
    let recorded: chrono::DateTime<chrono::Utc> =
        sqlx::query_scalar("SELECT paused_until FROM enrich_provider_pauses")
            .fetch_one(&db.pool)
            .await
            .unwrap();
    // The hour can turn between the two reads; then the count's is the later.
    assert!(
        recorded == hour.hour_ends_at || recorded + chrono::Duration::hours(1) == hour.hour_ends_at
    );
}

#[tokio::test]
async fn a_provider_without_a_budget_is_held_back_without_counting() {
    let db = TestDb::new().await;
    let mut recorder = PauseRecorder::new(PROVIDER);

    let held_back = hold_back_on_hourly_limit(&db.pool, limit(0), &mut recorder).await;

    assert_eq!(
        held_back,
        Some(HeldBack {
            cap: 0,
            local_hour: -1
        })
    );
    assert_eq!(recorded_cap(&db).await, Some(0));
    // On record for as long as the worker can go without a poll.
    let (left,): (f64,) = sqlx::query_as(
        "SELECT EXTRACT(EPOCH FROM paused_until - recorded_at)::float8 FROM enrich_provider_pauses",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap();
    assert!(
        (left - NO_BUDGET_EXPIRY.as_secs_f64()).abs() < 1.0,
        "{left}"
    );
}

#[tokio::test]
async fn the_recorded_pause_goes_when_the_provider_is_no_longer_held_back() {
    let db = TestDb::new().await;
    let mut recorder = PauseRecorder::new(PROVIDER);
    run_one(&db, "law_a").await;
    assert!(
        hold_back_on_hourly_limit(&db.pool, limit(1), &mut recorder)
            .await
            .is_some()
    );
    assert!(
        CurrentPauses::load(&db.pool)
            .await
            .unwrap()
            .is_paused(PROVIDER)
    );

    // The same hour with a higher limit, as after a restart with new settings.
    let held_back = hold_back_on_hourly_limit(&db.pool, limit(5), &mut recorder).await;

    assert_eq!(held_back, None);
    assert_eq!(recorded_cap(&db).await, None);
}

#[tokio::test]
async fn a_count_that_cannot_be_read_holds_nothing_back_and_keeps_the_recorded_pause() {
    let db = TestDb::new().await;
    let mut recorder = PauseRecorder::new(PROVIDER);
    run_one(&db, "law_a").await;
    assert!(
        hold_back_on_hourly_limit(&db.pool, limit(1), &mut recorder)
            .await
            .is_some()
    );
    // Only the count fails; the pause table can still be written.
    sqlx::query("ALTER TABLE enrich_run_starts RENAME TO moved_away")
        .execute(&db.pool)
        .await
        .unwrap();

    let held_back = hold_back_on_hourly_limit(&db.pool, limit(1), &mut recorder).await;

    assert_eq!(held_back, None, "the worker proceeds");
    assert_eq!(
        recorded_cap(&db).await,
        Some(1),
        "an unread count says nothing that should clear the pause"
    );
}
