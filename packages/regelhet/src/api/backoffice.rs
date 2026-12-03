//! The back office's routes: the executor's chronicle, work queue and
//! requests, per record its explanation, outcomes, tables and timeline, a
//! preview of a decision, and the decisions, facts and copies it records.

use std::collections::BTreeSet;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use regelrecht_poc_chronolexografie::kern::Uitleg;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::access::{self, Level, Principal};
use crate::service::{Decide, Record, SendCopy, Step};
use crate::{visibility, vlam};

use super::{ApiError, ApiResult, AppState, door_het_systeem, perform, to_value};

/// Every grant of the executor, with how far the acts that follow it are,
/// for any employee: what a reader may see of the executor's chronicle.
/// Each carries the day of the record that granted (`toegekend_op`) and
/// whom it concerns (`aanvrager`, the login field of the decision, and
/// `naam`, the applicant's name from the application when the UI spec has a
/// field for it), so a screen can name it without reading the chronicle.
/// Employees only: the route is the back office's.
pub(super) async fn grants(State(state): State<AppState>) -> ApiResult {
    let vervolg = state.service.grants().await?;
    Ok(Json(json!({ "vervolg": vervolg })))
}

/// The timeline of the application a record the executor's employees may
/// see belongs to ([`crate::timeline`]): only records of the executor, and
/// of another cell no more than the id of what reached the executor, as for
/// why a decision came out so.
pub(super) async fn backoffice_timeline(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult {
    let executor = state.service.executor();
    let own = state.service.record_ids(|cell| cell == executor).await?;
    let visible = state.service.seen_by_executor().await?;
    if !visible.contains(&id) {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "no record of the executor with this id",
        ));
    }
    let timeline = state
        .service
        .timeline(&id)
        .await?
        .ok_or_else(|| ApiError::new(StatusCode::NOT_FOUND, "no record with this id"))?
        .within(|x| own.contains(x), |x| visible.contains(x));
    Ok(Json(to_value(&timeline)?))
}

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

/// Why a decision of the executor came out so.
pub(super) async fn backoffice_explain(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult {
    executor_record(&state, &id, "decision").await?;
    let waarom = state.service.explain(&id).await?;
    Ok(Json(for_executor(&state, waarom).await?))
}

/// What the executor's submission `id` gives under its own article, such as
/// the last day of the period to decide that a hook on the application sets
/// (`kern::wat_volgt`): what a letter acknowledging it says.
pub(super) async fn backoffice_outcomes(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult {
    executor_record(&state, &id, "submission").await?;
    Ok(Json(state.service.outcomes(&id).await?))
}

/// The tables of the UI spec beside a submission of the executor
/// ([`crate::table`]), for every employee: each row with the records it
/// comes from, of the executor or of another cell that reached it. A record
/// the executor has not seen is in no row and no source, as in the rest of
/// the back office ([`crate::service::Service::seen_by_executor`]). Of a
/// record of another cell the table names the cell, the fact and the day,
/// not what else the record holds.
pub(super) async fn backoffice_tables(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult {
    executor_record(&state, &id, "submission").await?;
    Ok(Json(state.service.tables(&id).await?))
}

/// The decision a draft explanation is asked for.
#[derive(Debug, Deserialize)]
pub(super) struct DraftFor {
    besluit: String,
}

/// A draft explanation of a decision of the executor in plain language, by
/// Vlam, for a decider ([`crate::vlam`]). Vlam reads what an employee of the
/// executor sees of the decision, without personal data; nothing is recorded.
pub(super) async fn draft_explanation(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(d): Json<DraftFor>,
) -> ApiResult {
    principal.require(Level::Decider)?;
    let Some(config) = state.vlam.clone() else {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "Vlam is not configured",
        ));
    };
    executor_record(&state, &d.besluit, "decision").await?;
    let waarom = state.service.explain(&d.besluit).await?;
    let waarom = for_executor(&state, waarom).await?;
    let executor = state.service.executor();
    let chronicle = state.service.chronicle(executor).await?;
    let gram = chronicle["grammen"]
        .as_array()
        .and_then(|g| g.iter().find(|g| g["id"] == d.besluit.as_str()))
        .ok_or_else(|| ApiError::not_yours("decision"))?;
    // The case's own identifying fields go too: a KvK number of a sole
    // proprietorship is personal data, but no word in its key says so.
    let identity = state.service.identity_fields();
    let input = vlam::draft_input(state.service.executor_name(), gram, waarom, &identity);
    let concept = vlam::draft_explanation(&config, &input)
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "no draft explanation from Vlam");
            ApiError::new(StatusCode::BAD_GATEWAY, e.to_string())
        })?;
    tracing::info!(sub = %principal.sub(), decision = %d.besluit, "Vlam drafted an explanation");
    Ok(Json(json!({ "concept": concept, "model": config.model })))
}

/// Whether a preview also says why its outcome came out so: `?waarom=true`.
/// Without, it holds the outcome alone, which costs a fraction of the memory
/// and time ([`Uitleg`]); the screen asks for why only when someone opens it.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PreviewQuery {
    #[serde(default)]
    waarom: bool,
}

impl PreviewQuery {
    pub(super) fn uitleg(&self) -> Uitleg {
        if self.waarom {
            Uitleg::Met
        } else {
            Uitleg::Zonder
        }
    }
}

/// What a decision would come to, for a decider of the executor, as
/// [`decide`] checks it; nothing is recorded.
pub(super) async fn preview(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Query(q): Query<PreviewQuery>,
    Json(d): Json<Decide>,
) -> ApiResult {
    principal.require(Level::Decider)?;
    executor_decision(&state, &d).await?;
    let preview = state.service.preview(d, q.uitleg()).await?;
    Ok(Json(for_executor(&state, preview).await?))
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
    let mut kroniek = state.service.chronicle(&cel).await?;
    let ids: BTreeSet<String> = kroniek["grammen"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| g["id"].as_str().map(str::to_string))
        .collect();
    kroniek["door_het_systeem"] =
        Value::Object(door_het_systeem(&state, |id| ids.contains(id)).await?);
    Ok(Json(kroniek))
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

/// A fact the executor records, by a decider.
pub(super) async fn record(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(r): Json<Record>,
) -> ApiResult {
    // The kern resolves `verwijst_naar` only within the chronicle of
    // `r.cell` (a record id or a kenmerk of its beginning), which is the
    // executor's here, so it needs no check of its own.
    if r.cell != state.service.executor() {
        tracing::warn!(sub = %principal.sub(), cell = %r.cell, "refused a fact for another cell");
        return Err(access::forbidden());
    }
    principal.require(Level::Decider)?;
    if r.request.is_some() {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            "the executor answers no request; an external party does, through the admin panel",
        ));
    }
    perform(&state, &headers, Step::Record(r), &principal.actor())
        .await
        .map(Json)
}

/// A copy of a decision of the executor, by a decider.
pub(super) async fn send_copy(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(s): Json<SendCopy>,
) -> ApiResult {
    principal.require(Level::Decider)?;
    executor_record(&state, &s.decision, "decision").await?;
    perform(&state, &headers, Step::SendCopy(s), &principal.actor())
        .await
        .map(Json)
}

/// The requests the executor's policy made when an application came in,
/// such as the request to the GGD for an examination: per request its
/// record in the executor's chronicle, the party it went to, whether it is
/// still open, and the executor's record of the answer it received. Not the
/// party's own records: the executor reads what came back to it, not the
/// party's chronicle.
pub(super) async fn requests(State(state): State<AppState>) -> ApiResult {
    let requests: Vec<Value> = state
        .service
        .requests()
        .await?
        .into_iter()
        .map(|r| {
            json!({
                "verzoek": r.verzoek,
                "aan": r.aan,
                "aan_naam": state.service.cell_name(&r.aan),
                "open": r.open(),
                "antwoord_ontvangen": r.antwoord_ontvangen,
            })
        })
        .collect();
    Ok(Json(json!({ "verzoeken": requests })))
}
