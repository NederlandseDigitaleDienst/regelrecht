//! Fetching the text of a law for one traject, without a language model.
//!
//! The editor API asks for the text with [`request`] and follows it with
//! [`progress`]. The harvest worker downloads and converts it, because a large
//! law takes a few hundred megabytes and that is the process sized for it.
//! The editor commits the result with the member's own credentials; the worker
//! has no access to the traject's repository.
//!
//! It shares the `traject_harvest` queue, where `deliver` tells the two apart:
//! a job there with [`DELIVER`] is one of these.

use std::time::Duration;

use reqwest::Client;
use sqlx::PgPool;
use uuid::Uuid;

pub use regelrecht_harvester::error::NoTextReason;

use crate::error::{PipelineError, Result};
use crate::job_queue::{self, CreateJobRequest};
use crate::law_convert::GeneratedLaw;
use crate::models::{JobStatus, JobType, Priority};
use crate::tasks::{self, BlobKind};
use crate::traject_harvest::{TrajectHarvestPayload, harvest_law_in_dir};

/// The `deliver` value of these jobs.
pub const DELIVER: &str = "fetch";

/// How many fetches one account can have going at the same time.
const MAX_ACTIVE_PER_ACCOUNT: i64 = 5;

/// Someone is waiting, so ahead of what runs in the background.
const PRIORITY: i32 = 80;

/// The largest laws take a few seconds.
const TIMEOUT: Duration = Duration::from_secs(120);

/// A job that runs longer than this lost its worker: [`TIMEOUT`] ends it
/// otherwise.
const LOST_AFTER_SECS: f64 = 180.0;

const RESULT_PATH: &str = "law.yaml";

/// How far a fetch is.
#[derive(Debug, PartialEq, Eq)]
pub enum FetchProgress {
    /// In the queue.
    Waiting,
    /// The worker is downloading and converting.
    Converting,
    /// The regelwerk in YAML, until [`forget_text`].
    Ready(String),
    /// The regelwerk with this `$id` is in the traject, and [`forget_text`] ran.
    PickedUp(String),
    /// BWB has no text of this law.
    NoText(NoTextReason),
    Failed,
}

/// Queue a fetch of `bwb_id` and return its job, or the job of the same
/// request that is still going. `None` when the account has too many going.
///
/// # Errors
///
/// Returns an error when the database fails.
pub async fn request(
    pool: &PgPool,
    traject_id: Uuid,
    traject_ref: &str,
    bwb_id: &str,
    account_id: Uuid,
) -> Result<Option<Uuid>> {
    let mut tx = pool.begin().await?;
    // Two requests at once would not see each other's job.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('law_fetch:' || $1::text, 0))")
        .bind(account_id)
        .execute(&mut *tx)
        .await?;
    let active: Vec<(Uuid, bool)> = sqlx::query_as(
        "SELECT id, law_id = $1 AND payload->>'traject_id' = $2::text FROM jobs \
         WHERE job_type = 'traject_harvest' AND payload->>'deliver' = $3 \
           AND payload->>'requested_by' = $4::text \
           AND (status = 'pending' OR (status = 'processing' \
                AND started_at > now() - make_interval(secs => $5)))",
    )
    .bind(bwb_id)
    .bind(traject_id)
    .bind(DELIVER)
    .bind(account_id)
    .bind(LOST_AFTER_SECS)
    .fetch_all(&mut *tx)
    .await?;
    if let Some((same, _)) = active.iter().find(|(_, is_same)| *is_same) {
        return Ok(Some(*same));
    }
    if i64::try_from(active.len()).unwrap_or(i64::MAX) >= MAX_ACTIVE_PER_ACCOUNT {
        return Ok(None);
    }
    let payload = TrajectHarvestPayload {
        bwb_id: bwb_id.to_string(),
        traject_id,
        traject_ref: traject_ref.to_string(),
        law_name: None,
        provider: None,
        requested_by: Some(account_id),
        deliver: Some(DELIVER.to_string()),
    };
    let payload = serde_json::to_value(&payload)
        .map_err(|e| PipelineError::Worker(format!("serializing a fetch failed: {e}")))?;
    // One attempt: the member sees the failure at once and can ask again.
    let job = CreateJobRequest::new(JobType::TrajectHarvest, bwb_id)
        .with_traject_ref(traject_ref)
        .with_priority(Priority::new(PRIORITY))
        .with_payload(payload)
        .with_max_attempts(1);
    let job = job_queue::create_job(&mut *tx, job).await?;
    tx.commit().await?;
    Ok(Some(job.id))
}

/// How far the fetch `job_id` is; `None` when `account_id` asked for no such
/// fetch in this traject.
///
/// # Errors
///
/// Returns an error when the database fails.
pub async fn progress(
    pool: &PgPool,
    job_id: Uuid,
    traject_id: Uuid,
    account_id: Uuid,
) -> Result<Option<FetchProgress>> {
    let job: Option<(JobStatus, Option<serde_json::Value>, bool, Option<String>)> = sqlx::query_as(
        "SELECT status, result->'no_text', \
                COALESCE(started_at < now() - make_interval(secs => $5), false), \
                result->>'law_id' \
         FROM jobs \
         WHERE id = $1 AND job_type = 'traject_harvest' AND payload->>'deliver' = $2 \
           AND payload->>'traject_id' = $3::text AND payload->>'requested_by' = $4::text",
    )
    .bind(job_id)
    .bind(DELIVER)
    .bind(traject_id)
    .bind(account_id)
    .bind(LOST_AFTER_SECS)
    .fetch_optional(pool)
    .await?;
    let Some((status, no_text, lost, law_id)) = job else {
        return Ok(None);
    };
    let no_text = no_text.and_then(|reason| serde_json::from_value(reason).ok());
    Ok(Some(match status {
        JobStatus::Pending => FetchProgress::Waiting,
        JobStatus::Processing if lost => FetchProgress::Failed,
        JobStatus::Processing => FetchProgress::Converting,
        JobStatus::Completed => tasks::load_blobs(pool, job_id, BlobKind::Result)
            .await?
            .pop()
            .map(|blob| FetchProgress::Ready(blob.content))
            .or(law_id.map(FetchProgress::PickedUp))
            .unwrap_or(FetchProgress::Failed),
        JobStatus::Failed | JobStatus::Cancelled => {
            no_text.map_or(FetchProgress::Failed, FetchProgress::NoText)
        }
    }))
}

/// Drop the text of a fetch that is in the traject now.
///
/// # Errors
///
/// Returns an error when the database fails.
pub async fn forget_text(pool: &PgPool, job_id: Uuid) -> Result<()> {
    tasks::delete_blobs_for_job(pool, job_id).await
}

/// Why there is no regelwerk to give.
#[derive(Debug, thiserror::Error)]
pub enum LawFetchError {
    #[error("no consolidated text ({0:?})")]
    NoText(NoTextReason),
    #[error(transparent)]
    Failed(PipelineError),
}

impl From<PipelineError> for LawFetchError {
    fn from(error: PipelineError) -> Self {
        match error {
            PipelineError::Harvester(
                regelrecht_harvester::HarvesterError::NoConsolidatedText { reason, .. },
            ) => Self::NoText(reason),
            other => Self::Failed(other),
        }
    }
}

/// Harvest the version of `bwb_id` in force today, as validated YAML.
pub(crate) async fn fetch(
    bwb_id: &str,
    http_client: &Client,
) -> std::result::Result<GeneratedLaw, LawFetchError> {
    let work_dir = tempfile::tempdir().map_err(PipelineError::from)?;
    tokio::time::timeout(
        TIMEOUT,
        harvest_law_in_dir(work_dir.path(), bwb_id, http_client),
    )
    .await
    .map_err(|_| PipelineError::Worker("fetching the law timed out".to_string()))?
    .map_err(LawFetchError::from)
}

/// End the job with what [`fetch`] came to.
///
/// # Errors
///
/// Returns an error when the database fails.
pub async fn finish(
    pool: &PgPool,
    job_id: Uuid,
    fetched: std::result::Result<GeneratedLaw, LawFetchError>,
) -> Result<()> {
    let mut tx = pool.begin().await?;
    match fetched {
        Ok(law) => {
            tasks::insert_blob(&mut *tx, job_id, BlobKind::Result, RESULT_PATH, &law.yaml).await?;
            let result = serde_json::json!({ "law_id": law.meta.law_id });
            job_queue::complete_job(&mut *tx, job_id, Some(result)).await?;
        }
        Err(e) => {
            tracing::warn!(job_id = %job_id, error = %e, "fetching a law failed");
            let no_text = match &e {
                LawFetchError::NoText(reason) => Some(reason),
                LawFetchError::Failed(_) => None,
            };
            let result = serde_json::json!({ "error": e.to_string(), "no_text": no_text });
            job_queue::fail_job_terminal(&mut *tx, job_id, Some(result)).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}
