//! What the executor's screens read: the work queue, the requests, the
//! timeline, and per record its outcomes, tables, explanation and a
//! preview of a decision. Nothing here records anything.

use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::NaiveDate;
use regelrecht_cel::Gram;
use regelrecht_poc_chronolexografie::kern;
use regelrecht_poc_chronolexografie::stand::{self, Stand};
use regelrecht_poc_chronolexografie::vervolg;
use regelrecht_poc_chronolexografie::verzoek::{self, Verzoek};
use serde::Serialize;
use serde_json::{Map, Value, json};

use crate::store::StoredChronicle;

use super::step::with_system_findings;
use super::{Decide, Service, ServiceError, blocking, restore, stands_of, to_value};

/// A submission that waits for a decision of the cell whose chronicle holds
/// it: one not decided on yet, or one whose last decision a later record
/// revoked with nothing in its place (`stand::Stand::open`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Waiting {
    /// The submission.
    #[serde(rename = "stuk")]
    pub submission: Gram,
    /// The record the decision is to be taken after (`Decide::after`), when
    /// an earlier decision on it was revoked.
    #[serde(rename = "na", skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
}

impl From<stand::Open<'_, '_>> for Waiting {
    fn from(o: stand::Open<'_, '_>) -> Self {
        Self {
            submission: o.stuk.clone(),
            after: o.na.map(str::to_string),
        }
    }
}

/// The work queue of the executor ([`Service::work_queue`]).
#[derive(Debug, Clone, PartialEq)]
pub struct WorkQueue {
    /// The submissions that wait for its decision, in chronicle order.
    pub open: Vec<Waiting>,
}

/// A grant with how far the acts after it are, as the back office lists it
/// ([`Service::grants`]): the aggregate, the day of the grant, and the
/// applicant by the login field and by name.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Grant {
    #[serde(flatten)]
    pub stand: vervolg::Stand,
    /// The day the record that granted was recorded.
    #[serde(rename = "toegekend_op")]
    pub granted_on: Option<NaiveDate>,
    /// The login field of the decision on the application.
    #[serde(rename = "aanvrager")]
    pub applicant: Option<Value>,
    /// The name as the application recorded it, from the login; on the
    /// decision too when it took the application's fields along.
    #[serde(rename = "naam")]
    pub name: Option<Value>,
}

impl Service {
    /// The requests the executor made by its policy (`verzoek::verzoeken`),
    /// each with its receipt, the answer and the receipt of the answer, as
    /// the chronicles hold them now. The caller decides what of another
    /// cell's records it shows.
    ///
    /// # Errors
    ///
    /// When the store fails or the corpus does not load.
    pub async fn requests(&self) -> Result<Vec<Verzoek>, ServiceError> {
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            Ok(verzoek::verzoeken(&corpus, &cellen)?)
        })
        .await
    }

    /// What waits for a decision of the executor: its submissions not
    /// decided on yet, and those whose last decision a later record revoked
    /// with nothing in its place, such as an objection whose decision a
    /// court annulled; that one is to be decided again after the receipt of
    /// the judgment (`na`).
    ///
    /// # Errors
    ///
    /// When the store fails, or the kern cannot read a record's article.
    pub async fn work_queue(&self) -> Result<WorkQueue, ServiceError> {
        let (chronicles, stands) = self.stands().await?;
        let position = self.executor_position()?;
        let (Some(grams), Some(stand)) = (chronicles.get(position), stands.get(position)) else {
            return Err(ServiceError::Internal(
                "the store gave no chronicle for the executor".into(),
            ));
        };
        let open = stand.open(grams).into_iter().map(Waiting::from).collect();
        Ok(WorkQueue { open })
    }

    /// The timeline of the application the record `id` belongs to, from one
    /// read of every chronicle ([`crate::timeline::derive`]), not yet kept
    /// to what a reader may see: the caller does that
    /// ([`crate::timeline::Timeline::within`]).
    ///
    /// `None` when no cell holds `id`.
    ///
    /// # Errors
    ///
    /// When the store fails or the kern cannot read the chronicles.
    pub async fn timeline(
        &self,
        id: &str,
    ) -> Result<Option<crate::timeline::Timeline>, ServiceError> {
        let read = self.read().await?;
        let by_policy = read.by_policy();
        let corpus = Arc::clone(&self.corpus);
        let cells = self.cells.clone();
        let today = self.today().await?;
        let id = id.to_string();
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            let chronicles = cellen.kronieken();
            let stands = stands_of(&corpus, &chronicles)?;
            let requests = verzoek::verzoeken(&corpus, &cellen)?;
            let grants = vervolg::standen(&corpus, &cellen, today)?;
            let deadlines = kern::termijnvelden(&corpus, today)?;
            let per_cell: Vec<(String, Vec<Gram>, Stand)> = cells
                .into_iter()
                .zip(chronicles)
                .zip(stands)
                .map(|((c, g), s)| (c, g, s))
                .collect();
            let sources = crate::timeline::Sources {
                cells: &per_cell,
                executor: &corpus.casus.cel,
                requests: &requests,
                grants: &grants,
                after_grant: corpus.casus.na_toekenning.as_ref(),
                afleiding: &corpus.afleiding,
                deadlines: &deadlines,
                by_policy: &by_policy,
                today,
            };
            Ok(crate::timeline::derive(&sources, &id))
        })
        .await
    }

    /// The facts by which an external party answers a request of the
    /// executor, such as the GGD's advice: those the case file names as the
    /// answer to a request (`bij_aanvraag`). With a request open, the party
    /// records such a fact from that request.
    pub fn answer_facts(&self) -> Vec<&str> {
        self.corpus
            .casus
            .bij_aanvraag
            .iter()
            .filter_map(|o| o.antwoord.as_ref())
            .map(|a| a.feit.as_str())
            .collect()
    }

    /// The name a screen shows for the cell `cell` of the case.
    pub fn cell_name<'a>(&'a self, cell: &'a str) -> &'a str {
        self.corpus.cel_naam(cell)
    }

    /// What the submission `id` gives under its own article on the records
    /// as they are now ([`kern::wat_volgt`]), such as the last day of the
    /// period to decide that a hook on the application sets.
    ///
    /// # Errors
    ///
    /// When no cell holds `id`, or the engine cannot run its article.
    pub async fn outcomes(&self, id: &str) -> Result<Value, ServiceError> {
        let turn = self.heavy.take().await?;
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let id = id.to_string();
        blocking(move || {
            let _turn = turn;
            let cellen = restore(&corpus, read)?;
            Ok(kern::wat_volgt(&corpus, &cellen, &id)?)
        })
        .await
    }

    /// The tables of the UI spec beside the submission `id`
    /// ([`crate::table`]), without the tables of the executor's data
    /// (`edit`), which the panel Gegevens shows: per table its rows, each with the records it comes
    /// from, and per cell that recorded one of those its name. Rows and
    /// sources come only from what the executor has seen
    /// ([`Service::seen_by_executor`]), taken from the same read as the
    /// records. Nothing is recorded.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Refused`] when no cell holds `id`; when the store
    /// fails, or a table takes its rows from an outcome and the engine cannot
    /// run the submission's article.
    pub async fn tables(&self, id: &str) -> Result<Value, ServiceError> {
        let turn = self.heavy.take().await?;
        let position = self.executor_position()?;
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let id = id.to_string();
        blocking(move || {
            let _turn = turn;
            let chronicles: Vec<Vec<Gram>> = read
                .chronicles
                .into_iter()
                .map(StoredChronicle::into_grams)
                .collect();
            let seen = super::person::seen(chronicles.get(position).into_iter().flatten());
            let Some(submission) = chronicles.iter().flatten().find(|g| g.id == id).cloned() else {
                return Err(ServiceError::Refused(format!(
                    "no cell holds the record '{id}'"
                )));
            };
            let outcomes = if corpus.ui_spec.tabellen.iter().any(|t| t.uitkomst.is_some()) {
                let cellen = corpus.herstellen(chronicles.clone())?;
                kern::wat_volgt(&corpus, &cellen, &id)?
            } else {
                Value::Null
            };
            // Not a table of the executor's data (`edit`): that is kept in
            // the panel Gegevens, whole, and is about no one submission.
            let kept = |t: &regelrecht_poc_chronolexografie::ui_spec::Tabel| {
                corpus
                    .ui_spec
                    .gegevensbeheer
                    .iter()
                    .any(|b| b.tabel == t.naam)
            };
            let tables: Vec<crate::table::Table> = corpus
                .ui_spec
                .tabellen
                .iter()
                .filter(|t| !kept(t))
                .map(|t| crate::table::table(t, &submission, &outcomes, &chronicles, &seen))
                .collect();
            let names: Map<String, Value> = tables
                .iter()
                .flat_map(|t| &t.rows)
                .flat_map(|r| r.sources.iter().chain(r.looked_up.values()))
                .map(|s| (s.cell.clone(), Value::from(corpus.cel_naam(&s.cell))))
                .collect();
            Ok(json!({"tabellen": tables, "cel_namen": names}))
        })
        .await
    }

    /// Why the decision `id` came out as it did (`kern::waarom`): who filled
    /// each open term, and where each answer of a cell came from. Derived
    /// from the chronicles as they are now; nothing is recorded.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Refused`] when no cell holds `id` or it is no
    /// decision, and when the store fails.
    pub async fn explain(&self, id: &str) -> Result<Value, ServiceError> {
        let turn = self.heavy.take().await?;
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let id = id.to_string();
        blocking(move || {
            let _turn = turn;
            let cellen = restore(&corpus, read)?;
            // Without the whole trace as text: no screen of this server reads
            // it ([`crate::visibility`] drops it).
            let waarom = kern::waarom_met(&corpus, &cellen, &id, kern::Spoortekst::Zonder)?;
            Ok(to_value(&waarom)?)
        })
        .await
    }

    /// What the decision on the submission `d` would come to today, before
    /// it is taken (`kern::voorvertoning`): the outcome or the cell's
    /// refusal, and the findings a policy leaves to the authority for this
    /// case, and what the system would then do by itself (`automatisch`,
    /// [`vervolg::zou_automatisch`]). Taken on a copy of the cells; nothing
    /// is recorded. Why the outcome came out so (`waarom`) is in it only with
    /// [`kern::Uitleg::Met`]: it takes the decision again with the engine's
    /// trace, which is what makes a preview heavy.
    ///
    /// # Errors
    ///
    /// When the store fails, and what the kern fails on besides a refusal of
    /// the cell, which the preview carries as `geweigerd`.
    /// [`ServiceError::AtCapacity`] when no turn for heavy work came free.
    pub async fn preview(&self, d: Decide, uitleg: kern::Uitleg) -> Result<Value, ServiceError> {
        let turn = self.heavy.take().await?;
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let today = self.today().await?;
        blocking(move || {
            let _turn = turn;
            let cellen = restore(&corpus, read)?;
            let findings = with_system_findings(&corpus, &cellen, &d, today)?;
            let (preview, proef) = kern::voorvertoning_met_proef(
                &corpus,
                &cellen,
                &d.submission,
                d.after.as_deref(),
                &findings,
                today,
                uitleg,
            )?;
            let mut preview = to_value(&preview)?;
            // What the system would do by itself once this decision is taken,
            // such as ordering the card it grants: on the copy the preview
            // took the decision on, so it is not taken a second time; nothing
            // lands. A preview that cannot say so still shows the outcome.
            let automatisch = match proef {
                Some(proef) => vervolg::standen(&corpus, &cellen, today)
                    .and_then(|voor| vervolg::zou_automatisch(&corpus, &proef, &voor, today))
                    .unwrap_or_else(|e| {
                        tracing::debug!(error = %e, "no automatic acts to preview");
                        Vec::new()
                    }),
                None => Vec::new(),
            };
            if let Some(map) = preview.as_object_mut() {
                map.insert("automatisch".into(), Value::Array(automatisch));
            }
            Ok(preview)
        })
        .await
    }

    /// The chronicle of the cell `cell`: its records, its head, and what the
    /// kern says of them ([`stand::stand`]).
    ///
    /// # Errors
    ///
    /// When the case has no such cell, the store fails, or the kern cannot
    /// read a record's article.
    pub async fn chronicle(&self, cell: &str) -> Result<Value, ServiceError> {
        if !self.cells.iter().any(|c| c == cell) {
            return Err(ServiceError::UnknownCell(cell.to_string()));
        }
        let stored = self.store.load(cell).await?;
        let head = stored.head();
        let grams = stored.into_grams();
        let corpus = Arc::clone(&self.corpus);
        let (grams, stand) = blocking(move || {
            let stand = corpus
                .stand(&grams)?
                .met_woorden(&corpus.berichten.herroepingswoorden());
            Ok((grams, stand))
        })
        .await?;
        Ok(json!({
            "cel": cell,
            "cel_naam": self.corpus.cel_naam(cell),
            "kop": head,
            "grammen": grams,
            "stand": stand,
        }))
    }

    /// Per record the server recorded by an article of the executor's own
    /// policy, without a person ([`Channel::Policy`](crate::store::Channel::Policy)), that article: the
    /// request to the GGD an application brings about, the order of a card
    /// once a grant counts. A screen says of such a record that the system
    /// made it, and by which article.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn by_policy(&self) -> Result<BTreeMap<String, String>, ServiceError> {
        Ok(self.read().await?.by_policy())
    }

    /// Every grant of the executor today, with how far the acts that follow
    /// it are ([`vervolg::standen`]). Empty when the case names no such
    /// acts.
    ///
    /// # Errors
    ///
    /// When the store fails or the aggregate does not play.
    pub async fn standen(&self) -> Result<Vec<vervolg::Stand>, ServiceError> {
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let today = self.today().await?;
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            Ok(vervolg::standen(&corpus, &cellen, today)?)
        })
        .await
    }

    /// Every grant of the executor and how far the acts after it are
    /// ([`Service::standen`]), each with its day and its applicant from the
    /// executor's chronicle.
    ///
    /// # Errors
    ///
    /// When the store fails or the kern cannot play the aggregates.
    pub async fn grants(&self) -> Result<Vec<Grant>, ServiceError> {
        let standen = self.standen().await?;
        let grams = self.store.load(self.executor()).await?.into_grams();
        let record = |id: &str| grams.iter().find(|g| g.id == id);
        Ok(standen
            .into_iter()
            .map(|stand| {
                let decision = record(&stand.besluit);
                let application = decision
                    .and_then(|g| g.refers_to.as_deref())
                    .and_then(&record);
                let name = self.name_field().and_then(|field| {
                    [decision, application]
                        .into_iter()
                        .flatten()
                        .find_map(|g| g.fields.get(field).filter(|v| v.is_string()))
                        .cloned()
                });
                Grant {
                    granted_on: record(&stand.toekenning).map(|g| g.recorded_on),
                    applicant: decision
                        .and_then(|g| g.fields.get(self.login_field()))
                        .cloned(),
                    name,
                    stand,
                }
            })
            .collect())
    }
}
