//! Pending facts: a fact that an article firing as a hook requires for the
//! record it fired on (`requires[].when`, schema v0.8.26, RFC-060), and who
//! records it.
//!
//! An article on an application or a decision may require that something
//! happens because of it: ask another body for advice, send a card to the
//! printer. It says so in `requires`: the fact, who establishes it
//! (`competent_authority`), and the boolean output that says when it is
//! required (`when`). The article records nothing itself. Whoever does the
//! work records that fact, referring to the record the hook fired on, and
//! only after it succeeded: a card counts as sent to the printer once the
//! printer took it.
//!
//! A required fact is pending while no instance of it refers to that record,
//! and it lapses when that record, or the record it rests on, no longer
//! counts because a later record revoked it. There is no state beside the
//! chronicle: [`Cell::pending_facts`] derives the pending facts from it, and
//! the record's id is what makes a fact be recorded once
//! ([`Cell::record_pending_fact`]).
//!
//! Who records a pending fact is the cell's to say (`cel.yaml`,
//! `executors`): a person, who records it by hand, or a system the cell
//! couples ([`System`]). The law knows neither. [`Simulated`] is a system
//! that lets all work succeed, for a harness and for tests.
//!
//! A fact another authority establishes (`competent_authority`, RFC-051) is
//! no work for this cell: it waits for that authority ([`RecordedBy`]). Such
//! a fact may also be declared by another article and required here by
//! reference (`<regulation>#<article>#<fact>`, schema v0.8.27, RFC-061). The
//! competent cell finds it among its requests ([`Cell::requests_due`]) and
//! records it in its own chronicle, holding the record of the other cell it
//! answers (`received`, [`Cell::record_requested_fact`]). The requiring cell
//! asks the competent cell on which day it recorded that fact for its record
//! ([`SphereCell::fact_recorded_on`]), so the fact is no longer
//! pending there; it never reads the competent cell's chronicle. A fact with
//! `after` is pending only once the fact it names is recorded for the same
//! record.

use regelrecht_law_model::same_kind;
use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use regelrecht_engine::LawExecutionService;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use regelrecht_engine::Article;
use regelrecht_law_model::ArticleFact;

use crate::cell::Cell;
use crate::chronicle::{Gram, Received};
use crate::decision;
use crate::error::{Result, refused, setup};
use crate::reading;
use crate::shape;
use crate::sphere::{Required, SphereCell};

/// Who records a pending fact (`cel.yaml`, `executors`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Executor {
    /// A person, who records the fact once the work is done, such as at a
    /// button the cell offers. Where the cell names no one.
    #[default]
    Person,
    /// A system the cell couples, which [`Cell::record_system_facts`] calls.
    System,
}

/// A fact required for a record of the cell and not recorded yet
/// ([`Cell::pending_facts`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PendingFact {
    /// The fact, `<regulation>#<article>#<fact>`.
    pub fact: String,
    /// The record the hook fired on, which the fact will refer to.
    pub refers_to: String,
    /// The first day the fact can be recorded: the day that record was
    /// recorded, or, for a fact required `after` another, the day that
    /// other fact was recorded, if that is later.
    pub since: NaiveDate,
    /// The values the fact will hold, per field: from the outputs of the
    /// record, its fields, and the day of the record for its moment and the
    /// dates its stages require.
    pub fields: Map<String, Value>,
    /// Who records it: this cell, by the executor it configures, or the
    /// cell of another authority the cell waits for.
    pub recorded_by: RecordedBy,
}

/// Who records a pending fact ([`PendingFact::recorded_by`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RecordedBy {
    /// This cell establishes the fact, or the fact names no one who does:
    /// the executor the cell configures does the work (`executors`).
    Here(Executor),
    /// Another authority establishes the fact (`competent_authority`,
    /// RFC-051). The cell waits for it; its executors do nothing.
    Elsewhere(Awaited),
}

/// The authority a pending fact waits for ([`RecordedBy::Elsewhere`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Awaited {
    /// Who establishes the fact, as its declaration names them, for a
    /// message: `'GGD' or 'deskundige'`.
    pub authority: String,
    /// The cell of the sphere that is that authority, and records the fact;
    /// `None` when the sphere holds none, so that someone can see the fact
    /// waits for a cell nobody runs.
    pub cell: Option<String>,
}

/// A fact another cell requires for one of its records and this cell
/// establishes ([`Cell::requests_due`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Request {
    /// The cell whose record requires the fact.
    pub from: String,
    /// The fact as that cell derives it pending: its `refers_to` is the id of
    /// the record in the chronicle of `from`.
    pub pending: PendingFact,
}

/// A system that does the work a pending fact stands for, such as a call to
/// a printer. It returns once the work succeeded, with the values it adds
/// that the pending fact cannot derive (the number the printer gave the
/// job), or says why it did not succeed.
pub trait System {
    /// Do the work for `pending`.
    ///
    /// # Errors
    ///
    /// Why the work did not succeed; the fact then stays pending.
    fn do_work(&mut self, pending: &PendingFact)
    -> std::result::Result<Map<String, Value>, String>;
}

/// A system that lets all work succeed at once, without knowing what it
/// is: for a harness that has no real coupling, and for tests.
#[derive(Debug, Clone, Copy, Default)]
pub struct Simulated;

impl System for Simulated {
    fn do_work(
        &mut self,
        _pending: &PendingFact,
    ) -> std::result::Result<Map<String, Value>, String> {
        Ok(Map::new())
    }
}

/// What [`Cell::record_system_facts`] did: the facts it recorded, and the
/// facts that stay pending, with why.
#[derive(Debug, Default)]
pub struct SystemRun {
    /// The facts recorded for the work that succeeded.
    pub recorded: Vec<Gram>,
    /// The pending facts whose system said no, with why. Those stay pending,
    /// and a later run asks the system again.
    pub failed: Vec<(PendingFact, String)>,
    /// The pending facts whose work the system did but which the cell could
    /// not record with what the system returned, with that and why. Those
    /// stay pending too, and the chronicle does not show that the work
    /// happened, so a next run asks the system again. The caller settles them
    /// first: a person records the fact with [`Cell::record_pending_fact`].
    pub unrecorded: Vec<(PendingFact, Map<String, Value>, String)>,
}

/// A hook that fired on a record, and what the record gives it.
struct Fired<'g> {
    gram: &'g Gram,
    /// The hooks, `(law_id, article)`.
    hooks: Vec<(String, String)>,
    /// What the record gave: the outputs of the article and its hooks.
    outputs: BTreeMap<String, Value>,
    /// The dates the record's stages require, which the cell fills with the
    /// day of the record.
    dates: Vec<String>,
    /// The record a decision was taken on, such as the application: a fact
    /// required on the decision reads a field the decision does not hold
    /// from there, such as who applied and when.
    taken_on: Option<&'g Gram>,
}

impl Cell {
    /// The facts required for a record of this cell and not recorded yet,
    /// record by record (RFC-060). For each application and decision in the
    /// chronicle that counts, every hook that fired on it and requires a fact
    /// `when` is executed again as the record ran it (for an application
    /// [`Cell::submission_outputs`], asking the cells of `sphere`; for a
    /// decision what it holds); the fact is required when its `when` output
    /// is `true`, and, with `after`, once the fact `after` names is recorded
    /// for the record (RFC-061). It is pending while no executogram of the
    /// fact refers to the record: one of this cell, or, for a fact another
    /// authority establishes, one a cell of `sphere` says it recorded for the
    /// record ([`SphereCell::fact_recorded_on`], [`RecordedBy`]). A record a later
    /// record revoked requires nothing, and neither does a record that refers
    /// to a revoked one, such as an objection to a decision that is
    /// withdrawn: the pending fact lapses with what it rests on. A record
    /// that itself revokes the one it refers to, such as a withdrawal, keeps
    /// its pending facts.
    ///
    /// The hook runs under the corpus as it is now, in the version in force
    /// on the day of the record, not under the versions the record keeps
    /// (`law_versions`): a version that corrects the law with retroactive
    /// effect changes which facts are pending (RFC-060, open points).
    ///
    /// # Errors
    ///
    /// When a record's article or a hook cannot be read or run again, or the
    /// chronicle cannot be played to see which records count. Also when a
    /// required fact names a declaration that does not exist, when
    /// `sphere` holds more than one cell of the authority a fact waits for,
    /// and when a cell of `sphere` cannot be asked whether it recorded a fact.
    pub fn pending_facts(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
    ) -> Result<Vec<PendingFact>> {
        Ok(self
            .derive_required(service, sphere, None)?
            .into_iter()
            .map(|r| r.pending)
            .collect())
    }

    /// What the records of this cell require of the cell `asker` of
    /// `sphere` ([`SphereCell::required_of`]): the facts
    /// [`Cell::pending_facts`] derives that wait for `asker`, without asking
    /// `asker` whether it recorded them already. The asker knows that
    /// itself; asking it back would make two cells ask each other in a
    /// circle.
    pub(crate) fn required_by_records(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        asker: &str,
    ) -> Result<Vec<Required>> {
        self.derive_required(service, sphere, Some(asker))
    }

    /// [`Cell::pending_facts`], or with `asker` [`Cell::required_by_records`].
    fn derive_required(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        asker: Option<&str>,
    ) -> Result<Vec<Required>> {
        let grams = self.grams();
        let undone = service.undone_records(&reading::chronicle_records(grams)?)?;
        // A record lapses when it does not count, or when the record it
        // rests on, the one it refers to, does not count because of another
        // record: a withdrawal refers to the decision it revokes itself, and
        // keeps its own pending facts.
        let lapsed = |gram: &Gram| {
            undone.contains_key(&gram.id)
                || gram
                    .refers_to
                    .as_ref()
                    .and_then(|on| undone.get(on))
                    .is_some_and(|by| !by.contains(&gram.id))
        };
        let mut pending = Vec::new();
        for gram in self.grams().iter().filter(|g| !g.is_fact() && !lapsed(g)) {
            if let Some(fired) = self.fired_on(service, sphere, gram)? {
                pending.extend(self.pending_on(service, sphere, &fired, asker)?);
            }
        }
        Ok(pending)
    }

    /// The facts the hooks of `fired` require for its record and that are
    /// not recorded yet ([`Cell::pending_facts`]); with `asker`, those that
    /// wait for that cell, which is not asked ([`Cell::required_by_records`]).
    fn pending_on(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        fired: &Fired<'_>,
        asker: Option<&str>,
    ) -> Result<Vec<Required>> {
        let gram = fired.gram;
        let mut pending = Vec::new();
        for (law_id, number) in &fired.hooks {
            let Some(article) = shape::article_on(service, law_id, number, gram.recorded_on) else {
                continue;
            };
            for (required, fact) in required_when(article, law_id) {
                let when = required.when_output().unwrap_or_default();
                if fired.outputs.get(when) != Some(&Value::Bool(true))
                    || self.recorded_for(sphere, &fact, &gram.id, asker)?.is_some()
                {
                    continue;
                }
                // A fact required after another is due from the day that
                // other fact was recorded, which another cell may have done
                // later than the record. What the asker recorded, the asker
                // checks itself ([`Required::after`]).
                let mut since = gram.recorded_on;
                let mut waits_for = None;
                if let Some(after) = required.after.as_deref() {
                    let earlier = earlier_fact(article, law_id, after)?;
                    match self.recorded_for(sphere, &earlier, &gram.id, asker)? {
                        Some(day) => since = since.max(day),
                        None if asker.is_some() => waits_for = Some(earlier),
                        None => continue,
                    }
                }
                // Who records it is asked only of a fact still open: a fact
                // recorded stays recorded when the sphere changes.
                let recorded_by = self.recorded_by(service, sphere, &fact, gram.recorded_on)?;
                let for_asker = |asker: &str| {
                    matches!(&recorded_by, RecordedBy::Elsewhere(awaited)
                        if awaited.cell.as_deref() == Some(asker))
                };
                if asker.is_some_and(|asker| !for_asker(asker)) {
                    continue;
                }
                pending.push(Required {
                    pending: PendingFact {
                        fields: pending_fields(service, &fact, fired)?,
                        recorded_by,
                        refers_to: gram.id.clone(),
                        since,
                        fact,
                    },
                    after: waits_for,
                });
            }
        }
        Ok(pending)
    }

    /// Who records `fact` (`<regulation>#<article>#<fact>`), in the law in
    /// force on `day`: this cell, by its executor, when the declaration of
    /// the fact names it as competent or names no one; otherwise the cell of
    /// `sphere` of the authority it names, if there is one.
    ///
    /// # Errors
    ///
    /// When the fact is declared nowhere on `day`, and when `sphere` holds
    /// more than one cell of that authority: which of them records it is not
    /// for this cell to choose.
    fn recorded_by(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        fact: &str,
        day: NaiveDate,
    ) -> Result<RecordedBy> {
        let (article, declared) = shape::required_fact(service, fact, day)?;
        let (law_id, _, _) = shape::fact_parts(fact)?;
        let named = shape::fact_authority(service, law_id, article, declared, day)?
            .and_then(|competent| competent.named())
            .filter(|named| !self.authority().is_named_by(named));
        let Some(named) = named else {
            return Ok(RecordedBy::Here(self.executor(fact)));
        };
        let mut competent = sphere
            .iter()
            .filter(|cell| cell.recording_actor() != self.recording_actor())
            .filter(|cell| cell.authority().is_named_by(named));
        let cell = competent.next();
        if let (Some(first), Some(second)) = (cell, competent.next()) {
            return Err(setup(format!(
                "{fact} is established by {}, and both '{}' and '{}' are; one cell records \
                 it",
                regelrecht_engine::authorities(named),
                first.recording_actor(),
                second.recording_actor()
            )));
        }
        Ok(RecordedBy::Elsewhere(Awaited {
            authority: regelrecht_engine::authorities(named),
            cell: cell.map(|c| c.recording_actor().to_string()),
        }))
    }

    /// The facts other cells of `sphere` require for their records, which
    /// this cell establishes and has not recorded yet: its work list as the
    /// competent authority (RFC-061). This cell asks each of those cells
    /// which facts its records require of it ([`SphereCell::required_of`]),
    /// and takes off what its own chronicle holds: a request lapses when the
    /// record it rests on is revoked, and is done once this cell recorded the
    /// fact for it.
    ///
    /// # Errors
    ///
    /// When a cell of `sphere` cannot say what its records require.
    pub fn requests_due(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
    ) -> Result<Vec<Request>> {
        let mut due = Vec::new();
        for other in sphere
            .iter()
            .copied()
            .filter(|c| c.recording_actor() != self.recording_actor())
        {
            let from = other.recording_actor();
            let beside: Vec<&dyn SphereCell> = sphere
                .iter()
                .copied()
                .filter(|c| c.recording_actor() != from)
                .filter(|c| c.recording_actor() != self.recording_actor())
                .collect();
            for Required { mut pending, after } in other.required_of(service, self, &beside)? {
                if self
                    .received_for(&pending.fact, from, &pending.refers_to)
                    .is_some()
                {
                    continue;
                }
                if let Some(after) = after {
                    match self.received_for(&after, from, &pending.refers_to) {
                        Some(earlier) => pending.since = pending.since.max(earlier.recorded_on),
                        None => continue,
                    }
                }
                due.push(Request {
                    from: from.to_string(),
                    pending,
                });
            }
        }
        Ok(due)
    }

    /// Record, on `on`, the fact another cell requests ([`Cell::requests_due`]),
    /// with the values it derives from that cell's record and `supplied`
    /// beside them, such as the date of the examination. The executogram
    /// holds the record of the other cell it answers (`received`), and refers
    /// to nothing in this chronicle. The requesting cell finds it there.
    ///
    /// # Errors
    ///
    /// Refused when this cell recorded the fact for that record already, so
    /// that a request is answered once, when the record does not (or no
    /// longer) request it of this cell, and on a day before the fact is
    /// required ([`PendingFact::since`]). Refused too for what
    /// [`Cell::record_pending_fact`] refuses in `supplied`, and what
    /// [`Cell::record_executogram`] refuses.
    pub fn record_requested_fact(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        request: &Request,
        supplied: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        let (fact, record) = (&request.pending.fact, &request.pending.refers_to);
        if let Some(done) = self.received_for(fact, &request.from, record) {
            return Err(refused(format!(
                "{fact} for '{record}' of '{}' is recorded already, as '{}'",
                request.from, done.id
            )));
        }
        let due = self
            .requests_due(service, sphere)?
            .into_iter()
            .find(|r| {
                r.from == request.from && &r.pending.fact == fact && &r.pending.refers_to == record
            })
            .ok_or_else(|| {
                refused(format!(
                    "'{record}' of '{}' does not request {fact} of '{}'",
                    request.from,
                    self.recording_actor()
                ))
            })?;
        let received = Received {
            from: due.from,
            id: due.pending.refers_to.clone(),
            announced: None,
        };
        self.record_fact_of(service, sphere, &due.pending, supplied, Some(received), on)
    }

    /// Record the pending fact `pending` on `on`, with its values, referring
    /// to the record the hook fired on. Who calls this did the work the fact
    /// stands for, and it succeeded: a person at a button, or a system
    /// ([`Cell::record_system_facts`]). `supplied` gives what the pending fact
    /// cannot derive, such as the number the printer gave the job; a field it
    /// derives is not supplied.
    ///
    /// # Errors
    ///
    /// Refused when the fact is not pending (anymore): it already refers to
    /// the record, so it is recorded once, or the record does not require it.
    /// Refused when another authority establishes the fact: the cell waits
    /// for it, and that authority's cell records it
    /// ([`Cell::record_requested_fact`]). Refused on a day before the fact
    /// is required ([`PendingFact::since`]). Refused too when `supplied`
    /// holds a field the pending fact derives, and whatever
    /// [`Cell::record_executogram_referring`] refuses.
    pub fn record_pending_fact(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        pending: &PendingFact,
        supplied: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        if let Some(done) = self.referring_to(&pending.fact, &pending.refers_to) {
            return Err(refused(format!(
                "{} for '{}' is recorded already, as '{}'",
                pending.fact, pending.refers_to, done.id
            )));
        }
        let required = self
            .pending_facts(service, sphere)?
            .into_iter()
            .find(|p| p.fact == pending.fact && p.refers_to == pending.refers_to)
            .ok_or_else(|| {
                refused(format!(
                    "'{}' does not require {}",
                    pending.refers_to, pending.fact
                ))
            })?;
        if let RecordedBy::Elsewhere(awaited) = &required.recorded_by {
            return Err(refused(format!(
                "{} is established by {}; '{}' waits for it",
                required.fact,
                awaited.authority,
                self.recording_actor()
            )));
        }
        self.record_fact_of(service, sphere, &required, supplied, None, on)
    }

    /// Record the fact `pending`, which is required, with `supplied` beside
    /// what it derives: referring to its record in this chronicle, or, with
    /// `received`, holding the record of another cell it answers.
    fn record_fact_of(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        pending: &PendingFact,
        supplied: &Map<String, Value>,
        received: Option<Received>,
        on: NaiveDate,
    ) -> Result<Gram> {
        if on < pending.since {
            return Err(refused(format!(
                "{} for '{}' cannot be recorded on {on}, before it is required ({})",
                pending.fact, pending.refers_to, pending.since
            )));
        }
        if let Some(name) = supplied.keys().find(|k| pending.fields.contains_key(*k)) {
            return Err(refused(format!(
                "'{name}' of {} comes from the record it refers to; it is not supplied",
                pending.fact
            )));
        }
        let mut fields = pending.fields.clone();
        fields.extend(supplied.iter().map(|(k, v)| (k.clone(), v.clone())));
        match received {
            Some(received) => {
                self.record_received_fact(service, sphere, &pending.fact, &fields, received, on)
            }
            None => self.record_fact_referring(
                service,
                sphere,
                &pending.fact,
                &fields,
                Some(&pending.refers_to),
                on,
            ),
        }
    }

    /// Record on `on`, through `system`, every pending fact the cell gives
    /// to a system (`executors`) and that is required by `on`
    /// ([`PendingFact::since`]); a fact not yet required is not given to the
    /// system. Work that succeeds gets its fact; work that fails leaves the
    /// fact pending and is reported.
    ///
    /// # Errors
    ///
    /// When the pending facts cannot be derived.
    pub fn record_system_facts(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        system: &mut dyn System,
        on: NaiveDate,
    ) -> Result<SystemRun> {
        let mut run = SystemRun::default();
        let pending: Vec<PendingFact> = self
            .pending_facts(service, sphere)?
            .into_iter()
            .filter(|p| p.recorded_by == RecordedBy::Here(Executor::System) && p.since <= on)
            .collect();
        // Each fact was just derived as pending, and none is derived again
        // after one is recorded. A fact whose requirement has `effects`
        // could revoke the record another pending fact rests on; that work is
        // still done in this run (RFC-060, tradeoffs).
        // A fact the cell cannot record stays pending and the run goes on:
        // the system succeeded, and the other facts are still required.
        for fact in pending {
            match system.do_work(&fact) {
                Ok(supplied) => {
                    match self.record_fact_of(service, sphere, &fact, &supplied, None, on) {
                        Ok(gram) => run.recorded.push(gram),
                        Err(e) => run.unrecorded.push((fact, supplied, e.to_string())),
                    }
                }
                Err(why) => run.failed.push((fact, why)),
            }
        }
        Ok(run)
    }

    /// The day `fact` is recorded for `record` of this cell, if it is: by this
    /// cell, referring to it, or by another cell of `sphere`, which says so
    /// when asked ([`SphereCell::fact_recorded_on`]). Only a cell the fact
    /// names as competent records it so ([`Cell::record_requested_fact`]),
    /// and the answer does not depend on which cell that is, so it holds also
    /// when the sphere changes. The cell `skip` is not asked.
    ///
    /// # Errors
    ///
    /// When a cell of `sphere` cannot be asked.
    fn recorded_for(
        &self,
        sphere: &[&dyn SphereCell],
        fact: &str,
        record: &str,
        skip: Option<&str>,
    ) -> Result<Option<NaiveDate>> {
        if let Some(here) = self.referring_to(fact, record) {
            return Ok(Some(here.recorded_on));
        }
        for cell in sphere
            .iter()
            .filter(|c| c.recording_actor() != self.recording_actor())
            .filter(|c| Some(c.recording_actor()) != skip)
        {
            if let Some(day) = cell.fact_recorded_on(fact, self.recording_actor(), record)? {
                return Ok(Some(day));
            }
        }
        Ok(None)
    }

    /// The executogram of `fact` that refers to `record`, if any: the fact
    /// recorded for that record of this chronicle.
    fn referring_to(&self, fact: &str, record: &str) -> Option<&Gram> {
        self.executogram_of(fact, |g| g.refers_to.as_deref() == Some(record))
    }

    /// The executogram of `fact` that this cell recorded for `record` of the
    /// cell `from` (`received`), if any.
    pub(crate) fn received_for(&self, fact: &str, from: &str, record: &str) -> Option<&Gram> {
        self.executogram_of(fact, |g| {
            // A receipt of a copy refers to a decision of this cell; an
            // answer to a request refers to nothing here.
            g.refers_to.is_none()
                && g.received
                    .as_ref()
                    .is_some_and(|r| r.from == from && r.id == record)
        })
    }

    /// The first executogram of `fact` (`<regulation>#<article>#<fact>`) in
    /// this chronicle for which `about` holds.
    fn executogram_of(&self, fact: &str, about: impl Fn(&Gram) -> bool) -> Option<&Gram> {
        let (basis, name) = fact.rsplit_once('#')?;
        self.grams().iter().find(|g| {
            g.is_fact() && g.basis == basis && g.fact.as_deref() == Some(name) && about(g)
        })
    }

    /// The hooks that fired on `gram`, an application or a decision of this
    /// chronicle, with what the record gives them. `None` for a record of
    /// neither kind, or one on which no hook that requires a fact `when`
    /// fired.
    fn fired_on<'g>(
        &'g self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        gram: &'g Gram,
    ) -> Result<Option<Fired<'g>>> {
        let (law_id, article) = gram.basis.split_once('#').ok_or_else(|| {
            setup(format!(
                "chronolexogram '{}' has no basis '<regulation>#<article>'",
                gram.id
            ))
        })?;
        let date = gram.recorded_on.to_string();
        let submission = service
            .submission(law_id, article, &date)?
            .filter(|s| same_kind(&s.kind, &gram.kind));
        let Some(submission) = submission else {
            return self.fired_on_decision(service, gram, law_id, article);
        };
        let hooks = hooks_with_required_facts(
            service,
            gram.recorded_on,
            submission
                .articles
                .iter()
                .filter(|a| a.hook_point.is_some())
                .map(|a| (a.law_id.as_str(), a.article_number.as_str())),
        );
        if hooks.is_empty() {
            return Ok(None);
        }
        let dates = match &submission.stage {
            Some(stage) => shape::stage_dates(service, law_id, article, stage, gram.recorded_on)?,
            None => Vec::new(),
        };
        let outputs = self.submission_outputs(service, sphere, &gram.id)?;
        Ok(Some(Fired {
            gram,
            hooks,
            outputs,
            dates,
            taken_on: None,
        }))
    }

    /// The hooks that require a fact `when` on `gram`, a decision of article
    /// `article` of `law_id`, with what the decision gives them.
    fn fired_on_decision<'g>(
        &'g self,
        service: &LawExecutionService,
        gram: &'g Gram,
        law_id: &str,
        article: &str,
    ) -> Result<Option<Fired<'g>>> {
        let on = gram.recorded_on;
        let decides = shape::decision_kind_on(service, law_id, article, on)?
            .is_some_and(|character| same_kind(&character, &gram.kind));
        if !decides {
            return Ok(None);
        }
        // The stages of a decision, their hooks and the dates they require
        // are the same whether an application asked for it or not; only
        // where its fields come from differs. So the shape of a decision
        // taken ex officio serves both, also for an article no application
        // asks for.
        let shape = decision::derive_ex_officio(service, law_id, article, on)?;
        let hooks = hooks_with_required_facts(
            service,
            on,
            shape
                .stages
                .iter()
                .flat_map(|s| &s.articles)
                .filter(|a| a.hook_point.is_some())
                .map(|a| (a.law_id.as_str(), a.article_number.as_str())),
        );
        if hooks.is_empty() {
            return Ok(None);
        }
        let dates = shape
            .stages
            .iter()
            .flat_map(|s| &s.requires)
            .map(|r| r.name.clone())
            .collect();
        let taken_on = gram
            .refers_to
            .as_deref()
            .and_then(|id| self.grams().iter().find(|g| g.id == id));
        Ok(Some(Fired {
            gram,
            hooks,
            outputs: gram.outputs.clone(),
            dates,
            taken_on,
        }))
    }
}

/// The entries of `article` of `law_id` that require a fact `when` an
/// output is true (schema v0.8.26), each with that fact as
/// `<regulation>#<article>#<fact>`.
fn required_when<'a>(
    article: &'a Article,
    law_id: &'a str,
) -> impl Iterator<Item = (&'a ArticleFact, String)> {
    article
        .get_facts()
        .iter()
        .filter(|r| r.when.is_some())
        .filter_map(move |r| Some((r, r.fact_reference(law_id, &article.number)?)))
}

/// The fact `after` names (schema v0.8.27, RFC-061): the entry of `article`
/// of `law_id` whose `fact` it is, as `<regulation>#<article>#<fact>`.
///
/// # Errors
///
/// When the article requires no such fact; the loader refuses that.
fn earlier_fact(article: &Article, law_id: &str, after: &str) -> Result<String> {
    article
        .get_facts()
        .iter()
        .find(|r| r.fact.as_deref() == Some(after))
        .and_then(|r| r.fact_reference(law_id, &article.number))
        .ok_or_else(|| {
            setup(format!(
                "{law_id}#{}: a fact is required after '{after}', which the article does not \
                 require",
                article.number
            ))
        })
}

/// The hook articles among `hooks`, `(law_id, article)`, that require a fact
/// `when` on `on`, each once: an article that fires at two stages of the
/// record still requires its fact once.
fn hooks_with_required_facts<'a>(
    service: &LawExecutionService,
    on: NaiveDate,
    hooks: impl Iterator<Item = (&'a str, &'a str)>,
) -> Vec<(String, String)> {
    hooks
        .filter(|(law, number)| {
            shape::article_on(service, law, number, on)
                .is_some_and(|a| required_when(a, law).next().is_some())
        })
        .map(|(law, number)| (law.to_string(), number.to_string()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The values of the fact `fact` pending on the record of `fired`: per
/// field of the fact, by name, an output the record gave, else a field it
/// holds, else, for a date, the day of the record where the field is its
/// moment or a date its stages require. A field none of these has stays
/// out; recording the fact then refuses one that cannot be absent.
fn pending_fields(
    service: &LawExecutionService,
    fact: &str,
    fired: &Fired<'_>,
) -> Result<Map<String, Value>> {
    let gram = fired.gram;
    let day = Value::String(gram.recorded_on.to_string());
    // The names the day of the record fills: the dates its stages require
    // (a stage requires only a date the cell fills) and its moment.
    let moment = gram.moment.as_ref().and_then(|m| m.parameter.as_ref());
    let days: Vec<&String> = fired.dates.iter().chain(moment).collect();
    let mut values = Map::new();
    for field in shape::fact_fields(service, fact, gram.recorded_on, None)? {
        let is_day = days.contains(&&field.name);
        let value = fired
            .outputs
            .get(&field.name)
            .or_else(|| gram.fields.get(&field.name))
            .or_else(|| fired.taken_on.and_then(|t| t.fields.get(&field.name)))
            .cloned()
            .or_else(|| is_day.then(|| day.clone()));
        if let Some(value) = value {
            values.insert(field.name, value);
        }
    }
    Ok(values)
}
