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
//! The other cells of the case are external parties; the admin panel
//! (`/api/backoffice/beheer/...`) lets an admin enter what such a party did,
//! and reaches only that party's records and only what the input needs
//! ([`crate::external`]). What it records is kept as entered through the
//! panel ([`Channel::AdminPanel`](crate::store::Channel::AdminPanel)), by the admin's account.
//!
//! | Method and path | Who | What |
//! |---|---|---|
//! | `GET /health` | anyone | `ok` once the server runs |
//! | `GET /api/uiterlijk` | anyone | the accent colour, the title of the bar (`titel`), and the organisation the process belongs to (`organisatie: { naam, url }`, or `null`) |
//! | `GET /api/casus` | citizen or employee | the case, and today |
//! | `GET /api/formulier` | citizen or employee | the forms, with what the UI spec says of their fields |
//! | `GET /api/klok` | citizen or employee | today, and whether the clock can be set |
//! | `GET /api/ik` | citizen or employee | who is logged in, and what they may do ([`me`]) |
//! | `GET /api/dossier` | citizen | the records about the citizen, in every cell, with what the kern says of them (`stand`) and how far the acts after each of their grants are |
//! | `GET /api/dossier/waarom/{id}` | citizen | why a decision of their dossier came out so |
//! | `GET /api/dossier/tijdlijn/{id}` | citizen; a record of their dossier | the timeline of its application, within the dossier ([`crate::timeline`]) |
//! | `GET /api/dossier/uitkomsten/{id}` | citizen; a submission of their dossier | what it gives under its own article, such as the last day to decide: what its acknowledgement says |
//! | `POST /api/indieningen` | citizen | a submission ([`Submit`]) for themself |
//! | `POST /api/formulier/systeem` | citizen | what the system would fill in a submission on what the form holds now; records nothing |
//! | `GET /api/backoffice/cellen/{cel}/kroniek` | reader; the executor only | the executor's chronicle, with what the kern says of it (`stand`) |
//! | `GET /api/backoffice/werkvoorraad` | reader | the executor's submissions that wait for a decision ([`crate::service::WorkQueue`]) |
//! | `GET /api/backoffice/waarom/{id}` | reader; a decision of the executor | why it came out so |
//! | `GET /api/backoffice/tijdlijn/{id}` | reader; a record the executor sees | the timeline of its application: the executor's records ([`crate::timeline`]) |
//! | `GET /api/backoffice/uitkomsten/{id}` | reader; a submission of the executor | what it gives under its own article ([`backoffice_outcomes`]) |
//! | `GET /api/backoffice/tabellen/{id}` | reader; a submission of the executor | the tables of the UI spec beside it, each row with the records it comes from ([`crate::table`]) |
//! | `POST /api/backoffice/voorvertoning` | decider; a submission of the executor | what a decision ([`Decide`](crate::service::Decide)) would come to, without why unless `?waarom=true` ([`PreviewQuery`](backoffice::PreviewQuery)); records nothing |
//! | `GET /api/backoffice/verzoeken` | reader | the requests the executor's policy made, and whether an answer came back ([`requests`]) |
//! | `POST /api/backoffice/vastleggingen` | decider; for the executor | a fact the executor records ([`Record`](crate::service::Record)) |
//! | `GET /api/backoffice/vervolg` | reader | every grant and how far the acts after it are ([`grants`]) |
//! | `POST /api/backoffice/toezendingen` | decider; a decision of the executor | a copy of a decision ([`SendCopy`](crate::service::SendCopy)) |
//! | `POST /api/backoffice/besluiten` | decider; a submission of the executor | a decision ([`Decide`](crate::service::Decide)) |
//! | `PUT /api/backoffice/klok` | admin | set the clock, test mode only: `{ "datum": "YYYY-MM-DD" }` |
//! | `POST /api/backoffice/testomgeving/leegmaken` | admin; only in test mode, absent otherwise | empty every chronicle, the kept answers and the test clock ([`reset_test_environment`]) |
//! | `GET /api/backoffice/beheer/partijen` | admin | per external party what waits for it ([`crate::service::ExternalParty`]) |
//! | `POST /api/backoffice/beheer/vastleggingen` | admin | a fact an external party records; with `verzoek`, the answer to that open request |
//! | `POST /api/backoffice/beheer/voorvertoning` | admin; a submission of an external party | what its decision would come to, as above; records nothing |
//! | `POST /api/backoffice/beheer/besluiten` | admin; a submission of an external party | its decision |
//! | `POST /api/backoffice/beheer/toezendingen` | admin; a decision of an external party | a copy of it to the cell it concerns |
//!
//! A citizen acts only for themself. The login field of their application
//! comes from the claim of their account, never from the request, and a
//! submission that refers to a record must refer to one in their own
//! dossier. A record an employee names by id must be in the executor's
//! chronicle, and one the admin panel names in an external party's; one
//! that is not answers 404, the same as one that does not exist, so an id
//! does not tell whether it exists elsewhere.
//!
//! The citizen's routes are offered a second time, under `/fsc4b`, to apps
//! of the FSC voor Burgers channel ([`crate::fsc4b`]), when that channel is
//! configured; the handlers below serve both.
//!
//! Which groups exist follows from the instance's surface
//! ([`crate::surface::Surface`]): an instance for citizens registers the
//! shared routes, the citizen's and those of FSC voor Burgers; one for the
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
use crate::link::Link;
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
    backoffice_explain, backoffice_outcomes, backoffice_tables, backoffice_timeline, chronicle,
    decide, draft_explanation, grants, preview, record, requests, send_copy, work_queue,
};
pub(crate) use citizen::{
    CitizenResult, case_of, dossier_of, explain_for, forms_for, submit_for, timeline_for,
};
use citizen::{door_het_systeem, submitter};
pub use error::ApiError;
use error::ApiResult;
pub use state::{AppState, Organisation};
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
    let mut backoffice = Router::new()
        .route("/api/backoffice/cellen/{cel}/kroniek", get(chronicle))
        .route("/api/backoffice/werkvoorraad", get(work_queue))
        .route("/api/backoffice/besluiten", post(decide))
        .route("/api/backoffice/voorvertoning", post(preview))
        .route("/api/backoffice/waarom/{id}", get(backoffice_explain))
        .route("/api/backoffice/uitkomsten/{id}", get(backoffice_outcomes))
        .route("/api/backoffice/tabellen/{id}", get(backoffice_tables))
        .route("/api/backoffice/tijdlijn/{id}", get(backoffice_timeline))
        .route("/api/backoffice/verzoeken", get(requests))
        .route("/api/backoffice/vastleggingen", post(record))
        .route("/api/backoffice/vervolg", get(grants))
        .route("/api/backoffice/toezendingen", post(send_copy))
        .route("/api/backoffice/klok", put(set_clock));
    // Emptying the setup exists only where the clock can be set: in test
    // mode. In stable mode the route is not there at all.
    if state.clock.is_some() {
        backoffice = backoffice.route(
            "/api/backoffice/testomgeving/leegmaken",
            post(reset_test_environment),
        );
    }
    // Without Vlam the route is not there, and the screens offer no draft.
    if state.vlam.is_some() {
        backoffice = backoffice.route(
            "/api/backoffice/concepttoelichting",
            post(draft_explanation),
        );
    }
    let backoffice =
        backoffice.route_layer(middleware::from_fn_with_state(state.clone(), gate_employee));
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
        .route_layer(middleware::from_fn_with_state(state.clone(), gate_entering));
    // The server of an external party: its staff enter what the party does,
    // and nothing of the executor's back office exists. The clock and the
    // reset stay, for an admin in test mode.
    let mut party_tools = Router::new().route("/api/backoffice/klok", put(set_clock));
    if state.clock.is_some() {
        party_tools = party_tools.route(
            "/api/backoffice/testomgeving/leegmaken",
            post(reset_test_environment),
        );
    }
    let party_tools =
        party_tools.route_layer(middleware::from_fn_with_state(state.clone(), gate_employee));
    let fsc4b = state
        .fsc4b
        .as_ref()
        .map_or_else(Router::new, |f| crate::fsc4b::routes(f));
    let mut routes = Router::new()
        .route("/health", get(|| async { "ok" }))
        // Before any login: the login screen wears the accent too.
        .route("/api/uiterlijk", get(appearance))
        .merge(state.login.routes(state.surface))
        .merge(shared);
    if state.organisation.is_some() {
        routes = routes.route("/auth/organisatie", get(crate::login::organisation_handoff));
    }
    if state.surface.serves_citizens() {
        routes = routes.merge(citizen).merge(fsc4b);
    }
    if state.surface.serves_employees() {
        routes = if state.service.party().is_some() {
            routes.merge(party_tools).merge(admin_panel)
        } else {
            routes.merge(backoffice).merge(admin_panel)
        };
    }
    if state.surface.serves_employees() {
        routes = routes.route(crate::link::PARTIES_PATH, get(crate::link::parties));
    }
    if state.link.is_some() {
        routes = routes.merge(Link::routes());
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

/// A citizen. After a login through Keycloak on a case with a login step of
/// its own, the step logs the citizen in once per session first, so the
/// authentication the case requires is recorded before anything else
/// ([`crate::login::record_step_login`]).
async fn gate_citizen(
    State(state): State<AppState>,
    session: tower_sessions::Session,
    principal: Principal,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if principal.is_citizen() {
        crate::login::record_step_login(&state, &session, &principal).await?;
    }
    gate(principal, |p| p.is_citizen(), request, next).await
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

/// Who enters what an external party does: an admin, in the admin panel of
/// the executor's server; on the server of the party itself its own staff,
/// from the employee who decides upward.
async fn gate_entering(
    State(state): State<AppState>,
    principal: Principal,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let allowed: fn(&Principal) -> bool = if state.service.party().is_some() {
        |p| p.has(Level::Decider)
    } else {
        |p| p.has(Level::Admin)
    };
    gate(principal, allowed, request, next).await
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
/// ladder, and for an employee what that level lets them do for the
/// executor (`cellen`, which holds the executor only), and whether they may
/// enter the acts of external parties in the admin panel. The screen hides
/// what the account may not do; the routes still check every request
/// themselves.
async fn me(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
) -> ApiResult {
    // The name is only shown; a login or a statement that does not give it
    // leaves it out.
    let name = principal.name();
    let citizen = principal.citizen(&state.subject_claim).ok();
    let service = &state.service;
    // On the server of an external party nobody reads or decides for the
    // executor: its staff enter what their own party does.
    let cells: Vec<Value> = (principal.has(Level::Reader) && service.party().is_none())
        .then(|| {
            json!({
                "cel": service.executor(),
                "cel_naam": service.executor_name(),
                "lezen": true,
                "beslissen": principal.has(Level::Decider),
            })
        })
        .into_iter()
        .collect();
    Ok(Json(json!({
        "sub": principal.sub(),
        "naam": name,
        "burger": principal.is_citizen(),
        "identiteit": citizen.as_ref().map(access::Citizen::subject),
        "niveau": principal.level().map(Level::name),
        "cellen": cells,
        "partijen_invoeren": match service.party() {
            Some(_) => principal.has(Level::Decider),
            None => principal.has(Level::Admin),
        },
        "partij": service.party().map(|cel| json!({
            "cel": cel,
            "cel_naam": service.cell_name(cel),
        })),
        "klok_zetten": principal.has(Level::Admin) && state.clock.is_some(),
        // The route exists on the executor's server only.
        "concepttoelichting": principal.has(Level::Decider)
            && state.vlam.is_some()
            && state.service.party().is_none(),
    })))
}

/// Why a decision of the citizen's own dossier came out so.
async fn dossier_explain(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult {
    explain_for(&state, &principal, &id).await.map(Json)
}

/// What a submission in the citizen's own dossier gives under its own article,
/// as [`backoffice_outcomes`]: the outputs, values only, naming no record.
async fn dossier_outcomes(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult {
    let citizen = principal.citizen(&state.subject_claim)?;
    let dossier = state.service.dossier(citizen.subject()).await?;
    if !dossier.holds(&id) {
        return Err(ApiError::not_yours("submission in your dossier"));
    }
    Ok(Json(state.service.outcomes(&id).await?))
}

/// The timeline of the application a record of the citizen's own dossier
/// belongs to ([`crate::timeline`]): only records of that dossier, and no
/// next step that names another record.
async fn dossier_timeline(
    State(state): State<AppState>,
    Extension(principal): Extension<Principal>,
    Path(id): Path<String>,
) -> ApiResult {
    timeline_for(&state, &principal, &id).await.map(Json)
}

/// `value` as JSON.
fn to_value(value: &impl serde::Serialize) -> Result<Value, ApiError> {
    serde_json::to_value(value).map_err(|e| ServiceError::Internal(e.to_string()).into())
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
    let answer = state.service.perform(key, step, actor).await?;
    // The step may have made a record a linked cell is to receive.
    if let Some(link) = &state.link {
        link.wake();
    }
    Ok(answer)
}

/// A citizen submits for themself: the login field is theirs, and a
/// reference goes to a record of their own dossier.
/// What the system would fill in a submission under `artikel` of this
/// citizen today, on what the form holds now (`velden`): the form asks it
/// again when the applicant fills a field a source reads, such as the year
/// an amount or a table depends on. Nothing is recorded.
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
    Json(v): Json<SystemValues>,
) -> ApiResult {
    let citizen = principal.citizen(&state.subject_claim)?;
    let values = state
        .service
        .system_preview(v.artikel, submitter(&state, &principal, &citizen), v.velden)
        .await?;
    Ok(Json(Value::Object(values)))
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
/// and nothing else of the configuration. FSC voor Burgers gives the same
/// (`GET /fsc4b/uiterlijk`).
pub(crate) fn appearance_of(state: &AppState) -> Value {
    let title = state
        .title
        .as_ref()
        .map_or_else(|| state.service.case_title(), Title::as_str);
    let organisation = state
        .organisation
        .as_ref()
        .map(|o| json!({ "naam": o.name, "url": o.url }));
    json!({
        "accentkleur": state.accent.map(AccentColor::name),
        "titel": title,
        "organisatie": organisation,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use super::citizen::{
        login_claims, only_visible_records, with_login_field_by_system, without_login_offer,
    };
    use super::*;

    #[test]
    fn a_refusal_a_form_can_cause_answers_with_its_structure_beside_the_reason() {
        use regelrecht_cel::{Weigering, Weigeringsoort};
        let w = Weigering::new(
            Weigeringsoort::OntbreektInAanvraag,
            "laatste_verlofdag",
            "leerplichtwet_1969#13a",
            "the application lacks 'laatste_verlofdag'",
        );
        let e = ApiError::from(ServiceError::Geweigerd(w));
        assert_eq!(e.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = e.body();
        assert_eq!(body["weigering"]["soort"], "ontbreekt_in_aanvraag");
        assert_eq!(body["weigering"]["artikel"], "leerplichtwet_1969#13a");
        assert!(
            body["fout"]
                .as_str()
                .is_some_and(|f| f.starts_with("refused: "))
        );
    }

    #[test]
    fn a_full_server_answers_503_with_its_reason() {
        let e = ApiError::from(ServiceError::AtCapacity);
        assert_eq!(e.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(
            e.body()["fout"]
                .as_str()
                .is_some_and(|f| f.contains("try again")),
            "{}",
            e.body()
        );
    }

    #[test]
    fn the_forms_offer_no_identifiers_to_log_in_with() {
        let mut forms = json!({
            "indieningen": {
                "a#1": { "soort": "AANVRAAG", "inloggen": { "keuzes": ["999990019"] } },
                "a#2": { "soort": "BEZWAAR" },
            },
            "besluiten": {},
        });
        without_login_offer(&mut forms);
        assert_eq!(
            forms["indieningen"],
            json!({ "a#1": { "soort": "AANVRAAG" }, "a#2": { "soort": "BEZWAAR" } })
        );
    }

    #[test]
    fn the_login_field_of_a_case_with_its_own_login_is_filled_by_the_login() {
        let mut forms = json!({
            "indieningen": {
                "a#1": {
                    "velden": [{ "naam": "kvk_nummer" }, { "naam": "kenteken" }],
                    "systeem": { "dagtekening": { "soort": "datum" } },
                },
                "a#2": { "velden": [{ "naam": "kenteken" }], "systeem": {} },
                "a#3": {
                    "velden": [{ "naam": "kvk_nummer" }],
                    "systeem": { "kvk_nummer": { "soort": "inloggen", "inlog": "naam" } },
                },
            },
        });
        with_login_field_by_system(&mut forms, "kvk_nummer");
        assert_eq!(
            forms["indieningen"]["a#1"]["systeem"],
            json!({ "dagtekening": { "soort": "datum" }, "kvk_nummer": { "soort": "inloggen" } })
        );
        // A form that does not ask it gets nothing; what the kern says stays.
        assert_eq!(forms["indieningen"]["a#2"]["systeem"], json!({}));
        assert_eq!(
            forms["indieningen"]["a#3"]["systeem"]["kvk_nummer"],
            json!({ "soort": "inloggen", "inlog": "naam" })
        );
    }

    #[tokio::test]
    async fn a_case_without_a_login_of_its_own_keeps_its_forms_as_the_kern_gives_them() {
        use crate::clock::ControllableClock;
        use crate::store::memory::InMemoryStore;
        let (corpus, _) =
            crate::case::load(std::path::Path::new(crate::config::DEFAULT_MANIFEST)).unwrap();
        assert!(corpus.casus.inloggen.is_none());
        let store = Arc::new(InMemoryStore::new());
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        let service = crate::service::Service::start(corpus, store as _, clock)
            .await
            .unwrap();
        let mut before = service.forms().await.unwrap();
        without_login_offer(&mut before);
        let mut after = before.clone();
        with_login_field_by_system(&mut after, service.login_field());
        assert_eq!(after, before);
        // The kern itself marks the login field there, from the UI spec.
        let application = service.application_article();
        assert_eq!(
            before["indieningen"][application]["systeem"][service.login_field()]["soort"],
            "inloggen"
        );
    }

    #[test]
    fn the_forms_name_only_visible_records() {
        let mut forms = json!({ "eigen_velden": { "mine": ["a"], "theirs": ["b"] } });
        only_visible_records(&mut forms, &BTreeSet::from(["mine".to_string()]));
        assert_eq!(forms["eigen_velden"], json!({ "mine": ["a"] }));
    }

    #[test]
    fn a_field_filled_from_the_login_takes_the_identifier_or_the_name_and_nothing_else() {
        use std::collections::{BTreeMap, BTreeSet};
        let principal = Principal::new(
            "burger-1".into(),
            BTreeSet::from(["regelhet-burger".to_string()]),
            BTreeMap::from([
                ("bsn".to_string(), json!("999990032")),
                ("telefoon".to_string(), json!("0600000000")),
            ]),
            crate::store::Channel::TestLogin,
        )
        .with_name(Some("Anna Voorbeeld".into()));
        let inlog = login_claims(&principal, "bsn_aanvrager", "999990032");
        // Only what every UI spec that starts may ask: no other claim.
        assert_eq!(
            inlog,
            serde_json::from_value::<Map<String, Value>>(json!({
                "naam": "Anna Voorbeeld",
                "bsn_aanvrager": "999990032",
            }))
            .unwrap()
        );
    }
}
