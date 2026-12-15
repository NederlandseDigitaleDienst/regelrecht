//! Runs API: the harvests, enrichments and conversions requested in one
//! traject, running or finished, for the "Verwerkingen" page of a law and the
//! details of a task. Every member of the traject sees every run, with who
//! requested it; the query lives in `regelrecht_pipeline::traject_runs`.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde::{Deserialize, Serialize};

use regelrecht_pipeline::provider_pause::WaitReason;
use regelrecht_pipeline::traject_runs::{
    self, LawFilter, StopOutcome, StopScope, SwitchOutcome, TrajectRun,
};

use crate::accounts::AccountRecord;
use crate::error::{ErrorCode, HandlerError};
use crate::state::AppState;
use crate::task_requests::known_provider;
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

/// The body of a request to move a run to another provider.
#[derive(Deserialize)]
pub struct SwitchProviderRequest {
    /// The provider to run on, by the pipeline's name for it.
    pub provider: String,
}

/// The answer to a provider switch that went through.
#[derive(Serialize)]
pub struct SwitchProviderResponse {
    /// The provider the run names now.
    pub provider: String,
}

/// What a member reads when the run could not be moved, by why.
const NO_LONGER_PENDING: &str = "Deze verrijking is al gestart of gestopt.";
const PROVIDER_AT_ITS_LIMIT: &str = "Dit taalmodel wacht nu zelf op zijn uurlimiet.";
const PROVIDER_WITHOUT_BUDGET: &str = "Dit taalmodel verrijkt hier nu niet.";
const PROVIDER_TAKEN: &str = "Er loopt al een verrijking van dit regelwerk met dit taalmodel.";

/// POST /api/trajects/{traject_ref}/runs/{job_id}/provider
///
/// Move an enrichment of the traject that has not started yet to another
/// provider, in place: same job, same priority, same place in the queue. For
/// a run that waits because its provider is held back (`waiting` in the runs
/// list). Writer tier (the router), and the caller must be a member; any
/// member may move any member's run, as with [`stop`]. Any provider the
/// pipeline knows is accepted, except one that is held back right now.
///
/// # Errors
///
/// 503 without a database, 400 for an unknown provider or a malformed traject
/// ref, 404 for an unknown traject, 403 for a non-member, 500 when a
/// statement fails, and 409 with a text for the member when the run is no
/// longer pending (or is not a pending enrichment of this traject), when the
/// provider asked for is held back itself, or when another active enrichment
/// of the law already runs on it.
pub async fn switch_provider(
    State(state): State<AppState>,
    Extension(account): Extension<AccountRecord>,
    Path((traject_ref, job_id)): Path<(String, uuid::Uuid)>,
    Json(request): Json<SwitchProviderRequest>,
) -> Result<Json<SwitchProviderResponse>, HandlerError> {
    let pool = state.pool.as_ref().ok_or_else(|| {
        HandlerError::unavailable(ErrorCode::DatabaseUnavailable, "database not configured")
    })?;
    let provider = known_provider(&request.provider)?;
    let traject_id = resolve_traject_ref(pool, &traject_ref).await?;
    require_membership(pool, traject_id, account.id)
        .await
        .map_err(|status| (status, "not a member of this traject".to_string()))?;
    let outcome = traject_runs::switch_run_provider(pool, traject_id, job_id, provider)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, traject_ref = %traject_ref, job_id = %job_id, "moving run to another provider failed");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                "moving the run failed".to_string(),
            )
        })?;
    let refusal = match outcome {
        SwitchOutcome::Switched => {
            tracing::info!(
                account_id = %account.id,
                traject_ref = %traject_ref,
                job_id = %job_id,
                provider,
                "run moved to another provider"
            );
            return Ok(Json(SwitchProviderResponse {
                provider: provider.to_string(),
            }));
        }
        SwitchOutcome::NotPending => NO_LONGER_PENDING,
        SwitchOutcome::ProviderPaused(WaitReason::HourlyLimit) => PROVIDER_AT_ITS_LIMIT,
        SwitchOutcome::ProviderPaused(WaitReason::NoBudget) => PROVIDER_WITHOUT_BUDGET,
        SwitchOutcome::ProviderTaken => PROVIDER_TAKEN,
    };
    Err((StatusCode::CONFLICT, refusal.to_string()).into())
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
