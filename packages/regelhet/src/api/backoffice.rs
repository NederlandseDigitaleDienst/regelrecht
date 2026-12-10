//! The back office's routes: the executor's chronicle, work queue and open
//! work, per record its explanation, outcomes, tables and timeline, a
//! preview of a decision, and the decisions, facts and copies it records.

use std::collections::BTreeSet;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::{Extension, Json};
use regelrecht_poc_chronolexografie::kern::Uitleg;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::access::{self, Level, Principal};
use crate::service::{Decide, Record, SendCopy, Step};
use crate::visibility;

use super::{ApiError, ApiResult, AppState, perform, to_value};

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
    let mut chronicle = state.service.chronicle(&cel).await?;
    let ids: BTreeSet<String> = chronicle["grammen"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| g["id"].as_str().map(str::to_string))
        .collect();
    chronicle["door_het_systeem"] = Value::Object(by_system(&state, |id| ids.contains(id)).await?);
    Ok(Json(chronicle))
}

/// Per record for which `include` holds that a cell's system recorded
/// because the law required it, the article that declares the fact
/// ([`crate::service::Service::by_policy`]).
pub(super) async fn by_system(
    state: &AppState,
    include: impl Fn(&str) -> bool,
) -> Result<Map<String, Value>, ApiError> {
    Ok(state
        .service
        .by_policy()
        .await?
        .into_iter()
        .filter(|(id, _)| include(id))
        .map(|(id, artikel)| (id, Value::String(artikel)))
        .collect())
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

/// What the law requires the executor to record by hand and nobody has
/// recorded yet (`open_work`), each with the form to record it, and what its
/// records wait for from another authority (`waiting_for`): the part of the
/// forms about the executor's own cell, which the forms of `/api/formulier`
/// leave out ([`super::citizen`]). A request of another cell holds what the
/// executor needs to answer it (`given`), as the law gives it.
pub(super) async fn open_work(State(state): State<AppState>) -> ApiResult {
    let forms = state.service.forms().await?;
    let own = &forms["eigen"];
    Ok(Json(json!({
        "cel": state.service.executor(),
        "cel_naam": state.service.executor_name(),
        "open_work": own["open_work"],
        "waiting_for": own["waiting_for"],
    })))
}

/// The timeline of the application a record the executor's employees may
/// see belongs to ([`crate::timeline`]): only records of the executor, and
/// of another cell no more than the id of what reached the executor, as for
/// why a decision came out so.
pub(super) async fn timeline(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    let executor = state.service.executor();
    let own = state.service.record_ids(|cell| cell == executor).await?;
    let visible = state.service.seen_by_executor().await?;
    if !visible.contains(&id) {
        return Err(ApiError::not_yours("record"));
    }
    let timeline = state
        .service
        .timeline(&id)
        .await?
        .ok_or_else(|| ApiError::not_yours("record"))?
        .within(|x| own.contains(x), |x| visible.contains(x));
    Ok(Json(to_value(&timeline)?))
}

/// Why a decision of the executor came out so.
pub(super) async fn explain(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    executor_record(&state, &id, "decision").await?;
    let why = state.service.explain(&id).await?;
    Ok(Json(for_executor(&state, why).await?))
}

/// What the executor's submission `id` gives under its own article, such as
/// the last day of the period to decide that a hook on the application sets
/// (`kern::wat_volgt`): what a letter acknowledging it says.
pub(super) async fn outcomes(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    executor_record(&state, &id, "submission").await?;
    Ok(Json(state.service.outcomes(&id).await?))
}

/// The tables of the UI spec beside a submission of the executor
/// ([`crate::table`]): each row with the records it comes from, of the
/// executor or of another cell that reached it. Of a record of another cell
/// the table names the cell, the fact and the day, not what else the record
/// holds.
pub(super) async fn tables(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult {
    executor_record(&state, &id, "submission").await?;
    Ok(Json(state.service.tables(&id).await?))
}

/// Whether a preview also says why its outcome came out so: `?waarom=true`.
/// Without, it holds the outcome alone, which costs a fraction of the memory
/// and time ([`Uitleg`]); a screen asks for why only when someone opens it.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PreviewQuery {
    #[serde(default, rename = "waarom")]
    why: bool,
}

impl PreviewQuery {
    pub(super) fn uitleg(&self) -> Uitleg {
        if self.why {
            Uitleg::Met
        } else {
            Uitleg::Zonder
        }
    }
}

/// What a decision would come to, for a handler of the executor, as
/// [`decide`] checks it; nothing is recorded. A handler prepares the
/// decision with it, a decider takes it.
pub(super) async fn preview(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<PreviewQuery>,
    Json(d): Json<Decide>,
) -> ApiResult {
    principal.require(Level::Handler)?;
    executor_decision(&state, &d).await?;
    let preview = state.service.preview(d, q.uitleg()).await?;
    Ok(Json(for_executor(&state, preview).await?))
}

/// A fact the executor records, by a handler: a fact is no decision, which
/// only [`decide`] takes. With `verwijst_naar` it is the fact the law
/// requires for that record, of the executor or of another cell that asked
/// it of the executor; the kern refuses one it does not require.
pub(super) async fn record(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(r): Json<Record>,
) -> ApiResult {
    principal.require(Level::Handler)?;
    if r.cell != state.service.executor() {
        tracing::warn!(sub = %principal.sub(), cell = %r.cell, "refused a fact for another cell");
        return Err(access::forbidden());
    }
    // The record it refers to is named by id, like `na` of a decision, so
    // one the executor has not seen answers as one that does not exist.
    // A record of a cell that runs elsewhere is never seen here; the
    // executor may refer to it when that cell requests a fact of it.
    if let Some(refers_to) = &r.refers_to
        && !state.service.seen_by_executor().await?.contains(refers_to)
        && !state.service.requested_from_elsewhere(refers_to).await?
    {
        return Err(ApiError::not_yours("record"));
    }
    perform(&state, &headers, Step::Record(r), &principal.actor())
        .await
        .map(Json)
}

/// A copy of a decision of the executor, by a handler.
pub(super) async fn send_copy(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(s): Json<SendCopy>,
) -> ApiResult {
    principal.require(Level::Handler)?;
    executor_record(&state, &s.decision, "decision").await?;
    perform(&state, &headers, Step::SendCopy(s), &principal.actor())
        .await
        .map(Json)
}
