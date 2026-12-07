//! What the service knows about one person: their dossier across the cells,
//! and which cell holds a record, which the API asks to decide who may see
//! what.

use std::collections::BTreeSet;

use regelrecht_cel::Gram;
use regelrecht_poc_chronolexografie::stand::Stand;

use super::{Read, Service, ServiceError};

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
    /// a record of its received (`received`). This is the back office's one
    /// rule of visibility; a record another cell made and never sent is not
    /// among them.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn seen_by_executor(&self) -> Result<BTreeSet<String>, ServiceError> {
        let stored = self.store.load(self.executor()).await?;
        Ok(stored
            .into_grams()
            .into_iter()
            .flat_map(|g| std::iter::once(g.id).chain(g.received.map(|r| r.id)))
            .collect())
    }

    /// The ids of every record in the cells for which `include` holds.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn record_ids(
        &self,
        include: impl Fn(&str) -> bool,
    ) -> Result<BTreeSet<String>, ServiceError> {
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
