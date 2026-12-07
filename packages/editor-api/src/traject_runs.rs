//! Runs API: the harvests, enrichments and conversions requested in one
//! traject, running or finished, for the "Verwerkingen" page of a law and the
//! details of a task. Every member of the traject sees every run, with who
//! requested it; the query lives in `regelrecht_pipeline::traject_runs`.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};

use regelrecht_pipeline::traject_runs::{self, LawFilter, StopOutcome, StopScope, TrajectRun};

use crate::accounts::AccountRecord;
use crate::error::{ErrorCode, HandlerError};
use crate::state::AppState;
use crate::trajects::{require_membership, resolve_traject_ref};

#[derive(Serialize)]
pub struct TrajectRunList {
    /// Newest first, at most `traject_runs::MAX_RUNS`.
    pub runs: Vec<TrajectRun>,
}

/// The optional filter of the runs list: the runs about one law.
#[derive(Deserialize)]
pub struct RunsQuery {
    /// The law's `$id`. Without it the list holds every run of the traject.
    law_id: Option<String>,
    /// The law's BWB id, to include the traject harvest that fetched it.
    /// Read only together with `law_id`.
    bwb_id: Option<String>,
}

impl RunsQuery {
    fn law_filter(&self) -> Option<LawFilter<'_>> {
        let law_id = self.law_id.as_deref().filter(|id| !id.is_empty())?;
        Some(LawFilter {
            law_id,
            bwb_id: self.bwb_id.as_deref().filter(|id| !id.is_empty()),
        })
    }
}

/// GET /api/trajects/{traject_ref}/runs?law_id=…&bwb_id=…
pub async fn list(
    State(state): State<AppState>,
    Extension(account): Extension<AccountRecord>,
    Path(traject_ref): Path<String>,
    Query(query): Query<RunsQuery>,
) -> Result<Json<TrajectRunList>, HandlerError> {
    let pool = state.pool.as_ref().ok_or_else(|| {
        HandlerError::unavailable(ErrorCode::DatabaseUnavailable, "database not configured")
    })?;
    let traject_id = resolve_traject_ref(pool, &traject_ref).await?;
    require_membership(pool, traject_id, account.id)
        .await
        .map_err(|status| (status, "not a member of this traject".to_string()))?;
    let runs = traject_runs::list_traject_runs(pool, traject_id, account.id, query.law_filter())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, traject_ref = %traject_ref, "listing traject runs failed");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "listing runs failed".to_string(),
            )
        })?;
    Ok(Json(TrajectRunList { runs }))
}

/// The answer to a stop request.
#[derive(Serialize)]
pub struct StopResponse {
    /// `cancelled` (it had not started), `stopping` (the worker ends it at its
    /// next heartbeat, within 30 seconds) or `done` (nothing to stop).
    pub state: StopOutcome,
}

/// DELETE /api/trajects/{traject_ref}/runs/{job_id}
///
/// Stop an enrichment (delivered as review tasks) or a document conversion of
/// the traject. Writer tier (the router), and the caller must be a member;
/// any member may stop any member's run, as the runs list shows every run to
/// every member. Idempotent: a run that already ended, or that is not a
/// stoppable run of this traject, answers `done`.
///
/// # Errors
///
/// 503 without a database, 400 or 404 for a malformed or unknown traject
/// ref, 403 for a non-member, 500 when the queries fail.
pub async fn stop(
    State(state): State<AppState>,
    Extension(account): Extension<AccountRecord>,
    Path((traject_ref, job_id)): Path<(String, uuid::Uuid)>,
) -> Result<Json<StopResponse>, HandlerError> {
    let outcome = stop_run(&state, account.id, &traject_ref, job_id, StopScope::Any).await?;
    Ok(Json(StopResponse { state: outcome }))
}

/// Stop the run `job_id` of the traject behind `traject_ref` for the member
/// `account_id`: the membership check and the stop, shared by this route and
/// the older conversion route in `corpus_handlers`, which passes
/// [`StopScope::Conversions`] because it is open to readers.
///
/// # Errors
///
/// As [`stop`].
pub(crate) async fn stop_run(
    state: &AppState,
    account_id: uuid::Uuid,
    traject_ref: &str,
    job_id: uuid::Uuid,
    scope: StopScope,
) -> Result<StopOutcome, HandlerError> {
    let pool = state.pool.as_ref().ok_or_else(|| {
        HandlerError::unavailable(ErrorCode::DatabaseUnavailable, "database not configured")
    })?;
    let traject_id = resolve_traject_ref(pool, traject_ref).await?;
    require_membership(pool, traject_id, account_id)
        .await
        .map_err(|status| (status, "not a member of this traject".to_string()))?;
    let outcome = traject_runs::stop_traject_run(pool, traject_id, job_id, scope)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, traject_ref = %traject_ref, job_id = %job_id, "stopping run failed");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "stopping the run failed".to_string(),
            )
        })?;
    tracing::info!(
        account_id = %account_id,
        traject_ref = %traject_ref,
        job_id = %job_id,
        outcome = ?outcome,
        "run stop requested"
    );
    Ok(outcome)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(law_id: Option<&str>, bwb_id: Option<&str>) -> RunsQuery {
        RunsQuery {
            law_id: law_id.map(str::to_owned),
            bwb_id: bwb_id.map(str::to_owned),
        }
    }

    #[test]
    fn filters_on_a_law_only_when_one_is_named() {
        assert!(query(None, None).law_filter().is_none());
        assert!(query(Some(""), Some("BWBR0018451")).law_filter().is_none());
        assert!(query(None, Some("BWBR0018451")).law_filter().is_none());
    }

    #[test]
    fn carries_the_bwb_id_along_with_the_law() {
        let q = query(Some("wet_op_de_zorgtoeslag"), Some("BWBR0018451"));
        let filter = q.law_filter().expect("a named law should give a filter");
        assert_eq!(filter.law_id, "wet_op_de_zorgtoeslag");
        assert_eq!(filter.bwb_id, Some("BWBR0018451"));
        let q = query(Some("wet_op_de_zorgtoeslag"), Some(""));
        assert_eq!(q.law_filter().map(|f| f.bwb_id), Some(None));
    }
}
