//! What every handler shares: the service, the clock and what the
//! configuration adds ([`AppState`]), and what it gives the login
//! ([`Host`]).

use std::sync::Arc;

use serde_json::Value;

use crate::clock::ControllableClock;
use crate::link::Link;
use crate::login::Host;
use crate::service::Service;
use crate::surface::Surface;
use crate::theme::{AccentColor, Title};

use super::ApiError;

/// What every handler shares.
#[derive(Debug, Clone)]
pub struct AppState {
    pub(super) service: Arc<Service>,
    /// The side of the process this instance serves.
    pub(super) surface: Surface,
    /// The clock of the service, which the API reads and an admin sets.
    pub(super) clock: Arc<ControllableClock>,
    /// The claim of a citizen's account that identifies them.
    pub(super) subject_claim: Arc<str>,
    pub(super) http_client: reqwest::Client,
    /// The accent colour of the screens; none leaves them `donkerblauw`.
    pub(super) accent: Option<AccentColor>,
    /// The title in the bar of the screens; none carries the case's own.
    pub(super) title: Option<Title>,
    /// The link with the servers of cells that run elsewhere, if any.
    pub(super) link: Option<Arc<Link>>,
}

impl AppState {
    pub fn new(
        service: Arc<Service>,
        surface: Surface,
        clock: Arc<ControllableClock>,
        subject_claim: &str,
    ) -> Self {
        Self {
            service,
            surface,
            clock,
            subject_claim: subject_claim.into(),
            http_client: regelrecht_auth::http_client(),
            accent: None,
            title: None,
            link: None,
        }
    }

    /// The state with `link`, whose routes the server then serves.
    pub fn with_link(mut self, link: Option<Arc<Link>>) -> Self {
        self.link = link;
        self
    }

    /// The link with the servers of cells that run elsewhere, if any.
    pub fn link(&self) -> Option<&Link> {
        self.link.as_deref()
    }

    /// The state with the screens in the accent colour `accent`.
    pub fn with_accent(mut self, accent: Option<AccentColor>) -> Self {
        self.accent = accent;
        self
    }

    /// The state with `title` in the bar of the screens, or the case's own
    /// title when `None`.
    pub fn with_title(mut self, title: Option<Title>) -> Self {
        self.title = title;
        self
    }

    /// The side of the process this instance serves.
    pub fn surface(&self) -> Surface {
        self.surface
    }

    /// The claim of a citizen's account that identifies them.
    pub fn subject_claim(&self) -> &str {
        &self.subject_claim
    }

    pub fn http_client(&self) -> &reqwest::Client {
        &self.http_client
    }

    /// The process this server runs.
    pub fn service(&self) -> &Service {
        &self.service
    }
}

impl Host for AppState {
    fn surface(&self) -> Surface {
        self.surface
    }
    fn subject_claim(&self) -> &str {
        &self.subject_claim
    }
    fn http_client(&self) -> &reqwest::Client {
        &self.http_client
    }
    async fn test_personas(&self) -> Vec<Value> {
        crate::login::process_personas(self)
    }
    fn has_login_step(&self) -> bool {
        self.service.login_step().is_some()
    }
    async fn login_offer(&self) -> Result<Option<Value>, ApiError> {
        self.service.login_offer().await.map_err(ApiError::from)
    }
    async fn step_log_in(&self, user: &str, password: &str) -> Result<(String, String), ApiError> {
        crate::login::process_step_log_in(
            self,
            user,
            password,
            &crate::service::Service::step_actor(user),
        )
        .await
    }
}

crate::login::no_oidc_app_state!(AppState);
