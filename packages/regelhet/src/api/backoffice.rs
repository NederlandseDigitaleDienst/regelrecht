//! The back office's routes: the executor's chronicle and work queue, and
//! the decisions it takes.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::{Extension, Json};
use serde_json::{Value, json};

use crate::access::{self, Level, Principal};
use crate::service::{Decide, Step};
use crate::visibility;

use super::{ApiError, ApiResult, AppState, perform};

/// `value`, which explains a decision, as an employee of the executor may
/// see it ([`visibility::for_reader`]): nothing of another cell's own chronicle
/// but what reached the executor.
async fn for_executor(state: &AppState, value: Value) -> Result<Value, ApiError> {
    let visible = state.service.seen_by_executor().await?;
    Ok(visibility::for_reader(
        value,
        Some(state.service.executor()),
        &visible,
    ))
}

/// The executor's chronicle. Another cell of the case is refused, as an
/// external party whose chronicle no employee reads; a cell the case does
/// not have answers 404.
pub(super) async fn chronicle(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(cel): Path<String>,
) -> ApiResult {
    if state.service.is_external(&cel) {
        tracing::warn!(sub = %principal.sub(), cell = %cel, "refused an external party's chronicle");
        return Err(access::forbidden());
    }
    Ok(Json(state.service.chronicle(&cel).await?))
}

/// What waits for a decision of the executor: per submission the record the
/// decision is to be taken after, when an earlier one was revoked (`na`).
pub(super) async fn work_queue(State(state): State<AppState>) -> ApiResult {
    let queue = state.service.work_queue().await?;
    Ok(Json(json!({
        "cel": state.service.executor(),
        "cel_naam": state.service.executor_name(),
        "open": queue.open,
    })))
}

/// Allow when the executor's chronicle holds the record `id`; `what` names
/// the record in the 404 otherwise. Every route that reaches it lets a
/// reader or more through, so a holder that is the executor is readable.
async fn executor_record(state: &AppState, id: &str, what: &str) -> Result<(), ApiError> {
    match state.service.holder(id).await? {
        Some(cell) if cell == state.service.executor() => Ok(()),
        _ => Err(ApiError::not_yours(what)),
    }
}

/// Allow a decision `d` for the executor: on a submission in its
/// chronicle, after a record in it if one is named.
async fn executor_decision(state: &AppState, d: &Decide) -> Result<(), ApiError> {
    executor_record(state, &d.submission, "submission").await?;
    if let Some(after) = &d.after {
        executor_record(state, after, "record").await?;
    }
    Ok(())
}

/// A decision, by a decider of the executor.
pub(super) async fn decide(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(d): Json<Decide>,
) -> ApiResult {
    principal.require(Level::Decider)?;
    executor_decision(&state, &d).await?;
    let taken = perform(&state, &headers, Step::Decide(d), &principal.actor()).await?;
    Ok(Json(for_executor(&state, taken).await?))
}
