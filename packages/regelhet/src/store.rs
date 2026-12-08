//! Where the chronicles of the cells live between requests.
//!
//! The service talks to a [`ChronicleStore`] and nothing else, so the
//! storage can change without the service changing. The trait is shaped for
//! a database as much as for memory:
//!
//! - **per cell**: a chronicle is loaded by the cell's id (its recording
//!   actor), with its head, the number of records in it;
//! - **atomic**: one step may record in several cells (a GGD advice lands
//!   in the GGD's chronicle and in the municipality's), so a [`Commit`]
//!   appends to every cell at once or to none;
//! - **optimistic**: every cell in a commit names the head it was read at.
//!   When another request appended in between, the whole commit is refused
//!   with [`StoreError::Conflict`] and the service runs the step again on
//!   the new state. A cell the step only read is in the commit too, with no
//!   records, so a decision on a stale view of another cell is refused as
//!   well. A commit also names the generation it was read in
//!   ([`Commit::generation`]): a reset of test mode starts a new one, so a
//!   step read before it is refused ([`StoreError::Reset`]) even when the
//!   heads happen to stand where they stood;
//! - **idempotent**: a commit may carry an [`IdempotencyKey`] and the
//!   request it answered. A second commit under a key already used is not
//!   applied; the store hands back the first one's [`Receipt`] instead;
//! - **one moment**: a step reads all cells of its case at once
//!   ([`ChronicleStore::load_all`]), so it never sees one cell before a
//!   commit and another after it;
//! - **attributed**: a commit names who made it ([`Commit::recorded_by`]):
//!   the account and the channel it came in by ([`Channel`]). The store
//!   keeps both beside every record it appends, never inside the record: a
//!   gram says what the law made happen, the store says which account asked
//!   for it and how it was logged in;
//! - **notes beside the chronicles**: an employee may keep a note beside a
//!   record of their own cell ([`Note`]). A note is no record: no law made
//!   it happen, no cell reads it and no decision rests on it. The store keeps
//!   it apart from the chronicles, with who wrote it and when, and only adds:
//!   a later note corrects an earlier one. A reset of test mode empties them;
//! - **the test clock**: in test mode the day an admin set the clock to
//!   ([`ChronicleStore::test_day`]) lives beside the chronicles, so every
//!   instance on one store runs its steps on the same day. An instance for
//!   citizens and one for the back office ([`crate::surface`]) tell the
//!   same date without talking to each other.
//!
//! Two stores implement it, with the same behaviour, held to it by one set
//! of contract tests (`contract`):
//!
//! - [`memory::InMemoryStore`] holds it all in memory, empty at every start;
//! - [`postgres::PostgresStore`] keeps it in PostgreSQL, in the schema
//!   `regelhet`, append-only.

#[cfg(test)]
mod contract;
pub mod memory;
pub mod postgres;

use std::collections::BTreeSet;

use async_trait::async_trait;
use chrono::NaiveDate;
use regelrecht_cel::Gram;
use serde_json::Value;

/// The format a stored record is in: a `regelrecht_cel::Gram` as serde
/// writes it. A store that keeps records outside the process tags each
/// with it and refuses a record in any other format when it reads it
/// ([`StoreError::UnknownFormat`]); a change to the gram that an older
/// reader would misread raises this number.
pub const FORMAT_VERSION: i32 = 1;

/// One record as the store holds it: the gram, and who asked for the step
/// that recorded it.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredGram {
    pub gram: Gram,
    /// The account (its OIDC `sub`) whose request recorded it; `None` for
    /// what the server recorded itself, such as the case's beginning.
    pub recorded_by: Option<String>,
    /// The channel that account came in by; `None` beside `None`, and for
    /// what was stored before the channel was kept.
    pub recorded_via: Option<Channel>,
}

/// A note an employee keeps beside a record of their own cell, such as an
/// application: no fact of the law, read by no cell and by no decision, and
/// seen only by employees. `kind` says what the note is to the screens that
/// write it, such as a plain note (`notitie`); the store keeps it as given.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Note {
    /// The cell whose record it is about.
    pub cell: String,
    /// The id of that record.
    pub about: String,
    pub kind: String,
    pub text: String,
    /// The account (its `sub`) that wrote it.
    pub author: String,
    /// The name the login gave that account, if it gave one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author_name: Option<String>,
    /// When it was written, by the wall clock, in RFC 3339.
    pub written_at: String,
    /// The day of the case's clock it was written on, which in test mode is
    /// the day the clock was set to.
    pub day: NaiveDate,
}

/// A note as the store holds it, with the number it was kept under: the
/// notes of a cell in that order are the order they were written in.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredNote {
    pub number: u64,
    pub note: Note,
}

/// How an account was logged in when it asked for a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// A browser session after the login through Keycloak.
    Keycloak,
    /// A browser session after the test login of test mode.
    TestLogin,
    /// A session of the FSC voor Burgers channel ([`crate::fsc4b`]).
    Fsc4b,
    /// The admin panel of the back office, through which an admin records
    /// what an external party of the case did (the GGD's advice, the court's
    /// judgment), until a real link with that party replaces it. The record
    /// itself names the party (its `recording_actor`); the account beside it
    /// is the admin's.
    AdminPanel,
    /// The server itself, by an article of the executor's own policy that
    /// runs when an application comes in, such as the request to the GGD
    /// for an examination ([`regelrecht_poc_chronolexografie::verzoek`]).
    /// No account asked for it: the account beside the record is that
    /// article, `<regelwerk>#<article>`.
    Policy,
    /// A link with the server of another cell of the case: the record is
    /// one that cell's own server made and sent ([`crate::link`]). The
    /// account beside it names that cell.
    Link,
    /// A session or a call handed over by the front of the organisation the
    /// process belongs to ([`crate::organisatie`]), which logged the account
    /// in. The account beside the record is `<organisation id>:<sub>`.
    Organisation,
}

impl Channel {
    /// Every channel.
    pub const ALL: [Self; 7] = [
        Self::Keycloak,
        Self::TestLogin,
        Self::Fsc4b,
        Self::AdminPanel,
        Self::Policy,
        Self::Link,
        Self::Organisation,
    ];

    /// The name the store keeps.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Keycloak => "keycloak",
            Self::TestLogin => "testlogin",
            Self::Fsc4b => "fsc4b",
            Self::AdminPanel => "beheerpaneel",
            Self::Policy => "beleid",
            Self::Link => "koppeling",
            Self::Organisation => "organisatie",
        }
    }

    /// The channel the store kept as `name`.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.as_str() == name)
    }
}

/// Who asked for a step: the account and the channel it came in by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub account: String,
    pub channel: Channel,
}

/// The chronicle of one cell as the store holds it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StoredChronicle {
    pub grams: Vec<StoredGram>,
    /// The generation of the store it was read in: how often the store was
    /// reset before ([`ChronicleStore::reset`]). A commit names it.
    pub generation: u64,
}

impl StoredChronicle {
    /// The number of records in it: the head a commit names.
    pub fn head(&self) -> u64 {
        self.grams.len() as u64
    }

    /// Its records without who recorded them, as a cell takes them.
    pub fn into_grams(self) -> Vec<Gram> {
        self.grams.into_iter().map(|g| g.gram).collect()
    }
}

/// What a request asks to make unique: the client's own key for one
/// request, sent again with a retry of that request. Between 1 and
/// [`IdempotencyKey::MAX_LEN`] visible ASCII characters.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    /// The longest key, generous for a client's uuid with a prefix.
    pub const MAX_LEN: usize = 128;

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::str::FromStr for IdempotencyKey {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.is_empty() || s.len() > Self::MAX_LEN {
            return Err(format!(
                "an idempotency key has 1 to {} characters",
                Self::MAX_LEN
            ));
        }
        if !s.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("an idempotency key is visible ASCII, without spaces".into());
        }
        Ok(Self(s.to_string()))
    }
}

/// The records a commit appends to one cell, after the head it was read at.
/// No records: the cell was only read, and the commit holds only when its
/// head has not moved.
#[derive(Debug, Clone, PartialEq)]
pub struct CellAppend {
    pub cell: String,
    pub expected_head: u64,
    pub grams: Vec<Gram>,
}

/// What a request answered, kept under its key.
#[derive(Debug, Clone, PartialEq)]
pub struct Receipt {
    /// The request as the service received it: a retry under the same key
    /// with another request is refused rather than answered with this one.
    pub request: Value,
    pub response: Value,
}

/// A key and what the request under it answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Keyed {
    pub key: IdempotencyKey,
    pub receipt: Receipt,
}

/// One step's appends, all or none. With a key, the store keeps the
/// receipt under it; a request without one leaves nothing to replay, so
/// nothing is kept for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Commit {
    pub appends: Vec<CellAppend>,
    pub keyed: Option<Keyed>,
    /// Who made the step, kept beside each record it appends
    /// ([`StoredGram::recorded_by`], [`StoredGram::recorded_via`]).
    pub recorded_by: Option<Actor>,
    /// The ids of the records in it that the executor's own policy made in
    /// the same step, such as the request to the GGD an application brings
    /// about: kept as recorded through [`Channel::Policy`], by the article
    /// that made them, not by `recorded_by` ([`Commit::actor_of`]).
    pub by_policy: BTreeSet<String>,
    /// The generation the step read its chronicles in
    /// ([`StoredChronicle::generation`]). After a reset the heads may stand
    /// where they stood before it, while the records they count are others;
    /// the generation tells the two apart.
    pub generation: u64,
}

impl Commit {
    /// Refuse the commit when the store was reset since its read
    /// ([`StoreError::Reset`], before any head is compared), or else at the
    /// first append in its order whose head moved ([`StoreError::Conflict`]).
    /// `generation` is the store's now and `head_of` gives a cell's head now.
    ///
    /// # Errors
    ///
    /// [`StoreError::Reset`] or [`StoreError::Conflict`], as above.
    pub fn check(&self, generation: u64, head_of: impl Fn(&str) -> u64) -> Result<(), StoreError> {
        if generation != self.generation {
            return Err(StoreError::Reset {
                expected: self.generation,
                actual: generation,
            });
        }
        for append in &self.appends {
            let actual = head_of(&append.cell);
            if actual != append.expected_head {
                return Err(StoreError::Conflict {
                    cell: append.cell.clone(),
                    expected: append.expected_head,
                    actual,
                });
            }
        }
        Ok(())
    }

    /// Who is kept beside `gram` when this commit appends it.
    pub fn actor_of(&self, gram: &Gram) -> Option<Actor> {
        if self.by_policy.contains(&gram.id) {
            return Some(Actor {
                account: gram.basis.clone(),
                channel: Channel::Policy,
            });
        }
        self.recorded_by.clone()
    }
}

/// What became of a commit that the store did not refuse.
#[derive(Debug, Clone, PartialEq)]
pub enum Appended {
    /// Applied: every append is in its chronicle.
    Committed,
    /// Not applied: the key was used before, and this is what it answered.
    Replayed(Receipt),
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum StoreError {
    /// The head of `cell` moved since it was read: nothing was applied.
    #[error("the chronicle of '{cell}' is at {actual}, not at {expected}")]
    Conflict {
        cell: String,
        expected: u64,
        actual: u64,
    },
    /// The store was reset since the commit's chronicles were read: they are
    /// gone, whatever the heads say. Nothing was applied.
    #[error("the store was reset since the step read it (generation {actual}, not {expected})")]
    Reset { expected: u64, actual: u64 },
    /// A stored record is in a format this build does not read. Nothing
    /// is guessed: the chronicle is refused as a whole.
    #[error(
        "record {seq} of '{cell}' is stored in format {version}, and this build reads only format \
         {current}",
        current = FORMAT_VERSION
    )]
    UnknownFormat {
        cell: String,
        seq: u64,
        version: i32,
    },
    /// A record in the commit has the id of a stored record, or of another
    /// record in the same commit: nothing was applied. Ids are made by the
    /// cell, so this is a fault in the server, not in the request.
    #[error("a record with id '{id}' is already stored")]
    DuplicateGram { id: String },
    /// The store itself failed.
    #[error("chronicle store: {0}")]
    Backend(String),
}

/// The chronicles of the cells, behind whatever keeps them.
#[async_trait]
pub trait ChronicleStore: Send + Sync + std::fmt::Debug {
    /// The chronicle of `cell`, empty when nothing was recorded in it.
    ///
    /// # Errors
    ///
    /// [`StoreError::UnknownFormat`] when a record is in a format this
    /// build does not read; [`StoreError::Backend`] when the store fails.
    async fn load(&self, cell: &str) -> Result<StoredChronicle, StoreError>;

    /// The chronicles of `cells`, in that order, as they stood at one
    /// moment: a step reads every cell of its case from one state, never the
    /// municipality before a commit and the GGD after it.
    ///
    /// # Errors
    ///
    /// [`StoreError::UnknownFormat`] when a record is in a format this
    /// build does not read; [`StoreError::Backend`] when the store fails.
    async fn load_all(&self, cells: &[&str]) -> Result<Vec<StoredChronicle>, StoreError>;

    /// What the commit under `key` answered, if one was applied.
    ///
    /// # Errors
    ///
    /// [`StoreError::Backend`] when the store fails.
    async fn receipt(&self, key: &IdempotencyKey) -> Result<Option<Receipt>, StoreError>;

    /// Apply `commit`: every append after its expected head, and the receipt
    /// under its key if it has one, at once. A key used before applies
    /// nothing and gives [`Appended::Replayed`]; that check comes before the
    /// heads, so a retry of an applied request is answered even after other
    /// requests moved on.
    ///
    /// # Errors
    ///
    /// [`StoreError::Conflict`] when a head moved,
    /// [`StoreError::Reset`] when the store was reset since the read, and
    /// [`StoreError::DuplicateGram`] when a record's id is taken; then
    /// nothing is applied.
    /// [`StoreError::Backend`] when the store fails.
    async fn append(&self, commit: Commit) -> Result<Appended, StoreError>;

    /// The day the test clock was last set to, or `None` when it never was
    /// on this store.
    ///
    /// # Errors
    ///
    /// [`StoreError::Backend`] when the store fails.
    async fn test_day(&self) -> Result<Option<NaiveDate>, StoreError>;

    /// Set the test clock to `day`, for every instance on this store.
    ///
    /// # Errors
    ///
    /// [`StoreError::Backend`] when the store fails.
    async fn set_test_day(&self, day: NaiveDate) -> Result<(), StoreError>;

    /// Empty a test setup: the chronicles of every cell, the notes beside
    /// them, the answers kept under idempotency keys, and the test clock, which then stands on the
    /// case's start again. Then append `begin`, what the case begins with,
    /// each after a head of 0, so no request sees the store empty. All in one
    /// go, waiting for a commit that is under way, and starting a new
    /// generation, so a commit read before it is refused
    /// ([`StoreError::Reset`]). The sessions of the login and of FSC voor
    /// Burgers stay. Only the reset of test mode calls it ([`crate::api`]).
    ///
    /// # Errors
    ///
    /// [`StoreError::Backend`] when the store fails, or refuses a reset
    /// because a server in stable mode used it; nothing is emptied then.
    async fn reset(&self, begin: Vec<CellAppend>) -> Result<(), StoreError>;

    /// The ids of the records this server delivered to the server of the
    /// cell `to` over a link ([`crate::link`]).
    ///
    /// # Errors
    ///
    /// [`StoreError::Backend`] when the store fails.
    async fn delivered(&self, to: &str) -> Result<BTreeSet<String>, StoreError>;

    /// Keep that the record `gram` reached the server of the cell `to`. A
    /// second call for the same record changes nothing.
    ///
    /// # Errors
    ///
    /// [`StoreError::Backend`] when the store fails.
    async fn mark_delivered(&self, gram: &str, to: &str) -> Result<(), StoreError>;

    /// The notes beside the records of `cell`, in the order they were kept.
    ///
    /// # Errors
    ///
    /// [`StoreError::Backend`] when the store fails.
    async fn notes(&self, cell: &str) -> Result<Vec<StoredNote>, StoreError>;

    /// Keep `note`, after every note kept before it.
    ///
    /// # Errors
    ///
    /// [`StoreError::Backend`] when the store fails.
    async fn add_note(&self, note: Note) -> Result<StoredNote, StoreError>;
}
