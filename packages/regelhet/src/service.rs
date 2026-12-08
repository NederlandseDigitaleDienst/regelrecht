//! The steps of the process for every user at once: per request the cells
//! are loaded from the [`ChronicleStore`], the step of the kern runs on them
//! on the day the [`Clock`] gives, and what the step recorded goes back to
//! the store in one [`Commit`].
//!
//! The steps are those of the chronolexografie poc (`kern`); this module only
//! carries the state between them. A step that writes ([`Step`]) is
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
//! (`cel`). The other cells of the case are external parties
//! ([`crate::external`]); their chronicles run in the same commits, but what
//! they do comes in through the admin panel.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use chrono::NaiveDate;
use regelrecht_cel::Gram;
use regelrecht_poc_chronolexografie::aanvraagregels;
use regelrecht_poc_chronolexografie::brongegevens;
use regelrecht_poc_chronolexografie::kern::{self, Cellen, Corpus, Indiener};
use regelrecht_poc_chronolexografie::stand::Stand;
use regelrecht_poc_chronolexografie::ui_spec::Systeemvulling;
use serde::Serialize;
use serde_json::{Map, Value, json};
use tokio::sync::OwnedSemaphorePermit;

use crate::clock::Clock;
use crate::store::{
    Actor, Appended, CellAppend, Channel, ChronicleStore, Commit, IdempotencyKey, Keyed, Receipt,
    StoreError, StoredChronicle,
};

mod data;
mod heavy;
mod link;
mod login;
mod notes;
mod person;
mod step;
mod views;

use data::managed_fields;
use heavy::Turns;
pub use heavy::{DEFAULT_HEAVY_LIMIT, DEFAULT_HEAVY_WAIT, HeavyWork};
use link::LinkRole;
pub use link::{AnsweredRequest, ExternalParty, OpenRequest, Outbound};
use login::login_field;
pub use login::{LoginOutcome, NAME_FIELDS};
pub use person::{Dossier, SourceData};
pub use step::{Decide, LogIn, Record, SendCopy, Step, Submit, TakeOver};
pub use views::{Grant, Waiting, WorkQueue};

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
    /// The case names under `uitgeven` an answer the server cannot hand out
    /// on the login field alone ([`brongegevens::ongeschikt`]).
    #[error(
        "the case names answers under `uitgeven` that cannot be handed out on the login field \
         alone: {}",
        .0.join("; ")
    )]
    Handout(Vec<String>),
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
    /// The UI spec lets an employee type over, from an application on
    /// paper, the field the login fills with who applies (`typed` of
    /// `paper_intake`); the employee gives that apart.
    #[error(
        "the UI spec lets an employee type '{0}' over from paper (`typed` of `paper_intake`), \
         the field the login fills; the employee gives who applies above the form"
    )]
    PaperTyped(String),
    /// The UI spec keeps a fact of the executor's data (`edit`) that the
    /// executor does not record, or by a key that is no field of it.
    #[error("the UI spec keeps the executor's data by `edit`, but {0}")]
    ManagedData(String),
}

/// The claims of a login that a field of the UI spec can take with
/// `login: <claim>`: every login of this server (Keycloak, the test login,
/// FSC voor Burgers) keeps the identifier, which fills the login field, and
/// the browser logins the name. Nothing else.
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

impl From<StoreError> for ServiceError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

/// The cells of the case as one step read them: per cell, in the order of
/// the case, its records.
struct Read {
    chronicles: Vec<StoredChronicle>,
}

impl Read {
    /// Per record the server recorded by an article of the executor's own
    /// policy ([`Channel::Policy`]), that article.
    fn by_policy(&self) -> BTreeMap<String, String> {
        self.chronicles
            .iter()
            .flat_map(|c| &c.grams)
            .filter(|g| g.recorded_via == Some(Channel::Policy))
            .filter_map(|g| Some((g.gram.id.clone(), g.recorded_by.clone()?)))
            .collect()
    }

    /// The generation the chronicles were read in; one read is all one.
    fn generation(&self) -> u64 {
        self.chronicles.first().map_or(0, |c| c.generation)
    }
}

/// What a step that records came to: its answer, the appends to commit,
/// and which of their records the executor's policy made ([`Commit::by_policy`]).
struct Ran {
    response: Value,
    appends: Vec<CellAppend>,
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
    link: LinkRole,
    heavy: Turns,
}

impl Service {
    /// Empty the test setup: every chronicle, the kept answers and the test
    /// clock, and record what the case begins with, as at a fresh start, in
    /// the same go ([`ChronicleStore::reset`]). The caller sees to it that
    /// this runs only in test mode.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Store`] when the store fails; nothing is emptied then.
    pub async fn reset(&self) -> Result<(), ServiceError> {
        let begin = self.beginning().await?;
        Ok(self.store.reset(begin).await?)
    }

    /// The service for `corpus` on `store` and `clock`. When no cell of the
    /// case has a record yet, what the case begins with (its `begin`) is
    /// committed first, once, whichever instance gets there first.
    ///
    /// # Errors
    ///
    /// When the UI spec asks what this server does not do: no single login
    /// field ([`ServiceError::LoginField`]), a prefill the applicant may
    /// change (no longer: see [`Service::prefill_preview`]), or a claim of the login it does not
    /// keep ([`ServiceError::LoginClaim`]); when the store fails, or the
    /// case's beginning does not record.
    pub async fn start(
        corpus: Corpus,
        store: Arc<dyn ChronicleStore>,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, ServiceError> {
        let cells = corpus.cellen().map(str::to_string).collect();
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
        if let Some(paper) = &corpus.ui_spec.papieren_invoer
            && paper.overtypt.contains(&login_field)
        {
            return Err(ServiceError::PaperTyped(login_field));
        }
        if !corpus.casus.uitgeven.is_empty() {
            let today = clock.today().await?;
            let cellen = corpus.cell()?;
            let service = corpus.service()?;
            let refused = brongegevens::ongeschikt(&corpus, service, &cellen, &login_field, today)?;
            if !refused.is_empty() {
                return Err(ServiceError::Handout(refused));
            }
        }
        if !corpus.ui_spec.gegevensbeheer.is_empty() {
            let today = clock.today().await?;
            managed_fields(&corpus, today)?;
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
            link: LinkRole::default(),
            heavy: Turns::new(HeavyWork::default()),
        };
        service.begin().await?;
        Ok(service)
    }

    async fn begin(&self) -> Result<(), ServiceError> {
        let read = self.read().await?;
        if read.chronicles.iter().any(|c| c.head() > 0) {
            return Ok(());
        }
        let appends = self.beginning().await?;
        if appends.is_empty() {
            return Ok(());
        }
        // No key: the expected heads of 0 already make sure the beginning is
        // recorded once, whichever instance gets there first.
        let commit = Commit {
            appends,
            keyed: None,
            recorded_by: None,
            by_policy: BTreeSet::new(),
            generation: read.generation(),
        };
        match self.store.append(commit).await {
            // Another instance began first, or a reset recorded the
            // beginning itself: what is there counts.
            Ok(_) | Err(StoreError::Conflict { .. } | StoreError::Reset { .. }) => Ok(()),
            Err(e) => Err(e.into()),
        }
    }

    /// What the case begins with (its `begin`), per cell after a head of 0;
    /// nothing when it begins with no record at all.
    async fn beginning(&self) -> Result<Vec<CellAppend>, ServiceError> {
        let corpus = Arc::clone(&self.corpus);
        let begun = blocking(move || Ok(corpus.cell()?.kronieken())).await?;
        if begun.iter().all(Vec::is_empty) {
            return Ok(Vec::new());
        }
        Ok(self
            .cells
            .iter()
            .zip(begun)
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

    /// Today, by the clock of this service.
    ///
    /// # Errors
    ///
    /// When the clock keeps its day in the store and the store fails.
    pub async fn today(&self) -> Result<NaiveDate, ServiceError> {
        Ok(self.clock.today().await?)
    }

    /// The case as a screen shows it: its text and what follows from the
    /// law (`Corpus::beschrijving`), and today.
    ///
    /// # Errors
    ///
    /// As [`Service::today`].
    pub async fn case(&self) -> Result<Value, ServiceError> {
        let mut case = self.corpus.beschrijving();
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
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            Ok(kern::vormen(&corpus, &cellen, today)?)
        })
        .await
    }

    /// The cell this server runs the process for, whose employees log in to
    /// the back office: the case's own cell (`cel` in the case file).
    pub fn executor(&self) -> &str {
        &self.corpus.casus.cel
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

    /// Run at most `work.limit` heavy evaluations at once ([`HeavyWork`]),
    /// in place of [`HeavyWork::default`].
    #[must_use]
    pub fn with_heavy_work(mut self, work: HeavyWork) -> Self {
        self.heavy = Turns::new(work);
        self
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
            // PostgreSQL's jsonb cannot hold U+0000; refused for every store
            // alike, so the store in memory does not accept what Postgres
            // would fail on.
            return Err(ServiceError::Refused(
                "the request holds a NUL character (U+0000), which is not stored".into(),
            ));
        }
        if let Some(key) = &key
            && let Some(receipt) = self.store.receipt(key).await?
        {
            return replay(key, &request, receipt);
        }
        let step = Arc::new(step);
        // A decision is a heavy evaluation: it takes the decision again with
        // the trace for why. One turn for every attempt together, so an
        // attempt after a conflict never waits for a second turn while it
        // holds the first. Each attempt's work holds the turn too: when the
        // client goes away, this future is dropped while that work runs on.
        let turn = match step.as_ref() {
            Step::Decide(_) => Some(Arc::new(self.heavy.take().await?)),
            _ => None,
        };
        for _ in 0..MAX_ATTEMPTS {
            let ran = self.run(Arc::clone(&step), turn.clone()).await?;
            let commit = Commit {
                appends: ran.appends,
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
    /// recorded in each cell. `turn`, when given, is held until the work is
    /// done, also when the caller stops waiting for it.
    async fn run(
        &self,
        step: Arc<Step>,
        turn: Option<Arc<OwnedSemaphorePermit>>,
    ) -> Result<Ran, ServiceError> {
        let read = self.read().await?;
        let generation = read.generation();
        let corpus = Arc::clone(&self.corpus);
        let cells = self.cells.clone();
        let today = self.today().await?;
        // An application on paper counts from the day it was received, which
        // lies on or before today by the clock of the case.
        let on = match step.received_on() {
            Some(day) if day > today => {
                return Err(ServiceError::Refused(format!(
                    "the day of receipt ({day}) lies after today ({today})"
                )));
            }
            Some(day) => day,
            None => today,
        };
        blocking(move || {
            let _turn = turn;
            let before: Vec<Vec<String>> = read
                .chronicles
                .iter()
                .map(|c| c.grams.iter().map(|g| g.gram.id.clone()).collect())
                .collect();
            let mut cellen = restore(&corpus, read)?;
            let applied = step.apply(&corpus, &mut cellen, on)?;
            let appends = appended(cells, before, cellen.kronieken())?;
            Ok(Ran {
                response: applied.response,
                appends,
                by_policy: applied.by_policy.into_iter().collect(),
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
        let cells: Vec<&str> = self.cells.iter().map(String::as_str).collect();
        let chronicles = self.store.load_all(&cells).await?;
        if chronicles.len() != cells.len() {
            return Err(ServiceError::Internal(format!(
                "the store gave {} chronicles for {} cells",
                chronicles.len(),
                cells.len()
            )));
        }
        if chronicles
            .windows(2)
            .any(|pair| pair[0].generation != pair[1].generation)
        {
            return Err(ServiceError::Internal(
                "the store gave chronicles of more than one generation".into(),
            ));
        }
        Ok(Read { chronicles })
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
    Ok(corpus.herstellen(
        read.chronicles
            .into_iter()
            .map(StoredChronicle::into_grams)
            .collect(),
    )?)
}

/// Per cell what the step appended after the records `before` held, as a
/// commit takes it. A chronicle is append-only: one that lost or changed a
/// record it was read with is a bug, not a request to store.
fn appended(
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
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|e| ServiceError::Internal(format!("the step did not finish: {e}")))?
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) mod tests {
    use std::num::NonZeroUsize;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::time::Duration;

    use async_trait::async_trait;

    use super::*;
    use crate::clock::ControllableClock;
    use crate::store::memory::InMemoryStore;
    use regelrecht_poc_chronolexografie::ui_spec::{PapierenInvoer, Tabel};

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
        async fn delivered(&self, to: &str) -> Result<BTreeSet<String>, StoreError> {
            self.inner.delivered(to).await
        }
        async fn mark_delivered(&self, gram: &str, to: &str) -> Result<(), StoreError> {
            self.inner.mark_delivered(gram, to).await
        }
        async fn notes(&self, cell: &str) -> Result<Vec<crate::store::StoredNote>, StoreError> {
            self.inner.notes(cell).await
        }
        async fn add_note(
            &self,
            note: crate::store::Note,
        ) -> Result<crate::store::StoredNote, StoreError> {
            self.inner.add_note(note).await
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
                    appends: vec![CellAppend {
                        cell,
                        expected_head: now.head(),
                        grams: vec![gram],
                    }],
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

    async fn service(conflicts: usize) -> (Service, Arc<Contested>) {
        let (corpus, _) =
            crate::case::load(std::path::Path::new(crate::config::DEFAULT_MANIFEST)).unwrap();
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

    const GEMEENTE: &str = "gemeente_wilgendaal";
    const GGD: &str = "ggd_wilgendaal";
    const ADVICE: &str =
        "beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#5#geneeskundig_advies_uitgebracht";

    /// A service on a store of its own, linked as [`Service::with_link`]
    /// takes it.
    async fn linked(party: Option<&str>, with: &str) -> Service {
        let (s, _) = service(0).await;
        s.with_link(party, [with.to_string()]).unwrap()
    }

    /// Carry every record `from` still has to send over to `to`, as the
    /// link does, and confirm each.
    async fn carry(from: &Service, to: &Service) -> usize {
        let outbound = from.outbound().await.unwrap();
        for o in &outbound {
            let step = TakeOver {
                cell: from.own_cell().into(),
                fact: format!("{}#{}", o.gram.basis, o.gram.fact.as_deref().unwrap()),
                fields: o.gram.fields.clone().into_iter().collect(),
                on: o.gram.recorded_on,
            };
            to.take_over(from.own_cell(), &o.gram.id, step, true)
                .await
                .unwrap();
            from.confirm_delivery(&o.gram.id, &o.to).await.unwrap();
        }
        outbound.len()
    }

    /// The decision on a fresh application of the tests, as a preview asks
    /// it: the GGD's advice is not in yet, so the card is refused. Without an
    /// advice the policy leaves the criteria to the college, so the decision
    /// carries the college's findings on them.
    async fn decision_on_application(s: &Service) -> Decide {
        let aanvraag = s.perform(None, submission(), &actor()).await.unwrap();
        Decide {
            submission: aanvraag["id"].as_str().unwrap().to_string(),
            after: None,
            findings: serde_json::from_value(json!({
                "langdurige_loopbeperking_volgens_college": true,
                "continu_afhankelijk_van_hulp_bestuurder_volgens_college": false,
                "permanent_rolstoelgebonden_volgens_college": false,
                "ernstige_beperkingen_andere_dan_loopbeperkingen_volgens_college": false,
            }))
            .unwrap(),
        }
    }

    #[tokio::test]
    async fn a_preview_says_why_only_when_asked() {
        let (s, _) = service(0).await;
        let d = decision_on_application(&s).await;
        let kaal = s.preview(d.clone(), kern::Uitleg::Zonder).await.unwrap();
        let met = s.preview(d, kern::Uitleg::Met).await.unwrap();
        assert_eq!(
            kaal["voorlopig"]["besluit"]["outputs"],
            met["voorlopig"]["besluit"]["outputs"]
        );
        assert!(kaal["voorlopig"].get("waarom").is_none(), "{kaal}");
        assert!(met["voorlopig"]["waarom"]["keten"].is_array(), "{met}");
    }

    /// A service with one turn for heavy work, refused after a short wait.
    async fn with_one_turn() -> Service {
        let (s, _) = service(0).await;
        s.with_heavy_work(HeavyWork {
            limit: NonZeroUsize::MIN,
            wait: Duration::from_millis(200),
        })
    }

    #[tokio::test]
    async fn a_heavy_evaluation_that_fails_gives_its_turn_back() {
        let s = with_one_turn().await;
        // No decision has this id: `waarom` refuses inside the evaluation.
        let e = s.explain("geen-besluit").await.unwrap_err();
        assert!(matches!(e, ServiceError::Refused(_)), "{e}");
        let d = decision_on_application(&s).await;
        s.preview(d, kern::Uitleg::Zonder).await.unwrap();
    }

    #[tokio::test]
    #[allow(clippy::panic)]
    async fn a_heavy_evaluation_that_panics_gives_its_turn_back() {
        let s = with_one_turn().await;
        let turn = s.heavy.take().await.unwrap();
        let e = blocking(move || -> Result<(), ServiceError> {
            let _turn = turn;
            panic!("an evaluation that panics");
        })
        .await
        .unwrap_err();
        assert!(matches!(e, ServiceError::Internal(_)), "{e}");
        // The permit dropped with the closure while it unwound.
        drop(s.heavy.take().await.unwrap());
    }

    #[tokio::test]
    async fn a_decision_is_refused_while_another_holds_the_turn_and_gives_its_turn_back() {
        let s = with_one_turn().await;
        let d = decision_on_application(&s).await;
        let turn = s.heavy.take().await.unwrap();
        let e = s
            .perform(None, Step::Decide(d.clone()), &actor())
            .await
            .unwrap_err();
        assert!(matches!(e, ServiceError::AtCapacity), "{e}");
        drop(turn);
        s.perform(None, Step::Decide(d), &actor()).await.unwrap();
        // Its turn ended with the step.
        drop(s.heavy.take().await.unwrap());
    }

    #[tokio::test]
    async fn a_heavy_evaluation_waits_for_its_turn_and_is_refused_after_the_wait() {
        let (s, _) = service(0).await;
        let s = s.with_heavy_work(HeavyWork {
            limit: NonZeroUsize::MIN,
            wait: Duration::from_millis(50),
        });
        let d = decision_on_application(&s).await;
        // Another heavy evaluation holds the one turn.
        let turn = s.heavy.take().await.unwrap();
        let e = s
            .preview(d.clone(), kern::Uitleg::Zonder)
            .await
            .unwrap_err();
        assert!(matches!(e, ServiceError::AtCapacity), "{e}");
        assert!(matches!(
            s.explain("geen-besluit").await.unwrap_err(),
            ServiceError::AtCapacity
        ));
        // The outcomes and tables wait for a turn too: they may take an
        // earlier decision again with the trace.
        assert!(matches!(
            s.outcomes(&d.submission).await.unwrap_err(),
            ServiceError::AtCapacity
        ));
        assert!(matches!(
            s.tables(&d.submission).await.unwrap_err(),
            ServiceError::AtCapacity
        ));
        // A step that only reads the chronicle is no heavy evaluation.
        s.chronicle(GEMEENTE).await.unwrap();
        // Once that turn ends, the same request goes through.
        drop(turn);
        s.preview(d, kern::Uitleg::Zonder).await.unwrap();
    }

    #[tokio::test]
    async fn an_admin_enters_for_a_linked_party_only_as_an_allowed_fallback() {
        let gemeente = linked(None, GGD).await;
        assert!(!gemeente.enters_for(GGD));
        assert!(!gemeente.enters_as_fallback(GGD));
        let gemeente = gemeente.with_fallback_entry(true);
        assert!(gemeente.enters_for(GGD));
        assert!(gemeente.enters_as_fallback(GGD));
        // The party's own server enters for itself, never as a fallback,
        // and never for the executor.
        let ggd = linked(Some(GGD), GEMEENTE).await.with_fallback_entry(true);
        assert!(ggd.enters_for(GGD));
        assert!(!ggd.enters_as_fallback(GGD));
        assert!(!ggd.enters_for(GEMEENTE));
    }

    #[tokio::test]
    async fn a_request_and_its_answer_cross_between_two_servers() {
        let gemeente = linked(None, GGD).await;
        let ggd = linked(Some(GGD), GEMEENTE).await;
        // The application at the municipality brings the request about; its
        // receipt at the GGD lands in the municipality's own copy of that
        // cell, and the request waits to be sent.
        gemeente
            .perform(None, submission(), &actor())
            .await
            .unwrap();
        assert!(gemeente.requests().await.unwrap()[0].open());
        assert!(ggd.requests().await.unwrap().is_empty());
        assert_eq!(carry(&gemeente, &ggd).await, 1);
        assert_eq!(
            carry(&gemeente, &ggd).await,
            0,
            "a confirmed record is sent once"
        );

        // The GGD's own server now holds the request, and only the GGD is
        // entered for there.
        let parties = ggd.external_parties().await.unwrap();
        assert_eq!(parties.len(), 1);
        assert_eq!(parties[0].cell, GGD);
        let received = parties[0].requests[0].received.clone();
        assert!(
            gemeente
                .external_parties()
                .await
                .unwrap()
                .iter()
                .all(|p| p.cell != GGD),
            "the municipality's admin enters nothing for a linked party"
        );

        // The GGD answers on its own server; the advice crosses back and
        // closes the request at the municipality.
        let advice = Step::Record(Record {
            cell: GGD.into(),
            fact: ADVICE.into(),
            fields: serde_json::from_value(json!({
                "datum_onderzoek": "2026-10-16",
                "langdurige_loopbeperking": true,
                "continu_afhankelijk_van_hulp_bestuurder": false,
                "permanent_rolstoelgebonden": false,
                "ernstige_beperkingen_andere_dan_loopbeperkingen": false,
            }))
            .unwrap(),
            refers_to: None,
            request: Some(received.id),
            confirms: None,
        });
        ggd.store
            .set_test_day("2026-10-16".parse().unwrap())
            .await
            .unwrap();
        ggd.perform(None, advice, &actor()).await.unwrap();
        assert!(gemeente.requests().await.unwrap()[0].open());
        assert_eq!(carry(&ggd, &gemeente).await, 1);
        let request = &gemeente.requests().await.unwrap()[0];
        assert!(!request.open());
        assert!(request.antwoord_ontvangen.is_some());
        // The advice stands at the municipality on the day the GGD recorded
        // it, though the municipality's own clock was still behind.
        let advice = gemeente.store.load(GGD).await.unwrap();
        assert_eq!(
            advice.grams.last().unwrap().gram.recorded_on,
            "2026-10-16".parse::<NaiveDate>().unwrap()
        );
        // The municipality's clock followed the GGD's.
        assert_eq!(
            gemeente.today().await.unwrap(),
            "2026-10-16".parse().unwrap()
        );
        // What came over the link says so beside the record.
        let chronicle = gemeente.store.load(GGD).await.unwrap();
        let last = chronicle.grams.last().unwrap();
        assert_eq!(last.recorded_via, Some(crate::store::Channel::Link));
        assert_eq!(last.recorded_by.as_deref(), Some(GGD));
    }

    /// The GGD's advice on the applicant of [`submission`], examined on
    /// `datum_onderzoek`: an answer to `request`, or else a record that
    /// names the applicant itself.
    fn advice_on(datum_onderzoek: &str, request: Option<String>) -> Step {
        let mut fields: Map<String, Value> = serde_json::from_value(json!({
                "datum_onderzoek": datum_onderzoek,
                "langdurige_loopbeperking": true,
                "continu_afhankelijk_van_hulp_bestuurder": false,
                "permanent_rolstoelgebonden": false,
                "ernstige_beperkingen_andere_dan_loopbeperkingen": false,
        }))
        .unwrap();
        if request.is_none() {
            fields.insert("bsn_aanvrager".into(), Value::from("999990020"));
        }
        Step::Record(Record {
            cell: GGD.into(),
            fact: ADVICE.into(),
            fields,
            refers_to: None,
            request,
            confirms: None,
        })
    }

    #[tokio::test]
    async fn a_table_of_a_fact_holds_what_reached_the_executor_and_not_what_did_not() {
        let s = service_with(|corpus| {
            corpus
                .ui_spec
                .tabellen
                .push(regelrecht_poc_chronolexografie::ui_spec::Tabel {
                    naam: "adviezen".into(),
                    element: None,
                    rol: None,
                    rol_generiek: None,
                    veld: None,
                    uitkomst: None,
                    feit: Some(ADVICE.into()),
                    kolommen: Vec::new(),
                    elk: None,
                    herkomst: Vec::new(),
                    bij_indiening: BTreeMap::new(),
                    groep: None,
                    label: None,
                    help: None,
                });
        })
        .await;
        let aanvraag = s.perform(None, submission(), &actor()).await.unwrap();
        let aanvraag = aanvraag["id"].as_str().unwrap();
        // Two advices of the GGD, of the same fact. The service takes the
        // first only as the answer to the open request; that answer is not
        // what makes it visible to the executor (see below).
        let parties = s.external_parties().await.unwrap();
        let request = parties.iter().find(|p| p.cell == GGD).unwrap().requests[0]
            .received
            .id
            .clone();
        let received = s
            .perform(None, advice_on("2026-10-16", Some(request)), &actor())
            .await
            .unwrap();
        let unsent = s
            .perform(None, advice_on("2026-10-17", None), &actor())
            .await
            .unwrap();
        // A record of another cell reaches the executor as `received` on a
        // record of its own, which the service writes only for a copy of
        // another cell's decision, at its receipt or in a decision on it
        // (RFC-053). Both need a whole appeal, so the test writes
        // such a record into the store by hand, naming the first advice: that
        // makes it the one the executor received.
        let own = s.store.load(GEMEENTE).await.unwrap();
        let mut taken = own.grams[0].gram.clone();
        taken.id = "neemt-het-advies".into();
        taken.received = Some(regelrecht_cel::chronicle::Received {
            from: GGD.into(),
            id: received["id"].as_str().unwrap().into(),
        });
        s.store
            .append(Commit {
                appends: vec![CellAppend {
                    cell: GEMEENTE.into(),
                    expected_head: own.head(),
                    grams: vec![taken],
                }],
                keyed: None,
                recorded_by: None,
                by_policy: BTreeSet::new(),
                generation: own.generation,
            })
            .await
            .unwrap();
        let seen = s.seen_by_executor().await.unwrap();
        assert!(seen.contains(received["id"].as_str().unwrap()), "{seen:?}");
        assert!(!seen.contains(unsent["id"].as_str().unwrap()), "{seen:?}");

        let tables = s.tables(aanvraag).await.unwrap();
        let table = tables["tabellen"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["tabel"]["naam"] == "adviezen")
            .unwrap_or_else(|| panic!("no table 'adviezen' in {tables}"));
        let records: Vec<&str> = table["rijen"]
            .as_array()
            .unwrap_or_else(|| panic!("no rows in {table}"))
            .iter()
            .map(|r| r["herkomst"][0]["stuk"].as_str().unwrap())
            .collect();
        assert_eq!(records, [received["id"].as_str().unwrap()], "{table}");
    }

    #[tokio::test]
    async fn a_record_taken_over_twice_is_recorded_once() {
        let gemeente = linked(None, GGD).await;
        let ggd = linked(Some(GGD), GEMEENTE).await;
        gemeente
            .perform(None, submission(), &actor())
            .await
            .unwrap();
        let o = gemeente.outbound().await.unwrap().remove(0);
        let step = TakeOver {
            cell: GEMEENTE.into(),
            fact: format!("{}#{}", o.gram.basis, o.gram.fact.as_deref().unwrap()),
            fields: o.gram.fields.clone().into_iter().collect(),
            on: o.gram.recorded_on,
        };
        ggd.take_over(GEMEENTE, &o.gram.id, step.clone(), true)
            .await
            .unwrap();
        let head = ggd.store.load(GGD).await.unwrap().head();
        ggd.take_over(GEMEENTE, &o.gram.id, step.clone(), true)
            .await
            .unwrap();
        assert_eq!(ggd.store.load(GGD).await.unwrap().head(), head);
        // A cell this server is not linked with sends nothing here.
        let stranger = TakeOver {
            cell: "rechtbank_wilgendaal".into(),
            ..step
        };
        assert!(matches!(
            ggd.take_over("rechtbank_wilgendaal", "x", stranger, true)
                .await,
            Err(ServiceError::UnknownCell(_))
        ));
    }

    #[tokio::test]
    async fn a_reset_records_what_the_case_begins_with_again() {
        // A case of the poc's tests whose register begins with three means.
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../poc-chronolexografie/tests/bron-inlogstap/bron.yaml");
        let (corpus, _) = crate::case::load(&manifest).unwrap();
        let store = Arc::new(Contested {
            intrude: true,
            ..Contested::default()
        });
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        let s = Service::start(corpus, Arc::clone(&store) as _, clock)
            .await
            .unwrap();
        let ids = || async {
            let cells: Vec<&str> = s.cells.iter().map(String::as_str).collect();
            store
                .load_all(&cells)
                .await
                .unwrap()
                .into_iter()
                .flat_map(|c| c.into_grams().into_iter().map(|g| g.id))
                .collect::<Vec<_>>()
        };
        let heads = || async {
            let cells: Vec<&str> = s.cells.iter().map(String::as_str).collect();
            store
                .load_all(&cells)
                .await
                .unwrap()
                .iter()
                .map(StoredChronicle::head)
                .collect::<Vec<_>>()
        };
        let begun = heads().await;
        assert!(begun.iter().any(|h| *h > 0), "{begun:?}");
        // A record comes in right after the reset. The beginning is
        // recorded with the reset itself, so it is there all the same, and
        // the record that came in lands after it.
        s.reset().await.unwrap();
        let after = heads().await;
        let grown: Vec<u64> = begun
            .iter()
            .zip(&after)
            .map(|(b, a)| a.checked_sub(*b).unwrap())
            .collect();
        assert_eq!(grown.iter().sum::<u64>(), 1, "{begun:?} -> {after:?}");
        assert!(
            ids()
                .await
                .iter()
                .any(|id| id == "binnengekomen-na-de-reset")
        );
    }

    #[tokio::test]
    async fn a_step_that_a_reset_overtook_runs_again_on_what_the_reset_left() {
        // The default case begins with nothing, so the reset puts every head
        // back where the step read it: only the generation tells.
        let (s, store) = service(0).await;
        store.reset_first.store(true, Ordering::SeqCst);
        let gram = s.perform(None, submission(), &actor()).await.unwrap();
        assert_eq!(store.appends.load(Ordering::SeqCst), 2);
        let stored = store.inner.load("gemeente_wilgendaal").await.unwrap();
        assert_eq!(stored.generation, 1);
        assert_eq!(stored.into_grams()[0].id, gram["id"].as_str().unwrap());
    }

    /// The made-up `sub` of the account the tests act as.
    pub(crate) const ACTOR: &str = "00000000-0000-4000-8000-0000000000ac";

    /// [`ACTOR`] after the test login.
    pub(crate) fn actor() -> Actor {
        Actor {
            account: ACTOR.into(),
            channel: crate::store::Channel::TestLogin,
        }
    }

    /// The citizen of the tests, logged in with `method`, as the API makes
    /// them a submitter.
    pub(crate) fn submitter(method: &str) -> Indiener {
        Indiener {
            inlog: serde_json::from_value(json!({
                "bsn_aanvrager": "999990020",
                "naam": "A. de Vries",
            }))
            .unwrap(),
            inlogmiddel: Some(method.into()),
        }
    }

    pub(crate) fn submission() -> Step {
        Step::Submit(Submit {
            article: None,
            refers_to: None,
            fields: serde_json::from_value(json!({
                "kaart_als_bestuurder": true,
                "kaart_als_passagier": false,
                "adres_aanvrager": "Voorbeeldlaan 2",
            }))
            .unwrap(),
            submitter: Some(submitter("DigiD")),
            received_on: None,
        })
    }

    /// A service on the PoC's test source with a login step, whose
    /// accredited service knows the users bakker, kapper and bloemist.
    pub(crate) async fn login_step_service() -> Service {
        let manifest = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../poc-chronolexografie/tests/bron-inlogstap/bron.yaml");
        let (corpus, _) = crate::case::load(&manifest).unwrap();
        let store = Arc::new(InMemoryStore::new());
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        Service::start(corpus, store, clock).await.unwrap()
    }

    /// The service on the case of this crate after `adjust` changed it.
    async fn service_with(adjust: impl FnOnce(&mut Corpus)) -> Service {
        let (mut corpus, _) =
            crate::case::load(std::path::Path::new(crate::config::DEFAULT_MANIFEST)).unwrap();
        adjust(&mut corpus);
        let store = Arc::new(InMemoryStore::new());
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        Service::start(corpus, store, clock).await.unwrap()
    }

    #[tokio::test]
    async fn an_application_on_paper_counts_from_the_day_it_was_received_and_says_so() {
        use regelrecht_poc_chronolexografie::ui_spec::Kanaalveld;
        let s = service_with(|c| {
            c.ui_spec.papieren_invoer = Some(PapierenInvoer {
                kanaal: Some(Kanaalveld {
                    veld: "aanvraag_ondertekend".into(),
                    waarde: json!(true),
                }),
                overtypt: Vec::new(),
            });
        })
        .await;
        let on_paper = |day: &str| {
            let mut step = submission();
            if let Step::Submit(submit) = &mut step {
                // What the employee gives: the number, no means of login.
                submit.submitter = Some(Indiener {
                    inlog: serde_json::from_value(json!({ "bsn_aanvrager": "999990020" })).unwrap(),
                    inlogmiddel: None,
                });
                submit.received_on = Some(day.parse().unwrap());
            }
            step
        };
        let employee = Actor {
            account: "medewerker-1".into(),
            channel: crate::store::Channel::AdminPanel,
        };
        // Today is the case's day to play, 2026-10-13: the day after is
        // refused, and nothing is recorded.
        let e = s
            .perform(None, on_paper("2026-10-14"), &employee)
            .await
            .unwrap_err();
        assert!(matches!(e, ServiceError::Refused(_)), "{e}");
        assert_eq!(s.store.load("gemeente_wilgendaal").await.unwrap().head(), 0);

        let gram = s
            .perform(None, on_paper("2026-10-09"), &employee)
            .await
            .unwrap();
        assert_eq!(gram["recorded_on"], json!("2026-10-09"), "{gram}");
        assert_eq!(gram["fields"]["dagtekening"], json!("2026-10-09"), "{gram}");
        assert_eq!(gram["fields"]["bsn_aanvrager"], json!("999990020"));
        // The field the UI spec names holds its value for paper, over what
        // the system fills in it otherwise.
        assert_eq!(gram["fields"]["aanvraag_ondertekend"], json!(true));
        let stored = s.store.load("gemeente_wilgendaal").await.unwrap();
        assert_eq!(stored.grams[0].recorded_by.as_deref(), Some("medewerker-1"));
        assert_eq!(
            stored.grams[0].recorded_via,
            Some(crate::store::Channel::AdminPanel)
        );
        // A step from the screen runs on today, as before.
        let today = s.perform(None, submission(), &actor()).await.unwrap();
        assert_eq!(today["recorded_on"], json!("2026-10-13"));
        // The chronicle does not go back in time: a day of receipt before
        // its last record is refused.
        let e = s
            .perform(None, on_paper("2026-10-10"), &employee)
            .await
            .unwrap_err();
        assert!(matches!(e, ServiceError::Refused(_)), "{e}");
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
            panic!("bakker may log in");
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
        let keycloak = Actor {
            account: "kc-sub-1".into(),
            channel: Channel::Keycloak,
        };
        let outcome = s.log_in("bakker", "welkom", &keycloak).await.unwrap();
        assert!(matches!(outcome, LoginOutcome::LoggedIn(_)));
        let stored = s.store.load(cell).await.unwrap();
        let last = stored.grams.last().unwrap();
        assert_eq!(last.recorded_by.as_deref(), Some("kc-sub-1"));
        assert_eq!(last.recorded_via, Some(Channel::Keycloak));
    }

    #[tokio::test]
    async fn the_identity_fields_hold_the_login_field_and_every_field_filled_from_the_login() {
        let s = service_with(|_| {}).await;
        let fields = s.identity_fields();
        assert!(fields.contains(&s.login_field()), "{fields:?}");
        if let Some(name) = s.name_field() {
            assert!(fields.contains(&name), "{fields:?}");
        }
        for (field, fill) in &s.corpus.ui_spec.systeem {
            if matches!(
                fill,
                Systeemvulling::Inloggen | Systeemvulling::Inlogclaim(_)
            ) {
                assert!(fields.contains(&field.as_str()), "{field} missing");
            }
        }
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

    /// The answers the cell hands out are those the case names under
    /// `uitgeven`, and without that list none.
    #[tokio::test]
    async fn only_the_answers_the_case_names_under_uitgeven_go_out() {
        const EERDER: &str = "aanvrager_eerder_gehandicaptenparkeerkaart_verstrekt";
        let names = |data: &SourceData| -> Vec<String> {
            data.answers.antwoorden.keys().cloned().collect()
        };
        let none = service_with(|c| c.casus.uitgeven.clear())
            .await
            .source_data("999990032")
            .await
            .unwrap();
        assert!(names(&none).is_empty(), "{:?}", names(&none));
        assert!(!none.answers.bij_aanvraag.is_empty());
        let one = service_with(|c| c.casus.uitgeven = vec![EERDER.into()])
            .await
            .source_data("999990032")
            .await
            .unwrap();
        assert_eq!(names(&one), [EERDER]);
    }

    /// A name under `uitgeven` that needs more than the login field stops
    /// the server, with the name and what it needs.
    #[tokio::test]
    async fn an_answer_that_needs_more_than_the_login_field_stops_the_server() {
        const ADVIES: &str = "advies_langdurige_loopbeperking";
        let (mut corpus, _) =
            crate::case::load(std::path::Path::new(crate::config::DEFAULT_MANIFEST)).unwrap();
        corpus.casus.uitgeven = vec![ADVIES.into()];
        let store = Arc::new(InMemoryStore::new());
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        let e = Service::start(corpus, store, clock).await.unwrap_err();
        assert!(
            matches!(&e, ServiceError::Handout(why) if why.len() == 1 && why[0].contains(ADVIES) && why[0].contains("dagtekening_aanvraag")),
            "{e}"
        );
    }

    /// A check of a field (`check`) with the rule `from` and one message.
    fn check(from: &str) -> regelrecht_poc_chronolexografie::ui_spec::Controle {
        use regelrecht_poc_chronolexografie::ui_spec::{Controle, Controlemelding, Toon};
        Controle {
            from: from.into(),
            messages: BTreeMap::from([(
                "false".to_string(),
                Controlemelding {
                    tone: Toon::Warning,
                    text: "Niet compleet.".into(),
                },
            )]),
            pending: None,
        }
    }

    /// The rule of the Awb that a check of the tests asks: whether an
    /// application holds what it must, which reads both what the applicant
    /// fills and what the system fills.
    const COMPLEET: &str = "algemene_wet_bestuursrecht#4:2#aanvraag_bevat_wat_artikel_4_2_eist";

    /// The preview of a form computes each check on what the form holds now,
    /// as the system fills it, beside what the system fills; it records
    /// nothing.
    #[tokio::test]
    async fn a_check_says_what_its_rule_gives_on_the_form_as_it_is_now() {
        let s = service_with(|c| {
            c.ui_spec
                .controles
                .insert("adres_aanvrager".into(), check(COMPLEET));
        })
        .await;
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
            json!({ "bron": COMPLEET, "waarde": true }),
            "{met}"
        );
        // What the system fills stands beside it, as before.
        assert_eq!(met["systeem"]["aanvraag_ondertekend"], json!(true), "{met}");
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
            json!(COMPLEET)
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
        let start = |from: &'static str| async move {
            let (mut corpus, _) =
                crate::case::load(std::path::Path::new(crate::config::DEFAULT_MANIFEST)).unwrap();
            corpus
                .ui_spec
                .controles
                .insert("adres_aanvrager".into(), check(from));
            let store = Arc::new(InMemoryStore::new());
            let clock = Arc::new(ControllableClock::new(
                Arc::clone(&store) as _,
                corpus.casus.speeldatum,
            ));
            Service::start(corpus, store, clock).await
        };
        let e = start("algemene_wet_bestuursrecht#4:2#geen_uitvoer")
            .await
            .unwrap_err();
        assert!(
            matches!(&e, ServiceError::Check(why) if why.len() == 1 && why[0].contains("no output 'geen_uitvoer'")),
            "{e}"
        );
        let e = start("algemene_wet_bestuursrecht#99:99#x")
            .await
            .unwrap_err();
        assert!(matches!(&e, ServiceError::Check(_)), "{e}");
        assert!(start(COMPLEET).await.is_ok());
    }

    /// A table that makes a row per item of a field that is no list of its
    /// fact would show no item: the server does not start.
    #[tokio::test]
    async fn a_table_with_each_on_no_list_stops_the_server() {
        let (mut corpus, _) =
            crate::case::load(std::path::Path::new(crate::config::DEFAULT_MANIFEST)).unwrap();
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
            bij_indiening: BTreeMap::new(),
            groep: None,
            label: None,
            help: None,
        });
        let store = Arc::new(InMemoryStore::new());
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        let e = Service::start(corpus, store, clock).await.unwrap_err();
        assert!(
            matches!(&e, ServiceError::Table(why) if why.len() == 1 && why[0].contains("'T9'")),
            "{e}"
        );
    }

    /// The employee gives who applies above the paper form: the UI spec may
    /// not have the login field typed over (`typed` of `paper_intake`), also
    /// where only the case says which field that is.
    #[tokio::test]
    async fn typing_the_login_field_over_on_paper_stops_the_server() {
        let (mut corpus, _) =
            crate::case::load(std::path::Path::new(crate::config::DEFAULT_MANIFEST)).unwrap();
        corpus.ui_spec.papieren_invoer = Some(PapierenInvoer {
            kanaal: None,
            overtypt: vec!["bsn_aanvrager".into()],
        });
        let store = Arc::new(InMemoryStore::new());
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        let e = Service::start(corpus, store, clock).await.unwrap_err();
        assert!(
            matches!(&e, ServiceError::PaperTyped(field) if field == "bsn_aanvrager"),
            "{e}"
        );
    }

    #[tokio::test]
    async fn a_ui_spec_that_prefills_a_field_starts_the_server() {
        let (mut corpus, _) =
            crate::case::load(std::path::Path::new(crate::config::DEFAULT_MANIFEST)).unwrap();
        corpus
            .ui_spec
            .prefill
            .insert("adres_aanvrager".into(), "r#5#adres".into());
        let store = Arc::new(InMemoryStore::new());
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        // The form starts with what the source gives; the server starts.
        let service = Service::start(corpus, store, clock).await.unwrap();
        assert!(
            service
                .corpus
                .ui_spec
                .prefill
                .contains_key("adres_aanvrager")
        );
    }

    /// The field the UI spec marks as the applicant's name (`display_name`)
    /// names the applicant on a list; without it, the one the login fills
    /// with the name does.
    #[tokio::test]
    async fn the_field_marked_as_display_name_names_the_applicant() {
        let (mut corpus, _) =
            crate::case::load(std::path::Path::new(crate::config::DEFAULT_MANIFEST)).unwrap();
        let start = |corpus: Corpus| async move {
            let store = Arc::new(InMemoryStore::new());
            let clock = Arc::new(ControllableClock::new(
                Arc::clone(&store) as _,
                corpus.casus.speeldatum,
            ));
            Service::start(corpus, store, clock).await.unwrap()
        };
        assert_eq!(corpus.ui_spec.weergavenaam, None);
        assert_eq!(
            start(corpus.clone()).await.name_field(),
            Some("naam_aanvrager")
        );
        corpus.ui_spec.weergavenaam = Some("adres_aanvrager".into());
        assert_eq!(start(corpus).await.name_field(), Some("adres_aanvrager"));
    }

    /// A field the UI spec fills from a claim no login of this server keeps
    /// would stay empty on every channel: the server does not start.
    #[tokio::test]
    async fn a_field_filled_from_a_claim_no_login_keeps_stops_the_server() {
        use regelrecht_poc_chronolexografie::ui_spec::Systeemvulling;
        let (mut corpus, _) =
            crate::case::load(std::path::Path::new(crate::config::DEFAULT_MANIFEST)).unwrap();
        corpus.ui_spec.systeem.insert(
            "adres_aanvrager".into(),
            Systeemvulling::Inlogclaim("adres".into()),
        );
        let store = Arc::new(InMemoryStore::new());
        let clock = Arc::new(ControllableClock::new(
            Arc::clone(&store) as _,
            corpus.casus.speeldatum,
        ));
        let e = Service::start(corpus, store, clock).await.unwrap_err();
        assert!(
            matches!(e, ServiceError::LoginClaim(ref c) if c == &["adres"]),
            "{e}"
        );
    }

    #[tokio::test]
    async fn a_conflict_runs_the_step_again() {
        let (s, store) = service(2).await;
        let gram = s.perform(None, submission(), &actor()).await.unwrap();
        assert_eq!(gram["kind"], json!("AANVRAAG"));
        assert_eq!(store.appends.load(Ordering::SeqCst), 3);
        // The application and the request for an examination it brought
        // about, once.
        assert_eq!(s.store.load("gemeente_wilgendaal").await.unwrap().head(), 2);
        assert_eq!(s.store.load("ggd_wilgendaal").await.unwrap().head(), 1);
    }

    #[tokio::test]
    async fn conflicts_without_end_give_up_and_record_nothing() {
        let (s, _) = service(MAX_ATTEMPTS).await;
        let e = s.perform(None, submission(), &actor()).await.unwrap_err();
        assert!(matches!(e, ServiceError::Busy), "{e}");
        assert_eq!(s.store.load("gemeente_wilgendaal").await.unwrap().head(), 0);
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
        assert_eq!(s.store.load("gemeente_wilgendaal").await.unwrap().head(), 0);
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
        let stored = store.inner.load("gemeente_wilgendaal").await.unwrap();
        assert_eq!(stored.grams[0].recorded_by.as_deref(), Some(ACTOR));
        assert_eq!(
            stored.grams[0].recorded_via,
            Some(crate::store::Channel::TestLogin)
        );
        // The request the municipality's policy made with it, and its
        // receipt at the GGD, are the server's, by the article that made
        // them.
        let ggd = store.inner.load("ggd_wilgendaal").await.unwrap();
        for policy in [&stored.grams[1], &ggd.grams[0]] {
            assert_eq!(
                policy.recorded_by.as_deref(),
                Some("beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#9")
            );
            assert_eq!(policy.recorded_via, Some(crate::store::Channel::Policy));
        }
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
                    channel: crate::store::Channel::TestLogin,
                },
            )
            .await
            .unwrap_err();
        assert!(matches!(e, ServiceError::KeyReused(_)), "{e}");
        // The replay recorded no second application and no second request.
        assert_eq!(s.store.load("gemeente_wilgendaal").await.unwrap().head(), 2);
        assert_eq!(s.store.load("ggd_wilgendaal").await.unwrap().head(), 1);
    }

    #[tokio::test]
    async fn the_dossier_and_the_holder_of_a_record_come_from_the_chronicles() {
        let (s, _) = service(0).await;
        assert_eq!(s.login_field(), "bsn_aanvrager");
        let gram = s.perform(None, submission(), &actor()).await.unwrap();
        let id = gram["id"].as_str().unwrap();
        let mine = s.dossier("999990020").await.unwrap();
        assert!(mine.holds(id));
        // The application, the municipality's request for an examination of
        // the applicant, and its receipt at the GGD: each names the applicant.
        assert_eq!(mine.grams.len(), 3);
        assert!(s.dossier("999990021").await.unwrap().grams.is_empty());
        assert_eq!(
            s.holder(id).await.unwrap().as_deref(),
            Some("gemeente_wilgendaal")
        );
        assert_eq!(s.holder("no-such-record").await.unwrap(), None);
    }

    #[test]
    fn a_chronicle_that_lost_a_record_is_a_bug() {
        let e = appended(vec!["a".into()], vec![vec!["1".into()]], vec![vec![]]).unwrap_err();
        assert!(matches!(e, ServiceError::Internal(_)), "{e}");
        let e = appended(vec!["a".into()], vec![vec![]], vec![]).unwrap_err();
        assert!(matches!(e, ServiceError::Internal(_)), "{e}");
    }
}
