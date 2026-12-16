// Allowed crate-wide: test helpers outside a `#[test]` fn may unwrap, expect and
// panic too, because that is how a failing fixture reports itself.
// `allow-*-in-tests` in clippy.toml only reaches `#[test]` fns.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use serde_json::{Value, json};
use uuid::Uuid;

use regelrecht_pipeline::enrich_v2::request::{Overlap, Scope};
use regelrecht_pipeline::job_queue::{self, CreateJobRequest};
use regelrecht_pipeline::models::{JobStatus, JobType};
use regelrecht_pipeline::provider_pause::{Pause, WaitReason, record_pause};
use regelrecht_pipeline::run_activity::{RunActivity, RunStep};
use regelrecht_pipeline::tasks::{self, NewTask, TaskType};
use regelrecht_pipeline::test_utils::TestDb;
use regelrecht_pipeline::traject_runs::{
    LawFilter, StopOutcome, StopScope, SwitchOutcome, list_traject_runs, stop_traject_run,
    switch_run_provider,
};

const TRAJECT_REF: &str = "zorgtoeslag-abcd1234";

/// The traject the runs belong to: its refs end in the first eight hex
/// characters of this id.
fn traject_id() -> Uuid {
    Uuid::parse_str("abcd1234-0000-4000-8000-000000000000").unwrap()
}

async fn seed_account(db: &TestDb, sub: &str, name: &str) -> Uuid {
    let (id,): (Uuid,) = sqlx::query_as(
        "INSERT INTO accounts (person_sub, email, name) VALUES ($1, $1 || '@example.org', $2) RETURNING id",
    )
    .bind(sub)
    .bind(name)
    .fetch_one(&db.pool)
    .await
    .unwrap();
    id
}

async fn create_run(
    db: &TestDb,
    job_type: JobType,
    law_id: &str,
    traject_ref: Option<&str>,
    payload: Value,
) -> Uuid {
    let mut req = CreateJobRequest::new(job_type, law_id).with_payload(payload);
    if let Some(r) = traject_ref {
        req = req.with_traject_ref(r);
    }
    job_queue::create_job(&db.pool, req).await.unwrap().id
}

// The read query is under test, not the queue's transitions, so the fixtures
// set the end state directly.
async fn set_state(
    db: &TestDb,
    job_id: Uuid,
    status: &str,
    result: Option<Value>,
    progress: Option<Value>,
) {
    sqlx::query(
        "UPDATE jobs SET status = $2::job_status, result = $3, progress = $4, \
                started_at = now() - interval '5 minutes', \
                completed_at = CASE WHEN $2 IN ('completed', 'failed') THEN now() END \
         WHERE id = $1",
    )
    .bind(job_id)
    .bind(status)
    .bind(result)
    .bind(progress)
    .execute(&db.pool)
    .await
    .unwrap();
}

/// The runs one traject collected, plus three runs of other scopes.
struct SeededRuns {
    alice: Uuid,
    bob: Uuid,
    harvest: Uuid,
    enrich: Uuid,
    failed: Uuid,
    running: Uuid,
}

async fn set_task_statuses(db: &TestDb, job_id: Uuid, assignee: Uuid, statuses: &[&str]) {
    for (i, status) in statuses.iter().enumerate() {
        let task = tasks::create_task(
            &db.pool,
            NewTask {
                task_type: TaskType::JobReview,
                assignee_account_id: Some(assignee),
                traject_id: None,
                job_id: Some(job_id),
                title: format!("Artikel {}", i + 1),
                payload: Some(json!({ "article": (i + 1).to_string() })),
            },
        )
        .await
        .unwrap();
        sqlx::query("UPDATE tasks SET status = $2::task_status WHERE id = $1")
            .bind(task.id)
            .bind(status)
            .execute(&db.pool)
            .await
            .unwrap();
    }
}

async fn seed_runs(db: &TestDb) -> SeededRuns {
    let alice = seed_account(db, "sub-a", "Alice Voorbeeld").await;
    let bob = seed_account(db, "sub-b", "Bob Voorbeeld").await;

    // A harvest requested before the traject was renamed: same id part, old slug.
    let harvest = create_run(
        db,
        JobType::TrajectHarvest,
        "BWBR0018451",
        Some("oude-naam-abcd1234"),
        json!({ "law_name": "Wet op de zorgtoeslag", "requested_by": alice, "deliver": "task" }),
    )
    .await;
    set_state(db, harvest, "completed", None, None).await;

    let enrich = create_run(
        db,
        JobType::Enrich,
        "wet_op_de_zorgtoeslag",
        Some(TRAJECT_REF),
        json!({ "requested_by": bob, "deliver": "task", "provider": "requested-provider" }),
    )
    .await;
    let result = json!({
        "law_id": "wet_op_de_zorgtoeslag",
        "provider": "ran-provider",
        "articles_total": 12,
        "articles_with_machine_readable": 9,
        "coverage_score": 0.75,
        "markings": [{ "large": "not shipped" }]
    });
    set_state(
        db,
        enrich,
        "completed",
        Some(result),
        Some(json!({ "phase": "stale" })),
    )
    .await;
    set_task_statuses(
        db,
        enrich,
        bob,
        &["open", "approved", "approved", "rejected"],
    )
    .await;
    // A failure task on the same job is no part of its review.
    tasks::create_task(
        &db.pool,
        NewTask {
            task_type: TaskType::JobFailed,
            assignee_account_id: Some(bob),
            traject_id: None,
            job_id: Some(enrich),
            title: "Verrijking mislukt".into(),
            payload: None,
        },
    )
    .await
    .unwrap();

    let failed = create_run(
        db,
        JobType::DocumentConvert,
        "doc:zorgtoeslag-abcd1234/nota.md",
        Some(TRAJECT_REF),
        json!({ "target_path": "nota.md", "requested_by": alice, "deliver": "task" }),
    )
    .await;
    let error = json!({ "error": "conversie mislukt" });
    set_state(db, failed, "failed", Some(error), None).await;

    let running = create_run(
        db,
        JobType::Enrich,
        "zorgverzekeringswet",
        Some(TRAJECT_REF),
        json!({ "requested_by": alice, "deliver": "task" }),
    )
    .await;
    let progress = json!({
        "phase": "note of the agent",
        "worker": { "last_call": "checks", "articles": 9, "articles_with_machine_readable": 4 },
    });
    set_state(db, running, "processing", None, Some(progress)).await;

    // Not this traject's: another traject, a corpus-wide run, a corpus harvest.
    create_run(db, JobType::Enrich, "x", Some("ander-ffff0000"), json!({})).await;
    create_run(db, JobType::Enrich, "x", None, json!({})).await;
    create_run(db, JobType::Harvest, "x", Some(TRAJECT_REF), json!({})).await;

    SeededRuns {
        alice,
        bob,
        harvest,
        enrich,
        failed,
        running,
    }
}

#[tokio::test]
async fn lists_only_this_trajects_runs_newest_first_also_after_a_rename() {
    let db = TestDb::new().await;
    let seeded = seed_runs(&db).await;
    // The harvest was requested under the traject's old name; it still belongs.
    let runs = list_traject_runs(&db.pool, traject_id(), seeded.alice, None)
        .await
        .unwrap();
    let ids: Vec<Uuid> = runs.iter().map(|r| r.job_id).collect();
    assert_eq!(
        ids,
        vec![seeded.running, seeded.failed, seeded.enrich, seeded.harvest]
    );
    let harvest = runs.iter().find(|r| r.job_id == seeded.harvest).unwrap();
    assert_eq!(harvest.law_name.as_deref(), Some("Wet op de zorgtoeslag"));
    assert!(harvest.started_at.is_some() && harvest.completed_at.is_some());
}

#[tokio::test]
async fn gives_an_enrichment_its_outcome_and_review() {
    let db = TestDb::new().await;
    let seeded = seed_runs(&db).await;
    let runs = list_traject_runs(&db.pool, traject_id(), seeded.alice, None)
        .await
        .unwrap();
    let enrich = runs.iter().find(|r| r.job_id == seeded.enrich).unwrap();
    assert_eq!(enrich.requested_by_name.as_deref(), Some("Bob Voorbeeld"));
    assert_eq!(enrich.provider.as_deref(), Some("ran-provider"));
    assert_eq!(enrich.articles_total, Some(12));
    assert_eq!(enrich.articles_with_machine_readable, Some(9));
    assert_eq!(enrich.coverage_score, Some(0.75));
    // Progress describes a running job; a finished one carries none.
    assert_eq!(enrich.activity, RunActivity::default());
    let review = (
        enrich.tasks_open,
        enrich.tasks_approved,
        enrich.tasks_rejected,
        enrich.tasks_dismissed,
    );
    assert_eq!(review, (1, 2, 1, 0));
    // The open task is Bob's: Alice cannot pick it up from her task list.
    assert_eq!(enrich.tasks_open_mine, 0);
}

#[tokio::test]
async fn counts_the_open_tasks_of_the_member_asking() {
    let db = TestDb::new().await;
    let seeded = seed_runs(&db).await;
    let runs = list_traject_runs(&db.pool, traject_id(), seeded.bob, None)
        .await
        .unwrap();
    let enrich = runs.iter().find(|r| r.job_id == seeded.enrich).unwrap();
    assert_eq!((enrich.tasks_open, enrich.tasks_open_mine), (1, 1));
}

#[tokio::test]
async fn gives_a_failed_run_its_error_and_a_running_one_its_activity() {
    let db = TestDb::new().await;
    let seeded = seed_runs(&db).await;
    let runs = list_traject_runs(&db.pool, traject_id(), seeded.alice, None)
        .await
        .unwrap();

    let failed = runs.iter().find(|r| r.job_id == seeded.failed).unwrap();
    assert_eq!(failed.job_type, JobType::DocumentConvert);
    assert_eq!(failed.target_path.as_deref(), Some("nota.md"));
    assert_eq!(failed.error.as_deref(), Some("conversie mislukt"));
    assert_eq!(failed.requested_by_name.as_deref(), Some("Alice Voorbeeld"));

    let running = runs.iter().find(|r| r.job_id == seeded.running).unwrap();
    assert_eq!(running.status, JobStatus::Processing);
    assert_eq!(
        running.activity,
        RunActivity {
            step: Some(RunStep::Checks),
            articles_total: Some(9),
            articles_with_machine_readable: Some(4),
        }
    );
}

#[tokio::test]
async fn falls_back_to_the_requested_provider_while_an_enrichment_runs() {
    let db = TestDb::new().await;
    create_run(
        &db,
        JobType::Enrich,
        "x",
        Some(TRAJECT_REF),
        json!({ "provider": "requested-provider" }),
    )
    .await;
    let runs = list_traject_runs(&db.pool, traject_id(), Uuid::new_v4(), None)
        .await
        .unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].provider.as_deref(), Some("requested-provider"));
    assert_eq!(runs[0].requested_by_name, None);
}

#[tokio::test]
async fn narrows_to_one_law_with_the_harvest_that_fetched_it() {
    let db = TestDb::new().await;
    let seeded = seed_runs(&db).await;
    // The same law and BWB id in another traject: the law filter must not
    // reach past the traject match.
    let other = "ander-ffff0000";
    create_run(
        &db,
        JobType::Enrich,
        "wet_op_de_zorgtoeslag",
        Some(other),
        json!({}),
    )
    .await;
    create_run(
        &db,
        JobType::TrajectHarvest,
        "BWBR0018451",
        Some(other),
        json!({}),
    )
    .await;
    let law = LawFilter {
        law_id: "wet_op_de_zorgtoeslag",
        bwb_id: Some("BWBR0018451"),
    };
    let runs = list_traject_runs(&db.pool, traject_id(), seeded.alice, Some(law))
        .await
        .unwrap();
    let ids: Vec<Uuid> = runs.iter().map(|r| r.job_id).collect();
    assert_eq!(ids, vec![seeded.enrich, seeded.harvest]);

    // Without a BWB id there is no harvest to match.
    let law = LawFilter {
        law_id: "wet_op_de_zorgtoeslag",
        bwb_id: None,
    };
    let runs = list_traject_runs(&db.pool, traject_id(), seeded.alice, Some(law))
        .await
        .unwrap();
    let ids: Vec<Uuid> = runs.iter().map(|r| r.job_id).collect();
    assert_eq!(ids, vec![seeded.enrich]);
}

#[tokio::test]
async fn matches_a_bwb_id_only_on_a_harvest() {
    let db = TestDb::new().await;
    // An enrichment whose law_id happens to be the BWB id is not the harvest.
    create_run(
        &db,
        JobType::Enrich,
        "BWBR0018451",
        Some(TRAJECT_REF),
        json!({}),
    )
    .await;
    let law = LawFilter {
        law_id: "wet_op_de_zorgtoeslag",
        bwb_id: Some("BWBR0018451"),
    };
    let runs = list_traject_runs(&db.pool, traject_id(), Uuid::new_v4(), Some(law))
        .await
        .unwrap();
    assert!(runs.is_empty());
}

// --- Stopping a run ---

fn task_enrich_payload() -> Value {
    json!({
        "deliver": "task",
        "law_id": "wet_op_de_zorgtoeslag",
        "provider": "claude",
        "yaml_path": "wet/wet_op_de_zorgtoeslag/2025-01-01.yaml",
        "traject_id": traject_id().to_string(),
        "traject_ref": TRAJECT_REF,
    })
}

async fn create_task_enrich(db: &TestDb) -> Uuid {
    create_run(
        db,
        JobType::Enrich,
        "wet_op_de_zorgtoeslag",
        Some(TRAJECT_REF),
        task_enrich_payload(),
    )
    .await
}

async fn insert_input_blob(db: &TestDb, job_id: Uuid) {
    tasks::insert_blob(&db.pool, job_id, tasks::BlobKind::Input, "law.yaml", "x")
        .await
        .unwrap();
}

async fn count(db: &TestDb, sql: &str, job_id: Uuid) -> i64 {
    let (n,): (i64,) = sqlx::query_as(sqlx::AssertSqlSafe(sql.to_string()))
        .bind(job_id)
        .fetch_one(&db.pool)
        .await
        .unwrap();
    n
}

async fn blob_count(db: &TestDb, job_id: Uuid) -> i64 {
    count(
        db,
        "SELECT count(*) FROM job_blobs WHERE job_id = $1",
        job_id,
    )
    .await
}

async fn task_count(db: &TestDb, job_id: Uuid) -> i64 {
    count(db, "SELECT count(*) FROM tasks WHERE job_id = $1", job_id).await
}

async fn status_of(db: &TestDb, job_id: Uuid) -> JobStatus {
    job_queue::get_job(&db.pool, job_id).await.unwrap().status
}

#[tokio::test]
async fn stopping_a_pending_enrichment_cancels_it_and_drops_its_input() {
    let db = TestDb::new().await;
    let job = create_task_enrich(&db).await;
    insert_input_blob(&db, job).await;

    let outcome = stop_traject_run(&db.pool, traject_id(), job, StopScope::Any)
        .await
        .unwrap();
    assert_eq!(outcome, StopOutcome::Cancelled);
    let stopped = job_queue::get_job(&db.pool, job).await.unwrap();
    assert_eq!(stopped.status, JobStatus::Cancelled);
    assert!(stopped.completed_at.is_some());
    assert_eq!(blob_count(&db, job).await, 0);

    // Idempotent: the second request finds nothing to stop.
    let again = stop_traject_run(&db.pool, traject_id(), job, StopScope::Any)
        .await
        .unwrap();
    assert_eq!(again, StopOutcome::Done);
    // And no worker picks it up.
    assert!(
        job_queue::claim_job(&db.pool, None)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn a_stop_scoped_to_conversions_leaves_an_enrichment_alone() {
    let db = TestDb::new().await;
    let job = create_task_enrich(&db).await;
    insert_input_blob(&db, job).await;

    let outcome = stop_traject_run(&db.pool, traject_id(), job, StopScope::Conversions)
        .await
        .unwrap();
    assert_eq!(outcome, StopOutcome::Done);
    assert_eq!(status_of(&db, job).await, JobStatus::Pending);
    assert_eq!(blob_count(&db, job).await, 1);
}

#[tokio::test]
async fn a_cancelled_enrichment_does_not_block_a_new_request() {
    let db = TestDb::new().await;
    let job = create_task_enrich(&db).await;
    stop_traject_run(&db.pool, traject_id(), job, StopScope::Any)
        .await
        .unwrap();

    let mut conn = db.pool.acquire().await.unwrap();
    assert_eq!(
        job_queue::traject_enrich_overlap(
            &mut conn,
            "wet_op_de_zorgtoeslag",
            TRAJECT_REF,
            &Scope::default()
        )
        .await
        .unwrap(),
        Overlap::None
    );
    let again = job_queue::create_enrich_job_if_not_exists(
        &db.pool,
        CreateJobRequest::new(JobType::Enrich, "wet_op_de_zorgtoeslag")
            .with_traject_ref(TRAJECT_REF)
            .with_payload(task_enrich_payload()),
    )
    .await
    .unwrap();
    assert!(again.is_some(), "the unique active-enrich index lets it in");
}

#[tokio::test]
async fn stopping_a_processing_enrichment_records_the_request_for_the_worker() {
    let db = TestDb::new().await;
    let viewer = seed_account(&db, "viewer", "Viewer").await;
    let job = create_task_enrich(&db).await;
    let claimed = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    assert_eq!(claimed.id, job);

    let outcome = stop_traject_run(&db.pool, traject_id(), job, StopScope::Any)
        .await
        .unwrap();
    assert_eq!(outcome, StopOutcome::Stopping);
    assert_eq!(
        job_queue::heartbeat(&db.pool, job, claimed.started_at)
            .await
            .unwrap(),
        job_queue::Beat::StopRequested
    );
    // The runs list shows it winding down.
    let runs = list_traject_runs(&db.pool, traject_id(), viewer, None)
        .await
        .unwrap();
    let run = runs.iter().find(|r| r.job_id == job).unwrap();
    assert_eq!(run.status, JobStatus::Processing);
    assert!(run.cancel_requested_at.is_some());

    // Asked twice while it winds down: still stopping.
    let again = stop_traject_run(&db.pool, traject_id(), job, StopScope::Any)
        .await
        .unwrap();
    assert_eq!(again, StopOutcome::Stopping);

    regelrecht_pipeline::worker::cancel_enrich_task_job(&db.pool, &claimed)
        .await
        .unwrap();
    assert_eq!(status_of(&db, job).await, JobStatus::Cancelled);
    let after = stop_traject_run(&db.pool, traject_id(), job, StopScope::Any)
        .await
        .unwrap();
    assert_eq!(after, StopOutcome::Done);
}

#[tokio::test]
async fn a_stop_does_not_reach_another_trajects_or_a_corpus_run() {
    let db = TestDb::new().await;
    let other = create_run(
        &db,
        JobType::Enrich,
        "wet_op_de_zorgtoeslag",
        Some("ander-ffff0000"),
        task_enrich_payload(),
    )
    .await;
    let corpus = create_run(
        &db,
        JobType::Enrich,
        "wet_op_de_zorgtoeslag",
        Some(TRAJECT_REF),
        json!({ "provider": "claude" }),
    )
    .await;
    // Same eight hex characters, another traject: the full id tells them apart.
    let mut collision = task_enrich_payload();
    collision["traject_id"] = json!("abcd1234-ffff-4000-8000-000000000000");
    let lookalike = create_run(
        &db,
        JobType::Enrich,
        "wet_op_de_huurtoeslag",
        Some(TRAJECT_REF),
        collision,
    )
    .await;
    // A run of a kind that cannot be stopped.
    let harvest = create_run(
        &db,
        JobType::TrajectHarvest,
        "BWBR0018451",
        Some(TRAJECT_REF),
        json!({ "deliver": "task", "traject_id": traject_id().to_string() }),
    )
    .await;

    for job in [other, corpus, lookalike, harvest] {
        let outcome = stop_traject_run(&db.pool, traject_id(), job, StopScope::Any)
            .await
            .unwrap();
        assert_eq!(outcome, StopOutcome::Done);
        assert_eq!(status_of(&db, job).await, JobStatus::Pending);
    }
}

#[tokio::test]
async fn a_stop_before_the_result_lands_discards_it() {
    let db = TestDb::new().await;
    let job_id = create_task_enrich(&db).await;
    insert_input_blob(&db, job_id).await;
    let job = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    stop_traject_run(&db.pool, traject_id(), job_id, StopScope::Any)
        .await
        .unwrap();

    // The run finished anyway, before its heartbeat saw the stop, and on an
    // unfinished law, so it would otherwise queue a continuation.
    let workdir = tempfile::tempdir().unwrap();
    let law = workdir
        .path()
        .join("wet/wet_op_de_zorgtoeslag/2025-01-01.yaml");
    tokio::fs::create_dir_all(law.parent().unwrap())
        .await
        .unwrap();
    tokio::fs::write(&law, "verrijkt: ja").await.unwrap();
    let continuation = regelrecht_pipeline::worker::finish_enrich_task_job(
        &db.pool,
        &job,
        workdir.path(),
        std::slice::from_ref(&law),
        false,
        None,
    )
    .await
    .unwrap();

    assert!(continuation.is_none(), "no continuation after a stop");
    assert_eq!(status_of(&db, job_id).await, JobStatus::Cancelled);
    assert_eq!(
        blob_count(&db, job_id).await,
        0,
        "no input, no result blobs"
    );
    assert_eq!(task_count(&db, job_id).await, 0, "no review task");
    let (kept,): (i64,) = sqlx::query_as("SELECT count(*) FROM enrich_kept_proposals")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(kept, 0, "nothing kept for a later run");
    let (jobs,): (i64,) = sqlx::query_as("SELECT count(*) FROM jobs")
        .fetch_one(&db.pool)
        .await
        .unwrap();
    assert_eq!(jobs, 1, "no continuation job");
}

/// The race between a stop and a worker delivering its result, at the SQL
/// level: the delivering transaction locks the row first, so the stop waits
/// for its commit and then finds the job done. It never ends both completed
/// and cancelled.
#[tokio::test]
async fn a_stop_that_arrives_while_the_result_is_committed_finds_the_job_done() {
    let db = TestDb::new().await;
    let job_id = create_task_enrich(&db).await;
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();

    let mut tx = db.pool.begin().await.unwrap();
    assert!(
        !job_queue::stop_requested_for_update(&mut *tx, job_id)
            .await
            .unwrap()
    );
    let pool = db.pool.clone();
    let stop =
        tokio::spawn(
            async move { stop_traject_run(&pool, traject_id(), job_id, StopScope::Any).await },
        );
    // Give the stop time to reach the row lock and wait on it.
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(
        !stop.is_finished(),
        "the stop waits for the delivering transaction"
    );
    job_queue::complete_job(&mut *tx, job_id, None)
        .await
        .unwrap();
    tx.commit().await.unwrap();

    let outcome = stop.await.unwrap().unwrap();
    assert_eq!(outcome, StopOutcome::Done);
    let job = job_queue::get_job(&db.pool, job_id).await.unwrap();
    assert_eq!(job.status, JobStatus::Completed);
    let (requested,): (bool,) =
        sqlx::query_as("SELECT cancel_requested_at IS NOT NULL FROM jobs WHERE id = $1")
            .bind(job_id)
            .fetch_one(&db.pool)
            .await
            .unwrap();
    assert!(!requested, "a stop that found the job done leaves no trace");
}

/// The other order: the stop commits first, and the delivering transaction
/// sees it under its lock.
#[tokio::test]
async fn a_stop_committed_first_is_seen_by_the_delivering_transaction() {
    let db = TestDb::new().await;
    let job_id = create_task_enrich(&db).await;
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    stop_traject_run(&db.pool, traject_id(), job_id, StopScope::Any)
        .await
        .unwrap();

    let mut tx = db.pool.begin().await.unwrap();
    assert!(
        job_queue::stop_requested_for_update(&mut *tx, job_id)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn a_failure_after_a_stop_creates_no_failure_task() {
    let db = TestDb::new().await;
    let job_id = create_task_enrich(&db).await;
    insert_input_blob(&db, job_id).await;
    let job = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    stop_traject_run(&db.pool, traject_id(), job_id, StopScope::Any)
        .await
        .unwrap();

    regelrecht_pipeline::worker::fail_enrich_task_job_with_retry(&db.pool, &job, "killed")
        .await
        .unwrap();
    assert_eq!(status_of(&db, job_id).await, JobStatus::Cancelled);
    assert_eq!(task_count(&db, job_id).await, 0);
    assert_eq!(blob_count(&db, job_id).await, 0);
}

#[tokio::test]
async fn the_reaper_ends_a_stopped_run_without_a_task() {
    let db = TestDb::new().await;
    let job_id = create_task_enrich(&db).await;
    insert_input_blob(&db, job_id).await;
    job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    stop_traject_run(&db.pool, traject_id(), job_id, StopScope::Any)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE jobs SET started_at = now() - interval '1 hour', \
         heartbeat_at = now() - interval '10 minutes' WHERE id = $1",
    )
    .bind(job_id)
    .execute(&db.pool)
    .await
    .unwrap();

    let reaped = job_queue::reap_orphaned_jobs(&db.pool, std::time::Duration::from_secs(300))
        .await
        .unwrap();
    assert_eq!(reaped.len(), 1);
    assert_eq!(reaped[0].status, JobStatus::Cancelled);
    tasks::notify_reaped_task_jobs(&db.pool, &reaped)
        .await
        .unwrap();
    assert_eq!(task_count(&db, job_id).await, 0);
    assert_eq!(blob_count(&db, job_id).await, 0);
}

#[tokio::test]
async fn ending_a_stopped_run_the_reaper_ended_first_still_drops_its_input() {
    let db = TestDb::new().await;
    let job_id = create_task_enrich(&db).await;
    let job = job_queue::claim_job(&db.pool, None).await.unwrap().unwrap();
    stop_traject_run(&db.pool, traject_id(), job_id, StopScope::Any)
        .await
        .unwrap();
    sqlx::query("UPDATE jobs SET status = 'cancelled' WHERE id = $1")
        .bind(job_id)
        .execute(&db.pool)
        .await
        .unwrap();
    insert_input_blob(&db, job_id).await;

    regelrecht_pipeline::worker::cancel_enrich_task_job(&db.pool, &job)
        .await
        .unwrap();
    assert_eq!(blob_count(&db, job_id).await, 0);
}

// --- Waiting on a held-back provider, and moving to another ---

async fn provider_of(db: &TestDb, job_id: Uuid) -> Option<String> {
    let job = job_queue::get_job(&db.pool, job_id).await.unwrap();
    job.payload?.get("provider")?.as_str().map(str::to_owned)
}

#[tokio::test]
async fn a_pending_enrichment_on_a_paused_provider_says_what_it_waits_for() {
    let db = TestDb::new().await;
    let viewer = seed_account(&db, "sub-alice", "Alice").await;
    let job = create_task_enrich(&db).await;

    // Nothing recorded: the run is just in the queue.
    let runs = list_traject_runs(&db.pool, traject_id(), viewer, None)
        .await
        .unwrap();
    assert_eq!(runs[0].waiting, None);

    // On a whole second, so it reads back from the database as written.
    let until = chrono::DateTime::from_timestamp(chrono::Utc::now().timestamp() + 1800, 0).unwrap();
    record_pause(&db.pool, "claude", Pause::HourlyCap { cap: 2, until })
        .await
        .unwrap();
    let runs = list_traject_runs(&db.pool, traject_id(), viewer, None)
        .await
        .unwrap();
    let wait = runs[0].waiting.as_ref().expect("claude is paused");
    assert_eq!(wait.reason, WaitReason::HourlyLimit);
    assert_eq!(wait.provider, "claude");
    assert_eq!(wait.until, Some(until));
    assert_eq!(wait.alternatives, ["opencode"]);

    // Moved to the provider that is not paused, it waits for nothing.
    switch_run_provider(&db.pool, traject_id(), job, "opencode")
        .await
        .unwrap();
    let runs = list_traject_runs(&db.pool, traject_id(), viewer, None)
        .await
        .unwrap();
    assert_eq!(runs[0].provider.as_deref(), Some("opencode"));
    assert_eq!(runs[0].waiting, None);
}

#[tokio::test]
async fn switching_a_pending_enrichment_keeps_the_job_and_lets_it_be_claimed() {
    let db = TestDb::new().await;
    let job = create_task_enrich(&db).await;
    let before = job_queue::get_job(&db.pool, job).await.unwrap();
    // Held back with claude, the job is not claimable.
    assert!(
        job_queue::claim_enrich_job(&db.pool, Some("claude"), "claude")
            .await
            .unwrap()
            .is_none()
    );

    let outcome = switch_run_provider(&db.pool, traject_id(), job, "opencode")
        .await
        .unwrap();

    assert_eq!(outcome, SwitchOutcome::Switched);
    let after = job_queue::get_job(&db.pool, job).await.unwrap();
    assert_eq!(after.status, JobStatus::Pending);
    assert_eq!(after.priority, before.priority);
    assert_eq!(after.created_at, before.created_at);
    // Only the provider changed in the payload.
    let mut expected = task_enrich_payload();
    expected["provider"] = json!("opencode");
    assert_eq!(after.payload, Some(expected));
    let claimed = job_queue::claim_enrich_job(&db.pool, Some("claude"), "claude")
        .await
        .unwrap()
        .expect("the switched job");
    assert_eq!(claimed.id, job);
}

#[tokio::test]
async fn switching_an_enrichment_that_is_no_longer_pending_changes_nothing() {
    let db = TestDb::new().await;
    let job = create_task_enrich(&db).await;

    for status in ["processing", "completed", "failed", "cancelled"] {
        set_state(&db, job, status, None, None).await;
        let outcome = switch_run_provider(&db.pool, traject_id(), job, "opencode")
            .await
            .unwrap();
        assert_eq!(outcome, SwitchOutcome::NotPending, "{status}");
        assert_eq!(provider_of(&db, job).await.as_deref(), Some("claude"));
    }
}

#[tokio::test]
async fn a_switch_does_not_reach_another_trajects_or_a_corpus_run() {
    let db = TestDb::new().await;
    let other_traject = Uuid::parse_str("ffff0000-0000-4000-8000-000000000000").unwrap();
    let in_traject = create_task_enrich(&db).await;
    // A corpus-wide enrichment: no traject, not delivered as a task.
    let corpus = create_run(
        &db,
        JobType::Enrich,
        "wet_op_de_huurtoeslag",
        None,
        json!({ "provider": "claude" }),
    )
    .await;

    let outcome = switch_run_provider(&db.pool, other_traject, in_traject, "opencode")
        .await
        .unwrap();
    assert_eq!(outcome, SwitchOutcome::NotPending);
    let outcome = switch_run_provider(&db.pool, traject_id(), corpus, "opencode")
        .await
        .unwrap();
    assert_eq!(outcome, SwitchOutcome::NotPending);

    for job in [in_traject, corpus] {
        assert_eq!(provider_of(&db, job).await.as_deref(), Some("claude"));
    }
}

#[tokio::test]
async fn a_switch_onto_a_provider_that_already_enriches_the_law_changes_nothing() {
    let db = TestDb::new().await;
    let job = create_task_enrich(&db).await;
    // The queue's own guard (idx_unique_active_enrich_job); the editor-api
    // keeps a second request for the whole law out before it gets this far.
    let mut payload = task_enrich_payload();
    payload["provider"] = json!("opencode");
    create_run(
        &db,
        JobType::Enrich,
        "wet_op_de_zorgtoeslag",
        Some(TRAJECT_REF),
        payload,
    )
    .await;

    let outcome = switch_run_provider(&db.pool, traject_id(), job, "opencode")
        .await
        .unwrap();

    assert_eq!(outcome, SwitchOutcome::ProviderTaken);
    assert_eq!(provider_of(&db, job).await.as_deref(), Some("claude"));
}

#[tokio::test]
async fn a_switch_onto_a_provider_that_is_held_back_itself_changes_nothing() {
    let db = TestDb::new().await;
    let job = create_task_enrich(&db).await;
    let without_budget = Pause::NoBudget {
        expires_in: std::time::Duration::from_secs(600),
    };
    record_pause(&db.pool, "opencode", without_budget)
        .await
        .unwrap();

    let outcome = switch_run_provider(&db.pool, traject_id(), job, "opencode")
        .await
        .unwrap();

    assert_eq!(outcome, SwitchOutcome::ProviderPaused(WaitReason::NoBudget));
    assert_eq!(provider_of(&db, job).await.as_deref(), Some("claude"));
}

/// The cap on the provider a run leaves is not loosened by the move: the
/// attempt it already had there this hour stays counted.
#[tokio::test]
async fn switching_a_run_that_waits_for_a_retry_frees_no_run_on_its_old_provider() {
    let db = TestDb::new().await;
    let job = create_task_enrich(&db).await;
    job_queue::claim_enrich_job(&db.pool, None, "claude")
        .await
        .unwrap()
        .expect("the pending enrichment");
    let failed = job_queue::fail_job(&db.pool, job, None).await.unwrap();
    assert_eq!((failed.status, failed.attempts), (JobStatus::Pending, 1));
    let claude_runs = || async {
        job_queue::count_enrich_jobs_started_this_hour(&db.pool, "claude", "claude")
            .await
            .unwrap()
            .ran_this_hour
    };
    assert_eq!(claude_runs().await, 1);

    let outcome = switch_run_provider(&db.pool, traject_id(), job, "opencode")
        .await
        .unwrap();

    assert_eq!(outcome, SwitchOutcome::Switched);
    assert_eq!(claude_runs().await, 1);
}

#[tokio::test]
async fn the_runs_are_listed_when_the_pauses_cannot_be_read() {
    let db = TestDb::new().await;
    let viewer = seed_account(&db, "sub-alice", "Alice").await;
    create_task_enrich(&db).await;
    sqlx::query("ALTER TABLE enrich_provider_pauses RENAME TO moved_away")
        .execute(&db.pool)
        .await
        .unwrap();

    let runs = list_traject_runs(&db.pool, traject_id(), viewer, None)
        .await
        .unwrap();

    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].waiting, None);
}

/// Only an enrichment delivered as review tasks can be moved. Another enrich
/// job that carries the traject (the continuation of a walk, say) has a life
/// cycle of its own.
#[tokio::test]
async fn a_switch_does_not_reach_an_enrichment_of_the_traject_that_is_not_a_task() {
    let db = TestDb::new().await;
    let mut payload = task_enrich_payload();
    payload.as_object_mut().unwrap().remove("deliver");
    let job = create_run(
        &db,
        JobType::Enrich,
        "wet_op_de_zorgtoeslag",
        Some(TRAJECT_REF),
        payload,
    )
    .await;

    let outcome = switch_run_provider(&db.pool, traject_id(), job, "opencode")
        .await
        .unwrap();

    assert_eq!(outcome, SwitchOutcome::NotPending);
    assert_eq!(provider_of(&db, job).await.as_deref(), Some("claude"));
}

/// A run that waits for a retry still carries the result of the attempt that
/// failed. The provider it is listed with, and waits on, is the one its next
/// attempt runs on.
#[tokio::test]
async fn a_pending_run_names_the_provider_of_its_next_attempt_over_its_last_result() {
    let db = TestDb::new().await;
    let viewer = seed_account(&db, "sub-alice", "Alice").await;
    let job = create_task_enrich(&db).await;
    // An attempt on opencode failed; the request has since been moved to claude.
    set_state(
        &db,
        job,
        "pending",
        Some(json!({ "error": "no valid YAML", "provider": "opencode" })),
        None,
    )
    .await;
    let until = chrono::Utc::now() + chrono::Duration::minutes(30);
    record_pause(&db.pool, "claude", Pause::HourlyCap { cap: 2, until })
        .await
        .unwrap();

    let runs = list_traject_runs(&db.pool, traject_id(), viewer, None)
        .await
        .unwrap();

    assert_eq!(runs[0].provider.as_deref(), Some("claude"));
    let wait = runs[0].waiting.as_ref().expect("claude is paused");
    assert_eq!(wait.provider, "claude");

    // Once it runs, the provider is the one the result names.
    set_state(
        &db,
        job,
        "completed",
        Some(json!({ "provider": "opencode" })),
        None,
    )
    .await;
    let runs = list_traject_runs(&db.pool, traject_id(), viewer, None)
        .await
        .unwrap();
    assert_eq!(runs[0].provider.as_deref(), Some("opencode"));
}

#[tokio::test]
async fn a_database_error_other_than_a_unique_violation_is_not_read_as_a_taken_provider() {
    let db = TestDb::new().await;
    let job = create_task_enrich(&db).await;
    sqlx::query(
        "CREATE FUNCTION refuse_job_update() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'refused by test'; END $$",
    )
    .execute(&db.pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TRIGGER refuse_job_update BEFORE UPDATE ON jobs \
         FOR EACH ROW EXECUTE FUNCTION refuse_job_update()",
    )
    .execute(&db.pool)
    .await
    .unwrap();

    let outcome = switch_run_provider(&db.pool, traject_id(), job, "opencode").await;

    assert!(outcome.is_err(), "expected an error, got {outcome:?}");
}
