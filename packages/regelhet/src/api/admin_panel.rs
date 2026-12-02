//! The admin panel (`/api/backoffice/beheer/...`): an admin enters what an
//! external party did, on that party's records only ([`crate::external`]).

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use serde_json::{Value, json};

use crate::access::Principal;
use crate::service::{Decide, Record, SendCopy, Step};
use crate::store::Actor;

use super::backoffice::PreviewQuery;
use super::{ApiError, ApiResult, AppState, perform};

/// The external party whose chronicle holds the record `id`; `what` names
/// the record in the 404 otherwise, also when the executor holds it.
async fn external_holder(state: &AppState, id: &str, what: &str) -> Result<String, ApiError> {
    match state.service.holder(id).await? {
        Some(cell) if state.service.enters_for(&cell) => Ok(cell),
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

/// Per external party what the admin panel needs: the submissions that
/// wait for its decision (`open`), its decisions of which no copy was
/// received yet (`toe_te_zenden`), and the requests of the executor it has
/// not answered (`verzoeken`), each with the fact that answers it. The facts
/// it records and the decision forms come with the forms
/// (`GET /api/formulier`); `antwoord_op_verzoek` names those that answer a
/// request, which a party with an open request records from it.
pub(super) async fn external_parties(State(state): State<AppState>) -> ApiResult {
    let parties: Vec<Value> = state
        .service
        .external_parties()
        .await?
        .into_iter()
        .map(|p| {
            json!({
                "cel": p.cell,
                "cel_naam": p.name,
                "nooduitweg": p.fallback,
                "open": p.open,
                "toe_te_zenden": p.unsent,
                "verzoeken": p.requests.iter().map(|r| json!({
                    "verzoek": r.received,
                    "antwoordfeit": r.answer,
                })).collect::<Vec<_>>(),
                "beantwoord": p.answered.iter().map(|r| json!({
                    "verzoek": r.received,
                    "antwoord": r.answer,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(Json(json!({
        "uitvoerder": {
            "cel": state.service.executor(),
            "cel_naam": state.service.executor_name(),
        },
        "partijen": parties,
        "gekoppeld": state.service.linked_cells().map(|cel| json!({
            "cel": cel,
            "cel_naam": state.service.cell_name(cel),
            "voorkant": state.link.as_ref().and_then(|link| link.front_of(cel)),
        })).collect::<Vec<_>>(),
        "antwoord_op_verzoek": state.service.answer_facts(),
    })))
}

/// Who enters an external party's act, as the store keeps it: an admin
/// through the admin panel, or on the party's own server the employee
/// themself, through the login.
fn entering_actor(state: &AppState, principal: &Principal) -> Actor {
    if state.service.party().is_some() {
        principal.actor()
    } else {
        principal.admin_panel_actor()
    }
}

/// A fact an external party records, entered by an admin.
pub(super) async fn record_external(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(r): Json<Record>,
) -> ApiResult {
    // As for the executor, the kern resolves `verwijst_naar` within the
    // party's own chronicle only.
    if !state.service.enters_for(&r.cell) {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            format!(
                "'{}' is no external party of this process whose acts are entered here",
                r.cell
            ),
        ));
    }
    perform(
        &state,
        &headers,
        Step::Record(r),
        &entering_actor(&state, &principal),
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
        &entering_actor(&state, &principal),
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
        &entering_actor(&state, &principal),
    )
    .await
    .map(Json)
}
