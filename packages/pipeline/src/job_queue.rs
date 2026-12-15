use std::time::Duration;

use chrono::{DateTime, Utc};
use sqlx::postgres::types::PgInterval;
use uuid::Uuid;

use crate::enrich_v2::request::{Overlap, Scope};
use crate::error::{PipelineError, Result};
use crate::models::{Job, JobStatus, JobType, Priority};

/// Base delay before the first retry of a failed job. Effective retry latency
/// is this backoff plus up to the worker's max poll interval (the poll loop
/// only discovers due jobs on its next tick) — by design, not a bug.
pub const RETRY_BACKOFF_BASE: Duration = Duration::from_secs(30);

/// Maximum delay between retries of a failed job.
pub const RETRY_BACKOFF_CAP: Duration = Duration::from_secs(15 * 60);

/// Exponential backoff for retry `attempts`: `30s * 2^(attempts-1)`, capped
/// at 15 minutes. `attempts` is the number of attempts already spent (>= 1
/// when a job fails); values below 1 are treated as 1. The exponent is
/// clamped at 30 so the multiplication cannot overflow before the cap
/// applies.
///
/// `fail_job` applies the same formula in SQL (with [`RETRY_BACKOFF_BASE`] and
/// [`RETRY_BACKOFF_CAP`] bound as parameters, and the same exponent clamp) —
/// keep the two in sync.
pub fn retry_backoff(attempts: i32) -> Duration {
    let exponent = attempts.saturating_sub(1).clamp(0, 30) as u32;
    RETRY_BACKOFF_BASE
        .saturating_mul(2u32.saturating_pow(exponent))
        .min(RETRY_BACKOFF_CAP)
}

/// Convert a `Duration` to a Postgres interval bind parameter.
fn to_pg_interval(duration: Duration) -> Result<PgInterval> {
    PgInterval::try_from(duration)
        .map_err(|_| PipelineError::InvalidInput(format!("invalid interval: {duration:?}")))
}

/// Een door de reaper geraakte job. `status` is de NIEUWE status: `Pending`
/// wanneer er nog pogingen over waren (her-poging), `Failed` bij terminaal.
/// De payload rijdt mee zodat de aanroeper voor terminaal gefaalde
/// taak-flow-jobs alsnog een `job_failed`-taak kan aanmaken — zonder die
/// nazorg verdwijnt zo'n job stil uit de "Bezig"-lijst (zie
/// `tasks::notify_reaped_task_jobs`). `priority` rijdt mee voor de
/// enrich-nazorg (`worker::handle_reaped_enrich_jobs`), die een retry-job met
/// dezelfde prioriteit inplant.
#[derive(Debug, sqlx::FromRow)]
pub struct ReapedJob {
    pub id: Uuid,
    pub law_id: String,
    pub job_type: JobType,
    pub status: JobStatus,
    pub priority: i32,
    pub payload: Option<serde_json::Value>,
}

pub struct CreateJobRequest {
    pub job_type: JobType,
    pub law_id: String,
    /// Owning traject ref for traject-scoped jobs; `None` for corpus-wide
    /// harvest/enrich jobs.
    pub traject_ref: Option<String>,
    pub priority: Priority,
    pub payload: Option<serde_json::Value>,
    pub max_attempts: i32,
    /// Delay before the job becomes claimable (sets `scheduled_at` to
    /// `now() + delay`). `None` means claimable immediately.
    pub initial_delay: Option<Duration>,
}

impl CreateJobRequest {
    pub fn new(job_type: JobType, law_id: impl Into<String>) -> Self {
        Self {
            job_type,
            law_id: law_id.into(),
            traject_ref: None,
            priority: Priority::default(),
            payload: None,
            max_attempts: 3,
            initial_delay: None,
        }
    }

    /// Associate the job with an owning traject.
    pub fn with_traject_ref(mut self, traject_ref: impl Into<String>) -> Self {
        self.traject_ref = Some(traject_ref.into());
        self
    }

    pub fn with_priority(mut self, priority: Priority) -> Self {
        self.priority = priority;
        self
    }

    pub fn with_payload(mut self, payload: serde_json::Value) -> Self {
        self.payload = Some(payload);
        self
    }

    pub fn with_max_attempts(mut self, max_attempts: i32) -> Self {
        self.max_attempts = max_attempts.max(1);
        self
    }

    pub fn with_initial_delay(mut self, delay: Duration) -> Self {
        self.initial_delay = Some(delay);
        self
    }
}

/// Create a new job in the queue.
#[tracing::instrument(skip(executor, req), fields(job_type = ?req.job_type, law_id = %req.law_id, priority = req.priority.value()))]
pub async fn create_job<'e, E>(executor: E, req: CreateJobRequest) -> Result<Job>
where
    E: sqlx::PgExecutor<'e>,
{
    let initial_delay = req.initial_delay.map(to_pg_interval).transpose()?;
    let job = sqlx::query_as::<_, Job>(
        r#"
        INSERT INTO jobs (job_type, law_id, traject_ref, priority, payload, max_attempts, scheduled_at)
        VALUES ($1, $2, $3, $4, $5, $6, now() + $7::interval)
        RETURNING *
        "#,
    )
    .bind(req.job_type)
    .bind(&req.law_id)
    .bind(&req.traject_ref)
    .bind(req.priority.value())
    .bind(&req.payload)
    .bind(req.max_attempts)
    .bind(initial_delay)
    .fetch_one(executor)
    .await?;

    tracing::info!(job_id = %job.id, "job created");
    Ok(job)
}

/// The enrichment runs of one provider in one clock hour, as the hourly cap
/// reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::FromRow)]
pub struct HourlyRuns {
    /// The jobs that started a run on the provider in this clock hour.
    pub ran_this_hour: i64,
    /// The hour of day in Europe/Amsterdam (`0..=23`), which picks the day or
    /// the night cap.
    pub local_hour: i32,
    /// The end of this clock hour, when the count starts over.
    pub hour_ends_at: DateTime<Utc>,
}

/// Count the jobs that started an enrichment run on `provider` in the current
/// clock hour. See [`count_enrich_runs_in_hour`].
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn count_enrich_jobs_started_this_hour<'e, E>(
    executor: E,
    provider: &str,
    default_provider: &str,
) -> Result<HourlyRuns>
where
    E: sqlx::PgExecutor<'e>,
{
    count_enrich_runs_in_hour(executor, provider, default_provider, None).await
}

/// Count the jobs that started an enrichment run on `provider` in the clock
/// hour of `at`, or of the database's `now()` when `at` is `None`. `at` is
/// there so the hour bounds can be checked at a chosen moment.
///
/// Used to enforce a per-provider hourly run cap (see `ENRICH_HOURLY_LIMIT` +
/// `ENRICH_NIGHT_MULTIPLIER`), which protects a personal Claude subscription
/// token from running the whole corpus in one go.
///
/// A job counts when either of two records says it ran on the provider this
/// hour, and once however many say so:
///
/// - `enrich_run_starts`, which [`claim_enrich_job`] writes at every claim
///   with the provider that attempt runs on. It does not follow the job: a job
///   that later fails, is retried, or is moved to another provider keeps the
///   run it had on this one.
/// - `jobs` itself, as the count read it before there were run starts: an
///   enrich job whose last start is in this hour and whose payload names the
///   provider, or names none while `default_provider` (the worker's
///   `LLM_PROVIDER`) is the provider. A worker from before the run starts
///   claims without writing one, so during a rolling deploy this half keeps
///   the count from running low. It can go, with the index of migration 0022
///   that serves it, once no such worker is left.
///
/// Both are durable, so the cap holds across worker restarts. The second can
/// count a job for the provider its payload names now while its last start
/// was on another one; that errs on the side of the cap.
///
/// A clock hour in Europe/Amsterdam starts and ends on a UTC hour, because
/// the zone is a whole number of hours from UTC in summer and in winter. The
/// bounds are therefore truncated in UTC, which stays exact in the night the
/// clock goes back and one local hour happens twice. Only `local_hour` is
/// converted to local time.
///
/// Not transactional with the caller's claim: with N concurrent workers the cap
/// may be exceeded by up to N near the hour boundary. That's acceptable for a
/// spend guard.
///
/// # Errors
///
/// Returns an error when the query fails.
pub async fn count_enrich_runs_in_hour<'e, E>(
    executor: E,
    provider: &str,
    default_provider: &str,
    at: Option<DateTime<Utc>>,
) -> Result<HourlyRuns>
where
    E: sqlx::PgExecutor<'e>,
{
    // The two branches on `jobs` are written apart, each as the index of
    // 0022 on ((payload->>'provider'), started_at) can serve it; one COALESCE
    // over both would not use it.
    let runs = sqlx::query_as::<_, HourlyRuns>(
        r#"
        WITH hour AS (
            SELECT date_trunc('hour', COALESCE($2, now()) AT TIME ZONE 'UTC')
                       AT TIME ZONE 'UTC' AS starts_at,
                   COALESCE($2, now()) AS at
        )
        SELECT
            (SELECT COUNT(*) FROM (
                SELECT job_id FROM enrich_run_starts
                 WHERE provider = $1
                   AND started_at >= hour.starts_at
                   AND started_at < hour.starts_at + interval '1 hour'
                UNION
                SELECT id FROM jobs
                 WHERE job_type = 'enrich' AND started_at IS NOT NULL
                   AND payload->>'provider' = $1
                   AND started_at >= hour.starts_at
                   AND started_at < hour.starts_at + interval '1 hour'
                UNION
                SELECT id FROM jobs
                 WHERE job_type = 'enrich' AND started_at IS NOT NULL
                   AND payload->>'provider' IS NULL AND $1 = $3
                   AND started_at >= hour.starts_at
                   AND started_at < hour.starts_at + interval '1 hour'
            ) ran) AS ran_this_hour,
            EXTRACT(HOUR FROM hour.at AT TIME ZONE 'Europe/Amsterdam')::int AS local_hour,
            hour.starts_at + interval '1 hour' AS hour_ends_at
        FROM hour
        "#,
    )
    .bind(provider)
    .bind(at)
    .bind(default_provider)
    .fetch_one(executor)
    .await?;

    Ok(runs)
}

/// How long a run start is kept: well past the hour it counts in, with room
/// to look back at a day.
const RUN_START_RETENTION_DAYS: i32 = 2;

/// Delete the run starts older than two days, which no count reads anymore.
/// Returns how many went.
///
/// # Errors
///
/// Returns an error when the statement fails.
pub async fn prune_enrich_run_starts(pool: &sqlx::PgPool) -> Result<u64> {
    let pruned = sqlx::query(
        "DELETE FROM enrich_run_starts WHERE started_at < now() - make_interval(days => $1)",
    )
    .bind(RUN_START_RETENTION_DAYS)
    .execute(pool)
    .await?;
    Ok(pruned.rows_affected())
}

/// Claim the highest-priority pending job using FOR UPDATE SKIP LOCKED.
/// Jobs scheduled in the future (`scheduled_at > now()`, set by the retry
/// backoff) are skipped until they become due.
/// Returns None if no jobs are available.
///
/// Clears the progress of an earlier attempt, which describes work this
/// attempt has yet to do.
///
/// Not for enrich jobs outside tests: a worker claims those with
/// [`claim_enrich_job`], which also writes the run start the hourly cap
/// counts and honors a provider that is held back. A test in `worker.rs`
/// keeps the worker to that.
#[tracing::instrument(skip(executor))]
pub async fn claim_job<'e, E>(executor: E, job_type: Option<JobType>) -> Result<Option<Job>>
where
    E: sqlx::PgExecutor<'e>,
{
    // The single query handles both cases via a NULL-tolerant filter on $1:
    // NULL matches every pending job, a non-NULL value filters to that
    // job_type. Replaces the previous match-on-Option two-branch SQL.
    let job = sqlx::query_as::<_, Job>(
        r#"
        UPDATE jobs
        SET status = 'processing', started_at = now(), heartbeat_at = now(), attempts = attempts + 1,
            progress = NULL
        WHERE id = (
            SELECT id FROM jobs
            WHERE status = 'pending'
              AND ($1::job_type IS NULL OR job_type = $1)
              AND (scheduled_at IS NULL OR scheduled_at <= now())
            ORDER BY priority DESC, created_at ASC
            LIMIT 1
            FOR UPDATE SKIP LOCKED
        )
        RETURNING *
        "#,
    )
    .bind(job_type)
    .fetch_optional(executor)
    .await?;

    if let Some(ref j) = job {
        tracing::info!(job_id = %j.id, law_id = %j.law_id, attempt = j.attempts, "job claimed");
    }
    Ok(job)
}

/// Claim the next pending enrich job, like [`claim_job`], skipping jobs that
/// would run on `skip_provider`. A job runs on the provider in its payload, or
/// on `default_provider` (the worker's `LLM_PROVIDER`) when it names none.
///
/// This is how the hourly cap holds back one provider without stopping the
/// worker: once the claude runs of this hour are used up, jobs for another
/// provider still get claimed. With `skip_provider` `None` it claims any enrich
/// job.
///
/// The claim also writes the start to `enrich_run_starts`, with the provider
/// the attempt runs on, in the same statement. That is what the hourly cap
/// counts ([`count_enrich_runs_in_hour`]): the payload names the provider of
/// the next attempt and can change, the start that is written here cannot.
#[tracing::instrument(skip(executor))]
pub async fn claim_enrich_job<'e, E>(
    executor: E,
    skip_provider: Option<&str>,
    default_provider: &str,
) -> Result<Option<Job>>
where
    E: sqlx::PgExecutor<'e>,
{
    let job = sqlx::query_as::<_, Job>(
        r#"
        WITH claimed AS (
            UPDATE jobs
            SET status = 'processing', started_at = now(), heartbeat_at = now(),
                attempts = attempts + 1, progress = NULL
            WHERE id = (
                SELECT id FROM jobs
                WHERE status = 'pending'
                  AND job_type = 'enrich'
                  AND (scheduled_at IS NULL OR scheduled_at <= now())
                  AND ($1::text IS NULL OR COALESCE(payload->>'provider', $2) <> $1)
                ORDER BY priority DESC, created_at ASC
                LIMIT 1
                FOR UPDATE SKIP LOCKED
            )
            RETURNING *
        ), started AS (
            INSERT INTO enrich_run_starts (job_id, provider, started_at)
            SELECT id, COALESCE(payload->>'provider', $2), started_at FROM claimed
        )
        SELECT * FROM claimed
        "#,
    )
    .bind(skip_provider)
    .bind(default_provider)
    .fetch_optional(executor)
    .await?;

    if let Some(ref j) = job {
        tracing::info!(job_id = %j.id, law_id = %j.law_id, attempt = j.attempts, "job claimed");
    }
    Ok(job)
}

/// Mark a job as completed with an optional result payload.
#[tracing::instrument(skip(executor, result))]
pub async fn complete_job<'e, E>(
    executor: E,
    job_id: Uuid,
    result: Option<serde_json::Value>,
) -> Result<Job>
where
    E: sqlx::PgExecutor<'e>,
{
    let job = sqlx::query_as::<_, Job>(
        r#"
        UPDATE jobs
        SET status = 'completed', completed_at = now(), result = $2
        WHERE id = $1 AND status = 'processing'
        RETURNING *
        "#,
    )
    .bind(job_id)
    .bind(&result)
    .fetch_optional(executor)
    .await?
    .ok_or(PipelineError::JobNotProcessing(job_id))?;

    tracing::info!(job_id = %job.id, law_id = %job.law_id, "job completed");
    Ok(job)
}

/// Mark a job as failed. If attempts < max_attempts, reset to pending for
/// retry with an exponential backoff: `scheduled_at` is set to
/// `now() + 30s * 2^(attempts-1)`, capped at 15 minutes (see
/// [`retry_backoff`] — the SQL below implements the same formula), so a
/// transient outage doesn't burn all attempts within one poll interval.
///
/// A job that a member asked to stop (`cancel_requested_at` set) ends as
/// [`JobStatus::Cancelled`] instead: retrying it would undo the stop.
#[tracing::instrument(skip(executor, error_result))]
pub async fn fail_job<'e, E>(
    executor: E,
    job_id: Uuid,
    error_result: Option<serde_json::Value>,
) -> Result<Job>
where
    E: sqlx::PgExecutor<'e>,
{
    let job = sqlx::query_as::<_, Job>(
        r#"
        UPDATE jobs
        SET status = CASE
                WHEN cancel_requested_at IS NOT NULL THEN 'cancelled'::job_status
                WHEN attempts < max_attempts THEN 'pending'::job_status
                ELSE 'failed'::job_status
            END,
            result = $2,
            completed_at = CASE
                WHEN cancel_requested_at IS NOT NULL OR attempts >= max_attempts THEN now()
                ELSE NULL
            END,
            scheduled_at = CASE
                WHEN cancel_requested_at IS NULL AND attempts < max_attempts THEN
                    -- Clamp the exponent at 30 (like retry_backoff in Rust):
                    -- the product is computed BEFORE the LEAST cap, so an
                    -- unclamped exponent overflows the interval for large
                    -- attempt counts and the whole UPDATE errors.
                    now() + LEAST(
                        $3::interval * power(2, LEAST(GREATEST(attempts - 1, 0), 30)),
                        $4::interval
                    )
                ELSE NULL
            END
        WHERE id = $1 AND status = 'processing'
        RETURNING *
        "#,
    )
    .bind(job_id)
    .bind(&error_result)
    .bind(to_pg_interval(RETRY_BACKOFF_BASE)?)
    .bind(to_pg_interval(RETRY_BACKOFF_CAP)?)
    .fetch_optional(executor)
    .await?
    .ok_or(PipelineError::JobNotProcessing(job_id))?;

    match job.status {
        JobStatus::Pending => {
            tracing::info!(
                job_id = %job.id,
                attempt = job.attempts,
                max = job.max_attempts,
                retry_at = ?job.scheduled_at,
                "job failed, will retry after backoff"
            );
        }
        JobStatus::Failed => {
            tracing::warn!(job_id = %job.id, attempts = job.attempts, "job permanently failed after exhausting retries");
        }
        JobStatus::Cancelled => {
            tracing::info!(job_id = %job.id, "job failed after a stop was requested; marked cancelled");
        }
        JobStatus::Processing | JobStatus::Completed => {}
    }
    Ok(job)
}

/// Mark a job as permanently failed regardless of remaining attempts.
///
/// Unlike [`fail_job`], this never reschedules for retry: it sets `failed`
/// immediately even when `attempts < max_attempts`. Use this for deterministic
/// failures that cannot succeed on retry against the same inputs, where
/// retrying only burns budget and blocks the serial queue. Examples:
/// - the enrichment LLM produced no machine_readable sections, or its output
///   failed to parse; or
/// - enrichment base drift, where the base is stale relative to the recorded
///   provenance and every retry would re-fail against the same base (and, on
///   each non-final attempt, flip-flop the law status Enriching -> Harvested
///   before finally landing on Failed).
///
/// A job that a member asked to stop ends as [`JobStatus::Cancelled`], as in
/// [`fail_job`].
#[tracing::instrument(skip(executor, error_result))]
pub async fn fail_job_terminal<'e, E>(
    executor: E,
    job_id: Uuid,
    error_result: Option<serde_json::Value>,
) -> Result<Job>
where
    E: sqlx::PgExecutor<'e>,
{
    let job = sqlx::query_as::<_, Job>(
        r#"
        UPDATE jobs
        SET status = CASE
                WHEN cancel_requested_at IS NOT NULL THEN 'cancelled'::job_status
                ELSE 'failed'::job_status
            END,
            result = $2,
            completed_at = now(),
            scheduled_at = NULL
        WHERE id = $1 AND status = 'processing'
        RETURNING *
        "#,
    )
    .bind(job_id)
    .bind(&error_result)
    .fetch_optional(executor)
    .await?
    .ok_or(PipelineError::JobNotProcessing(job_id))?;

    if job.status == JobStatus::Cancelled {
        tracing::info!(job_id = %job.id, "job failed after a stop was requested; marked cancelled");
    } else {
        tracing::warn!(job_id = %job.id, attempts = job.attempts, "job terminally failed (non-retryable)");
    }
    Ok(job)
}

/// Mark a processing job as cancelled: the end of a job a member stopped.
///
/// # Errors
///
/// [`PipelineError::JobNotProcessing`] when the job is no longer processing
/// (the reaper got there first), or a database error.
pub async fn mark_cancelled<'e, E>(executor: E, job_id: Uuid) -> Result<Job>
where
    E: sqlx::PgExecutor<'e>,
{
    let job = sqlx::query_as::<_, Job>(
        r#"
        UPDATE jobs
        SET status = 'cancelled'::job_status,
            completed_at = now(),
            scheduled_at = NULL,
            cancel_requested_at = COALESCE(cancel_requested_at, now())
        WHERE id = $1 AND status = 'processing'
        RETURNING *
        "#,
    )
    .bind(job_id)
    .fetch_optional(executor)
    .await?
    .ok_or(PipelineError::JobNotProcessing(job_id))?;
    tracing::info!(job_id = %job.id, law_id = %job.law_id, "job cancelled");
    Ok(job)
}

/// Lock the job's row for the rest of the transaction and report whether a
/// member asked to stop it. Call it first in the transaction that delivers a
/// job's result: a stop request then lands either before this (the result is
/// discarded) or after the commit (the job is done and the stop finds
/// nothing). A job that is gone reads as not stopped; the statements after
/// this find that out themselves.
///
/// # Errors
///
/// Returns a database error.
pub async fn stop_requested_for_update<'e, E>(executor: E, job_id: Uuid) -> Result<bool>
where
    E: sqlx::PgExecutor<'e>,
{
    let requested: Option<bool> = sqlx::query_scalar(
        "SELECT cancel_requested_at IS NOT NULL FROM jobs WHERE id = $1 FOR UPDATE",
    )
    .bind(job_id)
    .fetch_optional(executor)
    .await?;
    Ok(requested.unwrap_or(false))
}

/// How often a worker records that it still holds its job. The orphan
/// timeout must be a few multiples of this, or a single slow database round
/// trip would let the reaper take back a job that is still running.
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);

/// Record that the worker holding a job is still working on it.
///
/// `claimed_at` is the `started_at` the claim returned, and serves as the
/// claim's token: a job that was reset and claimed again has a new
/// `started_at`, so a heartbeat left over from the earlier claim no longer
/// lands and cannot keep the later claim alive after its worker died.
///
/// Returns [`Beat::Lost`] when this claim no longer holds the job (it
/// finished, failed, was reaped, or was claimed again), which tells the
/// heartbeat to stop, and [`Beat::StopRequested`] when a member asked to stop
/// the job.
///
/// # Errors
///
/// Returns a database error.
pub async fn heartbeat<'e, E>(
    executor: E,
    job_id: Uuid,
    claimed_at: Option<chrono::DateTime<chrono::Utc>>,
) -> Result<Beat>
where
    E: sqlx::PgExecutor<'e>,
{
    let stop_requested: Option<bool> = sqlx::query_scalar(
        "UPDATE jobs SET heartbeat_at = now() \
         WHERE id = $1 AND status = 'processing' AND started_at IS NOT DISTINCT FROM $2 \
         RETURNING cancel_requested_at IS NOT NULL",
    )
    .bind(job_id)
    .bind(claimed_at)
    .fetch_optional(executor)
    .await?;
    Ok(match stop_requested {
        None => Beat::Lost,
        Some(true) => Beat::StopRequested,
        Some(false) => Beat::Held,
    })
}

/// What one heartbeat found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beat {
    /// The claim still holds the job.
    Held,
    /// The claim still holds the job, and a member asked to stop it.
    StopRequested,
    /// The claim no longer holds the job.
    Lost,
}

impl Beat {
    /// Whether the claim still holds the job, stop requested or not.
    pub fn holds(self) -> bool {
        matches!(self, Beat::Held | Beat::StopRequested)
    }
}

/// How long a job keeps beating past its own job timeout. The worker's
/// timeout normally ends the job well before this; the margin covers the
/// steps around the timed run (checkout, commit, push) that have no deadline
/// of their own.
pub const HEARTBEAT_GRACE: Duration = Duration::from_secs(10 * 60);

/// How long a job with this timeout keeps beating: the timeout plus
/// [`HEARTBEAT_GRACE`].
fn heartbeat_ceiling(job_timeout: Duration) -> Duration {
    job_timeout.saturating_add(HEARTBEAT_GRACE)
}

/// Keeps a claimed job's heartbeat going while it is alive, up to a ceiling.
///
/// Start one right after claiming a job and keep it in scope until the job is
/// done; dropping it stops the heartbeat. Bind it to a named variable
/// (`let _heartbeat = ...`), because `let _ = ...` drops it at once.
///
/// The heartbeat stops by itself after `job_timeout` plus [`HEARTBEAT_GRACE`].
/// A worker that is alive but stuck (a hung `git push`) would otherwise hold
/// its job forever; this way the reaper takes it back once the beats stop.
///
/// When a beat finds that a member asked to stop the job, the heartbeat fires
/// [`JobHeartbeat::stop_requested`] and keeps beating, so the reaper leaves
/// the job alone while the worker winds it down. A worker therefore notices a
/// stop within one [`HEARTBEAT_INTERVAL`].
pub struct JobHeartbeat {
    handle: tokio::task::JoinHandle<()>,
    stop: tokio_util::sync::CancellationToken,
}

impl JobHeartbeat {
    pub fn start(pool: sqlx::PgPool, job: &Job, job_timeout: Duration) -> Self {
        Self::start_with(
            pool,
            job,
            HEARTBEAT_INTERVAL,
            heartbeat_ceiling(job_timeout),
        )
    }

    /// [`JobHeartbeat::start`] with an explicit interval and ceiling, for tests.
    #[doc(hidden)]
    pub fn start_with(
        pool: sqlx::PgPool,
        job: &Job,
        interval: Duration,
        max_age: Duration,
    ) -> Self {
        let job_id = job.id;
        let claimed_at = job.started_at;
        let stop = tokio_util::sync::CancellationToken::new();
        let fire = stop.clone();
        let handle = tokio::spawn(async move {
            let deadline = tokio::time::Instant::now() + max_age;
            let mut tick = tokio::time::interval(interval);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
            // The first tick fires at once; `claim_job` has just set the
            // heartbeat, so skip it.
            tick.tick().await;
            loop {
                tick.tick().await;
                if tokio::time::Instant::now() >= deadline {
                    tracing::warn!(
                        job_id = %job_id,
                        max_age = ?max_age,
                        "job outlived its timeout; heartbeat stopped so the reaper can take it back"
                    );
                    break;
                }
                match heartbeat(&pool, job_id, claimed_at).await {
                    Ok(Beat::Held) => {}
                    Ok(Beat::StopRequested) => {
                        if !fire.is_cancelled() {
                            tracing::info!(job_id = %job_id, "stop requested for this job");
                        }
                        fire.cancel();
                    }
                    Ok(Beat::Lost) => {
                        tracing::debug!(job_id = %job_id, "claim no longer holds the job, heartbeat stopped");
                        break;
                    }
                    // A missed beat is not fatal: the reaper allows several.
                    Err(e) => {
                        tracing::warn!(job_id = %job_id, error = %e, "failed to record job heartbeat");
                    }
                }
            }
        });
        Self { handle, stop }
    }

    /// Fires when a member asks to stop the job. A worker that can stop its
    /// run races the run against this; one that cannot ignores it, and the
    /// job ends as cancelled when it fails (see [`fail_job`]) or is reaped.
    pub fn stop_requested(&self) -> tokio_util::sync::CancellationToken {
        self.stop.clone()
    }
}

impl Drop for JobHeartbeat {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

/// Reap orphaned jobs whose worker has stopped responding.
///
/// A job counts as orphaned when it is processing and the later of its last
/// heartbeat and its start is older than `timeout`, e.g. because the worker
/// crashed or was restarted. Taking the later of the two matters when a job
/// was reset and claimed again by a worker that does not beat (an old
/// version during a rolling deploy): its `heartbeat_at` is left over from
/// the earlier claim, and its fresh `started_at` is what counts. Postgres
/// `GREATEST` ignores a NULL, so a job claimed before heartbeats existed
/// falls back to its start. How long a job has been running does not matter
/// otherwise: a worker that keeps beating keeps its job, up to the ceiling
/// in [`JobHeartbeat`]. If the job still has retries left, it is reset to
/// 'pending'; otherwise it is marked 'failed'. A job that a member asked to
/// stop is marked 'cancelled' instead, whatever its attempts.
///
/// Returns the reaped jobs (atomically claimed by THIS caller: de UPDATE …
/// RETURNING geeft elke rij aan precies één concurrent reaper), zodat de
/// aanroeper nazorg kan doen — met name `tasks::notify_reaped_task_jobs`
/// voor terminaal gefaalde taak-flow-jobs.
#[tracing::instrument(skip(executor))]
pub async fn reap_orphaned_jobs<'e, E>(
    executor: E,
    timeout: std::time::Duration,
) -> Result<Vec<ReapedJob>>
where
    E: sqlx::PgExecutor<'e>,
{
    let timeout_interval = sqlx::postgres::types::PgInterval::try_from(timeout)
        .map_err(|_| PipelineError::InvalidInput(format!("invalid reaper timeout: {timeout:?}")))?;

    let reaped_rows = sqlx::query_as::<_, ReapedJob>(
        r#"
        WITH reaped AS (
            UPDATE jobs
            SET status = CASE
                    WHEN cancel_requested_at IS NOT NULL THEN 'cancelled'::job_status
                    WHEN attempts < max_attempts THEN 'pending'::job_status
                    ELSE 'failed'::job_status
                END,
                result = jsonb_build_object('error', 'reaped: job stuck in processing'),
                completed_at = CASE
                    WHEN cancel_requested_at IS NOT NULL OR attempts >= max_attempts THEN now()
                    ELSE NULL
                END
            WHERE status = 'processing'
              AND GREATEST(heartbeat_at, started_at) < now() - $1::interval
            RETURNING id, law_id, job_type, status, priority, payload
        )
        SELECT id, law_id, job_type, status, priority, payload FROM reaped
        "#,
    )
    .bind(timeout_interval)
    .fetch_all(executor)
    .await?;

    if !reaped_rows.is_empty() {
        tracing::warn!(
            count = reaped_rows.len(),
            "reaped orphaned jobs stuck in processing"
        );
    }
    Ok(reaped_rows)
}

/// Create a harvest job only if no active (pending/processing) harvest job
/// exists for this law.
///
/// Used by the worker's follow-up path (re-harvesting referenced laws). HTTP
/// harvest requests go through [`crate::harvest_request::request_harvest`]
/// instead, which adds the exhausted check and law-status bookkeeping.
///
/// Completed and failed jobs never block: a law that was harvested before
/// must remain re-harvestable.
///
/// The fast path uses `INSERT ... WHERE NOT EXISTS` (filtered by date) to
/// avoid a round-trip for the common non-racing case. When two requests race
/// and both pass the subquery, the partial unique index
/// `idx_unique_active_harvest_job` (migration 0011) rejects the second with
/// a 23505 unique-violation — we translate that into `Ok(None)` so callers
/// see the same "already exists" signal regardless of which path caught it.
///
/// Returns `Some(Job)` if a new job was created, `None` if a matching job already exists.
pub async fn create_harvest_job_if_not_exists<'e, E>(
    executor: E,
    req: CreateJobRequest,
    date: &str,
) -> Result<Option<Job>>
where
    E: sqlx::PgExecutor<'e>,
{
    let initial_delay = req.initial_delay.map(to_pg_interval).transpose()?;
    let result = sqlx::query_as::<_, Job>(
        r#"
        INSERT INTO jobs (job_type, law_id, priority, payload, max_attempts, scheduled_at)
        SELECT $1, $2, $3, $4, $5, now() + $7::interval
        WHERE NOT EXISTS (
            SELECT 1 FROM jobs
            WHERE job_type = 'harvest'
              AND law_id = $2
              AND (payload->>'date' = $6 OR payload->>'date' IS NULL)
              AND status IN ('pending', 'processing')
        )
        RETURNING *
        "#,
    )
    .bind(req.job_type)
    .bind(&req.law_id)
    .bind(req.priority.value())
    .bind(&req.payload)
    .bind(req.max_attempts)
    .bind(date)
    .bind(initial_delay)
    .fetch_optional(executor)
    .await;

    let job = match result {
        Ok(job) => job,
        Err(sqlx::Error::Database(ref db_err)) if db_err.code().as_deref() == Some("23505") => {
            return Ok(None);
        }
        Err(e) => return Err(e.into()),
    };

    if let Some(ref j) = job {
        tracing::info!(job_id = %j.id, law_id = %j.law_id, "follow-up harvest job created");
    }

    Ok(job)
}

/// Update the progress field of a running job.
///
/// Used by the enrich worker to report live phase information
/// (e.g. "mvt_research", "generating", "validating") while the LLM runs.
pub async fn update_progress<'e, E>(
    executor: E,
    job_id: Uuid,
    progress: serde_json::Value,
) -> Result<()>
where
    E: sqlx::PgExecutor<'e>,
{
    sqlx::query("UPDATE jobs SET progress = $2, updated_at = NOW() WHERE id = $1")
        .bind(job_id)
        .bind(&progress)
        .execute(executor)
        .await?;
    Ok(())
}

/// Get a job by ID.
pub async fn get_job<'e, E>(executor: E, job_id: Uuid) -> Result<Job>
where
    E: sqlx::PgExecutor<'e>,
{
    let job = sqlx::query_as::<_, Job>(r#"SELECT * FROM jobs WHERE id = $1"#)
        .bind(job_id)
        .fetch_optional(executor)
        .await?
        .ok_or(PipelineError::JobNotFound(job_id))?;

    Ok(job)
}

/// Create an enrich job if no active (pending/processing) enrich job exists
/// for this law_id + provider + traject scope.
///
/// Uses `INSERT ... ON CONFLICT DO NOTHING` against the
/// `idx_unique_active_enrich_job` partial unique index to atomically
/// prevent duplicates — no TOCTOU race regardless of isolation level. The
/// index keys on `(law_id, job_type, provider, COALESCE(traject_ref, ''))`,
/// so uniqueness is scoped per traject: a corpus-wide auto-enrich
/// (`traject_ref` NULL) and a traject-scoped enrich request (task-flow) for
/// the same law_id + provider no longer collide, and two different trajects
/// requesting the same law_id + provider don't block each other either. A
/// second active request within the *same* scope (same traject, or both
/// corpus-wide) still collides and loses with `None` (`Ok(None)`).
///
/// A request for named articles is outside the index and always goes in:
/// whether it may run beside another one is decided on its articles, by
/// [`traject_enrich_overlap`].
///
/// Returns `Some(job)` if created, `None` if a duplicate already existed.
pub async fn create_enrich_job_if_not_exists<'e, E>(
    executor: E,
    req: CreateJobRequest,
) -> Result<Option<Job>>
where
    E: sqlx::PgExecutor<'e>,
{
    let initial_delay = req.initial_delay.map(to_pg_interval).transpose()?;
    let job = sqlx::query_as::<_, Job>(
        r#"
        INSERT INTO jobs (job_type, law_id, traject_ref, priority, payload, max_attempts, scheduled_at)
        VALUES ($1, $2, $3, $4, $5, $6, now() + $7::interval)
        ON CONFLICT (law_id, job_type, (payload->>'provider'), COALESCE(traject_ref, ''))
            WHERE job_type = 'enrich' AND status IN ('pending', 'processing')
              AND (payload->'request'->'scope'->>'kind') IS DISTINCT FROM 'articles'
        DO NOTHING
        RETURNING *
        "#,
    )
    .bind(req.job_type)
    .bind(&req.law_id)
    .bind(&req.traject_ref)
    .bind(req.priority.value())
    .bind(&req.payload)
    .bind(req.max_attempts)
    .bind(initial_delay)
    .fetch_optional(executor)
    .await?;

    if let Some(ref j) = job {
        tracing::info!(job_id = %j.id, "enrich job created");
    }
    Ok(job)
}

/// What a new enrichment of this law in this traject shares with the ones
/// already pending or running there, with any provider.
///
/// The unique index behind [`create_enrich_job_if_not_exists`] keys on the
/// provider too, which is right for the corpus-wide lane, where two providers
/// write to separate places. In a traject they write the same file: a request
/// for the whole law with one model and a request for an article with another
/// would both run and each deliver a proposal the other does not know about.
/// Requests for articles that share nothing do not have that problem, because
/// a proposal is taken over article by article; see [`Scope::overlap`].
///
/// A job whose scope cannot be read counts as the whole law, so a payload
/// this code does not understand blocks rather than lets a second run in.
///
/// Takes a transaction-scoped advisory lock on the law in the traject first,
/// so two requests arriving together cannot both read "nothing in the way".
/// Call it inside the transaction that inserts the job.
///
/// # Errors
///
/// Returns an error when the lock or the lookup fails in the database.
pub async fn traject_enrich_overlap(
    conn: &mut sqlx::PgConnection,
    law_id: &str,
    traject_ref: &str,
    scope: &Scope,
) -> Result<Overlap> {
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('traject_enrich:' || $1 || ':' || $2, 0))",
    )
    .bind(traject_ref)
    .bind(law_id)
    .execute(&mut *conn)
    .await?;
    let active = sqlx::query_scalar::<_, Option<serde_json::Value>>(
        r#"
        SELECT payload->'request'->'scope' FROM jobs
        WHERE job_type = 'enrich' AND law_id = $1 AND traject_ref = $2
          AND status IN ('pending', 'processing')
        ORDER BY created_at, id
        "#,
    )
    .bind(law_id)
    .bind(traject_ref)
    .fetch_all(&mut *conn)
    .await?;
    let mut shared: Vec<String> = Vec::new();
    for running in active {
        let running: Scope = running
            .and_then(|json| serde_json::from_value(json).ok())
            .unwrap_or_default();
        match scope.overlap(&running) {
            Overlap::None => {}
            Overlap::WholeLaw => return Ok(Overlap::WholeLaw),
            Overlap::Articles(articles) => {
                for article in articles {
                    if !shared.contains(&article) {
                        shared.push(article);
                    }
                }
            }
        }
    }
    Ok(if shared.is_empty() {
        Overlap::None
    } else {
        Overlap::Articles(shared)
    })
}

/// List jobs with optional status filter.
pub async fn list_jobs<'e, E>(executor: E, status: Option<JobStatus>) -> Result<Vec<Job>>
where
    E: sqlx::PgExecutor<'e>,
{
    let jobs = match status {
        Some(s) => {
            sqlx::query_as::<_, Job>(
                r#"SELECT * FROM jobs WHERE status = $1 ORDER BY priority DESC, created_at ASC"#,
            )
            .bind(s)
            .fetch_all(executor)
            .await?
        }
        None => {
            sqlx::query_as::<_, Job>(r#"SELECT * FROM jobs ORDER BY priority DESC, created_at ASC"#)
                .fetch_all(executor)
                .await?
        }
    };

    Ok(jobs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heartbeat_stops_ten_minutes_after_the_job_timeout() {
        // The pipeline docs promise this margin for the untimed steps around
        // a run (checkout, commit, push).
        assert_eq!(
            heartbeat_ceiling(Duration::from_secs(3900)),
            Duration::from_secs(3900 + 10 * 60)
        );
    }

    #[test]
    fn retry_backoff_doubles_per_attempt() {
        assert_eq!(retry_backoff(1), Duration::from_secs(30));
        assert_eq!(retry_backoff(2), Duration::from_secs(60));
        assert_eq!(retry_backoff(3), Duration::from_secs(120));
        assert_eq!(retry_backoff(4), Duration::from_secs(240));
    }

    #[test]
    fn retry_backoff_is_capped_at_fifteen_minutes() {
        assert_eq!(retry_backoff(6), Duration::from_secs(15 * 60));
        assert_eq!(retry_backoff(10), RETRY_BACKOFF_CAP);
        assert_eq!(retry_backoff(i32::MAX), RETRY_BACKOFF_CAP);
    }

    #[test]
    fn retry_backoff_treats_non_positive_attempts_as_first() {
        assert_eq!(retry_backoff(0), RETRY_BACKOFF_BASE);
        assert_eq!(retry_backoff(-5), RETRY_BACKOFF_BASE);
    }
}
