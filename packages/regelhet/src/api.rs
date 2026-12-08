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
//! route reads their chronicles.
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
//! | `POST /api/indieningen` | citizen | a submission ([`Submit`]) for themself |
//! | `POST /api/formulier/systeem` | citizen | what the system would fill in a submission on what the form holds now, and what the rules of the UI spec's checks say of it; records nothing |
//! | `GET /api/backoffice/cellen/{cel}/kroniek` | reader; the executor only | the executor's chronicle, with what the kern says of it (`stand`) |
//! | `GET /api/backoffice/werkvoorraad` | reader | the executor's submissions that wait for a decision ([`crate::service::WorkQueue`]) |
//! | `POST /api/backoffice/besluiten` | decider; a submission of the executor | a decision ([`Decide`](crate::service::Decide)) |
//! | `PUT /api/backoffice/klok` | admin | set the clock: `{ "datum": "YYYY-MM-DD" }` |
//!
//! Handling and deciding are apart ([`Level`]): only a decider decides.
//!
//! A citizen acts only for themself. The login field of their application
//! comes from the claim of their account, never from the request, and a
//! submission that refers to a record must refer to one in their own
//! dossier. A record an employee names by id must be in the executor's
//! chronicle; one that is not answers 404, the same as one that does not exist, so an id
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

use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::access::{self, Level, Principal};
use crate::service::{Step, Submit};
use crate::store::{Actor, IdempotencyKey};
use crate::theme::{AccentColor, Title};

mod backoffice;
mod citizen;
mod error;
mod state;
mod test_tools;

use backoffice::{chronicle, decide, work_queue};
use citizen::submitter;
pub(crate) use citizen::{CitizenResult, case_of, dossier_of, forms_for, submit_for};
pub use error::ApiError;
use error::ApiResult;
pub use state::AppState;
use test_tools::{clock, set_clock};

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
        .route("/api/indieningen", post(submit))
        .route("/api/formulier/systeem", post(system_values))
        .route_layer(middleware::from_fn_with_state(state.clone(), gate_citizen));
    let backoffice = Router::new()
        .route("/api/backoffice/cellen/{cel}/kroniek", get(chronicle))
        .route("/api/backoffice/werkvoorraad", get(work_queue))
        .route("/api/backoffice/besluiten", post(decide))
        .route("/api/backoffice/klok", put(set_clock))
        .route_layer(middleware::from_fn_with_state(state.clone(), gate_employee));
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
        routes = routes.merge(backoffice);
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
