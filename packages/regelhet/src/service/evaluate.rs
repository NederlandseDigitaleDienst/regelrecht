//! What the screens ask the engine to evaluate for one record, without
//! recording anything: what a submission gives under its own article, the
//! tables beside it, why a decision came out so, and what a decision would
//! come to. Each is heavy work and waits for its turn ([`super::HeavyWork`]).

use std::sync::Arc;

use regelrecht_cel::Gram;
use regelrecht_poc_chronolexografie::kern;
use serde_json::{Map, Value, json};

use crate::store::StoredChronicle;

use super::step::with_system_findings;
use super::{Decide, Service, ServiceError, blocking, restore, restore_grams, to_value};

impl Service {
    /// What the submission `id` gives under its own article on the records
    /// as they are now ([`kern::wat_volgt`]), such as the last day of the
    /// period to decide that a hook on the application sets.
    ///
    /// # Errors
    ///
    /// When no cell holds `id`, the engine cannot run its article, or no
    /// turn for heavy work came free ([`ServiceError::AtCapacity`]).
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
    /// (`edit`), which are about no one submission: per table its rows, each
    /// with the records it comes from, and per cell that recorded one of
    /// those its name. Rows and sources come only from what the executor has
    /// seen ([`crate::table::seen`]), taken from the same read as the
    /// records.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Refused`] when no cell holds `id`; when the store
    /// fails, a table takes its rows from an outcome and the engine cannot
    /// run the submission's article, or no turn for heavy work came free.
    pub async fn tables(&self, id: &str) -> Result<Value, ServiceError> {
        let turn = self.heavy.take().await?;
        let position = self.executor_position()?;
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let id = id.to_string();
        blocking(move || {
            let _turn = turn;
            let elders = read.elders;
            let chronicles: Vec<Vec<Gram>> = read
                .chronicles
                .into_iter()
                .map(StoredChronicle::into_grams)
                .collect();
            let seen = crate::table::seen(chronicles.get(position).into_iter().flatten());
            let Some(submission) = chronicles.iter().flatten().find(|g| g.id == id).cloned() else {
                return Err(ServiceError::Refused(format!(
                    "no cell holds the record '{id}'"
                )));
            };
            let outcomes = if corpus.ui_spec.tabellen.iter().any(|t| t.uitkomst.is_some()) {
                let cellen = restore_grams(&corpus, chronicles.clone(), elders)?;
                kern::wat_volgt(&corpus, &cellen, &id)?
            } else {
                Value::Null
            };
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

    /// Why the decision `id` came out as it did ([`kern::waarom_met`]): who
    /// filled each open term, and where each answer of a cell came from.
    /// Without the whole trace as text: no screen of this server reads it
    /// ([`crate::visibility`] drops it).
    ///
    /// # Errors
    ///
    /// [`ServiceError::Refused`] when no cell holds `id` or it is no
    /// decision; when the store fails, or no turn for heavy work came free.
    pub async fn explain(&self, id: &str) -> Result<Value, ServiceError> {
        let turn = self.heavy.take().await?;
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let id = id.to_string();
        blocking(move || {
            let _turn = turn;
            let cellen = restore(&corpus, read)?;
            let waarom = kern::waarom_met(&corpus, &cellen, &id, kern::Spoortekst::Zonder)?;
            Ok(to_value(&waarom)?)
        })
        .await
    }

    /// What the decision `d` would come to today, before it is taken
    /// ([`kern::voorvertoning`]): the outcome or the cell's
    /// refusal, and the findings a policy leaves to the authority for this
    /// case. Taken on a copy of the cells; nothing is recorded. Why the
    /// outcome came out so (`waarom`) is in it only with
    /// [`kern::Uitleg::Met`]: that takes the decision again with the
    /// engine's trace, which is what makes a preview heavy.
    ///
    /// # Errors
    ///
    /// When the store fails, what the kern fails on besides a refusal of the
    /// cell (which the preview carries as `geweigerd`), and
    /// [`ServiceError::AtCapacity`] when no turn for heavy work came free.
    pub async fn preview(&self, d: Decide, uitleg: kern::Uitleg) -> Result<Value, ServiceError> {
        let today = self.today().await?;
        let turn = self.heavy.take().await?;
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        blocking(move || {
            let _turn = turn;
            let cellen = restore(&corpus, read)?;
            let findings = with_system_findings(&corpus, &cellen, &d, today)?;
            let preview = kern::voorvertoning(
                &corpus,
                &cellen,
                &d.submission,
                d.after.as_deref(),
                &findings,
                today,
                uitleg,
            )?;
            Ok(to_value(&preview)?)
        })
        .await
    }
}
