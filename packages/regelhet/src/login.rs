//! How people log in, and the sessions that remember it.
//!
//! The server offers the test login ([`test_login()`]): it writes the
//! session keys of `regelrecht_auth` with whatever roles and claims it is
//! sent, or, for the simulated DigiD of the citizen's side, a citizen with
//! the number and name it is sent. A case with a login step of its own
//! (`inloggen.inlogstap`) logs an applicant in through that step instead
//! ([`process_step_log_in`]). The rest of the server reads only the session
//! ([`crate::access::Principal`]).
//!
//! The test login lets anyone log in as any account. The configuration
//! therefore refuses every OIDC variable ([`crate::config`]): a deployment
//! that expects a login through an identity provider does not start on
//! this one.
//!
//! Where the sessions live and how a session is tied to the surface it
//! was made on is [`crate::sessions`].

use std::collections::{BTreeMap, BTreeSet};
use std::future::Future;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::{get, post};
use regelrecht_auth::{
    SESSION_KEY_AUTHENTICATED, SESSION_KEY_CLAIMS, SESSION_KEY_NAME, SESSION_KEY_ROLES,
    SESSION_KEY_SUB,
};
use serde_json::Value;
use tower_sessions::Session;

use crate::api::ApiError;
use crate::identity::Identifier;
use crate::surface::Surface;

mod case_step;
mod test_login;

pub use case_step::process_step_log_in;
pub use test_login::{TestLogin, citizen_personas, process_personas};
use test_login::{simulation, test_login, test_logout, test_personas};

/// What a server's state gives the login and the principal of a request.
pub trait Host: Clone + Send + Sync + 'static {
    /// The side the instance serves.
    fn surface(&self) -> Surface;
    /// The claim of a citizen's account that identifies them.
    fn subject_claim(&self) -> &str;
    fn http_client(&self) -> &reqwest::Client;
    /// The accounts the test login offers, as `GET /auth/testpersonen`
    /// gives them.
    fn test_personas(&self) -> impl Future<Output = Vec<Value>> + Send;
    /// The identifier of an applicant: the subject claim, and how the
    /// simulated login checks it.
    fn identifier(&self) -> Identifier {
        Identifier::for_claim(self.subject_claim())
    }
    /// Whether the case logs in through a login step of its own
    /// (`inloggen.inlogstap`): then only that step logs an applicant in.
    fn has_login_step(&self) -> bool {
        false
    }
    /// What the case's login step offers (`inlogstap::aanbod`), or `None`
    /// without one.
    fn login_offer(&self) -> impl Future<Output = Result<Option<Value>, ApiError>> + Send {
        async { Ok(None) }
    }
    /// Log in through the case's login step as `user` with `password`: the
    /// number under the case's login key and the name of whoever logged in.
    fn step_log_in(
        &self,
        user: &str,
        password: &str,
    ) -> impl Future<Output = Result<(String, String), ApiError>> + Send {
        let _ = (user, password);
        async {
            Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                "Deze casus heeft geen inlogstap.",
            ))
        }
    }
}

/// `regelrecht_auth::OidcAppState` for a [`Host`], for the shared
/// `/auth/status` and the refresh of a session: without a client both
/// answer as for a server without an identity provider.
macro_rules! no_oidc_app_state {
    ($state:ty) => {
        impl regelrecht_auth::OidcAppState for $state {
            fn oidc_client(&self) -> Option<&std::sync::Arc<regelrecht_auth::ConfiguredClient>> {
                None
            }
            fn end_session_url(&self) -> Option<&str> {
                None
            }
            fn oidc_config(&self) -> Option<&regelrecht_auth::OidcConfig> {
                None
            }
            fn is_auth_enabled(&self) -> bool {
                false
            }
            fn base_url(&self) -> Option<&str> {
                None
            }
            fn http_client(&self) -> &reqwest::Client {
                <$state as $crate::login::Host>::http_client(self)
            }
        }
    };
}
pub(crate) use no_oidc_app_state;

/// The routes under `/auth` of the test login.
pub fn routes<S: Host + regelrecht_auth::OidcAppState>() -> Router<S> {
    Router::new()
        .route("/auth/testlogin", post(test_login::<S>))
        .route("/auth/testpersonen", get(test_personas::<S>))
        .route("/auth/simulatie", get(simulation::<S>))
        .route("/auth/status", get(regelrecht_auth::handlers::status::<S>))
        .route("/auth/logout", get(test_logout))
}

/// An account as a session holds it.
struct SessionAccount<'a> {
    sub: &'a str,
    roles: &'a BTreeSet<String>,
    claims: &'a BTreeMap<String, Value>,
    name: &'a str,
}

/// Write `account` into `session` under the session keys of
/// `regelrecht_auth`. What the session held before goes first, and the
/// session gets a new id.
async fn write_session(session: &Session, account: &SessionAccount<'_>) -> Result<(), ApiError> {
    let failed =
        |e: tower_sessions::session::Error| ApiError::internal("writing the session of a login", e);
    session.clear().await;
    session.cycle_id().await.map_err(failed)?;
    session
        .insert(SESSION_KEY_AUTHENTICATED, true)
        .await
        .map_err(failed)?;
    session
        .insert(SESSION_KEY_SUB, account.sub)
        .await
        .map_err(failed)?;
    session
        .insert(SESSION_KEY_ROLES, account.roles)
        .await
        .map_err(failed)?;
    session
        .insert(SESSION_KEY_CLAIMS, account.claims)
        .await
        .map_err(failed)?;
    session
        .insert(SESSION_KEY_NAME, account.name)
        .await
        .map_err(failed)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[tokio::test]
    async fn a_login_leaves_nothing_of_the_session_before_it() {
        let store = Arc::new(tower_sessions_memory_store::MemoryStore::default());
        let session = Session::new(None, store, None);
        session.insert("earlier", "value").await.unwrap();
        let roles = BTreeSet::from(["regelhet-lezer".to_string()]);
        let claims = BTreeMap::new();
        let account = SessionAccount {
            sub: "lezer-1",
            roles: &roles,
            claims: &claims,
            name: "Lezer",
        };
        write_session(&session, &account).await.unwrap();
        let earlier: Option<String> = session.get("earlier").await.unwrap();
        assert_eq!(earlier, None);
        let sub: Option<String> = session.get(SESSION_KEY_SUB).await.unwrap();
        assert_eq!(sub.as_deref(), Some("lezer-1"));
    }
}
