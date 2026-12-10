//! A cell of the sphere as another cell knows it: by the questions it
//! answers, never by its chronicle (RFC-062).
//!
//! A cell that needs something another cell knows asks it. It asks who the
//! cell is, what it answers as it knew things on a day, which facts its
//! records require of the asking cell, and on which day it recorded a fact
//! for a record of the asking cell. The asked cell derives each answer from
//! its own chronicle, and the asking cell combines what it gets with what it
//! knows itself (P9 to P11 of the chronolexography paper). No cell reads the
//! chronicle of another, in one process or across servers.
//!
//! [`Cell`](crate::Cell) answers these questions for a cell whose chronicle
//! is in this process. A cell that runs elsewhere answers them over the wire.

use chrono::NaiveDate;
use regelrecht_engine::{Authority, LawExecutionService, OpenTermAnswerer};
use serde::Serialize;

use crate::error::Result;
use crate::pending::PendingFact;

/// A cell of the sphere, by the questions another cell asks it.
pub trait SphereCell {
    /// Who records in the cell's chronicle: the name the other cells know
    /// it by, and that a record they receive from it holds (`received`).
    fn recording_actor(&self) -> &str;

    /// Who the cell is (`cel.yaml`, RFC-046), for the engine to tell whether
    /// a binding asks it and for another cell to tell whether a fact names
    /// it as competent.
    fn authority(&self) -> &Authority;

    /// The cell as it answers a decision on `on` (RFC-048 §6): from what it
    /// recorded up to and including that day.
    fn known_on(&self, on: NaiveDate) -> Box<dyn OpenTermAnswerer + '_>;

    /// The facts the records of this cell require of `asker`: each fact
    /// whose declaration names the authority of `asker` as competent, for a
    /// record of this cell that counts, as this cell derives it from its own
    /// chronicle (RFC-061). It does not leave out what `asker` recorded
    /// already: only `asker` knows that, and it takes those off itself.
    ///
    /// `beside` are the other cells of the sphere as `asker` knows them,
    /// for a cell in this process, which derives the facts with them and
    /// `asker` as its sphere. A cell elsewhere knows its own sphere.
    ///
    /// # Errors
    ///
    /// When this cell cannot derive the facts its records require, or, for
    /// a cell elsewhere, cannot be asked.
    fn required_of(
        &self,
        service: &LawExecutionService,
        asker: &dyn SphereCell,
        beside: &[&dyn SphereCell],
    ) -> Result<Vec<Required>>;

    /// The day this cell recorded `fact` (`<regulation>#<article>#<fact>`)
    /// for the record `record` of the cell `from`, holding it as `received`
    /// ([`crate::Cell::record_requested_fact`]); `None` when it did not.
    ///
    /// # Errors
    ///
    /// For a cell elsewhere, when it cannot be asked.
    fn fact_recorded_on(&self, fact: &str, from: &str, record: &str) -> Result<Option<NaiveDate>>;
}

/// A fact a record of the asked cell requires of the asking cell
/// ([`SphereCell::required_of`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Required {
    /// The fact as the asked cell derives it: its `refers_to` is the id of
    /// the record in the chronicle of the asked cell, and its `since` the
    /// first day it can be recorded as far as the asked cell knows.
    pub pending: PendingFact,
    /// The fact the required one waits for (`after`, RFC-061), when the
    /// asked cell found it recorded for the same record neither in its own
    /// chronicle nor at a cell other than the asking one. It does not ask
    /// the asking cell back: that cell checks its own chronicle, and the
    /// fact is due once that holds the earlier one, from the day it was
    /// recorded if that is later than [`PendingFact::since`].
    pub after: Option<String>,
}
