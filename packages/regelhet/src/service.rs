//! The steps of the process for every user at once: per request the cells
//! are loaded from the [`ChronicleStore`], the step of the kern runs on them
//! on the day the [`Clock`] gives, and what the step recorded goes back to
//! the store in one [`Commit`].
//!
//! The steps are those of the chronolexografie poc (`kern`); this module only
//! carries the state between them. A step records in one cell's chronicle
//! ([`Commit::append`]): what another cell does because of it, that cell
//! records in a step of its own. A step that writes ([`Step`]) is
//! idempotent under its key, when it has one, and runs again on fresh
//! chronicles when another request got in first ([`StoreError::Conflict`]):
//! [`MAX_ATTEMPTS`] runs in all. A step that only reads records nothing.
//!
//! Who may run which step is the API's to decide ([`crate::access`]); the
//! service only carries who asked into the store, beside the records
//! ([`Commit::recorded_by`]), and answers the questions the API asks to
//! decide: which cell holds a record ([`Service::holder`]) and which
//! records are about one person ([`Service::dossier`]).
//!
//! The service runs the process for one cell, the executor
//! ([`Service::executor`]): the case's own cell, which the case file names
//! (`cel`), or the cell the configuration names (`REGELHET_CEL`). A cell of
//! the case that runs on another server is asked over the link
//! ([`crate::link`]): its place in a read holds an empty chronicle, every
//! sphere holds the cell elsewhere in its stead ([`Cellen::met_elders`]),
//! and no step records in it. The other cells of the case are external
//! parties ([`Service::is_external`]): each records in its own chronicle
//! here, and the executor asks them what it needs.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use chrono::NaiveDate;
use regelrecht_cel::Gram;
use regelrecht_poc_chronolexografie::aanvraagregels;
use regelrecht_poc_chronolexografie::kern::{self, Cellen, Corpus, Elders, Indiener};
use regelrecht_poc_chronolexografie::stand::Stand;
use regelrecht_poc_chronolexografie::ui_spec::Systeemvulling;
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::clock::Clock;
use crate::link::remote::{RemoteCell, take_failure};
use crate::link::{Link, LinkFailure};
use crate::store::{
    Actor, Appended, CellAppend, Channel, ChronicleStore, Commit, IdempotencyKey, Keyed, ReadHead,
    Receipt, StoreError, StoredChronicle,
};

mod evaluate;
mod heavy;
mod link;
mod login;
mod person;
mod step;
mod views;

use heavy::Turns;
pub use heavy::{DEFAULT_HEAVY_LIMIT, DEFAULT_HEAVY_WAIT, HeavyWork};
pub use link::AnswerError;
use login::login_field;
pub use login::{LoginOutcome, NAME_FIELDS};
pub use person::Dossier;
pub use step::{Decide, LogIn, Record, SendCopy, Step, Submit};
pub use views::{ExternalParty, Waiting, WorkQueue};

/// How often a step runs in all, the first run included, before the service
/// gives up after conflicts.
pub const MAX_ATTEMPTS: usize = 3;

fn to_value(value: &impl Serialize) -> kern::Result<Value> {
    serde_json::to_value(value)
        .map_err(|e| regelrecht_cel::Error::Setup(format!("the answer does not serialize: {e}")))
}

/// Why a step gives no answer.
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    /// The cell or the engine refused the request: the caller's to correct.
    #[error("{0}")]
    Refused(String),
    /// The cell refused for what a form can cause, structured
    /// ([`regelrecht_cel::Weigering`]): the answer carries it beside the
    /// English reason, so a screen says it in its own words.
    #[error("refused: {}", .0.bericht)]
    Geweigerd(regelrecht_cel::Weigering),
    #[error("there is no cell '{0}' in this process")]
    UnknownCell(String),
    /// A cell that runs on another server did not answer, so the step
    /// stopped and recorded nothing ([`crate::link::remote`]).
    #[error("the server of '{cell}' does not answer; nothing was recorded, try again later")]
    PeerUnavailable {
        cell: String,
        name: String,
        reason: String,
    },
    /// A cell that runs on another server refused the question the step
    /// asked it, so the step stopped and recorded nothing.
    #[error("the server of '{cell}' refused a question of this server; nothing was recorded")]
    PeerRefused {
        cell: String,
        name: String,
        reason: String,
    },
    /// The key was used before, for another request.
    #[error("the idempotency key '{0}' was used for another request")]
    KeyReused(String),
    /// Other requests kept getting in first.
    #[error("the chronicles changed {MAX_ATTEMPTS} times while the step ran; try again")]
    Busy,
    /// Every turn for a heavy evaluation stayed taken while the request
    /// waited ([`HeavyWork`]).
    #[error("the server is computing as much as it may at once; try again in a moment")]
    AtCapacity,
    #[error(transparent)]
    Store(StoreError),
    /// What the service cannot blame on the request.
    #[error("{0}")]
    Internal(String),
    /// The case names no single field that the login fills, so the server
    /// cannot tell whose application a submission is.
    #[error(
        "the case names {0} fields the login fills (inloggen.veld, or a UI spec field with \
         `fill: {{by: system}}` and no source); the server needs exactly one"
    )]
    LoginField(usize),
    /// The UI spec prefills fields the applicant may change (`fill: {from}`
    /// without `by: system`). This server computes no prefill, so the form
    /// would show those fields empty without saying why.
    #[error(
        "the UI spec prefills {0:?} with `fill: {{from: ...}}`, which this server does not \
         compute; fill such a field by the system (`by: system`) or leave it to the applicant"
    )]
    Prefill(Vec<String>),
    /// The UI spec fills a field from a claim of the login that no login of
    /// this server keeps ([`KEPT_CLAIMS`]), so the field would stay empty on
    /// every channel.
    #[error(
        "the UI spec fills a field from the login claim(s) {0:?}; a login of this server keeps \
         only the identifier (the login field) and `naam`"
    )]
    LoginClaim(Vec<String>),
    /// The UI spec checks a field with a rule the law in force does not
    /// hold (`check`, [`kern::controles_zonder_regel`]), so the form would
    /// never show its messages.
    #[error(
        "the UI spec checks a field with a rule the law does not hold: {}",
        .0.join("; ")
    )]
    Check(Vec<String>),
    /// The UI spec makes a row per item of a list (`each` of a table) on a
    /// field that is no list of its fact ([`kern::tabellen_zonder_lijst`]).
    #[error(
        "the UI spec makes a table row per item of a field that is no list of its fact: {}",
        .0.join("; ")
    )]
    Table(Vec<String>),
    /// The UI spec looks a value up (`lookup` on a column, `derived` under
    /// `edit`) in a fact or on a field the law in force does not hold
    /// ([`kern::opzoekingen_zonder_veld`]).
    #[error(
        "the UI spec looks a value up where the law holds none: {}",
        .0.join("; ")
    )]
    Lookup(Vec<String>),
    /// The UI spec asks a finding on a condition the law gives no ground
    /// for (`ask_when`, [`kern::vragen_zonder_grond`]): the submission lacks
    /// the field, or no decision on it takes the finding.
    #[error(
        "the UI spec asks a finding on a condition the law gives no ground for: {}",
        .0.join("; ")
    )]
    AskWhen(Vec<String>),
    /// The UI spec holds an applicant to one application per a field the
    /// application does not hold (`per` of `single_open`,
    /// [`aanvraagregels::perioden_zonder_veld`]), or gives a shape to a field
    /// no submission asks as a text (`format`,
    /// [`aanvraagregels::vormen_zonder_tekstveld`]).
    #[error(
        "the UI spec names a field the law does not ask so: {}",
        .0.join("; ")
    )]
    ApplicationRule(Vec<String>),
}

/// The claims of a login that a field of the UI spec can take with
/// `login: <claim>`: the test login keeps the identifier, which fills the
/// login field, and the name. Nothing else.
pub const KEPT_CLAIMS: [&str; 1] = [NAME_CLAIM];

/// The claim of the login that holds the name of who logged in.
pub const NAME_CLAIM: &str = "naam";

/// What a caller reads of a failure the service cannot blame on the
/// request; the cause goes to the log only.
pub const INTERNAL_FAILURE: &str = "the server failed on this request; the cause is in its log";

impl From<regelrecht_cel::Error> for ServiceError {
    fn from(e: regelrecht_cel::Error) -> Self {
        use regelrecht_cel::Error;
        match e {
            Error::Geweigerd(w) => Self::Geweigerd(w),
            Error::Refused(_) | Error::Stored(_) => Self::Refused(e.to_string()),
            // Mostly a value the request left out, which is the caller's to
            // give; it may also be a fault in a regelwerk, so it is logged.
            Error::Engine(_) => {
                tracing::warn!(error = %e, "the engine refused a step");
                Self::Refused(e.to_string())
            }
            Error::Setup(_) | Error::Io(_) => Self::Internal(e.to_string()),
        }
    }
}

impl From<LinkFailure> for ServiceError {
    fn from(failure: LinkFailure) -> Self {
        match failure {
            LinkFailure::Unreachable { cell, name, reason } => {
                Self::PeerUnavailable { cell, name, reason }
            }
            LinkFailure::Refused { cell, name, reason } => Self::PeerRefused { cell, name, reason },
        }
    }
}

impl From<crate::clock::ClockError> for ServiceError {
    fn from(e: crate::clock::ClockError) -> Self {
        match e {
            crate::clock::ClockError::Store(e) => Self::Store(e),
            crate::clock::ClockError::Peer(failure) => failure.into(),
        }
    }
}

impl From<StoreError> for ServiceError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

/// The cells of the case as one step read them: per cell, in the order of
/// the case, its records.
struct Read {
    chronicles: Vec<StoredChronicle>,
    /// The cells of the case that run elsewhere, which take the place of
    /// their empty chronicles in every sphere.
    elders: Elders,
}

impl Read {
    /// The generation the chronicles were read in; one read is all one.
    fn generation(&self) -> u64 {
        self.chronicles.first().map_or(0, |c| c.generation)
    }

    /// Per record a cell's system recorded ([`Channel::Policy`]), the
    /// article kept beside it.
    fn by_policy(&self) -> BTreeMap<String, String> {
        self.chronicles
            .iter()
            .flat_map(|c| &c.grams)
            .filter(|g| g.recorded_via == Some(Channel::Policy))
            .filter_map(|g| Some((g.gram.id.clone(), g.recorded_by.clone()?)))
            .collect()
    }
}

/// What a step that records came to: its answer, the records to commit in
/// the one cell it wrote to, the heads of the cells it read, and which of
/// its records the cell's system made ([`Commit::by_policy`]).
struct Ran {
    response: Value,
    append: CellAppend,
    read: Vec<ReadHead>,
    by_policy: BTreeSet<String>,
    /// The generation the step read in.
    generation: u64,
}

/// The process of one case, on a store and a clock.
#[derive(Debug)]
pub struct Service {
    corpus: Arc<Corpus>,
    /// The cells of the case by their id, the case's own first, in the order
    /// `Corpus::herstellen` takes their chronicles.
    cells: Vec<String>,
    /// The field of the application that identifies the applicant, filled
    /// by the login ([`login_field`]).
    login_field: String,
    store: Arc<dyn ChronicleStore>,
    clock: Arc<dyn Clock>,
    /// The turns for heavy evaluations ([`HeavyWork`]).
    heavy: Turns,
    /// The cell this server runs the process for ([`Service::executor`]).
    own: String,
    /// The link with the servers of the cells that run elsewhere, if any.
    link: Option<Arc<Link>>,
    /// The cells of the case that run elsewhere, as this server asks them.
    elders: Vec<Arc<RemoteCell>>,
}

impl Service {
    /// The service for `corpus` on `store` and `clock`. When no cell of the
    /// case has a record yet, what the case begins with (its `begin`) is
    /// committed first, once, whichever request gets there first.
    ///
    /// # Errors
    ///
    /// When the UI spec asks what this server does not do: no single login
    /// field ([`ServiceError::LoginField`]) or a claim of the login it does
    /// not keep ([`ServiceError::LoginClaim`]), or holds what the law does
    /// not (the other variants of [`ServiceError`]); when the store fails,
    /// or the case's beginning does not record.
    pub async fn start(
        corpus: Corpus,
        store: Arc<dyn ChronicleStore>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, ServiceError> {
        let own = corpus.casus.cel.clone();
        Self::start_as(corpus, store, clock, own, None).await
    }

    /// [`Service::start`] for the cell `own` of the case, with the cells of
    /// `link` running elsewhere. Without a link every cell runs here, as
    /// with [`Service::start`].
    ///
    /// # Errors
    ///
    /// As [`Service::start`], and [`ServiceError::UnknownCell`] when `own`
    /// or a cell of the link is no cell of the case, or `own` is one of the
    /// link's.
    pub async fn start_as(
        corpus: Corpus,
        store: Arc<dyn ChronicleStore>,
        clock: Arc<dyn Clock>,
        own: String,
        link: Option<Arc<Link>>,
    ) -> Result<Self, ServiceError> {
        let cells: Vec<String> = corpus.cellen().map(str::to_string).collect();
        if !cells.contains(&own) {
            return Err(ServiceError::UnknownCell(own));
        }
        let elders = match &link {
            Some(link) => elders_of(&corpus, link, &own)?,
            None => Vec::new(),
        };
        let login_field = login_field(&corpus)?;
        // A prefill the applicant may change (`fill: {from}`) is computed when
        // the form opens ([`Service::prefill_preview`]) and the form starts
        // with it; what the applicant submits is what the application holds.
        let unknown: Vec<String> = corpus
            .ui_spec
            .systeem
            .values()
            .filter_map(|fill| match fill {
                Systeemvulling::Inlogclaim(claim) if !KEPT_CLAIMS.contains(&claim.as_str()) => {
                    Some(claim.clone())
                }
                _ => None,
            })
            .collect();
        if !unknown.is_empty() {
            return Err(ServiceError::LoginClaim(unknown));
        }
        if !corpus.ui_spec.controles.is_empty() {
            let today = clock.today().await?;
            let missing = kern::controles_zonder_regel(&corpus, today)?;
            if !missing.is_empty() {
                return Err(ServiceError::Check(missing));
            }
        }
        if corpus.ui_spec.tabellen.iter().any(|t| t.elk.is_some()) {
            let today = clock.today().await?;
            let wrong = kern::tabellen_zonder_lijst(&corpus, today)?;
            if !wrong.is_empty() {
                return Err(ServiceError::Table(wrong));
            }
        }
        if corpus.ui_spec.een_lopend.is_some() || !corpus.ui_spec.veldvorm.is_empty() {
            let today = clock.today().await?;
            let mut unknown = aanvraagregels::perioden_zonder_veld(&corpus, today)?;
            unknown.extend(aanvraagregels::vormen_zonder_tekstveld(&corpus, today)?);
            if !unknown.is_empty() {
                return Err(ServiceError::ApplicationRule(unknown));
            }
        }
        if !corpus.ui_spec.vraag_als.is_empty() {
            let today = clock.today().await?;
            let cellen = corpus.cell()?;
            let groundless = kern::vragen_zonder_grond(&corpus, &cellen, today)?;
            if !groundless.is_empty() {
                return Err(ServiceError::AskWhen(groundless));
            }
        }
        let looks_up = corpus.ui_spec.tabellen.iter().any(|t| {
            t.kolommen
                .iter()
                .any(|k| k.lookup.is_some() || k.link.to().is_some())
        }) || corpus
            .ui_spec
            .gegevensbeheer
            .iter()
            .any(|b| !b.afgeleid.is_empty());
        if looks_up {
            let today = clock.today().await?;
            let wrong = kern::opzoekingen_zonder_veld(&corpus, today)?;
            if !wrong.is_empty() {
                return Err(ServiceError::Lookup(wrong));
            }
        }
        let service = Self {
            corpus: Arc::new(corpus),
            cells,
            login_field,
            store,
            clock,
            heavy: Turns::new(HeavyWork::default()),
            own,
            link,
            elders,
        };
        service.begin().await?;
        Ok(service)
    }

    /// The service with `work` as its turns for heavy evaluations, in place
    /// of [`HeavyWork::default`].
    #[must_use]
    pub fn with_heavy_work(mut self, work: HeavyWork) -> Self {
        self.heavy = Turns::new(work);
        self
    }

    async fn begin(&self) -> Result<(), ServiceError> {
        let read = self.read().await?;
        // Each cell on its own: a start that failed halfway left some cells
        // with their beginning and others without, and the next start
        // records what is missing. The chronicles come in the order of the
        // cells.
        let begun: BTreeSet<&str> = self
            .cells
            .iter()
            .zip(&read.chronicles)
            .filter(|(cell, c)| c.head() > 0 || self.runs_elsewhere(cell))
            .map(|(cell, _)| cell.as_str())
            .collect();
        if begun.len() == self.cells.len() {
            return Ok(());
        }
        // One commit per cell, as for any step. No key: the expected head of
        // 0 already makes sure each beginning is recorded once, whichever
        // request gets there first.
        let missing = self
            .beginning()
            .await?
            .into_iter()
            .filter(|append| !begun.contains(append.cell.as_str()));
        for append in missing {
            let commit = Commit {
                append,
                read: Vec::new(),
                keyed: None,
                recorded_by: None,
                by_policy: BTreeSet::new(),
                generation: read.generation(),
            };
            match self.store.append(commit).await {
                // Another request began first, or a reset recorded the
                // beginning itself: what is there counts.
                Ok(_) | Err(StoreError::Conflict { .. } | StoreError::Reset { .. }) => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

    /// What the case begins with (its `begin`), per cell that begins with a
    /// record, after a head of 0.
    pub(crate) async fn beginning(&self) -> Result<Vec<CellAppend>, ServiceError> {
        let corpus = Arc::clone(&self.corpus);
        let begun = blocking(move || Ok(corpus.cell()?.kronieken())).await?;
        Ok(self
            .cells
            .iter()
            .zip(begun)
            .filter(|(cell, grams)| !grams.is_empty() && !self.runs_elsewhere(cell))
            .map(|(cell, grams)| CellAppend {
                cell: cell.clone(),
                expected_head: 0,
                grams,
            })
            .collect())
    }

    /// The case's own title (`titel` in the case file), which the screens
    /// carry in their bar when the deployment names none.
    pub fn case_title(&self) -> &str {
        &self.corpus.casus.titel
    }

    /// The article of the case's application, which the login field
    /// belongs to.
    pub fn application_article(&self) -> &str {
        &self.corpus.casus.artikel
    }

    /// The fields of the case's application that the UI spec has the system
    /// fill, the login field among them: the server fills them, and a
    /// request may not.
    pub fn system_fields(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.login_field.as_str()).chain(
            self.corpus
                .ui_spec
                .systeem
                .keys()
                .map(String::as_str)
                .filter(|f| *f != self.login_field),
        )
    }

    /// What the system would fill in a submission under `article` of
    /// `submitter` today ([`kern::systeemvelden`]), for a form to show before
    /// it is submitted, on what the form starts with (`fields`, such as the
    /// prefill). Nothing is recorded; the submission fills it anew.
    ///
    /// # Errors
    ///
    /// When the store fails, or a source the UI spec names gives nothing.
    pub async fn system_preview(
        &self,
        article: String,
        submitter: Indiener,
        fields: Map<String, Value>,
    ) -> Result<Map<String, Value>, ServiceError> {
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let today = self.today().await?;
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            Ok(kern::systeemvelden(
                &corpus, &cellen, &article, None, &submitter, &fields, today,
            )?)
        })
        .await
    }

    /// What the form of a submission under `article` shows of `submitter`
    /// today on what it holds now (`fields`), before it is submitted: what
    /// the system would fill ([`Service::system_preview`]), as `systeem`,
    /// and per field a rule checks what that rule says (`check`,
    /// [`kern::controles`]), as `controles`. A check reads the form as the
    /// system fills it, the login field included. When the system cannot
    /// fill, `systeem_fout` says why and the checks read the form alone, so
    /// a message under a field does not wait for an unrelated source.
    /// Nothing is recorded.
    ///
    /// # Errors
    ///
    /// When the store fails, or `article` establishes no submission today;
    /// without a check, also when the system cannot fill, as
    /// [`Service::system_preview`].
    pub async fn form_preview(
        &self,
        article: String,
        submitter: Indiener,
        fields: Map<String, Value>,
    ) -> Result<Value, ServiceError> {
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let today = self.today().await?;
        let login_field = self.login_field.clone();
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            let systeem =
                kern::systeemvelden(&corpus, &cellen, &article, None, &submitter, &fields, today);
            let mut invoer = fields;
            if let Some(subject) = submitter.inlog.get(&login_field) {
                invoer.insert(login_field, subject.clone());
            }
            if let Ok(gevuld) = &systeem {
                invoer.extend(gevuld.clone());
            }
            let controles = kern::controles(&corpus, &cellen, &article, &invoer, today)?;
            let mut uit = Map::new();
            match systeem {
                Ok(gevuld) => {
                    uit.insert("systeem".into(), Value::Object(gevuld));
                }
                // Without a check the preview is what the system fills alone,
                // and fails as that does.
                Err(e) if corpus.ui_spec.controles.is_empty() => return Err(e.into()),
                Err(e) => {
                    uit.insert("systeem".into(), Value::Object(Map::new()));
                    // A fault of the setup reaches the log, not the applicant.
                    let message = match ServiceError::from(e) {
                        ServiceError::Internal(cause) => {
                            tracing::error!(error = %cause, "the preview of what the system fills failed");
                            INTERNAL_FAILURE.to_owned()
                        }
                        e => e.to_string(),
                    };
                    uit.insert("systeem_fout".into(), Value::from(message));
                }
            }
            uit.insert("controles".into(), Value::Object(controles));
            Ok(Value::Object(uit))
        })
        .await
    }

    /// What the form of the case's application starts with for `submitter`
    /// today, per field the UI spec prefills (`fill: {from}`, the applicant
    /// may change it): the value the source gives, where it comes from, and
    /// why it gives none, if so ([`kern::voorinvullen`]). The login field is
    /// what the source reads of the applicant. Nothing is recorded.
    ///
    /// # Errors
    ///
    /// When the store fails, or the case's article establishes no
    /// submission today.
    pub async fn prefill_preview(&self, submitter: Indiener) -> Result<Value, ServiceError> {
        if self.corpus.ui_spec.prefill.is_empty() {
            return Ok(Value::Object(Map::new()));
        }
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let today = self.today().await?;
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            let bronnen: Map<String, Value> = corpus
                .ui_spec
                .prefill
                .iter()
                .map(|(veld, bron)| (veld.clone(), Value::from(bron.as_str())))
                .collect();
            Ok(kern::voorinvullen(
                &corpus,
                &cellen,
                &bronnen,
                &submitter.inlog,
                today,
            )?)
        })
        .await
    }

    /// The service with its day from `clock` from now on, such as one that
    /// follows the clock of a linked server ([`crate::link::clock`]).
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// The linked cell whose server's clock this service follows, if any:
    /// its day is set there, not here.
    pub fn clock_follows(&self) -> Option<&str> {
        self.clock.follows()
    }

    /// Today, by the clock of this service.
    ///
    /// # Errors
    ///
    /// When the clock keeps its day in the store and the store fails.
    pub async fn today(&self) -> Result<NaiveDate, ServiceError> {
        Ok(self.clock.today().await?)
    }

    /// The case as a screen shows it: its text and what follows from the
    /// law (`Corpus::beschrijving`), and today. Its `cel` is the executor of
    /// this server ([`Service::executor`]), so the back office of a server
    /// that runs another cell than the case's own, such as the GGD beside
    /// the municipality, works for that cell; the case's own cell is then
    /// one of `andere_cellen`.
    ///
    /// # Errors
    ///
    /// As [`Service::today`].
    pub async fn case(&self) -> Result<Value, ServiceError> {
        let mut case = self.corpus.beschrijving();
        as_seen_by(&mut case, self.executor());
        if let Some(map) = case.as_object_mut() {
            map.insert("vandaag".into(), json!(self.today().await?));
        }
        Ok(case)
    }

    /// The forms of the process today (`kern::vormen`): per submission its
    /// fields, with what the UI spec of the source says of them, and per
    /// decision what the authority finds.
    ///
    /// # Errors
    ///
    /// When the store fails or the cell cannot derive the forms.
    pub async fn forms(&self) -> Result<Value, ServiceError> {
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let today = self.today().await?;
        let own = self.own.clone();
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            Ok(kern::vormen_voor(&corpus, &cellen, &own, today)?)
        })
        .await
    }

    /// The cell this server runs the process for, whose employees log in to
    /// the back office: the case's own cell (`cel` in the case file), or the
    /// one `REGELHET_CEL` names.
    pub fn executor(&self) -> &str {
        &self.own
    }

    /// Whether `cell` is a cell of the case other than the executor that
    /// runs here: an external party, whose chronicle no employee of the
    /// executor reads, and whose acts the admin panel enters.
    pub fn is_external(&self, cell: &str) -> bool {
        cell != self.executor()
            && self.cells.iter().any(|c| c == cell)
            && !self.runs_elsewhere(cell)
    }

    /// Whether `cell` runs on another server, linked with this one.
    pub fn runs_elsewhere(&self, cell: &str) -> bool {
        self.link
            .as_ref()
            .is_some_and(|link| link.cells().any(|c| c == cell))
    }

    /// Where the executor's chronicle stands in a read: its place among the
    /// cells.
    fn executor_position(&self) -> Result<usize, ServiceError> {
        self.cells
            .iter()
            .position(|c| c == self.executor())
            .ok_or_else(|| ServiceError::Internal("the executor is no cell of the case".into()))
    }

    /// The name a screen shows for the executor.
    pub fn executor_name(&self) -> &str {
        self.corpus.cel_naam(self.executor())
    }

    /// Empty the test setup ([`ChronicleStore::reset`]): every chronicle,
    /// the answers kept under idempotency keys and the test clock, then
    /// record what the case begins with again.
    ///
    /// # Errors
    ///
    /// When the corpus does not give the beginning, or the store fails.
    pub async fn reset(&self) -> Result<(), ServiceError> {
        let begin = self.beginning().await?;
        Ok(self.store.reset(begin).await?)
    }

    /// Run `step` for `actor` (an account and the channel it came in by) and
    /// commit what it recorded, with `actor` beside each record. Under a `key` the same
    /// account used before for the same request it answers as it did then
    /// and records nothing; under a key another account used, or used for
    /// another request, it refuses. Without a key every call records.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Refused`] when the cell refuses the step,
    /// [`ServiceError::KeyReused`] when the key answered another request,
    /// [`ServiceError::Busy`] after [`MAX_ATTEMPTS`] conflicts, and the
    /// store's and the service's own failures.
    pub async fn perform(
        &self,
        key: Option<IdempotencyKey>,
        step: Step,
        actor: &Actor,
    ) -> Result<Value, ServiceError> {
        // Who asked is part of the request a receipt keeps, so a key replays
        // only for the account that used it.
        let step_value = serde_json::to_value(&step)
            .map_err(|e| ServiceError::Internal(format!("the request does not serialize: {e}")))?;
        let request = json!({ "door": actor.account, "verzoek": step_value });
        if holds_nul(&request) {
            // PostgreSQL's jsonb cannot hold U+0000. Refused now, so the
            // behaviour does not change when a store in a database follows.
            return Err(ServiceError::Refused(
                "the request holds a NUL character (U+0000), which is not stored".into(),
            ));
        }
        if let Some(key) = &key
            && let Some(receipt) = self.store.receipt(key).await?
        {
            return replay(key, &request, receipt);
        }
        // A decision takes the whole decision with the engine's trace: heavy
        // work, which waits for its turn. The turn holds for every attempt.
        let _turn = match &step {
            Step::Decide(_) => Some(self.heavy.take().await?),
            _ => None,
        };
        let step = Arc::new(step);
        for _ in 0..MAX_ATTEMPTS {
            let ran = self.run(Arc::clone(&step)).await?;
            let commit = Commit {
                append: ran.append,
                read: ran.read,
                keyed: key.clone().map(|key| Keyed {
                    key,
                    receipt: Receipt {
                        request: request.clone(),
                        response: ran.response.clone(),
                    },
                }),
                recorded_by: Some(actor.clone()),
                by_policy: ran.by_policy,
                generation: ran.generation,
            };
            match self.store.append(commit).await {
                Ok(Appended::Committed) => return Ok(ran.response),
                Ok(Appended::Replayed(receipt)) => {
                    // Only a keyed commit is replayed.
                    let key = key.as_ref().ok_or_else(|| {
                        ServiceError::Internal("a commit without a key was replayed".into())
                    })?;
                    return replay(key, &request, receipt);
                }
                Err(StoreError::Conflict { cell, .. }) => {
                    tracing::debug!(%cell, "conflict; running the step again");
                }
                // The chronicles it read are gone: run it on what a reset
                // left, as on a fresh start.
                Err(StoreError::Reset { .. }) => {
                    tracing::debug!("reset since the read; running the step again");
                }
                Err(e) => return Err(e.into()),
            }
        }
        Err(ServiceError::Busy)
    }

    /// Run `step` on the chronicles as they are now, and say what it
    /// recorded, in the one cell it recorded in.
    async fn run(&self, step: Arc<Step>) -> Result<Ran, ServiceError> {
        let read = self.read().await?;
        let generation = read.generation();
        let corpus = Arc::clone(&self.corpus);
        let cells = self.cells.clone();
        let today = self.today().await?;
        let on = today;
        let own = self.own.clone();
        blocking(move || {
            let before: Vec<Vec<String>> = read
                .chronicles
                .iter()
                .map(|c| c.grams.iter().map(|g| g.gram.id.clone()).collect())
                .collect();
            let mut cellen = restore(&corpus, read)?;
            let response = step.apply(&corpus, &mut cellen, &own, on)?;
            let (mut append, mut read) = appended(cells, before, cellen.kronieken())?;
            // A cell elsewhere has no chronicle here to hold to a head, nor
            // to commit to: a step that recorded nothing commits to a cell
            // that runs here.
            read.retain(|head| !cellen.draait_elders(&head.cell));
            if cellen.draait_elders(&append.cell) {
                if !append.grams.is_empty() {
                    return Err(ServiceError::Internal(format!(
                        "the step recorded in '{}', which runs elsewhere",
                        append.cell
                    )));
                }
                if read.is_empty() {
                    return Err(ServiceError::Internal(
                        "no cell of the case runs here".into(),
                    ));
                }
                let local = read.remove(0);
                append = CellAppend {
                    cell: local.cell,
                    expected_head: local.head,
                    grams: Vec::new(),
                };
            }
            let by_policy = by_system(&cellen, &append, &response)?;
            Ok(Ran {
                response,
                append,
                read,
                by_policy,
                generation,
            })
        })
        .await
    }

    /// Every cell's chronicle, in the order of the case, with what the kern
    /// says of it ([`stand::stand`](regelrecht_poc_chronolexografie::stand::stand)).
    async fn stands(&self) -> Result<(Vec<Vec<Gram>>, Vec<Stand>), ServiceError> {
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        blocking(move || {
            let chronicles: Vec<Vec<Gram>> = read
                .chronicles
                .into_iter()
                .map(StoredChronicle::into_grams)
                .collect();
            let stands = stands_of(&corpus, &chronicles)?;
            Ok((chronicles, stands))
        })
        .await
    }

    /// Every cell's chronicle, in the order of the case, at one moment.
    async fn read(&self) -> Result<Read, ServiceError> {
        let cells: Vec<&str> = self
            .cells
            .iter()
            .map(String::as_str)
            .filter(|c| !self.runs_elsewhere(c))
            .collect();
        let mut local = self.store.load_all(&cells).await?.into_iter();
        if local.len() != cells.len() {
            return Err(ServiceError::Internal(format!(
                "the store gave {} chronicles for {} cells",
                local.len(),
                cells.len()
            )));
        }
        let generation = local.as_slice().first().map_or(0, |c| c.generation);
        // A cell elsewhere keeps its place in the order of the case, with
        // an empty chronicle.
        let mut chronicles = Vec::with_capacity(self.cells.len());
        for cell in &self.cells {
            if self.runs_elsewhere(cell) {
                chronicles.push(StoredChronicle {
                    grams: Vec::new(),
                    generation,
                });
            } else {
                chronicles.push(local.next().ok_or_else(|| {
                    ServiceError::Internal("the store gave too few chronicles".into())
                })?);
            }
        }
        if chronicles
            .windows(2)
            .any(|pair| pair[0].generation != pair[1].generation)
        {
            return Err(ServiceError::Internal(
                "the store gave chronicles of more than one generation".into(),
            ));
        }
        Ok(Read {
            chronicles,
            elders: self
                .elders
                .iter()
                .map(|c| Arc::clone(c) as Arc<dyn regelrecht_cel::SphereCell + Send + Sync>)
                .collect(),
        })
    }
}

/// What the kern says of each of `chronicles` ([`stand::stand`](regelrecht_poc_chronolexografie::stand::stand)), in their
/// order.
fn stands_of(corpus: &Corpus, chronicles: &[Vec<Gram>]) -> Result<Vec<Stand>, ServiceError> {
    let woorden = corpus.berichten.herroepingswoorden();
    chronicles
        .iter()
        .map(|grams| Ok(corpus.stand(grams)?.met_woorden(&woorden)))
        .collect()
}

/// The cells of the case with the chronicles `read` holds.
fn restore(corpus: &Corpus, read: Read) -> Result<Cellen, ServiceError> {
    restore_grams(
        corpus,
        read.chronicles
            .into_iter()
            .map(StoredChronicle::into_grams)
            .collect(),
        read.elders,
    )
}

/// The cells of the case with `chronicles`, in the order of the case, and
/// with `elders` running elsewhere.
fn restore_grams(
    corpus: &Corpus,
    chronicles: Vec<Vec<Gram>>,
    elders: Elders,
) -> Result<Cellen, ServiceError> {
    Ok(corpus.herstellen(chronicles)?.met_elders(elders)?)
}

/// The cells of `link` as this server asks them, each who it is by the
/// case (`cel.yaml`).
///
/// # Errors
///
/// [`ServiceError::UnknownCell`] when a cell of the link is no cell of the
/// case, or is `own`, the cell of this server.
fn elders_of(
    corpus: &Corpus,
    link: &Arc<Link>,
    own: &str,
) -> Result<Vec<Arc<RemoteCell>>, ServiceError> {
    let cellen = corpus.cell()?;
    link.cells()
        .map(|cell| {
            if cell == own {
                return Err(ServiceError::UnknownCell(format!(
                    "{cell} (it is this server's own cell, and runs here)"
                )));
            }
            let (found, _) = cellen
                .voor(cell)
                .map_err(|_| ServiceError::UnknownCell(cell.to_string()))?;
            let remote = RemoteCell::new(
                cell.to_string(),
                found.authority().clone(),
                Arc::clone(link),
            );
            Ok(Arc::new(remote))
        })
        .collect()
}

/// What the step appended after the records `before` held, as a commit
/// takes it: the records of the one cell it recorded in, and the heads of
/// every other cell it read. A chronicle is append-only: one that lost or
/// changed a record it was read with is a bug, not a request to store. A
/// step that recorded in more than one cell is refused: a cell records in
/// its own chronicle only, and a cell that needs what another recorded asks
/// that cell. The kern records each step in one chronicle, so this refusal
/// is a safety net.
fn appended(
    cells: Vec<String>,
    before: Vec<Vec<String>>,
    after: Vec<Vec<Gram>>,
) -> Result<(CellAppend, Vec<ReadHead>), ServiceError> {
    let mut appends = per_cell(cells, before, after)?;
    let grown: Vec<&str> = appends
        .iter()
        .filter(|a| !a.grams.is_empty())
        .map(|a| a.cell.as_str())
        .collect();
    if grown.len() > 1 {
        // A safety net: the kern records each step in one chronicle. Should
        // a step still grow two, nothing is stored, and since a retry cannot
        // help, the answer is a refusal and not a server fault.
        return Err(ServiceError::Refused(format!(
            "the step would record in the chronicles of {}, and a step records in one cell's chronicle",
            grown.join(", ")
        )));
    }
    if appends.is_empty() {
        return Err(ServiceError::Internal("the case has no cells".into()));
    }
    // The cell that grew, or else the first: a step that recorded nothing
    // commits nothing but the heads it read.
    let at = appends
        .iter()
        .position(|a| !a.grams.is_empty())
        .unwrap_or_default();
    let append = appends.remove(at);
    let read = appends
        .into_iter()
        .map(|a| ReadHead {
            cell: a.cell,
            head: a.expected_head,
        })
        .collect();
    Ok((append, read))
}

/// The ids among the records of `append` that the cell's system made in the
/// step, not the one the request asked for (its `response`): executograms of
/// a fact the cell has a system record (`executors`), recorded because the
/// law required it, such as the order of a card once it is granted.
fn by_system(
    cellen: &Cellen,
    append: &CellAppend,
    response: &Value,
) -> Result<BTreeSet<String>, ServiceError> {
    let asked = response
        .get("id")
        .or_else(|| response.get("besluit").and_then(|b| b.get("id")))
        .and_then(Value::as_str);
    let (cell, _) = cellen.voor(&append.cell)?;
    Ok(append
        .grams
        .iter()
        .filter(|g| Some(g.id.as_str()) != asked)
        .filter(|g| {
            g.fact.as_ref().is_some_and(|fact| {
                cell.executor(&format!("{}#{fact}", g.basis)) == regelrecht_cel::Executor::System
            })
        })
        .map(|g| g.id.clone())
        .collect())
}

/// Per cell what the step appended after the records `before` held.
fn per_cell(
    cells: Vec<String>,
    before: Vec<Vec<String>>,
    after: Vec<Vec<Gram>>,
) -> Result<Vec<CellAppend>, ServiceError> {
    if before.len() != cells.len() || after.len() != cells.len() {
        return Err(ServiceError::Internal(format!(
            "{} cells, read as {} chronicles and left as {}",
            cells.len(),
            before.len(),
            after.len()
        )));
    }
    cells
        .into_iter()
        .zip(before)
        .zip(after)
        .map(|((cell, before), mut after)| {
            let kept = after.len() >= before.len()
                && after.iter().zip(&before).all(|(gram, id)| &gram.id == id);
            if !kept {
                return Err(ServiceError::Internal(format!(
                    "the chronicle of '{cell}' changed a record it was read with"
                )));
            }
            let grams = after.split_off(before.len());
            Ok(CellAppend {
                cell,
                expected_head: before.len() as u64,
                grams,
            })
        })
        .collect()
}

/// The answer to a request under a key used before: the same answer when it
/// is the same request.
fn replay(key: &IdempotencyKey, request: &Value, receipt: Receipt) -> Result<Value, ServiceError> {
    // Two JSON values compare by content: serde_json's maps are ordered by
    // key (no `preserve_order` in this workspace), so the order a client
    // sent its fields in does not count.
    if &receipt.request == request {
        Ok(receipt.response)
    } else {
        Err(ServiceError::KeyReused(key.as_str().to_string()))
    }
}

/// Whether a string or key anywhere in `value` holds U+0000.
fn holds_nul(value: &Value) -> bool {
    match value {
        Value::String(s) => s.contains('\0'),
        Value::Array(items) => items.iter().any(holds_nul),
        Value::Object(map) => map.iter().any(|(k, v)| k.contains('\0') || holds_nul(v)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

/// Run `work` off the async runtime: a step builds an engine service and
/// executes regelwerken, which is CPU work.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ServiceError> + Send + 'static,
) -> Result<T, ServiceError> {
    tokio::task::spawn_blocking(move || {
        // What a cell elsewhere left on this thread before belongs to
        // another step.
        take_failure();
        match (work(), take_failure()) {
            // The step failed because a cell elsewhere gave no answer: say
            // that, not what the cell made of it. An error that does not
            // carry that failure is another one, and keeps its own name.
            (Err(e), Some(failure)) if e.to_string().contains(&failure.to_string()) => {
                Err(failure.into())
            }
            (done, Some(failure)) => {
                tracing::warn!(error = %failure, "a step went on without an answer of a cell elsewhere");
                done
            }
            (done, None) => done,
        }
    })
    .await
    .map_err(|e| ServiceError::Internal(format!("the step did not finish: {e}")))?
}

/// `case`, a description of the case (`Corpus::beschrijving`), with
/// `executor` as its `cel`: when the executor is another cell than the
/// case's own, the two trade places, with their names and the day each
/// begins, so the case's own cell becomes one of `andere_cellen`. A case
/// whose own cell is the executor, or without the executor among its other
/// cells, stays as it is.
fn as_seen_by(case: &mut Value, executor: &str) {
    let Some(map) = case.as_object_mut() else {
        return;
    };
    if map.get("cel").and_then(Value::as_str) == Some(executor) {
        return;
    }
    let Some(others) = map.get_mut("andere_cellen").and_then(Value::as_array_mut) else {
        return;
    };
    let Some(at) = others.iter().position(|c| c["cel"] == executor) else {
        return;
    };
    let mut cell = others.remove(at);
    for key in ["cel", "cel_naam", "begin"] {
        let own = map.get(key).cloned().unwrap_or(Value::Null);
        let theirs = cell.get(key).cloned().unwrap_or(Value::Null);
        map.insert(key.into(), theirs);
        if let Some(cell) = cell.as_object_mut() {
            cell.insert(key.into(), own);
        }
    }
    if let Some(others) = map.get_mut("andere_cellen").and_then(Value::as_array_mut) {
        others.insert(at, cell);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use async_trait::async_trait;

    use super::*;
    use crate::case::FIXTURE;
    use crate::clock::ControllableClock;
    use crate::store::Channel;
    use crate::store::memory::InMemoryStore;
    use regelrecht_poc_chronolexografie::ui_spec::Tabel;

    #[test]
    fn the_case_names_the_executor_as_its_cell() {
        let case = || {
            json!({
                "cel": "gemeente", "cel_naam": "de gemeente", "begin": "2026-01-01",
                "andere_cellen": [
                    {"cel": "ggd", "cel_naam": "de GGD", "begin": null},
                    {"cel": "rechtbank", "cel_naam": "de rechtbank", "begin": null}
                ]
            })
        };
        let mut seen = case();
        as_seen_by(&mut seen, "ggd");
        assert_eq!(
            seen,
            json!({
                "cel": "ggd", "cel_naam": "de GGD", "begin": null,
                "andere_cellen": [
                    {"cel": "gemeente", "cel_naam": "de gemeente", "begin": "2026-01-01"},
                    {"cel": "rechtbank", "cel_naam": "de rechtbank", "begin": null}
                ]
            })
        );
        // The case's own cell, or a cell the case does not know, changes nothing.
        for executor in ["gemeente", "elders"] {
            let mut seen = case();
            as_seen_by(&mut seen, executor);
            assert_eq!(seen, case(), "{executor}");
        }
    }

    /// The store in memory, refusing the first `conflicts` commits as if
    /// another request got in first. With `reset_first` the next commit
    /// finds a reset just before it, as when an admin empties the test
    /// setup while a step runs. With `intrude` a record lands right after
    /// every reset, as a submission that comes in at that moment.
    #[derive(Debug, Default)]
    struct Contested {
        inner: InMemoryStore,
        conflicts: usize,
        appends: AtomicUsize,
        reset_first: AtomicBool,
        intrude: bool,
    }

    #[async_trait]
    impl ChronicleStore for Contested {
        async fn load(&self, cell: &str) -> Result<StoredChronicle, StoreError> {
            self.inner.load(cell).await
        }
        async fn load_all(&self, cells: &[&str]) -> Result<Vec<StoredChronicle>, StoreError> {
            self.inner.load_all(cells).await
        }
        async fn receipt(&self, key: &IdempotencyKey) -> Result<Option<Receipt>, StoreError> {
            self.inner.receipt(key).await
        }
        async fn test_day(&self) -> Result<Option<NaiveDate>, StoreError> {
            self.inner.test_day().await
        }
        async fn set_test_day(&self, day: NaiveDate) -> Result<(), StoreError> {
            self.inner.set_test_day(day).await
        }
        async fn reset(&self, begin: Vec<CellAppend>) -> Result<(), StoreError> {
            let cell = begin
                .iter()
                .find(|a| !a.grams.is_empty())
                .map(|a| a.cell.clone());
            self.inner.reset(begin).await?;
            if let Some(cell) = cell.filter(|_| self.intrude) {
                let now = self.inner.load(&cell).await?;
                let mut gram = now.grams[0].gram.clone();
                gram.id = "binnengekomen-na-de-reset".into();
                let commit = Commit {
                    append: CellAppend {
                        cell,
                        expected_head: now.head(),
                        grams: vec![gram],
                    },
                    read: Vec::new(),
                    keyed: None,
                    recorded_by: None,
                    by_policy: BTreeSet::new(),
                    generation: now.generation,
                };
                self.inner.append(commit).await?;
            }
            Ok(())
        }
        async fn append(&self, commit: Commit) -> Result<Appended, StoreError> {
            if self.reset_first.swap(false, Ordering::SeqCst) {
                self.inner.reset(Vec::new()).await?;
            }
            if self.appends.fetch_add(1, Ordering::SeqCst) < self.conflicts {
                return Err(StoreError::Conflict {
                    cell: "x".into(),
                    expected: 0,
                    actual: 1,
                });
            }
            self.inner.append(commit).await
        }
    }

    /// The cell of the fixture that runs the process.
    const GEMEENTE: &str = "fictieve_gemeente";
    /// The other cell of the fixture, an external party.
    const KEURINGSDIENST: &str = "fictieve_keuringsdienst";
    /// A made-up citizen number of the BSN test range.
    const BSN: &str = "999990020";

    /// The fixture's case, as loaded.
    fn fixture() -> Corpus {
        crate::case::load(std::path::Path::new(FIXTURE)).unwrap().0
    }

    /// The service on `corpus`, on a store in memory.
    async fn start(corpus: Corpus) -> Result<Service, ServiceError> {
        let store = Arc::new(InMemoryStore::new());
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        Service::start(corpus, store, clock).await
    }

    /// The service on the fixture after `adjust` changed it.
    async fn service_with(adjust: impl FnOnce(&mut Corpus)) -> Service {
        let mut corpus = fixture();
        adjust(&mut corpus);
        start(corpus).await.unwrap()
    }

    /// The service on the fixture, on a store that refuses the first
    /// `conflicts` commits.
    async fn service(conflicts: usize) -> (Service, Arc<Contested>) {
        let corpus = fixture();
        let store = Arc::new(Contested {
            conflicts,
            ..Contested::default()
        });
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        let s = Service::start(corpus, Arc::clone(&store) as _, clock)
            .await
            .unwrap();
        (s, store)
    }

    /// The made-up `sub` of the account the tests act as.
    pub(crate) const ACTOR: &str = "00000000-0000-4000-8000-0000000000ac";

    /// [`ACTOR`] after the test login.
    pub(crate) fn actor() -> Actor {
        Actor {
            account: ACTOR.into(),
            channel: Channel::TestLogin,
        }
    }

    /// The citizen of the tests, logged in with `method`, as the API makes
    /// them a submitter.
    pub(crate) fn submitter(method: &str) -> Indiener {
        Indiener {
            inlog: serde_json::from_value(json!({
                "bsn_aanvrager": BSN,
                "naam": "A. Voorbeeld",
            }))
            .unwrap(),
            inlogmiddel: Some(method.into()),
        }
    }

    /// An application under the case's own article, as the citizen of the
    /// tests submits it.
    pub(crate) fn submission() -> Step {
        Step::Submit(Submit {
            article: None,
            refers_to: None,
            fields: serde_json::from_value(json!({
                "adres_aanvrager": "Voorbeeldlaan 2",
                "woont_in_gemeente": true,
            }))
            .unwrap(),
            submitter: Some(submitter("DigiD")),
        })
    }

    /// A service on the poc's test source with a login step, whose
    /// accredited service knows the users bakker, kapper and bloemist.
    pub(crate) async fn login_step_service() -> Service {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../poc-chronolexografie/tests/bron-inlogstap/bron.yaml");
        let (corpus, _) = crate::case::load(&manifest).unwrap();
        start(corpus).await.unwrap()
    }

    #[tokio::test]
    async fn a_conflict_runs_the_step_again() {
        let (s, store) = service(2).await;
        let gram = s.perform(None, submission(), &actor()).await.unwrap();
        assert_eq!(gram["kind"], json!("AANVRAAG"));
        assert_eq!(store.appends.load(Ordering::SeqCst), 3);
        assert_eq!(s.store.load(GEMEENTE).await.unwrap().head(), 1);
    }

    #[tokio::test]
    async fn conflicts_without_end_give_up_and_record_nothing() {
        let (s, _) = service(MAX_ATTEMPTS).await;
        let e = s.perform(None, submission(), &actor()).await.unwrap_err();
        assert!(matches!(e, ServiceError::Busy), "{e}");
        assert_eq!(s.store.load(GEMEENTE).await.unwrap().head(), 0);
    }

    #[tokio::test]
    async fn a_step_that_a_reset_overtook_runs_again_on_what_the_reset_left() {
        // The fixture begins with nothing, so the reset puts every head back
        // where the step read it: only the generation tells.
        let (s, store) = service(0).await;
        store.reset_first.store(true, Ordering::SeqCst);
        let gram = s.perform(None, submission(), &actor()).await.unwrap();
        assert_eq!(store.appends.load(Ordering::SeqCst), 2);
        let stored = store.inner.load(GEMEENTE).await.unwrap();
        assert_eq!(stored.generation, 1);
        assert_eq!(stored.into_grams()[0].id, gram["id"].as_str().unwrap());
    }

    #[tokio::test]
    async fn a_request_with_a_nul_character_is_refused_and_records_nothing() {
        let (s, _) = service(0).await;
        let mut step = submission();
        if let Step::Submit(submit) = &mut step {
            submit
                .fields
                .insert("adres_aanvrager".into(), json!("Voorbeeld\u{0}laan 2"));
        }
        let e = s.perform(None, step, &actor()).await.unwrap_err();
        assert!(matches!(e, ServiceError::Refused(_)), "{e}");
        assert_eq!(s.store.load(GEMEENTE).await.unwrap().head(), 0);
        assert!(holds_nul(&json!({ "a\u{0}": 1 })));
        assert!(!holds_nul(&json!({ "a": ["b", 1, null] })));
    }

    #[tokio::test]
    async fn a_step_is_recorded_as_made_by_its_account_and_a_key_replays_only_for_it() {
        let (s, store) = service(0).await;
        let key: IdempotencyKey = "k-1".parse().unwrap();
        let first = s
            .perform(Some(key.clone()), submission(), &actor())
            .await
            .unwrap();
        let stored = store.inner.load(GEMEENTE).await.unwrap();
        assert_eq!(stored.grams[0].recorded_by.as_deref(), Some(ACTOR));
        assert_eq!(stored.grams[0].recorded_via, Some(Channel::TestLogin));
        let again = s
            .perform(Some(key.clone()), submission(), &actor())
            .await
            .unwrap();
        assert_eq!(again, first);
        let e = s
            .perform(
                Some(key),
                submission(),
                &Actor {
                    account: "someone-else".into(),
                    channel: Channel::TestLogin,
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(e, ServiceError::KeyReused(_)), "{e}");
        // The replay recorded no second application.
        assert_eq!(s.store.load(GEMEENTE).await.unwrap().head(), 1);
    }

    #[tokio::test]
    async fn a_submission_holds_what_the_login_fills() {
        let (s, _) = service(0).await;
        let gram = s.perform(None, submission(), &actor()).await.unwrap();
        assert_eq!(gram["fields"]["bsn_aanvrager"], json!(BSN), "{gram}");
        assert_eq!(gram["fields"]["naam_aanvrager"], json!("A. Voorbeeld"));
    }

    #[tokio::test]
    async fn the_dossier_and_the_holder_of_a_record_come_from_the_chronicles() {
        let (s, _) = service(0).await;
        assert_eq!(s.login_field(), "bsn_aanvrager");
        let gram = s.perform(None, submission(), &actor()).await.unwrap();
        let id = gram["id"].as_str().unwrap();
        let mine = s.dossier(BSN).await.unwrap();
        assert!(mine.holds(id));
        assert_eq!(mine.grams.len(), 1);
        assert!(s.dossier("999990032").await.unwrap().grams.is_empty());
        assert_eq!(s.holder(id).await.unwrap().as_deref(), Some(GEMEENTE));
        assert_eq!(s.holder("no-such-record").await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_decision_answers_the_application_in_the_work_queue_and_the_dossier() {
        let (s, _) = service(0).await;
        let application = s.perform(None, submission(), &actor()).await.unwrap();
        let id = application["id"].as_str().unwrap().to_string();
        let queue = s.work_queue().await.unwrap();
        assert_eq!(queue.open.len(), 1);
        assert_eq!(queue.open[0].submission.id, id);

        let decision = Decide {
            submission: id.clone(),
            after: None,
            findings: Map::new(),
        };
        let taken = s
            .perform(None, Step::Decide(decision), &actor())
            .await
            .unwrap();
        assert!(s.work_queue().await.unwrap().open.is_empty(), "{taken}");
        // The application, the decision, and the order of the card the
        // system of the municipality recorded with it.
        let (dossier, stand) = s.dossier_with_stand(BSN).await.unwrap();
        assert_eq!(dossier.grams.len(), 3);
        assert!(stand.antwoorden.contains_key(&id), "{stand:?}");
        let chronicle = s.chronicle(GEMEENTE).await.unwrap();
        assert_eq!(chronicle["kop"], json!(3));
        assert_eq!(chronicle["cel_naam"], json!("Fictieve gemeente"));
    }

    #[tokio::test]
    async fn the_executor_records_a_fact_about_a_decision() {
        let (s, _) = service(0).await;
        let application = s.perform(None, submission(), &actor()).await.unwrap();
        let decision = Decide {
            submission: application["id"].as_str().unwrap().into(),
            after: None,
            findings: Map::new(),
        };
        s.perform(None, Step::Decide(decision), &actor())
            .await
            .unwrap();
        // The decision is the record after the application.
        let decision_id = s.store.load(GEMEENTE).await.unwrap().into_grams()[1]
            .id
            .clone();
        let fact = Step::Record(Record {
            cell: GEMEENTE.into(),
            fact: "fictieve_kaartwet#2#kaart_uitgereikt".into(),
            fields: serde_json::from_value(json!({ "balie": "Stadhuis" })).unwrap(),
            refers_to: Some(decision_id.clone()),
        });
        let gram = s.perform(None, fact, &actor()).await.unwrap();
        assert_eq!(gram["refers_to"], json!(decision_id), "{gram}");
        assert_eq!(s.store.load(GEMEENTE).await.unwrap().head(), 4);
    }

    /// What the cell's system records in the step, because the law requires
    /// it, is kept as made by the article that declares the fact; the record the
    /// request asked for is the account's.
    #[tokio::test]
    async fn a_fact_the_system_records_in_a_step_is_kept_as_made_by_its_article() {
        let (s, _) = service(0).await;
        let application = s.perform(None, submission(), &actor()).await.unwrap();
        let decision = Decide {
            submission: application["id"].as_str().unwrap().into(),
            after: None,
            findings: Map::new(),
        };
        s.perform(None, Step::Decide(decision), &actor())
            .await
            .unwrap();
        let stored = s.store.load(GEMEENTE).await.unwrap();
        let kept: Vec<(Option<&str>, Option<Channel>, Option<&str>)> = stored
            .grams
            .iter()
            .map(|g| {
                (
                    g.recorded_by.as_deref(),
                    g.recorded_via,
                    g.gram.fact.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            kept,
            [
                (Some(ACTOR), Some(Channel::TestLogin), None),
                (Some(ACTOR), Some(Channel::TestLogin), None),
                (
                    Some("fictieve_kaartwet#5"),
                    Some(Channel::Policy),
                    Some("kaart_besteld")
                ),
            ]
        );
    }

    #[tokio::test]
    async fn only_the_other_cells_of_the_case_are_external() {
        let (s, _) = service(0).await;
        assert_eq!(s.executor(), GEMEENTE);
        assert!(!s.is_external(GEMEENTE));
        assert!(s.is_external(KEURINGSDIENST));
        assert!(!s.is_external("no_such_cell"));
        assert!(matches!(
            s.chronicle("no_such_cell").await,
            Err(ServiceError::UnknownCell(_))
        ));
    }

    #[tokio::test]
    async fn a_login_through_the_step_records_the_authentication_once_granted() {
        let s = login_step_service().await;
        let cell = "voorbeeld_erkende_dienst";
        let head = || async { s.chronicle(cell).await.unwrap()["kop"].as_u64().unwrap() };
        let before = head().await;

        let refused = s
            .log_in("kapper", "welkom", &Service::step_actor("kapper"))
            .await
            .unwrap();
        assert_eq!(refused, LoginOutcome::NotAuthorized);
        let wrong = s
            .log_in("bakker", "verkeerd", &Service::step_actor("bakker"))
            .await
            .unwrap();
        assert_eq!(wrong, LoginOutcome::WrongPassword);
        assert_eq!(head().await, before, "a refused login records nothing");

        let LoginOutcome::LoggedIn(claims) = s
            .log_in("bakker", "welkom", &Service::step_actor("bakker"))
            .await
            .unwrap()
        else {
            unreachable!("bakker may log in");
        };
        assert_eq!(claims["kvk_nummer"], "99970011");
        assert_eq!(head().await, before + 1);
        let step = Step::LogIn(LogIn {
            gebruikersnaam: "bakker".into(),
            wachtwoord: "welkom".into(),
        });
        assert!(!serde_json::to_string(&step).unwrap().contains("welkom"));
        assert!(!format!("{step:?}").contains("welkom"));
    }

    #[tokio::test]
    async fn a_login_through_the_step_keeps_the_account_and_channel_that_asked() {
        let s = login_step_service().await;
        let cell = "voorbeeld_erkende_dienst";
        let outcome = s.log_in("bakker", "welkom", &actor()).await.unwrap();
        assert!(matches!(outcome, LoginOutcome::LoggedIn(_)));
        let stored = s.store.load(cell).await.unwrap();
        let last = stored.grams.last().unwrap();
        assert_eq!(last.recorded_by.as_deref(), Some(ACTOR));
        assert_eq!(last.recorded_via, Some(Channel::TestLogin));
    }

    #[tokio::test]
    async fn the_begin_names_the_numbers_of_the_login_key() {
        let s = login_step_service().await;
        let numbers: Vec<String> = s
            .begin_identities("kvk_nummer")
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(numbers, ["99970011", "99970022", "99970033"]);
        assert!(s.login_offer().await.unwrap().is_some());
    }

    #[tokio::test]
    async fn the_identity_fields_hold_the_login_field_and_every_field_filled_from_the_login() {
        let s = service_with(|_| {}).await;
        let fields = s.identity_fields();
        assert_eq!(fields, ["bsn_aanvrager", "naam_aanvrager"]);
        assert_eq!(s.name_field(), Some("naam_aanvrager"));
    }

    /// The field the UI spec marks as the display name names the applicant;
    /// without one, the field filled with the name does.
    #[tokio::test]
    async fn the_field_marked_as_display_name_names_the_applicant() {
        let mut corpus = fixture();
        assert_eq!(corpus.ui_spec.weergavenaam, None);
        assert_eq!(
            start(corpus.clone()).await.unwrap().name_field(),
            Some("naam_aanvrager")
        );
        corpus.ui_spec.weergavenaam = Some("adres_aanvrager".into());
        assert_eq!(
            start(corpus).await.unwrap().name_field(),
            Some("adres_aanvrager")
        );
    }

    /// A field the UI spec fills from a claim no login of this server keeps
    /// would stay empty: the server does not start.
    #[tokio::test]
    async fn a_field_filled_from_a_claim_no_login_keeps_stops_the_server() {
        let mut corpus = fixture();
        corpus.ui_spec.systeem.insert(
            "adres_aanvrager".into(),
            Systeemvulling::Inlogclaim("adres".into()),
        );
        let e = start(corpus).await.unwrap_err();
        assert!(
            matches!(e, ServiceError::LoginClaim(ref c) if c == &["adres"]),
            "{e}"
        );
    }

    /// A check of a field (`check`) with the rule `from` and one message.
    fn check(from: &str) -> regelrecht_poc_chronolexografie::ui_spec::Controle {
        use regelrecht_poc_chronolexografie::ui_spec::{Controle, Controlemelding, Toon};
        Controle {
            from: from.into(),
            messages: std::collections::BTreeMap::from([(
                "false".to_string(),
                Controlemelding {
                    tone: Toon::Warning,
                    text: "Niet compleet.".into(),
                },
            )]),
            pending: None,
        }
    }

    /// The rule of the fixture's administrative law that the check of the
    /// fixture asks: whether an application holds a name and an address,
    /// which reads both what the applicant fills and what the login fills.
    const VOLLEDIG: &str = "fictieve_bestuurswet#2#aanvraag_volledig";

    /// The preview of a form computes each check on what the form holds now,
    /// as the system fills it, beside what the system fills; it records
    /// nothing.
    #[tokio::test]
    async fn a_check_says_what_its_rule_gives_on_the_form_as_it_is_now() {
        let s = service_with(|_| {}).await;
        let article = s.application_article().to_string();
        let preview = |fields: Value| {
            s.form_preview(
                article.clone(),
                submitter("DigiD"),
                serde_json::from_value(fields).unwrap(),
            )
        };
        let met = preview(json!({ "adres_aanvrager": "Voorbeeldlaan 2" }))
            .await
            .unwrap();
        assert_eq!(
            met["controles"]["adres_aanvrager"],
            json!({ "bron": VOLLEDIG, "waarde": true }),
            "{met}"
        );
        // What the system fills stands beside it.
        assert_eq!(
            met["systeem"]["naam_aanvrager"],
            json!("A. Voorbeeld"),
            "{met}"
        );
        assert!(met.get("systeem_fout").is_none(), "{met}");
        let zonder = preview(json!({})).await.unwrap();
        assert_eq!(
            zonder["controles"]["adres_aanvrager"]["waarde"],
            json!(false),
            "{zonder}"
        );
        // Nothing was recorded.
        assert!(s.work_queue().await.unwrap().open.is_empty());
        // The forms carry the check, so the form knows what to show.
        let forms = s.forms().await.unwrap();
        assert_eq!(
            forms["controles"]["adres_aanvrager"]["from"],
            json!(VOLLEDIG)
        );
        assert_eq!(
            forms["controles"]["adres_aanvrager"]["messages"]["false"]["tone"],
            json!("warning")
        );
    }

    /// A check whose rule the law does not hold would never show a message:
    /// the server does not start.
    #[tokio::test]
    async fn a_check_with_a_rule_the_law_does_not_hold_stops_the_server() {
        let start_with = |from: &'static str| async move {
            let mut corpus = fixture();
            corpus
                .ui_spec
                .controles
                .insert("adres_aanvrager".into(), check(from));
            start(corpus).await
        };
        let e = start_with("fictieve_bestuurswet#2#geen_uitvoer")
            .await
            .unwrap_err();
        assert!(
            matches!(&e, ServiceError::Check(why) if why.len() == 1 && why[0].contains("no output 'geen_uitvoer'")),
            "{e}"
        );
        let e = start_with("fictieve_bestuurswet#99#x").await.unwrap_err();
        assert!(matches!(&e, ServiceError::Check(_)), "{e}");
        assert!(start_with(VOLLEDIG).await.is_ok());
    }

    /// A table that makes a row per item of a field that is no list of its
    /// fact would show no item: the server does not start.
    #[tokio::test]
    async fn a_table_with_each_on_no_list_stops_the_server() {
        let mut corpus = fixture();
        corpus.ui_spec.tabellen.push(Tabel {
            naam: "T9".into(),
            element: None,
            rol: None,
            rol_generiek: None,
            veld: None,
            uitkomst: None,
            feit: Some("regeling_x#1#niet_vastgelegd".into()),
            kolommen: Vec::new(),
            elk: Some("lijst".into()),
            herkomst: Vec::new(),
            bij_indiening: std::collections::BTreeMap::new(),
            groep: None,
            label: None,
            help: None,
        });
        let e = start(corpus).await.unwrap_err();
        assert!(
            matches!(&e, ServiceError::Table(why) if why.len() == 1 && why[0].contains("'T9'")),
            "{e}"
        );
    }

    /// The form starts with what a source gives (`fill: {from}`); the server
    /// starts.
    #[tokio::test]
    async fn a_ui_spec_that_prefills_a_field_starts_the_server() {
        let mut corpus = fixture();
        corpus
            .ui_spec
            .prefill
            .insert("adres_aanvrager".into(), "r#5#adres".into());
        let service = start(corpus).await.unwrap();
        assert!(
            service
                .corpus
                .ui_spec
                .prefill
                .contains_key("adres_aanvrager")
        );
    }

    #[test]
    fn a_chronicle_that_lost_a_record_is_a_bug() {
        let e = appended(vec!["a".into()], vec![vec!["1".into()]], vec![vec![]]).unwrap_err();
        assert!(matches!(e, ServiceError::Internal(_)), "{e}");
        let e = appended(vec!["a".into()], vec![vec![]], vec![]).unwrap_err();
        assert!(matches!(e, ServiceError::Internal(_)), "{e}");
    }

    /// A step records in one chronicle; the other cells it read are kept by
    /// their heads, so a commit on a stale view of them is refused.
    #[test]
    fn a_step_records_in_one_chronicle_and_holds_the_heads_it_read() {
        let gram = |id: &str, cell: &str| crate::store::contract::gram(id, cell);
        let (append, read) = appended(
            vec!["a".into(), "b".into()],
            vec![vec!["1".into()], vec![]],
            vec![vec![gram("1", "a")], vec![gram("2", "b")]],
        )
        .unwrap();
        assert_eq!((append.cell.as_str(), append.expected_head), ("b", 0));
        assert_eq!(
            read,
            [ReadHead {
                cell: "a".into(),
                head: 1
            }]
        );
        let e = appended(
            vec!["a".into(), "b".into()],
            vec![vec![], vec![]],
            vec![vec![gram("1", "a")], vec![gram("2", "b")]],
        )
        .unwrap_err();
        assert!(
            matches!(&e, ServiceError::Refused(why) if why.contains("a, b")),
            "{e}"
        );
    }
}
