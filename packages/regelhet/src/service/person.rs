//! What the service knows about one person: their dossier across the cells,
//! the source data handed out to them, and which cell holds a record, which
//! the API asks to decide who may see what.

use std::sync::Arc;

use chrono::NaiveDate;
use regelrecht_cel::Gram;
use regelrecht_poc_chronolexografie::brongegevens::{self, Brongegevens};
use regelrecht_poc_chronolexografie::stand::Stand;

use super::{Read, Service, ServiceError, blocking, restore};

/// What the executor hands out to one person on one day
/// ([`Service::source_data`]).
#[derive(Debug, Clone, PartialEq)]
pub struct SourceData {
    /// The day the answers are computed on, by the service's clock.
    pub day: NaiveDate,
    /// The id of the case.
    pub case: String,
    /// The executor's cell, which gives the answers.
    pub cell: String,
    pub answers: Brongegevens,
    /// The records of the person's dossier, per cell in the order of the
    /// case and in chronicle order within it.
    pub records: Vec<Gram>,
}

/// The records of every cell that are about one person, as
/// [`Service::dossier`] gives them.
#[derive(Debug, Clone, PartialEq)]
pub struct Dossier {
    /// Per cell in the order of the case, its records about the person.
    pub grams: Vec<Gram>,
}

impl Dossier {
    /// Whether the record `id` is in it.
    pub fn holds(&self, id: &str) -> bool {
        self.grams.iter().any(|g| g.id == id)
    }
}

impl Service {
    /// What the executor hands out to the person `subject` identifies in
    /// the login field, today: the answers of its cell that it gives on the
    /// login field alone ([`brongegevens::brongegevens`]), and the records
    /// of their dossier, read from the same state of the chronicles.
    /// Nothing is recorded. The records are those up to and including
    /// today, as the answers read them: with the test clock set back, a
    /// later record is no part of what the answers rest on.
    ///
    /// # Errors
    ///
    /// When the store fails. An answer the engine does not give is
    /// [`ServiceError::Internal`]: the request asks nothing of its own, so a
    /// refusal is the server's fault and not the citizen's to correct.
    pub async fn source_data(&self, subject: &str) -> Result<SourceData, ServiceError> {
        let read = self.read().await?;
        let today = self.today().await?;
        let records = self
            .dossier_grams(&read, subject)
            .into_iter()
            .filter(|g| g.recorded_on <= today)
            .collect();
        let corpus = Arc::clone(&self.corpus);
        let field = self.login_field.clone();
        let subject = subject.to_string();
        let answers = blocking(move || {
            let cellen = restore(&corpus, read)?;
            // The API logs an internal error and answers without its text.
            brongegevens::brongegevens(&corpus, &cellen, &field, &subject, today)
                .map_err(|e| ServiceError::Internal(format!("the source data: {e}")))
        })
        .await?;
        Ok(SourceData {
            day: today,
            case: self.corpus.casus.id.clone(),
            cell: self.executor().to_string(),
            answers,
            records,
        })
    }

    /// The records of every cell about the person `subject` identifies in
    /// the login field ([`crate::dossier`]), derived from the chronicles as
    /// they are now.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn dossier(&self, subject: &str) -> Result<Dossier, ServiceError> {
        let read = self.read().await?;
        Ok(Dossier {
            grams: self.dossier_grams(&read, subject),
        })
    }

    /// The records of `read` about the person `subject` identifies in the
    /// login field ([`crate::dossier`]), per cell in the order of the case
    /// and in chronicle order within it.
    fn dossier_grams(&self, read: &Read, subject: &str) -> Vec<Gram> {
        let all: Vec<&Gram> = read
            .chronicles
            .iter()
            .flat_map(|c| c.grams.iter().map(|g| &g.gram))
            .collect();
        let ids = crate::dossier::ids(&all, &self.login_field, subject);
        all.into_iter()
            .filter(|g| ids.contains(g.id.as_str()))
            .cloned()
            .collect()
    }

    /// [`Service::dossier`], with what the kern says of its records
    /// ([`Stand`]): what each is, which are revoked, and what answers each
    /// submission now. Read from the whole chronicles, kept to the records
    /// of the dossier ([`Stand::binnen`]): an entry that would name a record
    /// outside it is left out. For the citizen's screen; an access check needs only
    /// [`Service::dossier`].
    ///
    /// # Errors
    ///
    /// When the store fails, or the kern cannot read a record's article.
    pub async fn dossier_with_stand(
        &self,
        subject: &str,
    ) -> Result<(Dossier, Stand), ServiceError> {
        let (chronicles, stands) = self.stands().await?;
        let all: Vec<&Gram> = chronicles.iter().flatten().collect();
        let ids = crate::dossier::ids(&all, &self.login_field, subject);
        let grams = all
            .into_iter()
            .filter(|g| ids.contains(g.id.as_str()))
            .cloned()
            .collect();
        // Of each chronicle's standing, what is about the dossier and names
        // nothing outside it: no id of another person's record, or of a
        // record of an external party that did not reach the dossier.
        let mut stand = Stand::default();
        for s in stands {
            stand.neem_op(s.binnen(|id| ids.contains(id)));
        }
        Ok((Dossier { grams }, stand))
    }

    /// The ids of the records an employee of the executor may see: those
    /// of its chronicle, and those of another cell that reached it, as what
    /// a record of its received (`received`).
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn seen_by_executor(
        &self,
    ) -> Result<std::collections::BTreeSet<String>, ServiceError> {
        let stored = self.store.load(self.executor()).await?;
        Ok(seen(&stored.into_grams()))
    }

    /// The ids of every record in the cells for which `include` holds.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn record_ids(
        &self,
        include: impl Fn(&str) -> bool,
    ) -> Result<std::collections::BTreeSet<String>, ServiceError> {
        let read = self.read().await?;
        Ok(self
            .cells
            .iter()
            .zip(read.chronicles)
            .filter(|(cell, _)| include(cell))
            .flat_map(|(_, c)| c.grams.into_iter().map(|g| g.gram.id))
            .collect())
    }

    /// The cell whose chronicle holds the record `id`, if one does.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn holder(&self, id: &str) -> Result<Option<String>, ServiceError> {
        let read = self.read().await?;
        Ok(self
            .cells
            .iter()
            .zip(&read.chronicles)
            .find(|(_, c)| c.grams.iter().any(|g| g.gram.id == id))
            .map(|(cell, _)| cell.clone()))
    }
}

/// The ids an employee may see in `grams`, the executor's chronicle: each
/// record's own, and of a record of another cell it received, that record's.
pub(super) fn seen<'a>(
    grams: impl IntoIterator<Item = &'a Gram>,
) -> std::collections::BTreeSet<String> {
    grams
        .into_iter()
        .flat_map(|g| {
            std::iter::once(g.id.clone()).chain(g.received.as_ref().map(|r| r.id.clone()))
        })
        .collect()
}
