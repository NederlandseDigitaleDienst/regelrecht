//! The test login: it writes the session keys of `regelrecht_auth`, with
//! whatever roles and claims it is sent, or for the simulated DigiD a citizen with the number and name it is
//! sent. With it the made-up accounts the login screen offers (personas).

use std::collections::{BTreeMap, BTreeSet};

use axum::Json;
use axum::extract::{OriginalUri, State};
use axum::http::{StatusCode, Uri};
use axum::response::Redirect;
use serde::Deserialize;
use serde_json::{Value, json};
use tower_sessions::Session;

use crate::access::{CITIZEN, Level};
use crate::api::{ApiError, AppState};
use crate::identity::{Identifier, Kind, TEST_CITIZENS};

use super::{Host, SessionAccount, write_session};

/// What `POST /auth/testlogin` takes: a citizen by number and name, or an
/// account with whatever roles and claims. A body with both shapes' fields
/// fits neither and is refused.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub(super) enum TestLoginRequest {
    Simulated(SimulatedLogin),
    Step(StepLogin),
    Account(TestLogin),
}

/// A login of the simulated DigiD or eHerkenning: the applicant's number
/// (`nummer`, or `bsn` as before) and name, nothing else. Which number it is
/// follows from the case ([`Identifier`]). The server makes the account
/// itself, with the citizen's role only, so a request cannot add a role to
/// it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SimulatedLogin {
    #[serde(alias = "bsn")]
    nummer: String,
    naam: String,
}

/// A login through the login step of the case (`inloggen.inlogstap`), as
/// with eHerkenning: a user name the step's cell issued, and the password
/// of the simulation. The cell answers whether that user may act for the
/// service, and records the authentication when it may
/// ([`crate::service::Service::log_in`]).
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StepLogin {
    gebruikersnaam: String,
    wachtwoord: String,
}

/// The longest name the simulated DigiD takes, in characters.
const MAX_NAME_CHARS: usize = 100;

/// The fictional names of the citizens of the test login, in the order of
/// [`TEST_CITIZENS`].
const TEST_CITIZEN_NAMES: [&str; 2] = ["Anna Voorbeeld", "Bram Proef"];

// A citizen without a name would drop out of the list in silence.
const _: () = assert!(TEST_CITIZEN_NAMES.len() == TEST_CITIZENS.len());

/// The made-up names of the employees of the test login: the handler, the
/// decider and the admin.
const TEST_HANDLER_NAME: &str = "Bas Bedacht";
const TEST_DECIDER_NAME: &str = "Carla Fictief";
const TEST_ADMIN_NAME: &str = "Daan Verzonnen";

/// A test login: the account, its realm roles and its claims.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TestLogin {
    sub: String,
    #[serde(default)]
    rollen: BTreeSet<String>,
    #[serde(default)]
    claims: BTreeMap<String, Value>,
    #[serde(default)]
    naam: Option<String>,
}

/// `POST /auth/testlogin`: a session for the account in the body, as the
/// OIDC callback of `regelrecht_auth` would have made it, or for a citizen
/// of the simulated DigiD.
pub(super) async fn test_login<S: Host>(
    State(state): State<S>,
    session: Session,
    Json(request): Json<TestLoginRequest>,
) -> Result<Json<Value>, ApiError> {
    let login = match request {
        TestLoginRequest::Account(login) => {
            // With a login step only that step logs an applicant in: an
            // account form would make a citizen without the authentication
            // the case requires.
            if state.has_login_step() && login.rollen.contains(CITIZEN) {
                return Err(ApiError::new(
                    StatusCode::BAD_REQUEST,
                    "In deze casus logt een aanvrager in via de inlogstap.",
                ));
            }
            checked_account(&state.identifier(), login)
                .map_err(|m| ApiError::new(StatusCode::BAD_REQUEST, &m))?
        }
        TestLoginRequest::Simulated(simulated) => simulated_citizen(&state, &simulated)?,
        TestLoginRequest::Step(step) => {
            serves_citizens(&state)?;
            let (number, name) = state
                .step_log_in(step.gebruikersnaam.trim(), &step.wachtwoord)
                .await?;
            tracing::info!(gebruikersnaam = %step.gebruikersnaam.trim(), "login through the login step");
            applicant(&state.identifier(), &number, &name)
        }
    };
    if login.sub.trim().is_empty() {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            "a test login needs a `sub`",
        ));
    }
    write_session(
        &session,
        &SessionAccount {
            sub: &login.sub,
            roles: &login.rollen,
            claims: &login.claims,
            name: login.naam.as_deref().unwrap_or(&login.sub),
        },
    )
    .await?;
    tracing::info!(sub = %login.sub, roles = ?login.rollen, "test login");
    Ok(Json(json!({ "sub": login.sub, "rollen": login.rollen })))
}

/// The account of an applicant of the simulated login: the citizen's role
/// and nothing else, their number under the subject claim, and their name.
/// Refused for a case with a login step: there only the step logs in, as
/// it records the authentication the case requires.
fn simulated_citizen(state: &impl Host, simulated: &SimulatedLogin) -> Result<TestLogin, ApiError> {
    serves_citizens(state)?;
    let bad = |message: &str| ApiError::new(StatusCode::BAD_REQUEST, message);
    if state.has_login_step() {
        return Err(bad(
            "In deze casus logt u in met een gebruikersnaam van de inlogstap, niet met een nummer.",
        ));
    }
    let identifier = state.identifier();
    let number = identifier.parse(&simulated.nummer).map_err(bad)?;
    let name = check_name(&simulated.naam).map_err(|m| bad(&m))?;
    Ok(applicant(&identifier, &number, name))
}

/// An account of the test login as it came in, with every number it
/// carries under an identifying claim checked as the simulated login checks
/// a typed one ([`Identifier::parse`]): a BSN of the test range, a KvK
/// number of eight digits. That covers the instance's own claim and every
/// claim of a known kind, so no claim of a session holds a number the
/// simulated login would refuse. Without the check the account form would let a real BSN into a session
/// under such a claim. An account without one, such as an employee's,
/// passes unchanged. The `sub` stays free text: it is the account, not a
/// number this check knows the kind of.
///
/// # Errors
///
/// A message for the caller when such a claim holds no valid number.
fn checked_account(identifier: &Identifier, mut login: TestLogin) -> Result<TestLogin, String> {
    let checked: Vec<Identifier> = login
        .claims
        .keys()
        .map(|claim| Identifier::for_claim(claim))
        .filter(|i| i.claim() == identifier.claim() || i.kind() != Kind::Other)
        .collect();
    for claim in checked {
        let text = match &login.claims[claim.claim()] {
            Value::String(s) => s.clone(),
            Value::Number(n) => n.to_string(),
            _ => {
                return Err(format!(
                    "Zet onder de claim `{}` van een testlogin een nummer, als tekst of als getal.",
                    claim.claim()
                ));
            }
        };
        let number = claim.parse(&text)?;
        login
            .claims
            .insert(claim.claim().to_owned(), Value::from(number));
    }
    Ok(login)
}

/// `Ok` on an instance that serves citizens, `404` elsewhere.
fn serves_citizens(state: &impl Host) -> Result<(), ApiError> {
    if state.surface().serves_citizens() {
        return Ok(());
    }
    Err(ApiError::new(
        StatusCode::NOT_FOUND,
        "this instance serves no citizens",
    ))
}

/// The account of an applicant with `number` under the claim of
/// `identifier`, and `name`: the citizen's role and nothing else.
fn applicant(identifier: &Identifier, number: &str, name: &str) -> TestLogin {
    TestLogin {
        sub: identifier.subject(number),
        rollen: BTreeSet::from([CITIZEN.to_owned()]),
        claims: BTreeMap::from([(identifier.claim().to_owned(), Value::from(number))]),
        naam: Some(name.to_owned()),
    }
}

/// The name of the simulated login, trimmed, or a message for the
/// applicant.
fn check_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Vul een naam in.".to_owned());
    }
    if name.chars().count() > MAX_NAME_CHARS {
        return Err(format!(
            "Een naam is hoogstens {MAX_NAME_CHARS} tekens lang."
        ));
    }
    // A name goes into the session and onto every screen that shows it.
    if name.chars().any(char::is_control) {
        return Err("Een naam bestaat uit letters, spaties en leestekens.".to_owned());
    }
    Ok(name)
}

/// `GET /auth/simulatie`: what the simulated login of the citizens' side
/// asks. The number that identifies an applicant (`identiteit`: its claim,
/// label, kind and digits) and, for a case with a login step, what that
/// step offers (`inlogstap`: the cell, the service, the password of the
/// simulation and the user names), else `null`. There only beside the
/// test login, on an instance that serves citizens.
pub(super) async fn simulation<S: Host>(State(state): State<S>) -> Result<Json<Value>, ApiError> {
    serves_citizens(&state)?;
    let offer = state.login_offer().await?;
    Ok(Json(json!({
        "identiteit": state.identifier().describe(),
        "inlogstap": offer,
    })))
}

/// `GET /auth/logout` beside the test login: end the session and go back to
/// the start of the app, where a screen to get in waits. The start is the
/// path the server is mounted under: what the request's own path has in
/// front of `/auth/logout` (`/regelhet` behind the poc portal), or `/`.
/// The shared handler of `regelrecht_auth` sends a server without
/// `BASE_URL` to `//`, which a browser reads as a host and cannot open; the
/// test login has no `BASE_URL` and nowhere else to send anyone to.
pub(super) async fn test_logout(
    OriginalUri(original): OriginalUri,
    uri: Uri,
    session: Session,
) -> Result<Redirect, ApiError> {
    session
        .flush()
        .await
        .map_err(|e| ApiError::internal("ending the session of a test login", e))?;
    Ok(Redirect::to(start_of(original.path(), uri.path())))
}

/// The start of the app for a request to `routed` (its path as the router
/// of the app sees it) that arrived at `original`: what `original` has in
/// front of `routed`, or `/` when that is nothing.
fn start_of<'a>(original: &'a str, routed: &str) -> &'a str {
    match original.strip_suffix(routed) {
        Some(prefix) if !prefix.is_empty() => prefix,
        _ => "/",
    }
}

/// `GET /auth/testpersonen`: the accounts a test login can take, each as
/// `POST /auth/testlogin` takes it, with what it is (`soort`: `burger`,
/// `medewerker` or `beheerder`) so a screen can name it. Two citizens with
/// a made-up name and a made-up number of the test range; a decider of the
/// executor and an admin, who also enters what the external parties do,
/// each with a made-up name too.
/// Derived from the case, so another case gets its own, and only those of
/// the sides the
/// surface serves: the citizens on the instance for citizens, the employees
/// and the admin on the back office. There only beside the test login.
pub(super) async fn test_personas<S: Host>(State(state): State<S>) -> Json<Value> {
    Json(Value::Array(state.test_personas().await))
}

/// The accounts of the test login of a process: see [`test_personas`].
pub fn process_personas(state: &AppState) -> Vec<Value> {
    let surface = state.surface();
    let mut personas = Vec::new();
    if surface.serves_citizens() {
        personas.extend(applicant_personas(state));
    }
    if surface.serves_employees() {
        personas.extend(employee_personas(state));
    }
    personas
}

/// The citizens of the test login, with a made-up name and a made-up number
/// of the test range under the claim `claim`.
pub fn citizen_personas(claim: &str) -> impl Iterator<Item = Value> + '_ {
    TEST_CITIZENS
        .iter()
        .zip(TEST_CITIZEN_NAMES)
        .map(move |(bsn, name)| {
            json!({
                "soort": "burger",
                "sub": format!("burger-{bsn}"),
                "rollen": [CITIZEN],
                "claims": { claim: bsn },
                "identiteit": bsn,
                "naam": name,
            })
        })
}

/// The applicants of the test login of a process. A case that identifies
/// them by BSN gets the test citizens ([`citizen_personas`]). A case that
/// logs in on another key, such as a KvK number, gets the numbers of that
/// key in what its cells record before the first step, with the name a
/// record beside them gives: the businesses of the Chamber of Commerce
/// cell, say. A case with a login step gets none: there one logs in with a
/// user name of the step (`GET /auth/simulatie`).
fn applicant_personas(state: &AppState) -> Vec<Value> {
    let identifier = state.identifier();
    let service = state.service();
    if service.login_step().is_some() {
        return Vec::new();
    }
    match (identifier.kind(), service.login()) {
        (Kind::Bsn, _) => citizen_personas(identifier.claim()).collect(),
        // Another number than a BSN, without a login in the case to say
        // where such numbers are: the screen asks for one.
        (_, None) => Vec::new(),
        (_, Some(login)) => service
            .begin_identities(&login.sleutel)
            .iter()
            .filter(|(number, _)| identifier.parse(number).is_ok())
            .map(|(number, name)| {
                json!({
                    "soort": "burger",
                    "sub": identifier.subject(number),
                    "rollen": [CITIZEN],
                    "claims": { identifier.claim(): number },
                    "identiteit": number,
                    "label": identifier.label(),
                    "naam": name,
                })
            })
            .collect(),
    }
}

/// The employees of the test login, each with a made-up name: a handler and
/// a decider of the executor, each with their step of the ladder and nothing
/// else, and an admin.
fn employee_personas(state: &AppState) -> Vec<Value> {
    let service = state.service();
    let cell = service.executor();
    let cell_name = service.cell_name(cell);
    let mut personas: Vec<Value> = [
        (Level::Handler, TEST_HANDLER_NAME),
        (Level::Decider, TEST_DECIDER_NAME),
    ]
    .into_iter()
    .map(|(level, name)| {
        json!({
            "soort": "medewerker",
            "sub": format!("{}-{cell}", level.name()),
            "rollen": [level.role()],
            "niveau": level.name(),
            "naam": name,
            "cel": cell,
            "cel_naam": cell_name,
        })
    })
    .collect();
    personas.push(json!({
        "soort": "beheerder",
        "sub": "beheerder",
        "rollen": [Level::Admin.role()],
        "niveau": Level::Admin.name(),
        "naam": TEST_ADMIN_NAME,
    }));
    personas
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::access::CITIZEN;
    use crate::identity::Identifier;

    fn account(claims: &Value) -> TestLogin {
        serde_json::from_value(json!({ "sub": "x", "rollen": [CITIZEN], "claims": claims }))
            .unwrap()
    }

    #[test]
    fn the_start_is_what_the_path_has_in_front_of_the_route() {
        assert_eq!(start_of("/auth/logout", "/auth/logout"), "/");
        assert_eq!(
            start_of("/regelhet/auth/logout", "/auth/logout"),
            "/regelhet"
        );
        assert_eq!(start_of("/a/b/auth/logout", "/auth/logout"), "/a/b");
    }

    #[test]
    fn the_account_form_takes_only_a_number_the_simulated_login_takes() {
        let bsn = Identifier::for_claim(crate::identity::BSN);
        // A BSN of the test range passes, also as a JSON number, trimmed.
        let ok = checked_account(&bsn, account(&json!({ "bsn": " 999990032 " }))).unwrap();
        assert_eq!(ok.claims["bsn"], json!("999990032"));
        let ok = checked_account(&bsn, account(&json!({ "bsn": 999990032 }))).unwrap();
        assert_eq!(ok.claims["bsn"], json!("999990032"));
        // Outside the test range, failing the eleven test, or not a number.
        for claims in [
            json!({ "bsn": "123456782" }),
            json!({ "bsn": "999990033" }),
            json!({ "bsn": "abc" }),
            json!({ "bsn": ["999990032"] }),
        ] {
            assert!(checked_account(&bsn, account(&claims)).is_err(), "{claims}");
        }
        // An employee carries no number and passes unchanged.
        let employee = checked_account(&bsn, account(&json!({}))).unwrap();
        assert!(employee.claims.is_empty());
        // A KvK case checks the KvK number.
        let kvk = Identifier::for_claim(crate::identity::KVK);
        assert!(checked_account(&kvk, account(&json!({ "kvk_nummer": "1234" }))).is_err());
        assert!(checked_account(&kvk, account(&json!({ "kvk_nummer": "90123456" }))).is_ok());
        // A claim of a known kind is checked on an instance with another
        // claim too.
        assert!(checked_account(&bsn, account(&json!({ "kvk_nummer": "x" }))).is_err());
        assert!(checked_account(&kvk, account(&json!({ "bsn": "123456782" }))).is_err());
        // The instance's own claim of no known kind is still checked.
        let other = Identifier::for_claim("klantnummer");
        assert!(checked_account(&other, account(&json!({ "klantnummer": "a b" }))).is_err());
    }
}
