//! The way in for a process that belongs to an organisation: the front of
//! the organisation logged the account in and hands the browser over with a
//! statement it signed for this process ([`organisation_handoff`]).

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::Redirect;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;

use crate::access::Principal;
use crate::api::{ApiError, AppState};
use crate::store::Channel;

use super::{Host, SessionAccount, write_session};

/// The key in a session's data that marks it as handed over by the
/// organisation ([`OrganisationMark`]).
pub const SESSION_KEY_ORGANISATION: &str = "regelhet.organisatie";

/// The mark of a session the organisation handed over: for which account,
/// and how the front logged it in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrganisationMark {
    /// The account of the session, `<organisation id>:<sub>`; the mark
    /// counts only while the session holds that account.
    pub sub: String,
    /// `testlogin` or `keycloak`.
    pub inlog: String,
}

impl OrganisationMark {
    /// How the front logged the account in.
    pub fn login(&self) -> Channel {
        match self.inlog.as_str() {
            "keycloak" => Channel::Keycloak,
            _ => Channel::TestLogin,
        }
    }
}

/// What `GET /auth/organisatie` takes: the statement, and where to go.
#[derive(Debug, Deserialize)]
pub struct Handoff {
    token: String,
    naar: Option<String>,
}

/// `GET /auth/organisatie?token=<statement>&naar=<path>`: a session for the
/// account the organisation's statement names, then on to `naar` on this
/// server (`/` without it). There only on a process that belongs to an
/// organisation ([`crate::api::router`]).
///
/// # Errors
///
/// 400 when `naar` is no path of this server, 401 when the statement is
/// refused ([`Acceptor::accept`](crate::organisatie::statement::Acceptor::accept)), 403 when it gives no role here.
pub async fn organisation_handoff(
    State(state): State<AppState>,
    session: Session,
    Query(handoff): Query<Handoff>,
) -> Result<Redirect, ApiError> {
    let Some(acceptor) = Host::acceptor(&state) else {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "there is no such route",
        ));
    };
    let target = match handoff.naar.as_deref() {
        None | Some("") => "/",
        Some(path) => local_path(path).ok_or_else(|| {
            ApiError::new(StatusCode::BAD_REQUEST, "`naar` is a path on this server")
        })?,
    };
    let accepted = acceptor
        .accept(&handoff.token, crate::fsc4b::now_unix())
        .await
        .map_err(|e| {
            tracing::warn!(error = %e, "a hand-off of the organisation refused");
            ApiError::new(
                StatusCode::UNAUTHORIZED,
                "the organisation's statement is not valid; log in again at the organisation",
            )
        })?;
    let inlog = accepted.statement.login.as_str().to_string();
    let principal = Principal::of_organisation(accepted, Host::surface(&state));
    if !principal.is_user() {
        return Err(crate::access::forbidden());
    }
    let mark = OrganisationMark {
        sub: principal.sub().to_string(),
        inlog,
    };
    write_session(
        &session,
        &SessionAccount {
            sub: principal.sub(),
            roles: principal.roles(),
            claims: principal.claims(),
            name: principal.name().unwrap_or(principal.sub()),
        },
        Some(&mark),
    )
    .await?;
    tracing::info!(sub = %principal.sub(), naar = target, "handed over by the organisation");
    Ok(Redirect::to(target))
}

/// `path` when it is a path on this server: it starts with one `/`, and no
/// browser reads it as another host (`//host`, `/\host`).
pub(crate) fn local_path(path: &str) -> Option<&str> {
    let rest = path.strip_prefix('/')?;
    (!rest.starts_with('/') && !rest.starts_with('\\') && !path.chars().any(char::is_control))
        .then_some(path)
}
