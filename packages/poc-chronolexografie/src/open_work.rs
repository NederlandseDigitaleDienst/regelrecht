//! What the law requires of the cells of a case and nobody has recorded yet
//! (`requires[].when`, RFC-060 and RFC-061), as the poc shows it.
//!
//! A cell has two kinds of open work. A fact the law requires for one of its
//! own records and that it records itself by hand, such as handing out a card
//! the municipality granted ([`Cell::pending_facts`], recorded by a person).
//! And a fact another cell requires for one of its records that this cell's
//! authority establishes, such as the advice the GGD gives on an application
//! to the municipality ([`Cell::requests_due`]). The first refers to the own
//! record; the second holds the other cell's record as `received`, and the
//! cell that requires it reads it there. Both are recorded for one record
//! ([`OpenWork::record`]), through [`crate::kern::record`].
//!
//! A fact the cell's system records ([`regelrecht_cel::Executor::System`])
//! is no work for a person: the poc records it through a simulated system
//! after every step ([`crate::kern::systeemfeiten_vastleggen`]). A fact
//! another authority establishes, the cell waits for ([`Waiting`]).
//!
//! A fact required for a submission that no longer waits for a decision,
//! such as an advice on an application the college decided without it, is
//! no longer work and nobody waits for it: the decision did not wait for it
//! either. Once that decision is revoked and the submission waits again, so
//! does the fact ([`settled`]).
//!
//! Nothing here is kept beside the chronicles: each list is derived from
//! them anew.

use chrono::NaiveDate;
use regelrecht_cel::{Error, Executor, PendingFact, RecordedBy};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::kern::{Cellen, Corpus, Result};

/// A fact a cell records by hand for one record ([`open_work`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpenWork {
    /// The fact, `<regulation>#<article>#<fact>`.
    pub fact: String,
    /// The id of the record it is required for: one of this cell, or of the
    /// cell `from`.
    pub record: String,
    /// The cell whose record requires the fact, when that is another cell.
    pub from: Option<String>,
    /// The first day the fact can be recorded.
    pub since: NaiveDate,
    /// The values the fact takes from that record, which the form does not
    /// ask.
    pub given: Map<String, Value>,
}

/// A fact a cell's record requires and another authority records
/// ([`waiting_for`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Waiting {
    /// The fact, `<regulation>#<article>#<fact>`.
    pub fact: String,
    /// The id of the record of the cell it is required for.
    pub record: String,
    /// Who establishes it, as the declaration names them.
    pub authority: String,
    /// The cell of the case that is that authority, if there is one.
    pub cell: Option<String>,
}

/// The facts the cell `cell` records by hand: those its own records require
/// of a person, and those other cells of the case request of it, oldest
/// first.
///
/// # Errors
///
/// When `cell` is no cell of the case, and when a cell cannot derive its
/// pending facts.
pub fn open_work(corpus: &Corpus, cells: &Cellen, cell: &str) -> Result<Vec<OpenWork>> {
    let service = corpus.service()?;
    let (recording_cell, sphere) = cells.voor(cell)?;
    let own = recording_cell
        .pending_facts(service, &sphere)?
        .into_iter()
        .filter(|p| p.recorded_by == RecordedBy::Here(Executor::Person))
        .map(|p| open(p, None));
    let mut requested = Vec::new();
    for request in recording_cell.requests_due(service, &sphere)? {
        if !settled(corpus, cells, &request.pending.refers_to)? {
            requested.push(open(request.pending, Some(request.from)));
        }
    }
    let mut work: Vec<OpenWork> = own.chain(requested).collect();
    work.sort_by_key(|o| o.since);
    Ok(work)
}

fn open(pending: PendingFact, from: Option<String>) -> OpenWork {
    OpenWork {
        fact: pending.fact,
        record: pending.refers_to,
        from,
        since: pending.since,
        given: pending.fields,
    }
}

/// The facts the records of `cell` require and another authority records:
/// what the cell waits for.
///
/// # Errors
///
/// As [`open_work`].
pub fn waiting_for(corpus: &Corpus, cells: &Cellen, cell: &str) -> Result<Vec<Waiting>> {
    let (waiting_cell, sphere) = cells.voor(cell)?;
    let mut waiting = Vec::new();
    for p in waiting_cell.pending_facts(corpus.service()?, &sphere)? {
        if let RecordedBy::Elsewhere(awaited) = p.recorded_by
            && !settled(corpus, cells, &p.refers_to)?
        {
            waiting.push(Waiting {
                fact: p.fact,
                record: p.refers_to,
                authority: awaited.authority,
                cell: awaited.cell,
            });
        }
    }
    Ok(waiting)
}

/// Whether `record` is a submission that no longer waits for a decision:
/// decided on, or replaced, and not revoked since ([`crate::stand::Antwoord::wacht`]).
/// Any other record is not settled this way.
///
/// # Errors
///
/// When `record` is in no chronicle of the case, or its chronicle's process
/// cannot be derived ([`Corpus::stand`]).
fn settled(corpus: &Corpus, cells: &Cellen, record: &str) -> Result<bool> {
    let (holder, _) = cells.voor(cells.houder(record)?)?;
    let stand = corpus.stand(holder.grams())?;
    Ok(stand
        .antwoorden
        .get(record)
        .is_some_and(|answer| answer.wacht().is_none()))
}

/// The record whose request the fact `fact` with `fields`, recorded by
/// `cell` without naming a record, answers: the one request of another cell
/// for that fact, due on `on`, whose values it holds alike, as an advice
/// about an applicant answers the request for an advice about that
/// applicant. `None` when no request matches, and the fact is recorded on
/// its own. A request that takes no value from its record matches nothing
/// this way.
///
/// # Errors
///
/// Refused when more than one request matches: which one the fact answers,
/// the one who records it says, by naming its record. And as [`open_work`].
pub fn answered_record(
    corpus: &Corpus,
    cells: &Cellen,
    cell: &str,
    fact: &str,
    fields: &Map<String, Value>,
    on: NaiveDate,
) -> Result<Option<String>> {
    let mut matching = open_work(corpus, cells, cell)?.into_iter().filter(|o| {
        o.from.is_some()
            && o.fact == fact
            && o.since <= on
            && !o.given.is_empty()
            && o.given.iter().all(|(k, v)| fields.get(k) == Some(v))
    });
    let Some(first) = matching.next() else {
        return Ok(None);
    };
    if let Some(second) = matching.next() {
        return Err(Error::Refused(format!(
            "{fact} with these values answers the request for '{}' and the one for '{}'; name \
             the record it is for",
            first.record, second.record
        )));
    }
    Ok(Some(first.record))
}
