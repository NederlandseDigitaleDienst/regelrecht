//! The admin panel (`/api/backoffice/beheer/...`): an admin enters what an
//! external party of the case did, on that party's records only
//! ([`crate::external`]). Nobody works for such a party in this server, so
//! until a real link with it exists, an admin acts on its behalf. What the
//! panel records is kept as entered through it
//! ([`Channel::AdminPanel`](crate::store::Channel::AdminPanel)), by the
//! admin's account.

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use serde_json::{Value, json};

use crate::access::Principal;
use crate::service::{Decide, Record, SendCopy, Step};

use super::backoffice::PreviewQuery;
use super::{ApiError, ApiResult, AppState, perform};

/// The external party whose chronicle holds the record `id`; `what` names
/// the record in the 404 otherwise, also when the executor holds it.
async fn external_holder(state: &AppState, id: &str, what: &str) -> Result<String, ApiError> {
    match state.service.holder(id).await? {
        Some(cell) if state.service.is_external(&cell) => Ok(cell),
        _ => Err(ApiError::not_yours(what)),
    }
}

/// Allow a decision `d` for an external party: on a submission in its
/// chronicle, after a record in that same chronicle if one is named.
async fn external_decision(state: &AppState, d: &Decide) -> Result<(), ApiError> {
    let cell = external_holder(state, &d.submission, "submission of an external party").await?;
    if let Some(after) = &d.after
        && external_holder(state, after, "record").await? != cell
    {
        return Err(ApiError::not_yours("record"));
    }
    Ok(())
}

/// Per external party what the admin panel needs: the submissions that wait
/// for its decision (`open`), its decisions of which no copy was received
/// yet (`toe_te_zenden`), and what the law requires it to record and nobody
/// recorded yet (`open_work`), each with the form to record it; `null` when
/// a cell of the case runs elsewhere, and this server computes the open work
/// of its executor alone. The other
/// facts it records and its decision forms come with the forms
/// (`GET /api/formulier`). Beside them, the cells that run on a server of
/// their own (`gekoppeld`), each with where its employees work
/// (`voorkant`), if the configuration says.
pub(super) async fn external_parties(State(state): State<AppState>) -> ApiResult {
    let forms = state.service.forms().await?;
    let open_work = |cell: &str| {
        forms["andere_cellen"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| c["cel"] == cell)
            .map_or(Value::Array(Vec::new()), |c| c["open_work"].clone())
    };
    let parties: Vec<Value> = state
        .service
        .external_parties()
        .await?
        .into_iter()
        .map(|p| {
            json!({
                "cel": p.cell,
                "cel_naam": p.name,
                "open": p.open,
                "toe_te_zenden": p.unsent,
                "open_work": open_work(&p.cell),
            })
        })
        .collect();
    // The cells that run on a server of their own: the panel enters
    // nothing for them, and points to where their employees work.
    let linked: Vec<Value> = state
        .link()
        .into_iter()
        .flat_map(|link| link.linked())
        .map(|(cell, name, screens)| json!({ "cel": cell, "cel_naam": name, "voorkant": screens }))
        .collect();
    Ok(Json(json!({
        "uitvoerder": {
            "cel": state.service.executor(),
            "cel_naam": state.service.executor_name(),
        },
        "partijen": parties,
        "gekoppeld": linked,
    })))
}

/// A fact an external party records, entered by an admin. With
/// `verwijst_naar` it is the fact the law requires for that record, such as
/// the answer to what the executor asked of the party.
pub(super) async fn record_external(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(r): Json<Record>,
) -> ApiResult {
    if !state.service.is_external(&r.cell) {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            format!("'{}' is no external party of this process", r.cell),
        ));
    }
    perform(
        &state,
        &headers,
        Step::Record(r),
        &principal.admin_panel_actor(),
    )
    .await
    .map(Json)
}

/// What an external party's decision would come to; nothing is recorded.
pub(super) async fn preview_external(
    State(state): State<AppState>,
    Query(q): Query<PreviewQuery>,
    Json(d): Json<Decide>,
) -> ApiResult {
    external_decision(&state, &d).await?;
    Ok(Json(state.service.preview(d, q.uitleg()).await?))
}

/// An external party's decision on a submission in its chronicle, entered by
/// an admin.
pub(super) async fn decide_external(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(d): Json<Decide>,
) -> ApiResult {
    external_decision(&state, &d).await?;
    perform(
        &state,
        &headers,
        Step::Decide(d),
        &principal.admin_panel_actor(),
    )
    .await
    .map(Json)
}

/// A copy of an external party's decision to the cell it concerns, entered
/// by an admin.
pub(super) async fn send_copy_external(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(s): Json<SendCopy>,
) -> ApiResult {
    external_holder(&state, &s.decision, "decision of an external party").await?;
    perform(
        &state,
        &headers,
        Step::SendCopy(s),
        &principal.admin_panel_actor(),
    )
    .await
    .map(Json)
}
