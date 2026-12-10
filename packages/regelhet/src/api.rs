//! The HTTP API over the [`Service`](crate::service::Service), in JSON. The keys of a request and an
//! answer are those of the kern (`velden`, `bevindingen`, `op`), as the
//! chronolexografie poc speaks them.
//!
//! Every route but `/health` and the login (`/auth/...`, [`crate::login`])
//! needs a session; without one it answers 401. The routes come in four
//! groups, each behind its own gate ([`crate::access`] holds the roles).
//!
//! The back office works for one cell, the executor
//! ([`Service::executor`](crate::service::Service::executor)): its routes reach the executor's records only.
//! The other cells of the case are external parties
//! ([`Service::is_external`](crate::service::Service::is_external)): no
//! route reads their chronicles. The admin panel
//! (`/api/backoffice/beheer/...`) lets an admin enter what such a party did,
//! and reaches only that party's records and only what the input needs
//! ([`crate::external`]).
//!
//! | Method and path | Who | What |
//! |---|---|---|
//! | `GET /health` | anyone | `ok` once the server runs |
//! | `GET /api/uiterlijk` | anyone | the accent colour and the title of the bar (`titel`) |
//! | `GET /api/casus` | citizen or employee | the case, and today |
//! | `GET /api/formulier` | citizen or employee | the forms, with what the UI spec says of their fields |
//! | `GET /api/klok` | citizen or employee | today, and that the clock can be set |
//! | `GET /api/ik` | citizen or employee | who is logged in, and what they may do ([`me`]) |
//! | `GET /api/dossier` | citizen | the records about the citizen, in every cell, with what the kern says of them (`stand`) |
//! | `GET /api/dossier/waarom/{id}` | citizen; a decision of their dossier | why it came out so |
//! | `GET /api/dossier/uitkomsten/{id}` | citizen; a submission of their dossier | what it gives under its own article, such as the last day to decide on it |
//! | `GET /api/dossier/tijdlijn/{id}` | citizen; a record of their dossier | the timeline of its application, within the dossier ([`crate::timeline`]) |
//! | `POST /api/indieningen` | citizen | a submission ([`Submit`]) for themself |
//! | `POST /api/formulier/systeem` | citizen | what the system would fill in a submission on what the form holds now, and what the rules of the UI spec's checks say of it; records nothing |
//! | `GET /api/backoffice/cellen/{cel}/kroniek` | reader; the executor only | the executor's chronicle, with what the kern says of it (`stand`) |
//! | `GET /api/backoffice/werkvoorraad` | reader | the executor's submissions that wait for a decision ([`crate::service::WorkQueue`]) |
//! | `GET /api/backoffice/open-werk` | reader | what the law requires the executor to record and nobody has yet (`open_work`), and what its records wait for from another authority (`waiting_for`) |
//! | `GET /api/backoffice/waarom/{id}` | reader; a decision of the executor | why it came out so |
//! | `GET /api/backoffice/uitkomsten/{id}` | reader; a submission of the executor | what it gives under its own article |
//! | `GET /api/backoffice/tabellen/{id}` | reader; a submission of the executor | the tables of the UI spec beside it, each row with the records it comes from ([`crate::table`]) |
//! | `GET /api/backoffice/tijdlijn/{id}` | reader; a record the executor sees | the timeline of its application: the executor's records ([`crate::timeline`]) |
//! | `POST /api/backoffice/voorvertoning` | handler; a submission of the executor | what a decision ([`Decide`](crate::service::Decide)) would come to, without why unless `?waarom=true`; records nothing |
//! | `POST /api/backoffice/vastleggingen` | handler; for the executor | a fact the executor records ([`Record`](crate::service::Record)) |
//! | `POST /api/backoffice/toezendingen` | handler; a decision of the executor | a copy of a decision ([`SendCopy`](crate::service::SendCopy)) |
//! | `POST /api/backoffice/besluiten` | decider; a submission of the executor | a decision ([`Decide`](crate::service::Decide)) |
//! | `PUT /api/backoffice/klok` | admin | set the clock: `{ "datum": "YYYY-MM-DD" }` |
//! | `POST /api/backoffice/testomgeving/leegmaken` | admin | empty every chronicle, the kept answers and the test clock |
//! | `GET /api/backoffice/beheer/partijen` | admin | per external party what waits for it ([`crate::service::ExternalParty`]) |
//! | `POST /api/backoffice/beheer/vastleggingen` | admin | a fact an external party records |
//! | `POST /api/backoffice/beheer/voorvertoning` | admin; a submission of an external party | what its decision would come to; records nothing |
//! | `POST /api/backoffice/beheer/besluiten` | admin; a submission of an external party | its decision |
//! | `POST /api/backoffice/beheer/toezendingen` | admin; a decision of an external party | a copy of it to the cell it concerns |
//! | `POST /koppeling/v1/vragen` | a linked cell, by its signature | a question to the executor, answered signed ([`crate::link`]); only with a link |
//! | `GET /koppeling/v1/sleutel` | anyone | the public key the server signs with; only with a link |
//!
//! Handling and deciding are apart ([`Level`]): a handler prepares an
//! application (records what is no decision, sends copies, previews a
//! decision and why), and only a decider decides.
//!
//! A citizen acts only for themself. The login field of their application
//! comes from the claim of their account, never from the request, and a
//! submission that refers to a record must refer to one in their own
//! dossier. A record an employee names by id must be in the executor's
//! chronicle, and one the admin panel names in an external party's; one
//! that is not answers 404, the same as one that does not exist, so an id
//! does not tell whether it exists elsewhere.
//!
//! Which groups exist follows from the instance's surface
//! ([`crate::surface::Surface`]): an instance for citizens registers the
//! shared routes and the citizen's; one for the
//! back office the shared routes and those of the back office. A route of
//! the other side is not there, so it answers 404 like any unknown path.
//!
//! A `POST` takes an `Idempotency-Key` header: sent again by the same
//! account with the same request it answers as the first time and records
//! nothing; otherwise it is refused. Without the header every request
//! records anew. An error answers `{ "fout": "<why>" }`; a body that does
//! not parse gets axum's own plain-text rejection.

use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::access::{self, Level, Principal};
use crate::service::{ServiceError, Step, Submit};
use crate::store::{Actor, IdempotencyKey};
use crate::theme::{AccentColor, Title};

mod admin_panel;
mod backoffice;
mod citizen;
mod error;
mod state;
mod test_tools;

use admin_panel::{
    decide_external, external_parties, preview_external, record_external, send_copy_external,
};
use backoffice::{
    chronicle, decide, explain, open_work, outcomes, preview, record, send_copy, tables, timeline,
    work_queue,
};
use citizen::submitter;
pub(crate) use citizen::{
    CitizenResult, case_of, dossier_of, explain_for, forms_for, outcomes_for, submit_for,
    timeline_for,
};
pub use error::ApiError;
use error::ApiResult;
pub use state::AppState;
use test_tools::{clock, reset_test_environment, set_clock};

/// The header that carries a request's [`IdempotencyKey`].
pub const IDEMPOTENCY_KEY: &str = "idempotency-key";

/// The routes of the API on `state`, with the login's routes, for the
/// surface of `state`; the session layer goes around them
/// ([`crate::app`]).
pub fn router(state: AppState) -> Router {
    let shared = Router::new()
        .route("/api/casus", get(case))
        .route("/api/formulier", get(forms))
        .route("/api/klok", get(clock))
        .route("/api/ik", get(me))
        .route_layer(middleware::from_fn_with_state(state.clone(), gate_user));
    let citizen = Router::new()
        .route("/api/dossier", get(dossier))
        .route("/api/dossier/waarom/{id}", get(dossier_explain))
        .route("/api/dossier/uitkomsten/{id}", get(dossier_outcomes))
        .route("/api/dossier/tijdlijn/{id}", get(dossier_timeline))
        .route("/api/indieningen", post(submit))
        .route("/api/formulier/systeem", post(system_values))
        .route_layer(middleware::from_fn_with_state(state.clone(), gate_citizen));
    let backoffice = Router::new()
        .route("/api/backoffice/cellen/{cel}/kroniek", get(chronicle))
        .route("/api/backoffice/werkvoorraad", get(work_queue))
        .route("/api/backoffice/open-werk", get(open_work))
        .route("/api/backoffice/waarom/{id}", get(explain))
        .route("/api/backoffice/uitkomsten/{id}", get(outcomes))
        .route("/api/backoffice/tabellen/{id}", get(tables))
        .route("/api/backoffice/tijdlijn/{id}", get(timeline))
        .route("/api/backoffice/voorvertoning", post(preview))
        .route("/api/backoffice/vastleggingen", post(record))
        .route("/api/backoffice/toezendingen", post(send_copy))
        .route("/api/backoffice/besluiten", post(decide))
        .route("/api/backoffice/klok", put(set_clock))
        .route(
            "/api/backoffice/testomgeving/leegmaken",
            post(reset_test_environment),
        )
        .route_layer(middleware::from_fn_with_state(state.clone(), gate_employee));
    let admin_panel = Router::new()
        .route("/api/backoffice/beheer/partijen", get(external_parties))
        .route(
            "/api/backoffice/beheer/vastleggingen",
            post(record_external),
        )
        .route(
            "/api/backoffice/beheer/voorvertoning",
            post(preview_external),
        )
        .route("/api/backoffice/beheer/besluiten", post(decide_external))
        .route(
            "/api/backoffice/beheer/toezendingen",
            post(send_copy_external),
        )
        .route_layer(middleware::from_fn_with_state(state.clone(), gate_admin));
    let mut routes = Router::new()
        .route("/health", get(|| async { "ok" }))
        // Before any login: the login screen wears the accent too.
        .route("/api/uiterlijk", get(appearance))
        .merge(crate::login::routes())
        .merge(shared);
    if state.surface.serves_citizens() {
        routes = routes.merge(citizen);
    }
    if state.surface.serves_employees() {
        routes = routes.merge(backoffice).merge(admin_panel);
    }
    // Only a linked server answers other servers: without a link the
    // routes are not there, and the server is what it was without one.
    if state.link.is_some() {
        routes = routes.merge(crate::link::Link::routes());
    }
    routes.with_state(state)
}

/// Let the request through when `allowed` holds for its principal, with
/// the principal in its extensions for the handler.
async fn gate(
    principal: Principal,
    allowed: fn(&Principal) -> bool,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if !allowed(&principal) {
        tracing::warn!(sub = %principal.sub(), path = %request.uri().path(), "refused at the gate");
        return Err(access::forbidden());
    }
    request.extensions_mut().insert(principal);
    Ok(next.run(request).await)
}

/// A citizen or an employee.
async fn gate_user(
    principal: Principal,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    gate(principal, Principal::is_user, request, next).await
}

/// A citizen.
async fn gate_citizen(
    principal: Principal,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    gate(principal, Principal::is_citizen, request, next).await
}

/// An employee: a reader or more; the handler checks the level it needs
/// and that the records are the executor's.
async fn gate_employee(
    principal: Principal,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    gate(principal, |p| p.has(Level::Reader), request, next).await
}

/// An admin.
async fn gate_admin(
    principal: Principal,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    gate(principal, |p| p.has(Level::Admin), request, next).await
}

async fn case(State(state): State<AppState>) -> ApiResult {
    case_of(&state).await.map(Json)
}

async fn forms(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> ApiResult {
    forms_for(&state, &principal).await.map(Json)
}

async fn dossier(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> ApiResult {
    dossier_of(&state, &principal).await.map(Json)
}

/// Why a decision of the citizen's own dossier came out so.
async fn dossier_explain(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult {
    explain_for(&state, &principal, &id).await.map(Json)
}

/// What a submission of the citizen's own dossier gives under its own
/// article.
async fn dossier_outcomes(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult {
    outcomes_for(&state, &principal, &id).await.map(Json)
}

/// The timeline of the application a record of the citizen's own dossier
/// belongs to.
async fn dossier_timeline(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult {
    timeline_for(&state, &principal, &id).await.map(Json)
}

/// `value` as JSON.
fn to_value(value: &impl serde::Serialize) -> Result<Value, ApiError> {
    serde_json::to_value(value).map_err(|e| {
        ApiError::from(ServiceError::Internal(format!(
            "the answer does not serialize: {e}"
        )))
    })
}

/// Who is logged in, for a screen to show what they may do: their name,
/// whether they are a citizen and with which identifier, their level on the
/// ladder, for an employee what that level lets them do for the executor
/// (`cellen`, which holds the executor only), and whether they may set the
/// clock. The screen hides what the account may not do; the routes still
/// check every request themselves.
async fn me(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> ApiResult {
    let service = &state.service;
    let cells: Vec<Value> = principal
        .has(Level::Reader)
        .then(|| {
            json!({
                "cel": service.executor(),
                "cel_naam": service.executor_name(),
                "lezen": true,
                "behandelen": principal.has(Level::Handler),
                "beslissen": principal.has(Level::Decider),
            })
        })
        .into_iter()
        .collect();
    Ok(Json(principal.me(
        &state.subject_claim,
        json!({
            "cellen": cells,
            "klok_zetten": principal.has(Level::Admin),
        }),
    )))
}

/// The request's key, or none without the header.
fn key(headers: &HeaderMap) -> Result<Option<IdempotencyKey>, ApiError> {
    let Some(value) = headers.get(IDEMPOTENCY_KEY) else {
        return Ok(None);
    };
    value
        .to_str()
        .map_err(|_| "an idempotency key is visible ASCII, without spaces".to_string())
        .and_then(str::parse)
        .map(Some)
        .map_err(|e| ApiError::new(StatusCode::BAD_REQUEST, e))
}

async fn perform(
    state: &AppState,
    headers: &HeaderMap,
    step: Step,
    actor: &Actor,
) -> CitizenResult {
    let key = key(headers)?;
    Ok(state.service.perform(key, step, actor).await?)
}

/// What the system would fill in a submission under `artikel` of this
/// citizen today, on what the form holds now (`velden`), and what the rule
/// of each check of the UI spec says of it ([`Service::form_preview`]): the
/// form asks it again when the applicant fills a field a source or a rule
/// reads, such as the year an amount or a table depends on. Nothing is
/// recorded.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SystemValues {
    artikel: String,
    #[serde(default)]
    velden: Map<String, Value>,
}

async fn system_values(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Json(mut v): Json<SystemValues>,
) -> ApiResult {
    let citizen = principal.citizen(&state.subject_claim)?;
    // As in a submission, the login field holds the citizen, never what the
    // request says: a source that reads it would otherwise read someone else.
    v.velden.insert(
        state.service.login_field().to_string(),
        Value::from(citizen.subject()),
    );
    let preview = state
        .service
        .form_preview(v.artikel, submitter(&state, &principal, &citizen), v.velden)
        .await?;
    Ok(Json(preview))
}

async fn submit(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    headers: HeaderMap,
    Json(s): Json<Submit>,
) -> ApiResult {
    submit_for(&state, &principal, &headers, s).await.map(Json)
}

/// How the screens look: the accent colour, a theme of the NLDD design
/// system, or `null` when none is set (the screens then wear `donkerblauw`),
/// and the title in their bar, the deployment's or else the case's own.
async fn appearance(State(state): State<AppState>) -> Json<Value> {
    Json(appearance_of(&state))
}

/// [`appearance`] as a value: what anyone may know of how the screens look,
/// and nothing else of the configuration.
fn appearance_of(state: &AppState) -> Value {
    let title = state
        .title
        .as_ref()
        .map_or_else(|| state.service.case_title(), Title::as_str);
    json!({
        "accentkleur": state.accent.map(AccentColor::name),
        "titel": title,
    })
}
