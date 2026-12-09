//! Who may do what: the roles of the server, by name, in one place, and the
//! person a request comes from ([`Principal`]).
//!
//! The roles are realm roles as a login writes them into the session, all
//! named with [`ROLE_PREFIX`]:
//!
//! - [`CITIZEN`]: a citizen, who submits for themself and reads their own
//!   dossier, identified by a claim of their account ([`Citizen`]);
//! - a ladder for employees ([`Level`]): reader < handler < decider <
//!   admin. Holding a step holds the steps under it, whether or not
//!   the login gives the lower roles too. A role that is not on the ladder
//!   gives no step. Handling and deciding are apart: a handler prepares an
//!   application and records what is not a decision, and only a decider
//!   decides.
//!
//! An employee works for the executor of the case, the one cell the server
//! runs the process for ([`crate::service::Service::executor`]), so a step
//! of the ladder is all an employee needs. The other cells of the case (the
//! GGD that advises, the court that decides on an appeal) have no employees
//! here.
//!
//! The rules on top of them live in the API ([`crate::api`]): which route
//! asks which level, and which records it reaches.
//!
//! A principal comes from a browser session after the test login
//! ([`crate::login`]), read here from the session. What follows the
//! principal does not ask how it logged in; the store keeps the channel
//! beside each record ([`Principal::actor`]).
//!
//! A principal holds only the roles its instance admits
//! ([`crate::surface::Surface::admitted_roles`]): on the instance for
//! citizens never an employee's role, on the back office never the
//! citizen's, whatever the token or the test login gave the session. An
//! account with only the citizen's role is then nobody on the back office,
//! and every route there refuses it.

use std::collections::{BTreeMap, BTreeSet};

use axum::extract::FromRequestParts;
use axum::http::StatusCode;
use axum::http::request::Parts;
use regelrecht_auth::{
    SESSION_KEY_AUTHENTICATED, SESSION_KEY_CLAIMS, SESSION_KEY_NAME, SESSION_KEY_ROLES,
    SESSION_KEY_SUB,
};
use serde_json::Value;
use tower_sessions::Session;

use crate::api::ApiError;
use crate::login::Host;
use crate::store::{Actor, Channel};

/// What every role of this server starts with.
pub const ROLE_PREFIX: &str = "regelhet-";

/// A citizen: submits for themself and reads their own dossier.
pub const CITIZEN: &str = "regelhet-burger";

/// A step on the ladder of employees, lowest first: each may do what the
/// steps under it may.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Reads the executor's chronicle.
    Reader,
    /// Handles an application for the executor: records facts that are no
    /// decision, sends copies of decisions, and sees what a decision would
    /// come to and why. Takes no decision.
    Handler,
    /// Takes decisions for the executor, besides what a handler does.
    Decider,
    /// Sets the clock, besides what a decider does.
    Admin,
}

impl Level {
    /// Every level, lowest first.
    pub const ALL: [Self; 4] = [Self::Reader, Self::Handler, Self::Decider, Self::Admin];

    /// The name of this level: its role without [`ROLE_PREFIX`].
    pub fn name(self) -> &'static str {
        let role = self.role();
        role.strip_prefix(ROLE_PREFIX).unwrap_or(role)
    }

    /// The realm role of this level.
    pub fn role(self) -> &'static str {
        match self {
            Self::Reader => "regelhet-lezer",
            Self::Handler => "regelhet-behandelaar",
            Self::Decider => "regelhet-beslisser",
            Self::Admin => "regelhet-admin",
        }
    }
}

/// Whoever a request comes from: the account of its session, with its
/// realm roles and the claims the login kept. Extracting it answers 401
/// when the session holds no login.
#[derive(Debug, Clone)]
pub struct Principal {
    sub: String,
    roles: BTreeSet<String>,
    claims: BTreeMap<String, Value>,
    channel: Channel,
    /// The name the login gave, if it gave one.
    name: Option<String>,
}

/// The means a citizen logged in with on `channel`, as an application
/// states it (`login_method` in the UI spec): the simulated DigiD of the
/// test login counts as DigiD. This build logs in through the test login
/// only, so every other channel states none.
pub fn login_method(channel: Channel) -> Option<&'static str> {
    match channel {
        Channel::TestLogin => Some("DigiD"),
        Channel::Keycloak
        | Channel::Fsc4b
        | Channel::AdminPanel
        | Channel::Policy
        | Channel::Link
        | Channel::Organisation => None,
    }
}

impl Principal {
    /// A principal from what a session of `channel` holds.
    pub fn new(
        sub: String,
        roles: BTreeSet<String>,
        claims: BTreeMap<String, Value>,
        channel: Channel,
    ) -> Self {
        Self {
            sub,
            roles,
            claims,
            channel,
            name: None,
        }
    }

    /// The realm roles the principal holds here.
    pub fn roles(&self) -> &BTreeSet<String> {
        &self.roles
    }

    /// The claims the login kept.
    pub fn claims(&self) -> &BTreeMap<String, Value> {
        &self.claims
    }

    /// The principal with the name the login gave.
    pub fn with_name(mut self, name: Option<String>) -> Self {
        self.name = name.filter(|n| !n.trim().is_empty());
        self
    }

    /// The name the login gave, if it gave one.
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// The account's subject (`sub`), which the store keeps beside
    /// every record this principal makes.
    pub fn sub(&self) -> &str {
        &self.sub
    }

    /// The channel the principal came in by, also for the means an
    /// application states ([`login_method`]).
    pub fn channel(&self) -> Channel {
        self.channel
    }

    /// The principal as the store keeps it beside a record.
    pub fn actor(&self) -> Actor {
        Actor {
            account: self.sub.clone(),
            channel: self.channel,
        }
    }

    /// The principal as the store keeps it beside a record it enters in the
    /// admin panel for an external party: its own account, through the
    /// panel's channel.
    pub fn admin_panel_actor(&self) -> Actor {
        Actor {
            account: self.sub.clone(),
            channel: Channel::AdminPanel,
        }
    }

    /// Whether the principal holds a role of this server: a citizen or an
    /// employee.
    pub fn is_user(&self) -> bool {
        self.is_citizen() || self.level().is_some()
    }

    /// Whether the principal holds the citizen's role.
    pub fn is_citizen(&self) -> bool {
        self.roles.contains(CITIZEN)
    }

    /// The highest step of the ladder the principal holds, if any.
    pub fn level(&self) -> Option<Level> {
        Level::ALL
            .into_iter()
            .rev()
            .find(|l| self.roles.contains(l.role()))
    }

    /// Whether the principal holds at least `level`.
    pub fn has(&self, level: Level) -> bool {
        self.level().is_some_and(|held| held >= level)
    }

    /// Who is logged in as `GET /api/ik` shows it: the fields every server
    /// gives, with the citizen identified by the claim `claim`, and then the
    /// fields of `own`, an object of what this server adds. The name is only
    /// shown; a login or a statement that does not give it leaves it out.
    pub fn me(&self, claim: &str, own: Value) -> Value {
        let mut me = serde_json::json!({
            "sub": self.sub(),
            "naam": self.name(),
            "burger": self.is_citizen(),
            "identiteit": self.citizen(claim).ok().map(|c| c.subject),
            "niveau": self.level().map(Level::name),
        });
        if let (Some(fields), Value::Object(own)) = (me.as_object_mut(), own) {
            fields.extend(own);
        }
        me
    }

    /// The principal as a citizen identified by the claim `claim`.
    ///
    /// # Errors
    ///
    /// 403 when the principal is no citizen, or the account has no such
    /// claim, or holds it as anything but non-empty text.
    pub fn citizen(&self, claim: &str) -> Result<Citizen, ApiError> {
        if !self.is_citizen() {
            return Err(forbidden());
        }
        match self.claims.get(claim) {
            Some(Value::String(subject)) if !subject.trim().is_empty() => Ok(Citizen {
                sub: self.sub.clone(),
                subject: subject.clone(),
            }),
            _ => {
                tracing::warn!(sub = %self.sub, claim, "a citizen without an identifying claim");
                Err(ApiError::new(
                    StatusCode::FORBIDDEN,
                    "your account carries no identity to act as a citizen with",
                ))
            }
        }
    }

    /// Allow when the principal holds at least `level`.
    ///
    /// # Errors
    ///
    /// 403 otherwise.
    pub fn require(&self, level: Level) -> Result<(), ApiError> {
        if self.has(level) {
            Ok(())
        } else {
            tracing::warn!(sub = %self.sub, level = level.role(), "refused");
            Err(forbidden())
        }
    }
}

/// A citizen: the account and the identifier its claim holds, which fills
/// the login field of an application and picks out its dossier.
#[derive(Debug, Clone)]
pub struct Citizen {
    sub: String,
    subject: String,
}

impl Citizen {
    pub fn sub(&self) -> &str {
        &self.sub
    }

    /// The identifier of the citizen, from the claim of their account.
    pub fn subject(&self) -> &str {
        &self.subject
    }
}

/// The answer to a principal who may not do what they asked.
pub fn forbidden() -> ApiError {
    ApiError::new(StatusCode::FORBIDDEN, "you may not do this")
}

impl<S: Host> FromRequestParts<S> for Principal {
    type Rejection = ApiError;

    /// The principal of the request's browser session, with the roles the
    /// instance's surface admits.
    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let session = Session::from_request_parts(parts, state)
            .await
            .map_err(|(status, message)| ApiError::new(status, message))?;
        of_session(&session, state)
            .await?
            .ok_or_else(unauthenticated)
    }
}

fn unauthenticated() -> ApiError {
    ApiError::new(StatusCode::UNAUTHORIZED, "log in first")
}

/// The principal a browser session holds, or none when it holds no login.
async fn of_session<S: Host>(session: &Session, state: &S) -> Result<Option<Principal>, ApiError> {
    let read_error =
        |e: tower_sessions::session::Error| ApiError::internal("reading the session", e);
    let authenticated: Option<bool> = session
        .get(SESSION_KEY_AUTHENTICATED)
        .await
        .map_err(read_error)?;
    if authenticated != Some(true) {
        return Ok(None);
    }
    let sub: Option<String> = session.get(SESSION_KEY_SUB).await.map_err(read_error)?;
    let Some(sub) = sub.filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let roles: Option<BTreeSet<String>> =
        session.get(SESSION_KEY_ROLES).await.map_err(read_error)?;
    let claims: Option<BTreeMap<String, Value>> =
        session.get(SESSION_KEY_CLAIMS).await.map_err(read_error)?;
    // The name only fills a field the system shows; a session that does
    // not give it leaves that field empty, as `GET /api/ik` does.
    let name: Option<String> = session.get(SESSION_KEY_NAME).await.unwrap_or_else(|e| {
        tracing::warn!(error = %e, "reading the name from the session");
        None
    });
    Ok(Some(
        Principal::new(
            sub,
            state.surface().admitted_roles(roles.unwrap_or_default()),
            claims.unwrap_or_default(),
            Channel::TestLogin,
        )
        .with_name(name),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn principal(roles: &[&str]) -> Principal {
        Principal::new(
            "sub-1".into(),
            roles.iter().map(|r| r.to_string()).collect(),
            BTreeMap::from([("bsn".to_string(), Value::from("999990019"))]),
            Channel::TestLogin,
        )
    }

    #[test]
    fn every_role_has_the_prefix() {
        for role in Level::ALL.map(Level::role).into_iter().chain([CITIZEN]) {
            assert!(role.starts_with(ROLE_PREFIX), "{role}");
        }
    }

    #[test]
    fn a_level_holds_the_levels_under_it_and_no_other_role_gives_one() {
        let p = principal(&["regelhet-beslisser"]);
        assert_eq!(p.level(), Some(Level::Decider));
        assert!(p.has(Level::Reader));
        assert!(p.has(Level::Handler));
        assert!(p.has(Level::Decider));
        assert!(!p.has(Level::Admin));
        assert!(p.require(Level::Decider).is_ok());
        assert_eq!(
            p.require(Level::Admin).unwrap_err().status(),
            StatusCode::FORBIDDEN
        );
        // A role of the old cell model gives nothing.
        let p = principal(&["regelhet-cel-gemeente_wilgendaal"]);
        assert_eq!(p.level(), None);
        assert!(!p.is_user());
    }

    #[test]
    fn a_handler_reads_and_handles_but_does_not_decide() {
        // A token with only the handler's role, as one from before the
        // role went and came back: the step of a handler, nothing more.
        let p = principal(&["regelhet-behandelaar"]);
        assert_eq!(p.level(), Some(Level::Handler));
        assert!(p.is_user());
        assert!(p.has(Level::Reader));
        assert!(p.has(Level::Handler));
        assert!(!p.has(Level::Decider));
        assert_eq!(
            p.require(Level::Decider).unwrap_err().status(),
            StatusCode::FORBIDDEN
        );
        // Beside the reader's role it is still the handler's step.
        let p = principal(&["regelhet-behandelaar", "regelhet-lezer"]);
        assert_eq!(p.level(), Some(Level::Handler));
        // A reader does not handle.
        assert!(!principal(&["regelhet-lezer"]).has(Level::Handler));
    }

    #[test]
    fn the_ladder_is_ordered_lowest_first() {
        assert!(Level::ALL.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(Level::Handler.name(), "behandelaar");
    }

    #[test]
    fn a_citizen_needs_the_role_and_the_claim() {
        let c = principal(&[CITIZEN]).citizen("bsn").unwrap();
        assert_eq!(c.subject(), "999990019");
        assert_eq!(c.sub(), "sub-1");
        // Without the claim: refused for want of an identity.
        let no_claim = principal(&[CITIZEN]).citizen("kvk").unwrap_err();
        assert_eq!(no_claim.status(), StatusCode::FORBIDDEN);
        assert!(
            no_claim.body().to_string().contains("no identity"),
            "{}",
            no_claim.body()
        );
        // Without the role: the plain refusal, whatever the claim.
        let no_role = principal(&["regelhet-lezer"]).citizen("bsn").unwrap_err();
        assert_eq!(no_role.status(), StatusCode::FORBIDDEN);
        assert!(
            !no_role.body().to_string().contains("no identity"),
            "{}",
            no_role.body()
        );
    }
}
