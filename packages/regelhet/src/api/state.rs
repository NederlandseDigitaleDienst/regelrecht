//! What every handler shares: the service, the login, the clock and what
//! the configuration adds ([`AppState`]), and what it gives the login
//! ([`Host`]).

use std::sync::Arc;

use serde_json::Value;

use crate::clock::ControllableClock;
use crate::config::Mode;
use crate::fsc4b::Fsc4b;
use crate::link::Link;
use crate::login::{Host, Login};
use crate::organisatie::statement::Acceptor;
use crate::service::Service;
use crate::surface::Surface;
use crate::theme::{AccentColor, Title};
use crate::vlam::VlamConfig;

use super::ApiError;

/// What every handler shares.
#[derive(Debug, Clone)]
pub struct AppState {
    pub(super) service: Arc<Service>,
    pub(super) mode: Mode,
    /// The side of the process this instance serves.
    pub(super) surface: Surface,
    /// The clock the API sets, in test mode; none when the clock is real.
    pub(super) clock: Option<Arc<ControllableClock>>,
    pub(super) login: Login,
    /// The claim of a citizen's account that identifies them.
    pub(super) subject_claim: Arc<str>,
    pub(super) http_client: reqwest::Client,
    /// The FSC voor Burgers channel, when it is configured.
    pub(super) fsc4b: Option<Arc<Fsc4b>>,
    /// The accent colour of the screens; none leaves them `donkerblauw`.
    pub(super) accent: Option<AccentColor>,
    /// Vlam, for a draft explanation of a decision; none turns that off.
    pub(super) vlam: Option<Arc<VlamConfig>>,
    /// The title in the bar of the screens; none carries the case's own.
    pub(super) title: Option<Title>,
    /// The link with the servers of other cells, when one is configured.
    pub(super) link: Option<Arc<Link>>,
    /// The organisation the process belongs to, when it belongs to one.
    pub(super) organisation: Option<Organisation>,
}

/// The organisation a process belongs to: what its screens show of it, and
/// the check of its statements.
#[derive(Debug, Clone)]
pub struct Organisation {
    /// Its name.
    pub name: String,
    /// Its front on this instance's side, for the link back.
    pub url: Option<String>,
    pub acceptor: Arc<Acceptor>,
}

impl AppState {
    pub fn new(
        service: Arc<Service>,
        mode: Mode,
        surface: Surface,
        clock: Option<Arc<ControllableClock>>,
        login: Login,
        subject_claim: &str,
    ) -> Self {
        Self {
            service,
            mode,
            surface,
            clock,
            login,
            subject_claim: subject_claim.into(),
            http_client: regelrecht_auth::http_client(),
            fsc4b: None,
            accent: None,
            vlam: None,
            title: None,
            link: None,
            organisation: None,
        }
    }

    /// The state of a process that belongs to `organisation`.
    pub fn with_organisation(mut self, organisation: Organisation) -> Self {
        self.organisation = Some(organisation);
        self
    }

    /// The state with the screens in the accent colour `accent`.
    pub fn with_accent(mut self, accent: Option<AccentColor>) -> Self {
        self.accent = accent;
        self
    }

    /// The state with a draft explanation of a decision by Vlam.
    pub fn with_vlam(mut self, vlam: VlamConfig) -> Self {
        self.vlam = Some(Arc::new(vlam));
        self
    }

    /// The state with `title` in the bar of the screens, or the case's own
    /// title when `None`.
    pub fn with_title(mut self, title: Option<Title>) -> Self {
        self.title = title;
        self
    }

    /// The state with the FSC voor Burgers channel `fsc4b` open.
    pub fn with_fsc4b(mut self, fsc4b: Arc<Fsc4b>) -> Self {
        self.fsc4b = Some(fsc4b);
        self
    }

    /// The state with the link `link` to the servers of other cells.
    pub fn with_link(mut self, link: Arc<Link>) -> Self {
        self.link = Some(link);
        self
    }

    /// The link with the servers of other cells, when one is configured.
    pub fn link(&self) -> Option<&Arc<Link>> {
        self.link.as_ref()
    }

    /// The FSC voor Burgers channel, when it is configured.
    pub fn fsc4b(&self) -> Option<&Arc<Fsc4b>> {
        self.fsc4b.as_ref()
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
    fn login(&self) -> &Login {
        &self.login
    }
    fn http_client(&self) -> &reqwest::Client {
        &self.http_client
    }
    fn acceptor(&self) -> Option<&Acceptor> {
        self.organisation.as_ref().map(|o| o.acceptor.as_ref())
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
            None,
            &crate::service::Service::step_actor(user),
        )
        .await
    }
}

crate::login::oidc_app_state!(AppState);
