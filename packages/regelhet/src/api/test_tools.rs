//! What only test mode offers: setting the clock and emptying the test
//! environment.

use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::json;

use crate::access::{self, Level, Principal};
use crate::service::ServiceError;

use super::{ApiError, ApiResult, AppState};

async fn clock_state(state: &AppState) -> ApiResult {
    Ok(Json(json!({
        "datum": state.service.today().await?,
        "modus": state.mode.to_string(),
        "bestuurbaar": state.clock.is_some(),
    })))
}

pub(super) async fn clock(State(state): State<AppState>) -> ApiResult {
    clock_state(&state).await
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SetClock {
    datum: NaiveDate,
}

pub(super) async fn set_clock(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(body): Json<SetClock>,
) -> ApiResult {
    if !principal.has(Level::Admin) {
        return Err(access::forbidden());
    }
    let Some(clock) = &state.clock else {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            format!(
                "the clock follows the real date in {} mode and cannot be set",
                state.mode
            ),
        ));
    };
    clock
        .set(body.datum)
        .await
        .map_err(|e| ApiError::from(ServiceError::from(e)))?;
    tracing::info!(sub = %principal.sub(), day = %body.datum, "clock set");
    clock_state(&state).await
}

/// `POST /api/backoffice/testomgeving/leegmaken`: empty the test setup, for
/// the admin, only in test mode. Every chronicle goes, with what the admin
/// panel entered for external parties, the answers kept under idempotency
/// keys and the test clock, which stands on the case's start again. The
/// sessions stay, so the admin is not logged out and a citizen still in
/// sees an empty dossier. The log keeps who did it.
pub(super) async fn reset_test_environment(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> ApiResult {
    if !principal.has(Level::Admin) {
        return Err(access::forbidden());
    }
    // Registered only with a settable clock; checked again, so a stable
    // instance can never empty a chronicle.
    if state.clock.is_none() {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "there is no such route",
        ));
    }
    state.service.reset().await?;
    tracing::warn!(sub = %principal.sub(), "the test environment was emptied");
    clock_state(&state).await
}
