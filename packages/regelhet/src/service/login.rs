//! Logging in through the case's own login step: which field the login
//! fills, what the begin knows about who logs in, and what a login came to.

use std::sync::Arc;

use regelrecht_poc_chronolexografie::inlogstap;
use regelrecht_poc_chronolexografie::kern::Corpus;
use regelrecht_poc_chronolexografie::ui_spec::Systeemvulling;
use serde_json::{Map, Value};

use crate::store::{Actor, Channel, IdempotencyKey};

use super::{LogIn, NAME_CLAIM, Service, ServiceError, Step, blocking, restore};

/// What a login through the case's login step came to ([`Service::log_in`]).
#[derive(Debug, Clone, PartialEq)]
pub enum LoginOutcome {
    /// The service asserts these claims, and its cell recorded the
    /// authentication.
    LoggedIn(Map<String, Value>),
    /// The password is not the simulation's; nothing was recorded.
    WrongPassword,
    /// The register holds no authorization of this user for the service;
    /// nothing was recorded.
    NotAuthorized,
}

impl LoginOutcome {
    /// The outcome in `answer`, the step's answer as `inlogstap::Inlog`
    /// serializes it.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Internal`] for an answer of another shape: a change of
    /// `Inlog` is said, not read as a refusal.
    fn from_answer(answer: &Value) -> Result<Self, ServiceError> {
        match (answer["uitkomst"].as_str(), answer["reden"].as_str()) {
            (Some("ingelogd"), _) => answer["claims"]
                .as_object()
                .cloned()
                .map(Self::LoggedIn)
                .ok_or_else(|| ServiceError::Internal("a login without claims".into())),
            (Some("geweigerd"), Some("wachtwoord")) => Ok(Self::WrongPassword),
            (Some("geweigerd"), Some("geen_machtiging")) => Ok(Self::NotAuthorized),
            _ => Err(ServiceError::Internal(format!(
                "the login step answered in an unknown shape: {answer}"
            ))),
        }
    }
}

/// The fields of a record that name the identity beside a login key, in
/// order: the case's own `inloggen.naam` is tried first
/// ([`Service::begin_identities`] takes these when it has none).
pub const NAME_FIELDS: [&str; 3] = ["handelsnaam", "statutaire_naam", "naam"];

/// A login key as text: a string as it is, a number in digits.
fn identity_text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// The field of the case's application that the login fills: the case's
/// own login field (`inloggen.veld`), or else the one field its UI spec
/// has the system fill from the login (`fill: {by: system}` without a
/// source).
///
/// # Errors
///
/// [`ServiceError::LoginField`] when the UI spec names none or several.
pub(super) fn login_field(corpus: &Corpus) -> Result<String, ServiceError> {
    if let Some(login) = &corpus.casus.inloggen {
        return Ok(login.veld.clone());
    }
    let mut fields = corpus
        .ui_spec
        .systeem
        .iter()
        .filter(|(_, fill)| matches!(fill, Systeemvulling::Inloggen))
        .map(|(field, _)| field);
    match (fields.next(), fields.next()) {
        (Some(field), None) => Ok(field.clone()),
        (None, _) => Err(ServiceError::LoginField(0)),
        (Some(_), Some(_)) => Err(ServiceError::LoginField(2 + fields.count())),
    }
}

impl Service {
    /// The field of the case's application that identifies the applicant.
    pub fn login_field(&self) -> &str {
        &self.login_field
    }

    /// The fields of the case's application that identify the applicant: the
    /// login field, and every field the UI spec fills from the login
    /// (`Systeemvulling::Inloggen` or `Inlogclaim`), such as a name or an
    /// address. What leaves this server for a model goes without them.
    pub fn identity_fields(&self) -> Vec<&str> {
        let from_login = self
            .corpus
            .ui_spec
            .systeem
            .iter()
            .filter(|(_, fill)| {
                matches!(
                    fill,
                    Systeemvulling::Inloggen | Systeemvulling::Inlogclaim(_)
                )
            })
            .map(|(field, _)| field.as_str());
        let mut fields: Vec<&str> = std::iter::once(self.login_field())
            .chain(from_login)
            .collect();
        fields.sort_unstable();
        fields.dedup();
        fields
    }

    /// The field of the case's application that holds the applicant's name:
    /// the one the UI spec marks as such (`display_name`), else the one it
    /// fills from the login's name ([`NAME_CLAIM`]). `None` when the spec
    /// names neither.
    pub fn name_field(&self) -> Option<&str> {
        let spec = &self.corpus.ui_spec;
        spec.weergavenaam.as_deref().or_else(|| {
            spec.systeem
                .iter()
                .find(|(_, fill)| matches!(fill, Systeemvulling::Inlogclaim(c) if c == NAME_CLAIM))
                .map(|(field, _)| field.as_str())
        })
    }

    /// What the login screen of the case's login step shows today: the cell
    /// that checks, the service, the password of the simulation and the user
    /// names of the means of login that cell issued (`inlogstap::aanbod`).
    /// `None` for a case without a login step.
    ///
    /// # Errors
    ///
    /// When the store fails or the cell of the step is not of the case.
    pub async fn login_offer(&self) -> Result<Option<Value>, ServiceError> {
        if self.login_step().is_none() {
            return Ok(None);
        }
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let today = self.today().await?;
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            Ok(Some(inlogstap::aanbod(&corpus, &cellen, today)?))
        })
        .await
    }

    /// The claims the case's login step asserts today for `gebruikersnaam`
    /// (`inlogstap::raadplegen`), without recording the login: `None` when
    /// the step grants that user no access.
    ///
    /// # Errors
    ///
    /// When the store fails, the case has no login step, or its cell
    /// refuses to answer.
    pub async fn step_claims(
        &self,
        gebruikersnaam: &str,
    ) -> Result<Option<Map<String, Value>>, ServiceError> {
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let today = self.today().await?;
        let gebruikersnaam = gebruikersnaam.to_owned();
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            Ok(inlogstap::raadplegen(
                &corpus,
                &cellen,
                &gebruikersnaam,
                None,
                today,
            )?)
        })
        .await
    }

    /// The login step of the case (`inloggen.inlogstap`), if it has one.
    pub fn login_step(&self) -> Option<&regelrecht_poc_chronolexografie::casus::Inlogstap> {
        self.corpus.casus.inloggen.as_ref()?.inlogstap.as_ref()
    }

    /// The login of the case (`inloggen`), if it has one.
    pub fn login(&self) -> Option<&regelrecht_poc_chronolexografie::casus::Inloggen> {
        self.corpus.casus.inloggen.as_ref()
    }

    /// The identities the case's begin gives for the login key `key`, such
    /// as the businesses of a Chamber of Commerce cell for `kvk_nummer`:
    /// each value of `key` in what any cell records before the first step,
    /// in the order of the case, with the first name a record beside it
    /// gives ([`NAME_FIELDS`]).
    pub fn begin_identities(&self, key: &str) -> Vec<(String, Option<String>)> {
        let casus = &self.corpus.casus;
        let begins = std::iter::once(casus.begin.as_ref())
            .chain(casus.andere_cellen.iter().map(|a| a.begin.as_ref()))
            .flatten();
        let mut out: Vec<(String, Option<String>)> = Vec::new();
        for record in begins.flat_map(|b| &b.executogrammen) {
            let Some(value) = record.velden.get(key).and_then(identity_text) else {
                continue;
            };
            let own = self.login().and_then(|l| l.naam.as_deref());
            let name = own
                .into_iter()
                .chain(NAME_FIELDS)
                .find_map(|f| record.velden.get(f).and_then(Value::as_str))
                .map(str::to_owned);
            match out.iter_mut().find(|(v, _)| *v == value) {
                Some((_, known)) => {
                    if known.is_none() {
                        *known = name;
                    }
                }
                None => out.push((value, name)),
            }
        }
        out
    }

    /// Log in through the case's login step as `gebruikersnaam` with
    /// `wachtwoord`, on today's date: the cell of the step answers whether
    /// that user may act for the service, and when it may, records the fact
    /// of the case's login, in a commit of its own
    /// (`inlogstap::inloggen`). A login takes no idempotency key: the stored
    /// request leaves out the password, so a replay would skip its check.
    /// `actor` is who logged in and how, as the record keeps it: the test
    /// login's form, or an account of Keycloak ([`Service::step_actor`]).
    ///
    /// # Errors
    ///
    /// What [`Service::perform`] refuses, such as a case without a login
    /// step.
    pub async fn log_in(
        &self,
        gebruikersnaam: &str,
        wachtwoord: &str,
        actor: &Actor,
    ) -> Result<LoginOutcome, ServiceError> {
        self.log_in_once(gebruikersnaam, wachtwoord, None, actor)
            .await
    }

    /// [`Service::log_in`] under `key`: a second login under the same key
    /// gives the first one's outcome and records nothing. Only for a login
    /// through Keycloak, where the server itself gives the password of the
    /// simulation and the key names the session and the account, so a
    /// replay skips no check the caller could have failed.
    ///
    /// # Errors
    ///
    /// As [`Service::log_in`].
    pub(crate) async fn log_in_once(
        &self,
        gebruikersnaam: &str,
        wachtwoord: &str,
        key: Option<IdempotencyKey>,
        actor: &Actor,
    ) -> Result<LoginOutcome, ServiceError> {
        let step = Step::LogIn(LogIn {
            gebruikersnaam: gebruikersnaam.to_owned(),
            wachtwoord: wachtwoord.to_owned(),
        });
        LoginOutcome::from_answer(&self.perform(key, step, actor).await?)
    }

    /// Who logs in at the login step through the test login's form, with
    /// `gebruikersnaam`: no account but the step's own user.
    pub fn step_actor(gebruikersnaam: &str) -> Actor {
        Actor {
            account: format!("inlogstap:{gebruikersnaam}"),
            channel: Channel::TestLogin,
        }
    }
}
