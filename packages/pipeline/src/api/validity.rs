use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use regelrecht_harvester::manifest::{Validity, download_validity};
use regelrecht_harvester::validate_bwb_id;
use regelrecht_shared::dates::today_str;
use serde::Deserialize;

use crate::ApiState;

#[derive(Deserialize)]
pub struct ValidityParams {
    pub bwb_id: String,
}

/// GET /harvest/validity?bwb_id=...: whether a law applies today, according to
/// its BWB manifest.
///
/// # Errors
///
/// 400 for a malformed id, 502 when BWB gives no usable answer.
pub async fn law_validity(
    State(state): State<ApiState>,
    Query(params): Query<ValidityParams>,
) -> Result<Json<Validity>, (StatusCode, String)> {
    let bwb_id = params.bwb_id.trim();
    validate_bwb_id(bwb_id).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    download_validity(&state.http_client, bwb_id, &today_str())
        .await
        .map(Json)
        .map_err(|e| {
            tracing::warn!(bwb_id, error = %e, "validity lookup failed");
            (StatusCode::BAD_GATEWAY, "BWB lookup failed".to_string())
        })
}
