//! What the UI spec gives the back office beside the steps of the case:
//! notes beside a submission (`notes`), the list Te beslissen
//! (`decide_list`), and the entry of an application that came in on paper
//! (`paper_intake`). A note is no record: the chronicle does not change.

use regelrecht_poc_chronolexografie::ui_spec::PapierenInvoer;

use crate::store::{Note, StoredNote};

use super::{Service, ServiceError};

impl Service {
    /// Whether employees keep notes beside a submission (`notes` in the UI
    /// spec).
    pub fn keeps_notes(&self) -> bool {
        self.corpus.ui_spec.notities
    }

    /// The route by which an employee enters an application that came in on
    /// paper (`paper_intake` in the UI spec), and the field that then says
    /// so; `None` without it.
    pub fn paper_intake(&self) -> Option<&PapierenInvoer> {
        self.corpus.ui_spec.papieren_invoer.as_ref()
    }

    /// The fields of the case's application that the system fills otherwise
    /// and an employee may type over from an application on paper (`typed`
    /// of `paper_intake`); never the login field.
    pub fn paper_typed(&self) -> impl Iterator<Item = &str> {
        self.paper_intake()
            .into_iter()
            .flat_map(|p| &p.overtypt)
            .map(String::as_str)
            .filter(|f| *f != self.login_field)
    }

    /// Whether the work queue has a list Te beslissen (`decide_list` in the
    /// UI spec): a submission is put before the decider, and sent back, by a
    /// note of its own kind.
    pub fn has_decide_list(&self) -> bool {
        self.corpus.ui_spec.beslislijst.is_some()
    }

    /// The notes beside the executor's records, in the order they were kept.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn notes(&self) -> Result<Vec<StoredNote>, ServiceError> {
        Ok(self.store.notes(self.executor()).await?)
    }

    /// Keep a note of `kind` with `text` by the account `author` (named
    /// `author_name`) beside the executor's record `about`, on today's date
    /// of the case's clock. The chronicle does not change: a note is no
    /// record, and nothing the law makes happen reads it.
    ///
    /// # Errors
    ///
    /// When the clock or the store fails.
    pub async fn add_note(
        &self,
        about: String,
        kind: String,
        text: String,
        author: String,
        author_name: Option<String>,
    ) -> Result<StoredNote, ServiceError> {
        let note = Note {
            cell: self.executor().to_string(),
            about,
            kind,
            text,
            author,
            author_name,
            written_at: chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            day: self.today().await?,
        };
        Ok(self.store.add_note(note).await?)
    }
}
