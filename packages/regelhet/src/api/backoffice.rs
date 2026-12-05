//! The back office's routes: the executor's chronicle, work queue and
//! requests, per record its explanation, outcomes, tables and timeline, a
//! preview of a decision, and the decisions, facts and copies it records;
//! where the UI spec asks for them, the executor's data (`edit`), notes
//! beside a submission (`notes`, `decide_list`) and an application entered
//! from paper (`paper_intake`).

use std::collections::BTreeSet;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::{Extension, Json};
use chrono::NaiveDate;
use regelrecht_poc_chronolexografie::kern::Indiener;
use regelrecht_poc_chronolexografie::kern::Uitleg;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::access::{self, Level, Principal};
use crate::login::Host;
use crate::service::{Decide, Record, SendCopy, Step, Submit};
use crate::store::StoredNote;
use crate::{visibility, vlam};

use super::citizen::no_system_fields;
use super::{ApiError, ApiResult, AppState, door_het_systeem, perform, to_value};

/// Every grant of the executor, with how far the acts that follow it are,
/// for any employee: what a reader may see of the executor's chronicle.
/// Each carries the day of the record that granted (`toegekend_op`) and
/// whom it concerns (`aanvrager`, the login field of the decision, and
/// `naam`, the applicant's name from the application, in the field the UI
/// spec names the applicant by (`display_name`) or fills from the login,
/// when it has one), so a screen can name it without reading the chronicle.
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

/// The executor's data as it stands now, for a data manager or an admin
/// ([`crate::managed`]): per table the UI spec gives the role
/// `gegevensbeheerder` to keep, the last record per key.
pub(super) async fn managed_data(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> ApiResult {
    if !principal.manages_data() {
        tracing::warn!(sub = %principal.sub(), "refused the executor's data");
        return Err(access::forbidden());
    }
    let tables = state.service.managed_tables().await?;
    let names: Map<String, Value> = tables
        .iter()
        .flat_map(|t| &t.rows)
        .flat_map(|r| r.looked_up.values())
        .map(|s| {
            (
                s.cell.clone(),
                Value::from(state.service.cell_name(&s.cell)),
            )
        })
        .collect();
    Ok(Json(json!({ "gegevens": tables, "cel_namen": names })))
}

/// A row of a table of the executor's data as the form holds it while a data
/// manager types.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DerivedFor {
    tabel: String,
    #[serde(default)]
    velden: Map<String, Value>,
}

/// What the server would look up for the fields under `derived` of a table
/// of the executor's data, for a data manager or an admin
/// ([`crate::service::Service::derived_values`]). Records nothing.
pub(super) async fn derived_values(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(d): Json<DerivedFor>,
) -> ApiResult {
    if !principal.manages_data() {
        tracing::warn!(sub = %principal.sub(), "refused a lookup in the executor's data");
        return Err(access::forbidden());
    }
    Ok(Json(
        state.service.derived_values(&d.tabel, &d.velden).await?,
    ))
}

/// Whether `principal` may have the executor record `r`. A fact of the
/// executor's data that the UI spec gives the role `gegevensbeheerder` to
/// keep: a data manager or an admin, on its own (about no other record);
/// a handler or a decider does not, as keeping that data is no part of
/// handling an application. Any other fact: a handler.
pub(super) fn may_record(state: &AppState, principal: &Principal, r: &Record) -> bool {
    if state.service.is_managed_fact(&r.fact) {
        principal.manages_data() && r.refers_to.is_none()
    } else {
        principal.has(Level::Handler)
    }
}

/// A fact the executor records, by a handler: a fact is no decision, which
/// only [`decide`] takes. A data manager records the executor's data the
/// same way ([`may_record`]).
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
    if !may_record(&state, &principal, &r) {
        tracing::warn!(sub = %principal.sub(), fact = %r.fact, "refused a fact");
        return Err(access::forbidden());
    }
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

/// The kind of a plain note: what an employee writes beside a submission.
const NOTE: &str = "notitie";

/// The kind of a note that puts a submission before the decider, with the
/// advice in its text if there is one (`decide_list`).
const PUT_BEFORE: &str = "voorgelegd";

/// The kind of a note by which a decider sends a submission back, with the
/// reason as its text (`decide_list`).
const SENT_BACK: &str = "teruggestuurd";

/// The longest note, in characters.
const NOTE_MAX: usize = 4000;

/// A note an employee writes beside a record of the executor, such as an
/// application (`notes` in the UI spec).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NewNote {
    /// The id of the record it is about.
    over: String,
    tekst: String,
    /// What the note is; a plain note when absent.
    #[serde(default)]
    soort: Option<String>,
}

/// A note as the back office reads it; `eigen` when `viewer` wrote it.
fn note_json(n: &StoredNote, viewer: &str) -> Value {
    json!({
        "nummer": n.number,
        "over": n.note.about,
        "soort": n.note.kind,
        "tekst": n.note.text,
        "auteur": n.note.author_name,
        "eigen": n.note.author == viewer,
        "geschreven": n.note.written_at,
        "dag": n.note.day,
    })
}

/// The notes beside the executor's records, for every employee: a note is
/// no record and no citizen sees it.
pub(super) async fn notes(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> ApiResult {
    let notes = state.service.notes().await?;
    let notes: Vec<Value> = notes
        .iter()
        .map(|n| note_json(n, principal.sub()))
        .collect();
    Ok(Json(json!({ "notities": notes })))
}

/// A note beside a record of the executor, kept with the account and the
/// name of whoever wrote it: a plain note by any employee where the UI spec
/// keeps notes; where it has a list Te beslissen, a submission put before
/// the decider by any employee, or sent back with a reason by a decider.
pub(super) async fn write_note(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(n): Json<NewNote>,
) -> ApiResult {
    let kind = n.soort.unwrap_or_else(|| NOTE.to_string());
    // Sending back is the decider's; putting before the decider is anyone's.
    if kind == SENT_BACK {
        principal.require(Level::Decider)?;
    }
    executor_record(&state, &n.over, "record").await?;
    let kept_here = match kind.as_str() {
        NOTE => state.service.keeps_notes(),
        PUT_BEFORE | SENT_BACK => state.service.has_decide_list(),
        _ => false,
    };
    if !kept_here {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("a note of the kind `{kind}` is not kept here"),
        ));
    }
    let text = n.tekst.trim();
    // Only a submission put before the decider may go without a text.
    let empty_allowed = kind == PUT_BEFORE;
    if (text.is_empty() && !empty_allowed) || text.chars().count() > NOTE_MAX {
        return Err(ApiError::new(
            StatusCode::UNPROCESSABLE_ENTITY,
            format!("a note holds 1 to {NOTE_MAX} characters"),
        ));
    }
    let kept = state
        .service
        .add_note(
            n.over,
            kind,
            text.to_string(),
            principal.sub().to_string(),
            principal.name().map(str::to_string),
        )
        .await?;
    Ok(Json(note_json(&kept, principal.sub())))
}

/// The longest name of an applicant an employee enters, in characters.
const NAME_MAX: usize = 200;

/// An application of the case's own article that came in on paper, as an
/// employee enters it on behalf of the applicant (`paper_intake` in the UI
/// spec): who applies (`aanvrager`, the number the login identifies an
/// applicant by), their name if the form names it (`naam`, what the login's
/// name fills otherwise), the day it was received (`ontvangen`) and what the
/// applicant filled in (`velden`), the same fields as on the screen, and
/// with them the fields the UI spec lets the employee type over from the
/// paper form (`typed`).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PaperSubmit {
    aanvrager: String,
    #[serde(default)]
    naam: Option<String>,
    ontvangen: NaiveDate,
    #[serde(default)]
    velden: Map<String, Value>,
}

/// An application received on paper, entered by a handler on behalf of the
/// applicant, with the same forms, checks and system values as one the
/// applicant submits themself ([`super::submit_for`]). What the login gives
/// there, the employee gives here: the applicant's number, checked as the
/// login checks it, and their name. The application counts from the day it
/// was received, which may not lie after today by the clock of the case
/// ([`Submit::received_on`]); the field the UI spec names says it came in on
/// paper. A field the system fills otherwise may stand among `velden` only
/// where the UI spec lets the employee type it over (`typed` of
/// `paper_intake`): what the employee gives for it goes in the application,
/// and one left out or empty the system fills as on the screen. No means of
/// login is known. The store keeps the employee beside it, through the
/// admin panel's channel, as for what an admin enters on behalf of an
/// external party.
pub(super) async fn submit_on_paper(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(p): Json<PaperSubmit>,
) -> ApiResult {
    principal.require(Level::Handler)?;
    let unprocessable = |m: String| ApiError::new(StatusCode::UNPROCESSABLE_ENTITY, m);
    let applicant = state
        .identifier()
        .parse(&p.aanvrager)
        .map_err(|m| unprocessable(m.to_string()))?;
    // What the employee left empty of the fields typed over is no value: the
    // system fills those.
    let mut velden = p.velden;
    let typed: Vec<&str> = state.service.paper_typed().collect();
    velden.retain(|field, value| {
        !typed.contains(&field.as_str())
            || !matches!(value, Value::Null)
                && !matches!(value, Value::String(s) if s.trim().is_empty())
    });
    let mut asked = velden.clone();
    asked.retain(|field, _| !typed.contains(&field.as_str()));
    no_system_fields(&state, &asked)?;
    let channel = state.service.paper_intake().and_then(|i| i.kanaal.as_ref());
    if let Some(k) = channel
        && velden.contains_key(&k.veld)
    {
        return Err(unprocessable(format!(
            "'{}' says the application came in on paper; the server fills it",
            k.veld
        )));
    }
    let name = p.naam.as_deref().map(str::trim).filter(|n| !n.is_empty());
    if name.is_some_and(|n| n.chars().count() > NAME_MAX) {
        return Err(unprocessable(format!(
            "a name holds at most {NAME_MAX} characters"
        )));
    }
    let field = state.service.login_field();
    let mut inlog = Map::new();
    if let Some(name) = name {
        inlog.insert(crate::service::NAME_CLAIM.into(), Value::from(name));
    }
    inlog.insert(field.to_string(), Value::from(applicant.as_str()));
    let mut fields = velden;
    fields.insert(field.to_string(), Value::from(applicant));
    let s = Submit {
        article: None,
        refers_to: None,
        fields,
        submitter: Some(Indiener {
            inlog,
            inlogmiddel: None,
        }),
        received_on: Some(p.ontvangen),
    };
    perform(
        &state,
        &headers,
        Step::Submit(s),
        &principal.admin_panel_actor(),
    )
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
