//! Logging in through the case's own login step: the account logged in,
//! and the process records the authentication in its own chronicle, once
//! per account and session.

use axum::http::StatusCode;
use serde_json::{Value, json};
use tower_sessions::Session;

use crate::access::Principal;
use crate::api::{ApiError, AppState};
use crate::service::LoginOutcome;
use crate::store::{Channel, IdempotencyKey};

use super::Host;

/// What the applicant reads when the step authorizes the user for no
/// access to the service.
const NOT_AUTHORIZED: &str = "De erkende dienst geeft deze gebruiker geen toegang tot deze dienst.";

/// A login through the login step of the process's case: the step's cell
/// checks the user name and the password and records the authentication
/// in a commit; its claims give the number under the case's login key
/// (`inloggen.sleutel`) and, when it asserts one, the name. The number and
/// the name of whoever logged in.
///
/// # Errors
///
/// `400` with a message for the applicant when the step refuses: a wrong
/// password, or a user the register does not authorize for the service;
/// and what the service refuses.
pub async fn process_step_log_in(
    state: &AppState,
    user: &str,
    password: &str,
    actor: &crate::store::Actor,
) -> Result<(String, String), ApiError> {
    step_log_in_once(state, user, password, None, actor).await
}

/// [`process_step_log_in`] under `key`, for a login through Keycloak
/// ([`crate::service::Service::log_in_once`]).
async fn step_log_in_once(
    state: &AppState,
    user: &str,
    password: &str,
    key: Option<IdempotencyKey>,
    actor: &crate::store::Actor,
) -> Result<(String, String), ApiError> {
    let bad = |message: &str| ApiError::new(StatusCode::BAD_REQUEST, message);
    let service = state.service();
    let Some(login) = service.login().filter(|_| service.login_step().is_some()) else {
        return Err(bad("Deze casus heeft geen inlogstap."));
    };
    let claims = match service
        .log_in_once(user, password, key, actor)
        .await
        .map_err(ApiError::from)?
    {
        LoginOutcome::LoggedIn(claims) => claims,
        LoginOutcome::WrongPassword => {
            return Err(bad(&format!(
                "Het wachtwoord klopt niet. In deze simulatie is het {}.",
                regelrecht_poc_chronolexografie::inlogstap::WACHTWOORD
            )));
        }
        LoginOutcome::NotAuthorized => {
            return Err(bad(NOT_AUTHORIZED));
        }
    };
    let number = asserted_number(state, &login.sleutel, &claims)?;
    let name = login
        .naam
        .as_deref()
        .and_then(|n| claims.get(n).and_then(Value::as_str))
        .map(str::to_owned)
        .or_else(|| {
            service
                .begin_identities(&login.sleutel)
                .into_iter()
                .find(|(v, _)| *v == number)
                .and_then(|(_, n)| n)
        })
        .unwrap_or_else(|| user.to_owned());
    Ok((number, name))
}

/// The number `claims` of the login step assert under the case's login key
/// `sleutel`, checked as a typed one would be.
///
/// # Errors
///
/// `500` when the claims hold no valid number there, with the cause in the
/// log: a case whose register holds no valid number is a mistake in the case.
fn asserted_number(
    state: &AppState,
    sleutel: &str,
    claims: &serde_json::Map<String, Value>,
) -> Result<String, ApiError> {
    let asserted = match claims.get(sleutel) {
        Some(Value::String(s)) => Some(s.clone()),
        Some(Value::Number(n)) => Some(n.to_string()),
        _ => None,
    };
    asserted
        .and_then(|n| state.identifier().parse(&n).ok())
        .ok_or_else(|| {
            ApiError::internal(
                "the login step of the case asserts no valid number under its login key; the cause is in the case",
                sleutel,
            )
        })
}

/// What the step asserts for `user`, without recording: `Ok(None)` when it
/// asserts `number`, so the login may be recorded; otherwise the outcome
/// the session notes, a refusal or the number the step asserts instead.
async fn compare_step_number(
    state: &AppState,
    user: &str,
    number: &str,
) -> Result<Option<Value>, ApiError> {
    let service = state.service();
    let Some(login) = service.login() else {
        return Ok(Some(json!({ "geweigerd": "geen inlogstap" })));
    };
    let Some(claims) = service.step_claims(user).await.map_err(ApiError::from)? else {
        tracing::warn!(user, "the login step refused the account of Keycloak");
        return Ok(Some(json!({ "geweigerd": NOT_AUTHORIZED })));
    };
    let asserted = asserted_number(state, &login.sleutel, &claims)?;
    if asserted == number {
        return Ok(None);
    }
    tracing::error!(
        user,
        number,
        asserted,
        "the login step asserts another number than the token: a mistake in the realm"
    );
    Ok(Some(json!({ "afwijkend": asserted, "token": number })))
}

/// The key in a session that says the case's login step logged the
/// citizen of a login through Keycloak in, with the number it asserted.
const SESSION_KEY_STEP_LOGIN: &str = "regelhet.inlogstap";

/// After a login through Keycloak, on a case with a login step of its own
/// (`inloggen.inlogstap`): log the account in at that step once per
/// session, as the test login does with a user name and the password of
/// the simulation, so the step's cell records the authentication the case
/// requires. The Keycloak user name (`preferred_username`) is the user name
/// at the step; the step must assert the number the token carries.
///
/// The step is asked first what it asserts for that user, without recording
/// anything, and the login is recorded only when the number matches the
/// token's. A refusal, or another number at the comparison, records nothing
/// and is noted in the session, so it is not tried on every request: the
/// application then lacks the authentication, as it would after a real
/// refusal.
///
/// The comparison is a read and the login a separate commit. When the
/// step's register changes between them, the login is still recorded for
/// the number the step then asserts; the server logs the difference and
/// notes it in the session (`vastgelegd_voor`). Issue #2138 proposes to
/// record at the submission instead, which closes this gap.
///
/// # Errors
///
/// When the session does not read or write, or the service fails.
pub async fn record_step_login(
    state: &AppState,
    session: &Session,
    principal: &Principal,
) -> Result<(), ApiError> {
    if principal.channel() != Channel::Keycloak || !state.has_login_step() {
        return Ok(());
    }
    let failed =
        |e: tower_sessions::session::Error| ApiError::internal("the session of a login step", e);
    // The marker names the account: a session another account logs in on
    // keeps its data (the OIDC callback only cycles its id).
    let done: Option<Value> = session.get(SESSION_KEY_STEP_LOGIN).await.map_err(failed)?;
    if done.is_some_and(|d| d["sub"] == principal.sub()) {
        return Ok(());
    }
    // Requests that arrive at once each see no marker: the key makes the
    // step commit once for this session and account, and the others replay
    // its answer.
    // A session not stored yet has no id, and no key: it is one request.
    // The account enters the key as a hash, so a `sub` of any length or
    // alphabet still makes a key that parses.
    let key = session.id().and_then(|id| {
        use sha2::{Digest, Sha256};
        let sub: String = Sha256::digest(principal.sub().as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        format!("inlogstap:{id}:{sub}")
            .parse::<IdempotencyKey>()
            .inspect_err(|e| tracing::warn!(error = %e, "no idempotency key for the login step"))
            .ok()
    });
    let claim = state.subject_claim();
    let user = principal
        .claims()
        .get(crate::config::USERNAME_CLAIM)
        .and_then(Value::as_str);
    let number = principal.claims().get(claim).and_then(Value::as_str);
    let outcome = match (user, number) {
        (Some(user), Some(number)) => match compare_step_number(state, user, number).await? {
            Some(noted) => noted,
            None => match step_log_in_once(
                state,
                user,
                regelrecht_poc_chronolexografie::inlogstap::WACHTWOORD,
                key,
                // The record keeps the Keycloak account that logged in, not
                // the test login's form.
                &principal.actor(),
            )
            .await
            {
                Ok((asserted, _)) if asserted == number => {
                    tracing::info!(
                        user,
                        number,
                        "the login step recorded the login through Keycloak"
                    );
                    json!({ "vastgelegd": number })
                }
                Ok((asserted, _)) => {
                    // The register changed between the comparison and the
                    // login: the step recorded its own user's login, and the
                    // realm gave that user another number.
                    tracing::error!(
                        user,
                        number,
                        asserted,
                        "the login step asserts another number than the token: a mistake in the realm"
                    );
                    json!({ "vastgelegd_voor": asserted, "token": number })
                }
                Err(e) if e.status().is_client_error() => {
                    let reason = e.body()["fout"].clone();
                    tracing::warn!(user, %reason, "the login step refused the account of Keycloak");
                    json!({ "geweigerd": reason })
                }
                Err(e) => return Err(e),
            },
        },
        _ => {
            tracing::warn!(sub = %principal.sub(), claim, "a login through Keycloak without a user name or number for the login step");
            json!({ "geweigerd": "geen gebruikersnaam of nummer" })
        }
    };
    let mut outcome = outcome;
    outcome["sub"] = Value::from(principal.sub());
    session
        .insert(SESSION_KEY_STEP_LOGIN, outcome)
        .await
        .map_err(failed)
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};
    use std::sync::Arc;

    use super::*;
    use crate::access::CITIZEN;
    use crate::login::tests::offline_login;
    use crate::surface::Surface;

    /// A login through Keycloak on a case with a login step: the step
    /// logs the account in once per session, by its Keycloak user name,
    /// and records the authentication; a second request records nothing.
    #[tokio::test]
    async fn a_login_through_keycloak_is_logged_in_at_the_case_step_once() {
        let service = Arc::new(crate::service::tests::login_step_service().await);
        let state = AppState::new(
            Arc::clone(&service),
            crate::config::Mode::Test,
            Surface::Citizen,
            None,
            offline_login(),
            "kvk_nummer",
        );
        let cell = "voorbeeld_erkende_dienst";
        let head = || async {
            service.chronicle(cell).await.unwrap()["kop"]
                .as_u64()
                .unwrap()
        };
        let before = head().await;
        let account = |user: &str, number: &str| {
            Principal::new(
                format!("kc-{user}"),
                BTreeSet::from([CITIZEN.to_string()]),
                BTreeMap::from([
                    ("kvk_nummer".to_string(), Value::from(number)),
                    (crate::config::USERNAME_CLAIM.to_string(), Value::from(user)),
                ]),
                Channel::Keycloak,
            )
        };
        let session = || {
            Session::new(
                None,
                Arc::new(tower_sessions_memory_store::MemoryStore::default()),
                None,
            )
        };

        let bakker = session();
        record_step_login(&state, &bakker, &account("bakker", "99970011"))
            .await
            .unwrap();
        assert_eq!(head().await, before + 1);
        record_step_login(&state, &bakker, &account("bakker", "99970011"))
            .await
            .unwrap();
        assert_eq!(head().await, before + 1, "once per session");

        // Refused at the step, or a number other than the token's: nothing
        // is recorded, and it is not tried again in that session.
        let kapper = session();
        record_step_login(&state, &kapper, &account("kapper", "99970022"))
            .await
            .unwrap();
        let other = session();
        record_step_login(&state, &other, &account("bakker", "99970033"))
            .await
            .unwrap();
        assert_eq!(
            head().await,
            before + 1,
            "another number than the token's records nothing"
        );
        let noted: Option<Value> = other.get(SESSION_KEY_STEP_LOGIN).await.unwrap();
        assert_eq!(
            noted,
            Some(json!({ "afwijkend": "99970011", "token": "99970033", "sub": "kc-bakker" }))
        );

        // Another account on a session that holds a marker is logged in at
        // the step again.
        record_step_login(&state, &bakker, &account("bloemist", "99970033"))
            .await
            .unwrap();
        assert_eq!(head().await, before + 2);
    }

    /// Requests of one stored session that arrive before the marker is
    /// written replay the first one's step and record nothing more.
    #[tokio::test]
    async fn a_second_request_of_the_session_replays_the_step() {
        let service = Arc::new(crate::service::tests::login_step_service().await);
        let state = AppState::new(
            Arc::clone(&service),
            crate::config::Mode::Test,
            Surface::Citizen,
            None,
            offline_login(),
            "kvk_nummer",
        );
        let head = || async {
            service.chronicle("voorbeeld_erkende_dienst").await.unwrap()["kop"]
                .as_u64()
                .unwrap()
        };
        let before = head().await;
        let bakker = Principal::new(
            "kc-bakker".into(),
            BTreeSet::from([CITIZEN.to_string()]),
            BTreeMap::from([
                ("kvk_nummer".to_string(), Value::from("99970011")),
                (
                    crate::config::USERNAME_CLAIM.to_string(),
                    Value::from("bakker"),
                ),
            ]),
            Channel::Keycloak,
        );
        let store = Arc::new(tower_sessions_memory_store::MemoryStore::default());
        let session = Session::new(None, store, None);
        session.insert("x", 1).await.unwrap();
        session.save().await.unwrap();
        record_step_login(&state, &session, &bakker).await.unwrap();
        // As a request that read the session before the marker was written.
        session.remove_value(SESSION_KEY_STEP_LOGIN).await.unwrap();
        record_step_login(&state, &session, &bakker).await.unwrap();
        assert_eq!(head().await, before + 1);
    }
}
