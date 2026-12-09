//! What the executor's screens read: the work queue and a cell's
//! chronicle. Nothing here records anything.

use std::sync::Arc;

use regelrecht_cel::Gram;
use regelrecht_poc_chronolexografie::stand;
use serde::Serialize;
use serde_json::{Value, json};

use super::{Service, ServiceError, blocking};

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
}
