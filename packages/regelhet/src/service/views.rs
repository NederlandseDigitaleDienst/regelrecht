//! What the executor's screens read: the work queue, a cell's chronicle,
//! the timeline of an application, the records a cell's system made, and
//! the external parties as the admin panel shows them. Nothing here records
//! anything.

use std::collections::BTreeMap;
use std::sync::Arc;

use regelrecht_cel::{Executor, Gram};
use regelrecht_poc_chronolexografie::kern::{self, Cellen, Corpus};
use regelrecht_poc_chronolexografie::stand::{self, Stand};
use serde::Serialize;
use serde_json::{Value, json};

use crate::store::StoredChronicle;
use crate::timeline::{Pending, RecordedBy, Timeline};

use super::{Service, ServiceError, blocking, restore, stands_of};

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

/// An external party as the admin panel shows it
/// ([`Service::external_parties`]): only what an input on its behalf needs,
/// never its whole chronicle.
#[derive(Debug, Clone, PartialEq)]
pub struct ExternalParty {
    /// The cell, by its recording actor.
    pub cell: String,
    /// The name a screen shows for it.
    pub name: String,
    /// The submissions in its chronicle that wait for its decision.
    pub open: Vec<Waiting>,
    /// Its decisions of which no other cell received a copy yet
    /// ([`crate::external::unsent`]).
    pub unsent: Vec<Gram>,
}

/// The work queue of the executor ([`Service::work_queue`]).
#[derive(Debug, Clone, PartialEq)]
pub struct WorkQueue {
    /// The submissions that wait for its decision, in chronicle order.
    pub open: Vec<Waiting>,
}

impl Service {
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

    /// The name a screen shows for the cell `cell` of the case.
    pub fn cell_name<'a>(&'a self, cell: &'a str) -> &'a str {
        self.corpus.cel_naam(cell)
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

    /// The timeline of the application the record `id` belongs to
    /// ([`crate::timeline`]), from every chronicle as it is now. The caller
    /// keeps it to what its reader may see ([`Timeline::within`]).
    ///
    /// `None` when no cell holds `id`.
    ///
    /// # Errors
    ///
    /// When the store fails or the kern cannot read the chronicles.
    pub async fn timeline(&self, id: &str) -> Result<Option<Timeline>, ServiceError> {
        let read = self.read().await?;
        let by_policy = read.by_policy();
        let corpus = Arc::clone(&self.corpus);
        let cells = self.cells.clone();
        let today = self.today().await?;
        let id = id.to_string();
        let own = self.own.clone();
        blocking(move || {
            let chronicles: Vec<Vec<Gram>> = read
                .chronicles
                .iter()
                .cloned()
                .map(StoredChronicle::into_grams)
                .collect();
            let stands = stands_of(&corpus, &chronicles)?;
            let cellen = restore(&corpus, read)?;
            let pending = pending_facts(&corpus, &cellen, &cells)?;
            let deadlines = kern::termijnvelden(&corpus, today)?;
            let per_cell: Vec<(String, Vec<Gram>, Stand)> = cells
                .into_iter()
                .zip(chronicles)
                .zip(stands)
                .map(|((c, g), s)| (c, g, s))
                .collect();
            let sources = crate::timeline::Sources {
                cells: &per_cell,
                executor: &own,
                pending: &pending,
                afleiding: &corpus.afleiding,
                deadlines: &deadlines,
                by_policy: &by_policy,
                today,
            };
            Ok(crate::timeline::derive(&sources, &id))
        })
        .await
    }

    /// Per record a cell's system recorded because the law required it
    /// ([`Channel::Policy`](crate::store::Channel::Policy)), the article that
    /// declares its fact, such as the order of a card once it is granted. A
    /// screen says of such a record that the system made it, and by which
    /// article.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn by_policy(&self) -> Result<BTreeMap<String, String>, ServiceError> {
        Ok(self.read().await?.by_policy())
    }

    /// Per external party, in the order of the case, what the admin panel
    /// needs to enter its acts: the submissions that wait for its decision
    /// and its decisions of which no copy was received yet. Not its
    /// chronicle: what else the party recorded stays out of view. What the
    /// law requires it to record, the forms list per cell (`open_work`).
    ///
    /// # Errors
    ///
    /// When the store fails, or the kern cannot read a record's article.
    pub async fn external_parties(&self) -> Result<Vec<ExternalParty>, ServiceError> {
        let (chronicles, stands) = self.stands().await?;
        let afleiding = &self.corpus.afleiding;
        let per_cell: Vec<(&str, Vec<Gram>, Stand)> = self
            .cells
            .iter()
            .map(String::as_str)
            .zip(chronicles)
            .zip(stands)
            .map(|((cell, grams), stand)| (cell, grams, stand))
            .collect();
        Ok(per_cell
            .iter()
            .filter(|(cell, _, _)| self.is_external(cell))
            .map(|(cell, grams, stand)| {
                let elsewhere: Vec<&Gram> = per_cell
                    .iter()
                    .filter(|(other, _, _)| other != cell)
                    .flat_map(|(_, g, _)| g)
                    .collect();
                ExternalParty {
                    cell: (*cell).to_string(),
                    name: self.corpus.cel_naam(cell).to_string(),
                    open: stand.open(grams).into_iter().map(Waiting::from).collect(),
                    unsent: crate::external::unsent(grams, &elsewhere, stand, afleiding)
                        .into_iter()
                        .cloned()
                        .collect(),
                }
            })
            .collect())
    }
}

/// Every fact the law requires of a cell of `cells` and nobody recorded
/// yet, each once: by the cell whose record requires it, which also names
/// who records it ([`regelrecht_cel::PendingFact::recorded_by`]).
fn pending_facts(
    corpus: &Corpus,
    cellen: &Cellen,
    cells: &[String],
) -> Result<Vec<Pending>, ServiceError> {
    let service = corpus.service()?;
    let mut pending = Vec::new();
    for name in cells {
        let (cell, sphere) = cellen.voor(name)?;
        for p in cell.pending_facts(service, &sphere)? {
            let by = match p.recorded_by {
                regelrecht_cel::RecordedBy::Here(Executor::Person) => {
                    RecordedBy::Person { cell: name.clone() }
                }
                regelrecht_cel::RecordedBy::Here(Executor::System) => {
                    RecordedBy::System { cell: name.clone() }
                }
                regelrecht_cel::RecordedBy::Elsewhere(awaited) => RecordedBy::Elsewhere {
                    authority: awaited.authority,
                    cell: awaited.cell,
                },
            };
            pending.push(Pending {
                fact: p.fact,
                record: p.refers_to,
                since: p.since,
                by,
            });
        }
    }
    Ok(pending)
}
