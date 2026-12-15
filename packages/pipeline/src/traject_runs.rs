//! The runs of one traject: every harvest, enrichment and conversion that was
//! requested in it, running or finished, with what came of it. Backs the
//! "Verwerkingen" overview in the editor.
//!
//! The task list only shows what still runs (see
//! [`crate::tasks::list_running_task_jobs_for_account`]) and what is left to
//! do; once a run is done, the only trace of it was a task. This is the
//! history: who started what, how long it took, and the outcome, which for an
//! enrichment includes how its review went (the tasks it created, by status).
//!
//! A run belongs to a traject through `jobs.traject_ref`. That ref carries the
//! traject's name as a slug, frozen at the moment of the request, so a renamed
//! traject would lose its older runs on an exact match. Only the last eight
//! hex characters identify the traject: the first eight of its id
//! (`traject_ref` in editor-api's trajects.rs). The query matches on those,
//! taken from the traject id the caller already resolved.

use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::Result;
use crate::models::{JobStatus, JobType};
use crate::provider_pause::{CurrentPauses, RunWait, WaitReason};
use crate::run_activity::RunActivity;

/// How many runs one request returns at most, newest first.
pub const MAX_RUNS: i64 = 200;

/// One run in the traject's history, as the editor shows it.
///
/// A flat read model rather than an enum per job type: it mirrors one row of
/// the query below, and the fields that only some job types fill are `None`
/// for the others. Which are filled is documented per field.
#[derive(Debug, Clone, sqlx::FromRow, Serialize)]
pub struct TrajectRun {
    pub job_id: Uuid,
    pub job_type: JobType,
    /// The law the run is about. A conversion carries a synthetic key here
    /// (`doc:` or `lawdoc:`) and a traject harvest the BWB id; read
    /// `target_path` and `law_name` for those.
    pub law_id: String,
    /// The file of a conversion: the target of a document conversion, the
    /// uploaded file name of a law conversion.
    pub target_path: Option<String>,
    /// The display name a traject harvest was requested under.
    pub law_name: Option<String>,
    pub status: JobStatus,
    pub attempts: i32,
    pub max_attempts: i32,
    pub created_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    /// The name of the member who requested the run; `None` for a run without
    /// a requester or whose account is gone.
    pub requested_by_name: Option<String>,
    /// The last error. Set on a failed run, and on a run that failed once and
    /// waits for its next attempt.
    pub error: Option<String>,
    /// The LLM provider of an enrichment: the one it ran on when it finished,
    /// otherwise the one it was requested with. A pending run names the one
    /// in its request, also after an earlier attempt on another provider.
    pub provider: Option<String>,
    /// Enrichment only: articles in the law, and articles with a
    /// `machine_readable` section afterwards (pre-existing ones included).
    pub articles_total: Option<i64>,
    pub articles_with_machine_readable: Option<i64>,
    /// Enrichment only: the share of previously unenriched articles that got
    /// a `machine_readable` section. Coverage, not correctness.
    pub coverage_score: Option<f64>,
    /// Document conversion only: the route the conversion took
    /// (deterministic or with a language model).
    pub converted_with: Option<String>,
    /// What the run is doing, only while it is processing: on a stopped run it
    /// would describe a moment that has passed.
    #[sqlx(try_from = "Option<serde_json::Value>")]
    pub activity: RunActivity,
    /// The review tasks this run created, by status, whoever they are
    /// assigned to.
    pub tasks_open: i64,
    pub tasks_approved: i64,
    pub tasks_rejected: i64,
    pub tasks_dismissed: i64,
    /// The open review tasks assigned to the member asking. A review task goes
    /// to whoever requested the run, and the task list shows a member only
    /// their own, so this is what the viewer can actually pick up.
    pub tasks_open_mine: i64,
    /// When a member asked to stop the run. Set on a processing run that is
    /// still winding down ("Wordt gestopt") and kept on the cancelled run
    /// after.
    pub cancel_requested_at: Option<DateTime<Utc>>,
    /// What a pending enrichment waits for when its provider is held back;
    /// `None` for every other run. Filled after the query, from the pauses
    /// the worker recorded.
    #[sqlx(skip)]
    pub waiting: Option<RunWait>,
}

/// The id part of a traject's refs: the first eight hex characters of its id.
fn traject_key(traject_id: Uuid) -> String {
    let simple = traject_id.simple().to_string();
    simple.chars().take(8).collect()
}

/// Narrows the runs to those about one law: its enrichments, and the traject
/// harvest that fetched it into the traject.
#[derive(Debug, Clone, Copy)]
pub struct LawFilter<'a> {
    /// The law's `$id`, which an enrichment carries as its `law_id`.
    pub law_id: &'a str,
    /// The law's BWB id, which a traject harvest carries as its `law_id`
    /// (the law has no `$id` yet when it is requested). `None` for a law
    /// without one, such as a regelwerk made from a document.
    pub bwb_id: Option<&'a str>,
}

/// The runs requested in the traject `traject_id`, newest first, at most
/// [`MAX_RUNS`]; with `law`, only the runs about that law. Every member sees
/// every run of the traject; the caller checks membership. `viewer` is the
/// member asking, for `tasks_open_mine`.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn list_traject_runs(
    pool: &PgPool,
    traject_id: Uuid,
    viewer: Uuid,
    law: Option<LawFilter<'_>>,
) -> Result<Vec<TrajectRun>> {
    // The traject match is written exactly as idx_jobs_traject_key (migration
    // 0038) indexes it: `right(traject_ref, 9)` with `traject_ref IS NOT NULL`.
    // Rephrase it and the planner falls back to scanning every traject's jobs.
    let mut runs = sqlx::query_as::<_, TrajectRun>(
        "SELECT j.id AS job_id, j.job_type, j.law_id, \
                COALESCE(j.payload->>'target_path', j.payload->>'filename') AS target_path, \
                j.payload->>'law_name' AS law_name, \
                j.status, j.attempts, j.max_attempts, \
                j.created_at, j.started_at, j.completed_at, \
                a.name AS requested_by_name, \
                j.result->>'error' AS error, \
                CASE WHEN j.status = 'pending' THEN j.payload->>'provider' \
                     ELSE COALESCE(j.result->>'provider', j.payload->>'provider') END AS provider, \
                (j.result->>'articles_total')::bigint AS articles_total, \
                (j.result->>'articles_with_machine_readable')::bigint AS articles_with_machine_readable, \
                (j.result->>'coverage_score')::float8 AS coverage_score, \
                j.result->>'converted_with' AS converted_with, \
                CASE WHEN j.status = 'processing' THEN j.progress END AS activity, \
                COALESCE(t.open, 0) AS tasks_open, \
                COALESCE(t.approved, 0) AS tasks_approved, \
                COALESCE(t.rejected, 0) AS tasks_rejected, \
                COALESCE(t.dismissed, 0) AS tasks_dismissed, \
                COALESCE(t.open_mine, 0) AS tasks_open_mine, \
                j.cancel_requested_at \
         FROM jobs j \
         LEFT JOIN accounts a ON a.id::text = j.payload->>'requested_by' \
         LEFT JOIN LATERAL ( \
             SELECT count(*) FILTER (WHERE status = 'open') AS open, \
                    count(*) FILTER (WHERE status = 'approved') AS approved, \
                    count(*) FILTER (WHERE status = 'rejected') AS rejected, \
                    count(*) FILTER (WHERE status = 'dismissed') AS dismissed, \
                    count(*) FILTER (WHERE status = 'open' AND assignee_account_id = $3) AS open_mine \
             FROM tasks WHERE tasks.job_id = j.id AND tasks.task_type = 'job_review' \
         ) t ON true \
         WHERE j.traject_ref IS NOT NULL \
           AND right(j.traject_ref, 9) = '-' || $1 \
           AND j.job_type IN ('enrich', 'document_convert', 'law_convert', 'traject_harvest') \
           AND ($4::text IS NULL \
                OR j.law_id = $4 \
                OR (j.job_type = 'traject_harvest' AND j.law_id = $5::text)) \
         ORDER BY j.created_at DESC, j.id \
         LIMIT $2",
    )
    .bind(traject_key(traject_id))
    .bind(MAX_RUNS)
    .bind(viewer)
    .bind(law.map(|l| l.law_id))
    .bind(law.and_then(|l| l.bwb_id))
    .fetch_all(pool)
    .await?;
    if runs.iter().any(|run| run.status == JobStatus::Pending) {
        let pauses = CurrentPauses::load_or_none(pool).await;
        for run in &mut runs {
            run.waiting = pauses.wait_of(run.job_type, run.status, run.provider.as_deref());
        }
    }
    Ok(runs)
}

/// What a request to stop a run did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StopOutcome {
    /// The run had not started: it is cancelled now, and its input is gone.
    Cancelled,
    /// The run is processing: the request is recorded, and the worker ends
    /// it at its next heartbeat (see [`crate::job_queue::HEARTBEAT_INTERVAL`]).
    Stopping,
    /// Nothing to stop: the run already ended, or it is not a run of this
    /// traject that a member can stop.
    Done,
}

/// Which runs a stop request may reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopScope {
    /// Every kind a member can stop: an enrichment delivered as review tasks,
    /// and a document conversion.
    Any,
    /// Document conversions only, for the older conversion route, which
    /// stays at the reader tier.
    Conversions,
}

impl StopScope {
    fn job_type(self) -> Option<JobType> {
        match self {
            StopScope::Any => None,
            StopScope::Conversions => Some(JobType::DocumentConvert),
        }
    }
}

/// Stop the run `job_id` of the traject `traject_id`, on behalf of a member
/// (the caller checks membership and the role it requires).
///
/// Two kinds of run can be stopped: an enrichment delivered as review tasks,
/// and a document conversion. The corpus-wide runs, the law conversions and
/// the traject harvests have a life cycle of their own; `scope` narrows the
/// kinds further. A pending run becomes
/// [`JobStatus::Cancelled`] at once and its input goes (the input blobs of an
/// enrichment, the upload of a conversion); a processing one gets
/// `cancel_requested_at`, which the worker's heartbeat reads.
///
/// One UPDATE decides, so the row is judged as it is when the statement holds
/// its lock. A worker claiming the run at that moment either claimed it first
/// (this records a stop) or finds it cancelled. A worker delivering the result
/// at that moment holds the row lock from
/// [`crate::job_queue::stop_requested_for_update`] until it commits; this
/// then finds the run done and stops nothing.
///
/// Idempotent: a second request for a run that is winding down is
/// `Stopping` again, and one for a run that ended is `Done`.
///
/// # Errors
///
/// Returns an error when a query fails; nothing changed then.
pub async fn stop_traject_run(
    pool: &PgPool,
    traject_id: Uuid,
    job_id: Uuid,
    scope: StopScope,
) -> Result<StopOutcome> {
    let mut tx = pool.begin().await?;
    // The traject match is the one idx_jobs_traject_key indexes (see
    // list_traject_runs), narrowed by the full traject id in the payload: two
    // trajects can share the eight hex characters of the ref.
    let stopped: Option<(JobStatus, JobType, Option<String>)> = sqlx::query_as(
        "UPDATE jobs \
         SET status = CASE WHEN status = 'pending' THEN 'cancelled'::job_status ELSE status END, \
             completed_at = CASE WHEN status = 'pending' THEN now() ELSE completed_at END, \
             scheduled_at = CASE WHEN status = 'pending' THEN NULL ELSE scheduled_at END, \
             cancel_requested_at = COALESCE(cancel_requested_at, now()) \
         WHERE id = $1 \
           AND status IN ('pending', 'processing') \
           AND traject_ref IS NOT NULL \
           AND right(traject_ref, 9) = '-' || $2 \
           AND payload->>'traject_id' = $3 \
           AND ((job_type = 'enrich' AND payload->>'deliver' = 'task') \
                OR job_type = 'document_convert') \
           AND ($4::job_type IS NULL OR job_type = $4) \
         RETURNING status, job_type, payload->>'upload_id'",
    )
    .bind(job_id)
    .bind(traject_key(traject_id))
    .bind(traject_id.to_string())
    .bind(scope.job_type())
    .fetch_optional(&mut *tx)
    .await?;
    // The UPDATE leaves a matched row either cancelled or processing.
    let outcome = match stopped {
        Some((JobStatus::Cancelled, job_type, upload_id)) => {
            drop_unstarted_input(&mut tx, job_id, job_type, upload_id.as_deref()).await?;
            StopOutcome::Cancelled
        }
        Some((JobStatus::Processing, _, _)) => StopOutcome::Stopping,
        Some((JobStatus::Pending | JobStatus::Completed | JobStatus::Failed, _, _)) | None => {
            StopOutcome::Done
        }
    };
    tx.commit().await?;
    if outcome != StopOutcome::Done {
        tracing::info!(job_id = %job_id, outcome = ?outcome, "stop requested for traject run");
    }
    Ok(outcome)
}

/// What a request to move a run to another provider did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchOutcome {
    /// The run is still pending and now names the new provider.
    Switched,
    /// Nothing changed: the run is no longer pending (a worker claimed it, or
    /// it was stopped), or it is not an enrichment of this traject.
    NotPending,
    /// Nothing changed: the provider asked for is held back itself right now,
    /// for this reason, so the run would only wait there.
    ProviderPaused(WaitReason),
    /// Nothing changed: another active enrichment of the same law in this
    /// traject already names that provider.
    ProviderTaken,
}

/// Move the pending enrichment `job_id` of the traject `traject_id` to
/// `provider`, on behalf of a member (the caller checks membership, the role
/// and that the pipeline knows `provider`).
///
/// Only the provider in the payload changes: the job keeps its id, priority
/// and place in the queue, and a payload carries nothing else that depends on
/// the provider. For a run that waits on a provider the worker holds back
/// (see [`crate::provider_pause`]), this is what lets it start now.
///
/// Any provider the pipeline knows may be asked for, also for a run that is
/// not waiting, except one that is held back at this moment. That check is a
/// read before the UPDATE: a pause recorded in between is not seen, and the
/// run then waits on the new provider as it did on the old.
///
/// A run that waits for a retry keeps the starts it already had on its old
/// provider in that provider's hourly count
/// ([`crate::job_queue::count_enrich_runs_in_hour`]), so moving it frees no
/// run there.
///
/// One UPDATE decides, as in [`stop_traject_run`]: a worker claiming the run
/// at that moment either claimed it first (this changes nothing) or claims it
/// with the new provider.
///
/// # Errors
///
/// Returns an error when the statement fails; nothing changed then.
pub async fn switch_run_provider(
    pool: &PgPool,
    traject_id: Uuid,
    job_id: Uuid,
    provider: &str,
) -> Result<SwitchOutcome> {
    if let Some(reason) = CurrentPauses::load(pool).await?.pause_of(provider) {
        return Ok(SwitchOutcome::ProviderPaused(reason));
    }
    let switched = sqlx::query(
        "UPDATE jobs \
         SET payload = jsonb_set(payload, '{provider}', to_jsonb($4::text)) \
         WHERE id = $1 \
           AND status = 'pending' \
           AND traject_ref IS NOT NULL \
           AND right(traject_ref, 9) = '-' || $2 \
           AND payload->>'traject_id' = $3 \
           AND job_type = 'enrich' AND payload->>'deliver' = 'task'",
    )
    .bind(job_id)
    .bind(traject_key(traject_id))
    .bind(traject_id.to_string())
    .bind(provider)
    .execute(pool)
    .await;
    let outcome = match switched {
        Ok(done) if done.rows_affected() > 0 => SwitchOutcome::Switched,
        Ok(_) => SwitchOutcome::NotPending,
        // idx_unique_active_enrich_job: the law already has an active
        // enrichment on that provider in this traject.
        Err(sqlx::Error::Database(ref db_err)) if db_err.code().as_deref() == Some("23505") => {
            SwitchOutcome::ProviderTaken
        }
        Err(e) => return Err(e.into()),
    };
    if outcome == SwitchOutcome::Switched {
        tracing::info!(job_id = %job_id, provider, "traject run moved to another provider");
    }
    Ok(outcome)
}

/// The input of a run that was cancelled before it started: nothing will read
/// it again.
async fn drop_unstarted_input(
    tx: &mut sqlx::PgConnection,
    job_id: Uuid,
    job_type: JobType,
    upload_id: Option<&str>,
) -> Result<()> {
    crate::tasks::delete_blobs_for_job(&mut *tx, job_id).await?;
    let upload = upload_id.and_then(|id| Uuid::parse_str(id).ok());
    if job_type == JobType::DocumentConvert
        && let Some(upload) = upload
    {
        sqlx::query("DELETE FROM document_uploads WHERE id = $1")
            .bind(upload)
            .execute(&mut *tx)
            .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traject_key_is_the_first_eight_hex_characters_of_the_id() {
        let id = Uuid::parse_str("ABCD1234-0000-4000-8000-000000000000").unwrap();
        assert_eq!(traject_key(id), "abcd1234");
    }
}
