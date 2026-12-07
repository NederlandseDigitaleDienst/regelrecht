//! Logging in through the case's own login step: the account logged in,
//! and the process records the authentication in its own chronicle.

use axum::http::StatusCode;
use serde_json::Value;

use crate::api::{ApiError, AppState};
use crate::service::LoginOutcome;
use crate::store::IdempotencyKey;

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
    key: Option<IdempotencyKey>,
    actor: &crate::store::Actor,
) -> Result<(String, String), ApiError> {
    let bad = |message: &str| ApiError::new(StatusCode::BAD_REQUEST, message);
    let service = state.service();
    let Some(login) = service.login().filter(|_| service.login_step().is_some()) else {
        return Err(bad("Deze casus heeft geen inlogstap."));
    };
    let claims = match service
        .log_in(user, password, key, actor)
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
