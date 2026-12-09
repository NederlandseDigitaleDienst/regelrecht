//! The clock of test mode: what day it is, and an admin sets it.

use axum::extract::State;
use axum::{Extension, Json};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::json;

use crate::access::{self, Level, Principal};
use crate::service::ServiceError;

use super::{ApiError, ApiResult, AppState};

/// Today, in test mode, on a clock an admin can set. The screens read
/// `modus` and `bestuurbaar` to offer the clock.
async fn clock_state(state: &AppState) -> ApiResult {
    Ok(Json(json!({
        "datum": state.service.today().await?,
        "modus": "test",
        "bestuurbaar": true,
    })))
}

/// `GET /api/klok`.
pub(super) async fn clock(State(state): State<AppState>) -> ApiResult {
    clock_state(&state).await
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SetClock {
    datum: NaiveDate,
}

/// `PUT /api/backoffice/klok`: set the clock, for an admin.
pub(super) async fn set_clock(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(body): Json<SetClock>,
) -> ApiResult {
    if !principal.has(Level::Admin) {
        return Err(access::forbidden());
    }
    state
        .clock
        .set(body.datum)
        .await
        .map_err(|e| ApiError::from(ServiceError::from(e)))?;
    tracing::info!(sub = %principal.sub(), day = %body.datum, "clock set");
    clock_state(&state).await
}
