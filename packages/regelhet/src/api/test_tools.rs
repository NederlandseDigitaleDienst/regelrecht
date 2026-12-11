//! What test mode offers an admin: setting the clock, and emptying the
//! test environment.

use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::json;

use crate::access::{self, Level, Principal};
use crate::service::ServiceError;

use super::{ApiError, ApiResult, AppState};

/// Today, in test mode, on a clock an admin can set. The screens read
/// `modus` and `bestuurbaar` to offer the clock.
///
/// A clock that follows the server of a linked cell (`REGELHET_KLOK_VAN`)
/// is not set here: `bestuurbaar` is false, and `volgt` names that cell.
async fn clock_state(state: &AppState) -> ApiResult {
    let follows = state.service.clock_follows();
    let mut answer = json!({
        "datum": state.service.today().await?,
        "modus": "test",
        "bestuurbaar": follows.is_none(),
    });
    if let Some(cell) = follows {
        answer["volgt"] = json!({ "cel": cell, "cel_naam": state.service.cell_name(cell) });
    }
    Ok(Json(answer))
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
    if let Some(cell) = state.service.clock_follows() {
        return Err(ApiError::new(
            StatusCode::CONFLICT,
            format!("the clock of this server follows that of '{cell}'; set it there"),
        ));
    }
    state
        .clock
        .set(body.datum)
        .await
        .map_err(|e| ApiError::from(ServiceError::from(e)))?;
    tracing::info!(sub = %principal.sub(), day = %body.datum, "clock set");
    clock_state(&state).await
}

/// `POST /api/backoffice/testomgeving/leegmaken`: empty the test setup, for
/// an admin. Every chronicle goes, with what the admin panel entered for
/// external parties, the answers kept under idempotency keys and the test
/// clock, which stands on the case's start again; then the case's beginning
/// is recorded anew. The sessions stay, so the admin is not logged out and a
/// citizen still in sees an empty dossier. The log keeps who did it.
pub(super) async fn reset_test_environment(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> ApiResult {
    if !principal.has(Level::Admin) {
        return Err(access::forbidden());
    }
    state.service.reset().await?;
    tracing::warn!(sub = %principal.sub(), "the test environment was emptied");
    clock_state(&state).await
}
