//! A cell: it keeps a chronicle and records submissions and the decisions
//! on them in it.
//!
//! A submission may refer to a decision in the chronicle (`refers_to`). A
//! field of type `decision` then holds that decision, and a field that the
//! decision holds by name comes from it too (RFC-045 §6). The chronolexogram
//! keeps a decision by its id; the engine gets its decision value
//! `{basis, taken_on, fields, findings, outputs}`, where `taken_on`
//! is the article of the submission it was taken on. A decision output of
//! the deciding article is a decision the cell records as well, in the same
//! append. The cell knows no article that does this; the law names it with
//! the type.

use regelrecht_law_model::{same_kind, short_kind};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use chrono::NaiveDate;
use regelrecht_engine::{
    ArticleResult, Authority, Call, ChronicleRecord, FilledBy, LawExecutionService,
    OpenTermAnswerer, OutputProvenance, ParameterType, RegulationRead, RegulatoryLayer, Value,
    authorities,
};
use serde_json::Map;

use crate::chronicle::{
    Afschrift, Chronicle, EXECUTOGRAM, Gram, GramMoment, Received, ReceivedDecision,
};
use crate::decision::{self, Announcement, DecisionShape, Source, finding_field};
use crate::error::{Result, Weigeringsoort, geweigerd, refused, setup};
use crate::files::{Disk, Files};
use crate::identity;
use crate::pending::Executor;
use crate::reading::{AnswerParameter, Asked, GivenAnswer, Reader};
use crate::shape::{self, Field, Shape};
use crate::sources::{Citing, read_as_cited};
use crate::sphere::{ReadUpTo, Required, SphereCell};
use crate::versions::{self, LawSince};
use regelrecht_law_model::stored;

/// A cell. It holds who it is, its catalogue of answers and its chronicle,
/// not the law: every call that needs the law gets the service that
/// executes it, and the reductions the catalogue names are rulework in that
/// service (RFC-048).
///
/// A cell is opened with its directory, which holds `cel.yaml` and its own
/// reductions (`reductions`, [`crate::identity`]). The cell reads which
/// reductions it keeps from there; the service loads them.
#[derive(Debug)]
pub struct Cell {
    recording_actor: String,
    /// Who the cell is (`cel.yaml`, RFC-046).
    authority: Authority,
    /// Per answer the cell gives, the `$id` of its reduction (`cel.yaml`,
    /// `answers`, RFC-048).
    answers: BTreeMap<String, String>,
    /// The `$id`s of the reductions the cell keeps (`reductions`).
    reductions: BTreeSet<String>,
    /// Per required fact that the cell carries out, who does it (`cel.yaml`,
    /// `executors`, RFC-060).
    executors: BTreeMap<String, Executor>,
    chronicle: Chronicle,
}

/// What a decision is taken on: an application of this chronicle (with
/// `after` when it is taken again), or nothing (ex officio), about the
/// record `refers_to` names if any.
enum Taken<'a> {
    On {
        application: &'a str,
        after: Option<&'a str>,
    },
    ExOfficio {
        refers_to: Option<&'a str>,
    },
}

/// The decision a submission refers to: one in the cell's own chronicle, by
/// its id, or one of another cell, by the copy that cell made of it
/// ([`Cell::afschrift`], RFC-053).
#[derive(Debug, Clone, Copy)]
pub enum Reference<'a> {
    Local(&'a str),
    Received(&'a Afschrift),
}

impl Cell {
    /// The cell of `recording_actor`, with its chronicle in the JSON Lines file
    /// at `path` and its identity and catalogue in its directory `cell_dir`
    /// (`cel.yaml`) and its reductions (`reductions`). A `cell_dir` that is no
    /// directory, or that is the directory of the reductions of no cell
    /// ([`identity::REDUCTIONS`] beside the cells), is an error, and so is an
    /// answer of a reduction the cell does not keep ([`identity::read`]). A
    /// chronolexogram in the chronicle recorded by another actor is an error,
    /// and so is an executogram that refers to a chronolexogram or holds
    /// outputs (RFC-051).
    pub fn open(
        recording_actor: impl Into<String>,
        path: impl AsRef<Path>,
        cell_dir: impl AsRef<Path>,
    ) -> Result<Self> {
        Self::with_chronicle(
            &Disk,
            recording_actor.into(),
            cell_dir.as_ref(),
            Chronicle::open(path)?,
        )
    }

    /// The cell of `recording_actor`, with an empty chronicle in memory and
    /// its identity read from its directory `cell_dir`, as [`Cell::open`]
    /// reads it.
    pub fn in_memory(
        recording_actor: impl Into<String>,
        cell_dir: impl AsRef<Path>,
    ) -> Result<Self> {
        Self::in_memory_from(&Disk, recording_actor, cell_dir)
    }

    /// [`Cell::in_memory`], with the cell directory read through `files`,
    /// such as a [`crate::Bundle`] a browser holds.
    pub fn in_memory_from(
        files: &dyn Files,
        recording_actor: impl Into<String>,
        cell_dir: impl AsRef<Path>,
    ) -> Result<Self> {
        Self::with_chronicle(
            files,
            recording_actor.into(),
            cell_dir.as_ref(),
            Chronicle::in_memory(),
        )
    }

    /// The cell as [`Cell::in_memory_from`] opens it, with `grams` in its
    /// chronicle in memory: a chronicle kept elsewhere and read back, such
    /// as a browser keeps it across a reload. The chronolexograms are
    /// checked as [`Cell::open`] checks the lines of its file.
    pub fn restore(
        files: &dyn Files,
        recording_actor: impl Into<String>,
        cell_dir: impl AsRef<Path>,
        grams: Vec<Gram>,
    ) -> Result<Self> {
        Self::with_chronicle(
            files,
            recording_actor.into(),
            cell_dir.as_ref(),
            Chronicle::in_memory_with(grams)?,
        )
    }

    /// The cell with `chronicle` and its identity read from `cell_dir`
    /// through `files`, after the checks of [`Cell::open`] on the directory
    /// and the chronicle.
    fn with_chronicle(
        files: &dyn Files,
        recording_actor: String,
        cell_dir: &Path,
        chronicle: Chronicle,
    ) -> Result<Self> {
        if !files.is_dir(cell_dir) {
            return Err(setup(format!(
                "{}: no directory of the cell of '{recording_actor}'",
                cell_dir.display()
            )));
        }
        if identity::is_shared_reductions(cell_dir) {
            return Err(setup(format!(
                "{}: no cell; this directory holds the reductions of no cell, which every cell \
                 applies to its own chronicle",
                cell_dir.display()
            )));
        }
        let identity::Identity {
            authority,
            answers,
            reductions,
            executors,
        } = identity::read(files, cell_dir)?;
        if let Some(g) = chronicle
            .grams()
            .iter()
            .find(|g| g.recording_actor != recording_actor)
        {
            return Err(setup(format!(
                "chronolexogram '{}' in the chronicle of '{recording_actor}' was recorded by '{}'",
                g.id, g.recording_actor
            )));
        }
        for (position, gram) in chronicle.grams().iter().enumerate() {
            check_executogram(gram, &recording_actor)?;
            refuse_decision_recorded_in_turn(gram, chronicle.grams(), &recording_actor)?;
            let before = &chronicle.grams()[..position];
            refuse_request_answered_twice(gram, before, &recording_actor)?;
            // A fact that refers to a record without having received a copy
            // (schema v0.8.15) refers to one before it.
            if let (true, None, Some(on)) = (
                gram.is_fact(),
                gram.received.as_ref(),
                gram.refers_to.as_deref(),
            ) && !before.iter().any(|g| g.id == on)
            {
                return Err(setup(format!(
                    "executogram '{}' in the chronicle of '{recording_actor}' refers to \
                         '{on}', which is not a chronolexogram before it",
                    gram.id
                )));
            }
            // A decision taken again names a chronolexogram before it that
            // refers to the last decision on the same submission.
            if let Some(after) = gram.after.as_deref() {
                let last = gram
                    .refers_to
                    .as_deref()
                    .and_then(|on| decisions_on(before, on).last().copied());
                let later = before.iter().find(|g| g.id == after);
                let follows = later.zip(last).is_some_and(|(later, last)| {
                    later.refers_to.as_deref() == Some(last.id.as_str())
                });
                if !follows {
                    return Err(setup(format!(
                        "chronolexogram '{}' in the chronicle of '{recording_actor}' is taken \
                         after '{after}', which is not before it or does not refer to the last \
                         decision on its submission",
                        gram.id
                    )));
                }
            }
            // The receipt of a copy refers to a chronolexogram before it that
            // is no executogram. Whether that is a decision needs the law,
            // which `Cell::record_receipt` has and opening does not.
            if let (Some(_), Some(on)) = (gram.received.as_ref(), gram.refers_to.as_deref())
                && !before.iter().any(|g| g.id == on && !g.is_fact())
            {
                return Err(setup(format!(
                    "the receipt '{}' in the chronicle of '{recording_actor}' refers to \
                         '{on}', which is not a chronolexogram before it or is an executogram",
                    gram.id
                )));
            }
        }
        Ok(Self {
            recording_actor,
            authority,
            answers,
            reductions,
            executors,
            chronicle,
        })
    }

    /// Who carries out the required fact `fact`
    /// (`<regulation>#<article>#<fact>`) when it is open (`cel.yaml`,
    /// `executors`, RFC-060): a person where the cell names no one.
    pub fn executor(&self, fact: &str) -> Executor {
        self.executors.get(fact).copied().unwrap_or_default()
    }

    /// The cell as the engine's answerer for a decision that reads `grams`
    /// ([`Reader`]), explaining the term `explain` if one is given.
    fn reader<'c>(&'c self, grams: Vec<Gram>, explain: Option<&'c str>) -> Reader<'c> {
        Reader::new(
            &self.recording_actor,
            &self.authority,
            &self.answers,
            &self.reductions,
            grams,
            explain,
        )
    }

    /// The answers the cell gives: per answer the `$id` of the reduction
    /// whose output it is (`cel.yaml`, `answers`, RFC-048).
    pub fn answers(&self) -> &BTreeMap<String, String> {
        &self.answers
    }

    /// The `$id`s of the reductions the cell keeps (`reductions`).
    pub fn reductions(&self) -> &BTreeSet<String> {
        &self.reductions
    }

    pub fn recording_actor(&self) -> &str {
        &self.recording_actor
    }

    /// Who the cell is, from its `cel.yaml` (RFC-046).
    pub fn authority(&self) -> &Authority {
        &self.authority
    }

    /// The cell as it answers from its chronicle read up to `upto`
    /// ([`SphereCell::known`]): a day reads up to the last sequence number
    /// recorded on or before it.
    fn reader_up_to(&self, upto: ReadUpTo) -> Reader<'_> {
        let sequence = match upto {
            ReadUpTo::Day(on) => self.chronicle.last_on(on),
            ReadUpTo::Sequence(sequence) => sequence,
        };
        self.reader(self.chronicle.up_to(sequence).to_vec(), None)
    }

    pub fn grams(&self) -> &[Gram] {
        self.chronicle.grams()
    }

    /// The decisions of this cell that rest on what the cell `cell`
    /// recorded up to and including `sequence` ([`Chronicle::citing`]).
    pub fn citing<'g, 'c>(
        &'g self,
        cell: &'c str,
        sequence: u64,
    ) -> impl Iterator<Item = &'g Gram> + use<'g, 'c> {
        self.chronicle.citing(cell, sequence)
    }

    /// A copy of this cell with its chronicle in memory, to try a decision
    /// on: what is recorded in the copy is not kept in this cell or its file.
    pub fn sandbox(&self) -> Self {
        Self {
            recording_actor: self.recording_actor.clone(),
            authority: self.authority.clone(),
            answers: self.answers.clone(),
            reductions: self.reductions.clone(),
            executors: self.executors.clone(),
            chronicle: self.chronicle.in_memory_copy(),
        }
    }

    /// Record the submission that article `article` of `law_id` establishes,
    /// received on `on`, with the values the applicant and the intake channel
    /// supplied in `supplied`, referring to the decision `reference` if it is
    /// given: one in this chronicle, or the copy of a decision of another
    /// cell (RFC-053).
    ///
    /// The cell refuses a field the law does not ask, the moment that counts
    /// (the cell fills it), and a value of the wrong type. A field may be
    /// left out. It takes `on` as the moment, passes it to the engine,
    /// executes the article (so the hooks on the submission run) and
    /// appends one chronolexogram.
    ///
    /// What the cell takes from the decision it refers to ([`Cell::referred`]):
    /// the field of type `decision`, of which a submission has at most one,
    /// and, below schema v0.10.0, every other field that decision holds by
    /// name. On v0.10.0 a hook on the submission reads those as
    /// `$act.refers_to.<name>` instead (RFC-062). The submitter supplies
    /// neither. Without a reference, a `decision` field is left
    /// out. The cell refuses a reference to what is no decision in its
    /// chronicle.
    ///
    /// A copy of a decision of another cell fills the `decision` field with
    /// the copy's decision value itself, not an id: this cell cannot replay
    /// that decision, and keeps what it received. The other fields come from
    /// the copied chronolexogram by name, as from a decision of its own. The
    /// chronolexogram holds `received` instead of `refers_to`. The cell
    /// refuses a copy of its own decision, and a copy of what is no decision.
    #[allow(clippy::too_many_arguments)]
    pub fn record_submission(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        law_id: &str,
        article: &str,
        reference: Option<Reference<'_>>,
        supplied: &Map<String, serde_json::Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        let shape = shape::derive(service, law_id, article, on)?;
        let (filled, from_referred) = self.referred(service, &shape, reference, on)?;
        check_supplied(&shape, supplied, &from_referred)?;
        self.record(service, sphere, &shape, supplied, filled, on)
    }

    /// What a submission of `shape` takes from the decision `refers_to`:
    /// its field of type `decision`, which holds that decision's id, and
    /// every other field that decision holds by name or, where an override
    /// voided it, gives (such as the end of a period that a hook on the
    /// decision computes). Returns what the cell fills, and the names the
    /// submitter may not supply: these, and the `decision` field also without
    /// `refers_to`. A submission without a `decision` field takes nothing
    /// over: it refers to the decision but holds its own values.
    fn referred(
        &self,
        service: &LawExecutionService,
        shape: &Shape,
        reference: Option<Reference<'_>>,
        on: NaiveDate,
    ) -> Result<(Filled, Vec<String>)> {
        let decisions: Vec<String> = shape
            .fields
            .iter()
            .filter(|f| f.type_ == ParameterType::Decision)
            .map(|f| f.name.clone())
            .collect();
        if decisions.len() > 1 {
            return Err(setup(format!(
                "the {} of {} holds {} decisions ({}); the cell fills one, from the \
                 chronolexogram it refers to",
                shape.kind,
                shape.basis(),
                decisions.len(),
                decisions.join(", ")
            )));
        }
        let (referred, mut filled, announced) = match reference {
            None => return Ok((Filled::default(), decisions)),
            // A record without a field of type `decision`, such as the
            // withdrawal of an application, may refer to any record of the
            // chronicle: the regelwerk says what the reference means
            // (RFC-062).
            Some(Reference::Local(id)) if decisions.is_empty() => {
                if !self.grams().iter().any(|g| g.id == id) {
                    return Err(refused(format!(
                        "there is no chronolexogram '{id}' in the chronicle of '{}'",
                        self.recording_actor
                    )));
                }
                let filled = Filled {
                    refers_to: Some(id.to_string()),
                    referred: self.concerned(service, Some(id))?,
                    ..Filled::default()
                };
                return Ok((filled, Vec::new()));
            }
            Some(Reference::Local(id)) => {
                let referred = self.decision_gram(service, id)?;
                let mut filled = Filled {
                    refers_to: Some(id.to_string()),
                    ..Filled::default()
                };
                if let Some(name) = decisions.first() {
                    filled
                        .fields
                        .insert(name.clone(), serde_json::Value::String(id.to_string()));
                }
                (referred, filled, self.announcement_of(service, id)?)
            }
            // The cell keeps a copy of another cell's decision only as the
            // value of a field of type `decision`, so only such a record can
            // read it again as the record it refers to ([`received_referred`]).
            // Below schema v0.10.0 no hook reads that record (`$act`), and
            // such a submission keeps referring to the copy without reading it.
            Some(Reference::Received(copy))
                if decisions.is_empty() && reads_referred(service, shape, on) =>
            {
                return Err(refused(format!(
                    "the {} of {} holds no field of type decision, so it cannot refer to the \
                     copy of '{}' of '{}'",
                    shape.kind,
                    shape.basis(),
                    copy.gram.id,
                    copy.from
                )));
            }
            Some(Reference::Received(copy)) => {
                let referred = self.received_decision(service, copy)?;
                let mut filled = Filled {
                    received: Some(Received {
                        from: copy.from.clone(),
                        id: referred.id.clone(),
                        announced: copy.announcement.as_ref().map(announcement_held),
                        decision: Some(ReceivedDecision {
                            kind: referred.kind.clone(),
                            recorded_on: referred.recorded_on,
                        }),
                    }),
                    ..Filled::default()
                };
                if let Some(name) = decisions.first() {
                    filled.fields.insert(name.clone(), copy.value.clone());
                }
                (referred, filled, copy.announcement.as_ref())
            }
        };
        // Only a submission that holds the decision it refers to as a field
        // of type `decision`, such as an objection that contests it, takes
        // over what that decision holds. Another submission that refers to a
        // decision, such as an application for a duplicate of what the
        // decision granted, is about it but is no part of it: it holds its
        // own values under its own day.
        // A copy of another cell's decision is read from the decision value
        // it keeps, as when the submission is computed again, so both read
        // the same.
        filled.referred = match &filled.received {
            Some(received) => received_referred(service, shape, &filled.fields, received)?,
            None => Some(held_in(service, self.grams(), referred)?),
        };
        if decisions.is_empty() {
            return Ok((filled, Vec::new()));
        }
        // From schema v0.10.0 a hook on the submission reads what the
        // decision and its announcement hold as `$act.refers_to` (RFC-062),
        // so the cell couples no other field to them by name.
        if reads_referred(service, shape, on) {
            return Ok((filled, decisions));
        }
        let from_referred =
            couple_by_name(service, shape, referred, announced, &decisions, &mut filled)?;
        Ok((filled, from_referred))
    }

    /// The announcement of the decision `id` in this chronicle that counts
    /// ([`Cell::announce`], which records one per decision while one
    /// counts): a record of a kind other than the decision's that refers to
    /// it and that the decision's article recorded, the act of a later stage
    /// of its procedure.
    fn announcement_of(&self, service: &LawExecutionService, id: &str) -> Result<Option<&Gram>> {
        announcement_in(service, self.grams(), id)
    }

    /// The decision `id` in this chronicle: a chronolexogram on a submission
    /// whose article, in the law in force on the day it was recorded, takes
    /// a decision of its kind.
    fn decision_gram(&self, service: &LawExecutionService, id: &str) -> Result<&Gram> {
        let gram = self.grams().iter().find(|g| g.id == id).ok_or_else(|| {
            refused(format!(
                "there is no chronolexogram '{id}' in the chronicle of '{}'",
                self.recording_actor
            ))
        })?;
        check_decision(service, gram)?;
        Ok(gram)
    }

    /// The decision a copy of another cell is of ([`Reference::Received`]):
    /// a decision as the law in force on its day takes it, made by the cell
    /// that recorded it, and not one of this cell.
    fn received_decision<'c>(
        &self,
        service: &LawExecutionService,
        copy: &'c Afschrift,
    ) -> Result<&'c Gram> {
        let gram = &copy.gram;
        if copy.from == self.recording_actor || gram.recording_actor != copy.from {
            return Err(refused(format!(
                "the copy of '{}' is made by '{}' of a chronolexogram recorded by '{}'; the cell \
                 of '{}' takes a copy of a decision that another cell recorded and copied",
                gram.id, copy.from, gram.recording_actor, self.recording_actor
            )));
        }
        check_decision(service, gram)?;
        let basis = copy.value.get("basis").and_then(serde_json::Value::as_str);
        if basis != Some(gram.basis.as_str()) {
            return Err(refused(format!(
                "the copy of '{}' holds a decision value under {basis:?}, not under {}",
                gram.id, gram.basis
            )));
        }
        Ok(gram)
    }

    /// Record a submission of `shape` on `on`: `supplied` from the
    /// submitter, already checked, and `filled` from the cell.
    fn record(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        shape: &Shape,
        supplied: &Map<String, serde_json::Value>,
        filled: Filled,
        on: NaiveDate,
    ) -> Result<Gram> {
        // A field the application leaves out and that can be absent is absent:
        // the application is what the applicant sent (RFC-036), and the
        // chronolexogram says so with `null`. One that cannot be absent stays
        // unknown to the engine, and the chronolexogram names it as missing: an
        // incomplete application is still an application (Awb 4:5).
        let mut fields = BTreeMap::new();
        let mut missing = Vec::new();
        for field in &shape.fields {
            let value = match filled.fields.get(&field.name).or(supplied.get(&field.name)) {
                Some(value) => value.clone(),
                None if field.nullable => serde_json::Value::Null,
                None => {
                    missing.push(field.name.clone());
                    continue;
                }
            };
            fields.insert(field.name.clone(), value);
        }
        // The date of the act is a field of the act: the cell records it,
        // so a decision on the application reads it there (RFC-062). The day
        // of recording, unless the submitter gave an earlier one.
        let mut supplied_dates = Vec::new();
        for name in &shape.dated {
            let (value, given) = act_date(name, &shape.basis(), supplied.get(name), on)?;
            if given {
                supplied_dates.push(name.clone());
            }
            fields.insert(name.clone(), value);
        }
        let moment = shape.moment.as_ref().map(|m| GramMoment {
            parameter: m.parameter.clone(),
            on,
            declared_by: m.declared_by.clone(),
        });

        // The article runs, with the hooks on the submission, so that a
        // submission the law cannot take is not recorded. What it gives is
        // not kept: it follows from the fields and the law of the day, and
        // the cell computes it again when asked ([`Cell::submission_outputs`]).
        let mut law_versions = Vec::new();
        self.given(
            service,
            sphere,
            shape,
            &fields,
            moment.as_ref(),
            filled.referred.as_ref(),
            on,
            self.grams().to_vec(),
            &mut law_versions,
        )?;

        let gram = Gram {
            id: uuid::Uuid::now_v7().to_string(),
            kind: shape.kind.clone(),
            basis: shape.basis(),
            fact: None,
            refers_to: filled.refers_to,
            received: filled.received,
            after: None,
            recording_actor: self.recording_actor.clone(),
            sequence: 0,
            recorded_at: None,
            sources: Vec::new(),
            recorded_on: on,
            moment,
            fields,
            missing,
            outputs: BTreeMap::new(),
            law_versions,
            supplied_dates,
        };
        Ok(self.chronicle.append(gram)?.clone())
    }

    /// What the article that establishes a submission of `shape` gives on
    /// `fields`, with the moment `moment`, in the law in force on `on`: its
    /// own outputs and those of the hooks on the submission, such as the
    /// last day of the decision period (Awb 4:13). Adds the regulation
    /// versions it ran to `law_versions`.
    ///
    /// The cells answer the engine as they did when the submission came in
    /// (RFC-048): this cell from `own`, its chronicle up to the submission,
    /// and every other cell of `sphere` from what it recorded up to and
    /// including `on` ([`SphereCell::known`]). A record made on a later day does
    /// not change what the submission gives. A record that another cell makes
    /// later on the same day does change it when the submission is asked
    /// again by day. Each answer says up to which sequence number it read,
    /// but the submission does not keep those numbers yet.
    #[allow(clippy::too_many_arguments)]
    fn given(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        shape: &Shape,
        fields: &BTreeMap<String, serde_json::Value>,
        moment: Option<&GramMoment>,
        referred: Option<&Referred>,
        on: NaiveDate,
        own: Vec<Gram>,
        law_versions: &mut Vec<RegulationRead>,
    ) -> Result<BTreeMap<String, serde_json::Value>> {
        let law_id = shape.law_id.as_str();
        let article = shape.article.as_str();
        // An act of schema v0.10.0 that lists no outputs and is performed at
        // no stage computes nothing: it is recorded with what is given
        // (RFC-062).
        if shape.stage.is_none() && shape.outputs.is_empty() {
            return Ok(BTreeMap::new());
        }
        // The engine gets the fields and the moment.
        let day = json_date(on);
        let mut parameters: BTreeMap<String, Value> = fields
            .iter()
            .map(|(k, v)| Ok((k.clone(), stored::from_stored(v)?)))
            .collect::<Result<_>>()?;
        if let Some(name) = moment.and_then(|m| m.parameter.as_ref()) {
            parameters.insert(name.clone(), day.clone());
        }
        // A decision the submission holds by its id reaches the engine as
        // its decision value.
        for field in shape
            .fields
            .iter()
            .filter(|f| f.type_ == ParameterType::Decision)
        {
            if let Some(serde_json::Value::String(id)) = fields.get(&field.name) {
                let gram = self.decision_gram(service, id)?.clone();
                let value = self.decision_value(service, sphere, &gram)?;
                parameters.insert(field.name.clone(), stored::from_stored(&value)?);
            }
        }
        let date = on.to_string();
        let reader = self.reader(own, None);
        let others = known_on(sphere, on);
        let mut call = Answerers::new(&reader, &others).call(BTreeMap::new());
        // A hook on the submission reads the record it refers to as
        // `$act.refers_to` (RFC-062).
        call.refers_to = concerning(referred);
        let result = match &shape.stage {
            // In a procedure, the application is recorded at its own stage,
            // with the outputs that belong to it and the hooks on it; the
            // decision's outputs wait for the stages of the decision
            // (RFC-045 §5). A date the stage requires is the day of recording.
            Some(stage) => {
                for name in shape::stage_dates(service, law_id, article, stage, on)? {
                    parameters.entry(name).or_insert_with(|| day.clone());
                }
                service.execute_stage_in(law_id, article, stage, None, parameters, call, &date)?
            }
            None => {
                let outputs: Vec<&str> = shape.outputs.iter().map(String::as_str).collect();
                service.evaluate_law_in(law_id, &outputs, parameters, call, &date)?
            }
        };
        note_versions(service, &result, law_versions)?;
        let mut output_values = BTreeMap::new();
        collect_outputs(&result, &mut output_values)?;
        Ok(output_values)
    }

    /// What the article that established the submission `id` gives on it,
    /// with the hooks on it: executed again on what the submission holds, in
    /// the law in force on the day it was recorded, with the answers this
    /// cell gave from its chronicle up to the submission and those of the
    /// cells of `sphere` as they knew them that day. The chronolexogram holds
    /// what was submitted and not what follows from it (RFC-045); a decision
    /// on the submission takes these the same way.
    ///
    /// # Errors
    ///
    /// When `id` is no submission of this chronicle or its article cannot be
    /// run again. Also when a record of the chronicle before the submission
    /// refers to or names an announcement of the decision it refers to, so
    /// the cell plays that chronicle to see which announcement counts
    /// ([`announcement_in`]), and an article of a record in it is not loaded.
    pub fn submission_outputs(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        id: &str,
    ) -> Result<BTreeMap<String, serde_json::Value>> {
        let gram = self.grams().iter().find(|g| g.id == id).ok_or_else(|| {
            refused(format!(
                "there is no chronolexogram '{id}' in the chronicle of '{}'",
                self.recording_actor
            ))
        })?;
        self.outputs_of_submission(service, sphere, gram)
    }

    /// [`Cell::submission_outputs`] of `gram`.
    fn outputs_of_submission(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        gram: &Gram,
    ) -> Result<BTreeMap<String, serde_json::Value>> {
        let shape = recorded_shape(service, gram)?;
        if !same_kind(&gram.kind, &shape.kind) || gram.fact.is_some() {
            return Err(refused(format!(
                "chronolexogram '{}' is a {} under {}, not the {} it establishes",
                gram.id, gram.kind, gram.basis, shape.kind
            )));
        }
        // What the referred record and its announcement held when the
        // submission was recorded: an announcement recorded later leaves the
        // outcome as it was.
        let before = self.grams_before(&gram.id);
        let referred = match (&gram.refers_to, &gram.received) {
            (Some(id), _) => concerned_in(service, &before, Some(id))?,
            (None, Some(received)) => received_referred(service, &shape, &gram.fields, received)?,
            (None, None) => None,
        };
        self.given(
            service,
            sphere,
            &shape,
            &gram.fields,
            gram.moment.as_ref(),
            referred.as_ref(),
            gram.recorded_on,
            before,
            &mut Vec::new(),
        )
    }

    /// Record an executogram on `on` (RFC-051): an instance of the fact
    /// `fact`, `<regulation>#<article>#<fact>`, that the article requires
    /// (`requires`, schema v0.8.7), such as the receipt of the report of a
    /// medical examination, with the values `supplied` for the parameters the
    /// fact holds. No regulation runs for it; the article must be in force on
    /// `on` and require that fact.
    ///
    /// The cell refuses a fact the article does not require, a field
    /// the fact does not hold, a value of the wrong type, and a field that
    /// cannot be absent and is left out: there is no submission whose
    /// incompleteness a law speaks of, so what is recorded is whole or not
    /// recorded. A field that can be absent and is left out is `null`. Where
    /// the fact names who establishes it (`competent_authority`, RFC-051),
    /// the cell records it only when that names the cell.
    pub fn record_executogram(
        &mut self,
        service: &LawExecutionService,
        fact: &str,
        supplied: &Map<String, serde_json::Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        self.record_executogram_referring(service, fact, supplied, None, on)
    }

    /// [`Cell::record_executogram`], for a fact about the earlier
    /// chronolexogram `refers_to` of this chronicle (schema v0.8.17).
    /// `refers_to` names the record this record is about, as it does for
    /// every record: a suspension of a decision, a correction of a
    /// registration, or the record that a ruling on further appeal annulled
    /// the ruling the cell received a copy of. Where the fact declares
    /// effects, the law says what it does with that record (`revokes:
    /// refers_to`); a projection with `per` reads the fact in the aggregate
    /// of the record it is about. This widens RFC-053, under which only the
    /// receipt of a copy referred to anything.
    ///
    /// # Errors
    ///
    /// Refused, besides what [`Cell::record_executogram`] refuses: a
    /// `refers_to` that names no chronolexogram of this chronicle, and, for a
    /// fact of a law on v0.8.16 or earlier, one on a fact without effects.
    pub fn record_executogram_referring(
        &mut self,
        service: &LawExecutionService,
        fact: &str,
        supplied: &Map<String, serde_json::Value>,
        refers_to: Option<&str>,
        on: NaiveDate,
    ) -> Result<Gram> {
        self.record_fact_referring(service, &[], fact, supplied, refers_to, on)
    }

    /// [`Cell::record_executogram_referring`], with the cells of `sphere`
    /// answering the hooks on a fact recorded as an act of a kind
    /// (an act of a declared kind, schema v0.10.0), as they knew it on `on`.
    ///
    /// # Errors
    ///
    /// As [`Cell::record_executogram_referring`], and when a hook on the act
    /// fails.
    pub fn record_fact_referring(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        fact: &str,
        supplied: &Map<String, serde_json::Value>,
        refers_to: Option<&str>,
        on: NaiveDate,
    ) -> Result<Gram> {
        let declared = shape::fact_fields(service, fact, on, Some(&self.authority))?;
        if let Some(referred) = refers_to {
            // Up to schema v0.8.16 only a fact with effects refers to a
            // record: the record they revoke.
            let (_, required) = shape::required_fact(service, fact, on)?;
            let (basis, _) = shape::split_fact(fact)?;
            let law = basis
                .split_once('#')
                .and_then(|(law_id, _)| service.resolver().get_law_for_date(law_id, Some(on)));
            if required.effects().is_empty() && !law.is_none_or(|l| from_version(l, (0, 8, 17))) {
                return Err(refused(format!(
                    "the fact {fact} refers to '{referred}', but declares no effects; up to \
                     schema v0.8.16 only a fact with effects refers to the record they revoke"
                )));
            }
            if !self.grams().iter().any(|g| g.id == referred) {
                return Err(refused(format!(
                    "the fact {fact} refers to '{referred}', which is no chronolexogram in the \
                     chronicle of '{}'",
                    self.recording_actor
                )));
            }
        }
        let what = format!("executogram of {fact}");
        let (dates, rest) = split_act_dates(service, fact, supplied, on)?;
        let (rest, findings) = split_findings(service, fact, &declared, rest, on)?;
        let fields = whole(&declared, &rest, &what)?;
        self.append_fact(
            service,
            sphere,
            fact,
            (fields, dates, findings),
            refers_to.map(str::to_string),
            None,
            on,
        )
    }

    /// [`Cell::record_executogram`], for a fact this cell establishes because
    /// a record of another cell requires it (RFC-061): the executogram holds
    /// that record as `received` and refers to nothing in this chronicle.
    /// [`Cell::record_requested_fact`] checks that the record requests it.
    pub(crate) fn record_received_fact(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        fact: &str,
        supplied: &Map<String, serde_json::Value>,
        received: Received,
        on: NaiveDate,
    ) -> Result<Gram> {
        let declared = shape::fact_fields(service, fact, on, Some(&self.authority))?;
        let (dates, rest) = split_act_dates(service, fact, supplied, on)?;
        let (rest, findings) = split_findings(service, fact, &declared, rest, on)?;
        let fields = whole(&declared, &rest, &format!("executogram of {fact}"))?;
        self.append_fact(
            service,
            sphere,
            fact,
            (fields, dates, findings),
            None,
            Some(received),
            on,
        )
    }

    /// Append the fact `fact` with `fields`, already whole. A fact whose
    /// requirement names a kind of act (an act of a declared kind, schema v0.10.0,
    /// RFC-062) is recorded as an act of that kind: the field of the kind
    /// that holds the date of the act gets `on`, the hooks on that kind of
    /// act run, with the cells of `sphere` answering as they knew it on
    /// `on`, and the record holds what they gave. Whoever records the act
    /// gives the findings a hook on it asks of the deciding authority
    /// (`decided_per_case_by`), as for a decision; the record holds them
    /// with its fields. Any other fact is an executogram.
    #[allow(clippy::too_many_arguments)]
    fn append_fact(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        fact: &str,
        (mut fields, supplied, findings): (
            Values,
            Map<String, serde_json::Value>,
            Map<String, serde_json::Value>,
        ),
        refers_to: Option<String>,
        received: Option<Received>,
        on: NaiveDate,
    ) -> Result<Gram> {
        let Some((_, dated)) = shape::fact_act(service, fact, on)? else {
            return self.append_executogram(fact, fields, refers_to, received, on);
        };
        let (law_id, article, name) = fact_article(fact)?;
        let date = on.to_string();
        let mut supplied_dates = Vec::new();
        for field in dated {
            let (value, given) = act_date(&field, fact, supplied.get(&field), on)?;
            if given {
                supplied_dates.push(field.clone());
            }
            fields.insert(field, value);
        }
        let parameters: BTreeMap<String, Value> = fields
            .iter()
            .map(|(k, v)| Ok((k.clone(), stored::from_stored(v)?)))
            .collect::<Result<_>>()?;
        // The act concerns the record it refers to, such as the beschikking
        // an issue hands out (RFC-062): the hooks on it may narrow by that
        // decision's kind and variant.
        let referred = self.concerned(service, refers_to.as_deref())?;
        let reader = self.reader(self.grams().to_vec(), None);
        let others = known_on(sphere, on);
        // Every answer the hooks on the act take is cited with it (P20), as
        // for a decision.
        let cited = RefCell::new(Vec::new());
        let own = Citing::new(&reader, &cited);
        let others: Vec<Box<dyn OpenTermAnswerer + '_>> = others
            .iter()
            .map(|other| Box::new(Citing::new(other.as_ref(), &cited)) as Box<dyn OpenTermAnswerer>)
            .collect();
        let call = Answerers::new(&own, &others).call(engine_values(&findings)?);
        let fact_act = regelrecht_engine::FactAct {
            fact: name,
            refers_to: concerning(referred.as_ref()),
        };
        let (kind, result) = service
            .execute_fact_act_in(law_id, article, fact_act, parameters, call, &date)
            .map_err(|e| match e {
                regelrecht_engine::EngineError::FindingsNotAsked { findings } => refused(format!(
                    "no hook on the act {fact} asks {findings:?} of the deciding authority"
                )),
                e => e.into(),
            })?;
        fields.extend(findings);
        let mut law_versions = Vec::new();
        note_versions(service, &result, &mut law_versions)?;
        let mut outputs = BTreeMap::new();
        collect_outputs(&result, &mut outputs)?;
        let gram = Gram {
            id: uuid::Uuid::now_v7().to_string(),
            kind,
            basis: format!("{law_id}#{article}"),
            fact: Some(name.to_string()),
            refers_to,
            received,
            after: None,
            recording_actor: self.recording_actor.clone(),
            sequence: 0,
            recorded_at: None,
            sources: cited.take(),
            recorded_on: on,
            moment: None,
            fields,
            missing: Vec::new(),
            outputs,
            law_versions,
            supplied_dates,
        };
        Ok(self.chronicle.append(gram)?.clone())
    }

    /// The record `refers_to` names, as an act recorded now concerns it
    /// ([`concerned_in`] of the whole chronicle).
    fn concerned(
        &self,
        service: &LawExecutionService,
        refers_to: Option<&str>,
    ) -> Result<Option<Referred>> {
        concerned_in(service, self.grams(), refers_to)
    }

    /// The findings the hooks on the act a record of the fact `fact` would
    /// be may ask of this cell's authority (`decided_per_case_by`), as
    /// fields: what whoever records the act gives beside its fields, as for
    /// a decision. `refers_to` is the record the act concerns. Empty for a
    /// fact that is no act of a kind.
    ///
    /// # Errors
    ///
    /// When `fact` is no fact an article in force on `on` requires, or a
    /// hook on its kind cannot be matched.
    pub fn act_findings(
        &self,
        service: &LawExecutionService,
        fact: &str,
        refers_to: Option<&str>,
        on: NaiveDate,
    ) -> Result<Vec<Field>> {
        if shape::fact_act(service, fact, on)?.is_none() {
            return Ok(Vec::new());
        }
        let (law_id, article, name) = fact_article(fact)?;
        let referred = self.concerned(service, refers_to)?;
        let fact_act = regelrecht_engine::FactAct {
            fact: name,
            refers_to: concerning(referred.as_ref()),
        };
        Ok(service
            .fact_act_terms(law_id, article, fact_act, &on.to_string())?
            .iter()
            .filter(|t| t.is_finding(&self.authority))
            .map(finding_field)
            .collect())
    }

    /// Append an executogram of `fact` with `fields`, already whole.
    fn append_executogram(
        &mut self,
        fact: &str,
        fields: Values,
        refers_to: Option<String>,
        received: Option<Received>,
        on: NaiveDate,
    ) -> Result<Gram> {
        let (basis, name) = shape::split_fact(fact)?;
        let gram = Gram {
            id: uuid::Uuid::now_v7().to_string(),
            kind: EXECUTOGRAM.to_string(),
            basis: basis.to_string(),
            fact: Some(name.to_string()),
            refers_to,
            received,
            after: None,
            recording_actor: self.recording_actor.clone(),
            sequence: 0,
            recorded_at: None,
            sources: Vec::new(),
            recorded_on: on,
            moment: None,
            fields,
            missing: Vec::new(),
            outputs: BTreeMap::new(),
            law_versions: Vec::new(),
            supplied_dates: Vec::new(),
        };
        Ok(self.chronicle.append(gram)?.clone())
    }

    /// A copy of the decision `id` for another cell (RFC-053): the
    /// chronolexogram, its decision value from a replay in this cell
    /// ([`Cell::decision_value`]), and what the submission it was taken on
    /// had received from another cell. Only the cell that took a decision
    /// can build its value; the replay asks the cells of `sphere` as the
    /// decision did. Refused for what is no decision.
    ///
    /// # Errors
    ///
    /// Refused for what is no decision; an error when its value cannot be
    /// built again. Also when a record refers to or names an announcement of
    /// the decision, so the cell plays the chronicle to see which
    /// announcement counts ([`announcement_in`]), and an article of a record
    /// in it is not loaded.
    pub fn afschrift(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        id: &str,
    ) -> Result<Afschrift> {
        let gram = self.decision_gram(service, id)?.clone();
        let value = self.nested_value(service, sphere, &gram)?;
        let about = gram
            .refers_to
            .as_deref()
            .and_then(|submission| self.grams().iter().find(|g| g.id == submission))
            .and_then(|submission| submission.received.clone());
        let announcement = self.announcement_of(service, &gram.id)?.cloned();
        Ok(Afschrift {
            from: self.recording_actor.clone(),
            gram,
            value,
            about,
            announcement,
        })
    }

    /// The decision value of `gram` for a copy: as [`Cell::decision_value`],
    /// with every decision a field of type `decision` holds by its id
    /// replaced by that decision's value, nested in the same way (RFC-053).
    /// Each replay asks the cells of `sphere`.
    /// The receiving cell cannot look an id up, and a court that calls the
    /// decision anew needs the decision it contested.
    fn nested_value(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        gram: &Gram,
    ) -> Result<serde_json::Value> {
        let mut value = self.decision_value(service, sphere, gram)?;
        let typed: Vec<String> = gram
            .basis
            .split_once('#')
            .and_then(|(law_id, article)| {
                shape::article_on(service, law_id, article, gram.recorded_on)
            })
            .and_then(|article| article.get_execution_spec())
            .and_then(|execution| execution.parameters.as_ref())
            .into_iter()
            .flatten()
            .filter(|p| p.param_type == ParameterType::Decision)
            .map(|p| p.name.clone())
            .collect();
        for name in typed {
            let Some(serde_json::Value::String(id)) =
                value.get("fields").and_then(|f| f.get(&name)).cloned()
            else {
                continue;
            };
            let held = self.decision_gram(service, &id)?.clone();
            let nested = self.nested_value(service, sphere, &held)?;
            if let Some(fields) = value
                .get_mut("fields")
                .and_then(serde_json::Value::as_object_mut)
            {
                fields.insert(name, nested);
            }
        }
        Ok(value)
    }

    /// Record the receipt of `copy`, a copy of a decision of another cell
    /// that concerns the decision `refers_to` of this cell, as an executogram
    /// of the fact `fact` on `on` (RFC-053): the cell records that it
    /// received the copy, with the parameters the fact holds taken by name
    /// from the copied chronolexogram. The executogram refers to the
    /// decision it concerns and holds what it received; that is what this
    /// adds to [`Cell::record_executogram`].
    ///
    /// Refused, besides what [`Cell::record_executogram`] refuses: a copy of
    /// what is no decision or that this cell made, a `refers_to` that is no
    /// decision of this cell, a copy that does not concern it (its `about`
    /// names another decision), a receipt dated before the copied decision,
    /// a copy that lacks a field the fact cannot do without, and a copy of a
    /// decision this cell already received a copy of: receiving the same
    /// copy twice records it once.
    pub fn record_receipt(
        &mut self,
        service: &LawExecutionService,
        fact: &str,
        copy: &Afschrift,
        refers_to: &str,
        on: NaiveDate,
    ) -> Result<Gram> {
        let received = self.received_decision(service, copy)?;
        // A receipt refers to a decision of this cell; an executogram that
        // holds `received` and refers to nothing answers a request of the
        // other cell (`record_requested_fact`), and is no copy.
        if let Some(earlier) = self.chronicle.grams().iter().find(|g| {
            (g.kind == EXECUTOGRAM || g.fact.is_some())
                && g.refers_to.is_some()
                && g.received
                    .as_ref()
                    .is_some_and(|r| r.from == copy.from && r.id == received.id)
        }) {
            return Err(refused(format!(
                "the copy of '{}' of '{}' is already received, as '{}': a copy is received once",
                received.id, copy.from, earlier.id
            )));
        }
        self.decision_gram(service, refers_to)?;
        let concerns = Received {
            from: self.recording_actor.clone(),
            id: refers_to.to_string(),
            announced: None,
            decision: None,
        };
        if !copy
            .about
            .as_ref()
            .is_some_and(|a| a.from == concerns.from && a.id == concerns.id)
        {
            return Err(refused(format!(
                "the copy of '{}' concerns {}, not the decision '{refers_to}' of '{}'",
                received.id,
                copy.about.as_ref().map_or_else(
                    || "no decision of another cell".to_string(),
                    |a| format!("'{}' of '{}'", a.id, a.from)
                ),
                self.recording_actor
            )));
        }
        if on < received.recorded_on {
            return Err(refused(format!(
                "the copy of '{}', recorded on {}, cannot be received on {on}",
                received.id, received.recorded_on
            )));
        }
        let declared = shape::fact_fields(service, fact, on, Some(&self.authority))?;
        let what = format!("receipt of {fact}");
        let supplied: Map<String, serde_json::Value> = declared
            .iter()
            .filter_map(|f| received.held(&f.name).map(|v| (f.name.clone(), v.clone())))
            .collect();
        let mut fields = whole(&declared, &supplied, &what)?;
        let (basis, name) = shape::split_fact(fact)?;
        // A fact of schema v0.10.0 is an act of its kind (RFC-062): the
        // receipt is one, dated the day the cell receives the copy.
        let kind = match shape::fact_act(service, fact, on)? {
            Some((kind, dated)) => {
                for field in dated {
                    fields
                        .entry(field)
                        .or_insert_with(|| serde_json::Value::String(on.to_string()));
                }
                kind
            }
            None => EXECUTOGRAM.to_string(),
        };
        let gram = Gram {
            id: uuid::Uuid::now_v7().to_string(),
            kind,
            basis: basis.to_string(),
            fact: Some(name.to_string()),
            refers_to: Some(refers_to.to_string()),
            received: Some(Received {
                from: copy.from.clone(),
                id: received.id.clone(),
                announced: None,
                decision: None,
            }),
            after: None,
            recording_actor: self.recording_actor.clone(),
            sequence: 0,
            recorded_at: None,
            sources: Vec::new(),
            recorded_on: on,
            moment: None,
            fields,
            missing: Vec::new(),
            outputs: BTreeMap::new(),
            law_versions: Vec::new(),
            supplied_dates: Vec::new(),
        };
        Ok(self.chronicle.append(gram)?.clone())
    }

    /// Take the decision of article `article` of `law_id` on the application
    /// recorded as chronolexogram `application`, on `on` (RFC-046).
    ///
    /// What the decision asks comes from the application, the holder's
    /// policy and the cell ([`decision::derive`]). The cell answers the
    /// engine for the whole decision ([`Reader`], RFC-048): where a policy
    /// binds an open term to an answer of the cell, also in an article the
    /// decision calls, the engine asks the cell, which runs the reduction its
    /// catalogue names on its chronicle and gives the lexostatus. The
    /// reductions are rulework in `service`, as the corpus holds them.
    /// `supplied`
    /// holds what the deciding authority
    /// supplies itself, such as a parameter of a hook, and `findings` what it
    /// found for this case, by the id of the open term the law leaves to it
    /// per case (`decided_per_case_by`, RFC-045 §5). All findings reach the
    /// engine apart from the parameters, so each applies to every article in
    /// the decision that leaves the term to the authority: the deciding
    /// article, and an article it calls, such as a decision called anew. The
    /// cell checks a finding on a term of the deciding article as one of its
    /// inputs, and refuses one on such a term that another authority
    /// answers: the one the term names (`competent_authority`), or the one
    /// that executes its article ([`regelrecht_engine::DecisionTerm`]). The
    /// engine refuses one that no article in the decision asks, or of the
    /// wrong type. A finding for a call anew is so given only once
    /// that call happens: given while the decision does not call anew (the
    /// objection is not admissible, say), no article asks it and the
    /// decision is refused. The chronolexogram keeps each finding among its
    /// fields; which of them the decision used, and not a regulation that
    /// set it aside, a replay says ([`Cell::findings`]).
    ///
    /// The cell refuses an application that is not in its chronicle or not
    /// one of this article, one already decided on, a value it takes from
    /// elsewhere, and a value of the wrong type. It runs the stages of the
    /// decision ([`decision::DecisionShape::stages`]) on the day `on` and appends
    /// one chronolexogram that refers to the application. The chronicle's
    /// clock keeps the decision on or after the application.
    ///
    /// A submission that refers to a decision D (`refers_to`):
    /// - when the deciding article has an output of type `decision`, so may
    ///   take a decision that replaces D, the reductions read the chronicle
    ///   without D, so D does not count against itself, also where the
    ///   engine asks the cell in D's article called anew; otherwise they read
    ///   D as any other decision;
    /// - a field of type `decision` reaches the engine as D's decision value
    ///   (`Cell::decision_value`); the chronolexogram keeps D's id;
    /// - in that value, the dates the stages of D's article require of the
    ///   cell are `on` (`refresh`).
    ///
    /// Every output of type `decision` that is not null is a decision the
    /// deciding article takes in turn, such as the new decision a decision on
    /// an objection puts in the place of the revoked one (Awb 7:11, second
    /// paragraph). The cell checks it (`Cell::decided`), keeps it as the
    /// value of that output, and records it after the decision as a decision
    /// of its own that refers to the decision that took it, so its act fires
    /// the hooks like any decision. It falls with the decision that took it,
    /// such as when a court annuls that decision (Awb 8:72). Returns the
    /// decisions recorded: the decision first, then each taken in turn.
    #[allow(clippy::too_many_arguments)]
    pub fn decide(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        law_id: &str,
        article: &str,
        application: &str,
        supplied: &Map<String, serde_json::Value>,
        findings: &Map<String, serde_json::Value>,
        on: NaiveDate,
    ) -> Result<Vec<Gram>> {
        self.decide_on(
            service,
            sphere,
            law_id,
            article,
            Taken::On {
                application,
                after: None,
            },
            supplied,
            findings,
            on,
        )
    }

    /// [`Cell::decide`] on a submission already decided on, once more
    /// (RFC-053). `after` names a later chronolexogram that refers to the
    /// last decision on that submission, such as the receipt of a judgment
    /// that annulled it; the new decision holds it as `after`. The rule names
    /// no article: whether the earlier decision still stands is for whoever
    /// reads the chronicle.
    ///
    /// Refused, besides what `decide` refuses: a submission not decided on
    /// yet, and an `after` that is not in the chronicle or refers to another
    /// chronolexogram than the last decision on it.
    #[allow(clippy::too_many_arguments)]
    pub fn decide_after(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        law_id: &str,
        article: &str,
        application: &str,
        after: &str,
        supplied: &Map<String, serde_json::Value>,
        findings: &Map<String, serde_json::Value>,
        on: NaiveDate,
    ) -> Result<Vec<Gram>> {
        self.decide_on(
            service,
            sphere,
            law_id,
            article,
            Taken::On {
                application,
                after: Some(after),
            },
            supplied,
            findings,
            on,
        )
    }

    /// Take the decision of article `article` of `law_id` on no
    /// application (ex officio), such as a withdrawal (schema v0.8.17). The
    /// authority supplies every parameter in `supplied` and its findings in
    /// `findings`, as for [`Cell::decide`]; the cell fills the dates the
    /// stages require. `refers_to` names the earlier chronolexogram of this
    /// chronicle the decision is about, such as the decision it withdraws; a
    /// decision about nothing earlier leaves it out.
    ///
    /// Refused, besides what `decide` refuses: a `refers_to` that is no
    /// chronolexogram of this chronicle, a deciding article that takes a
    /// decision in turn (that needs the submission it is taken on), and an
    /// effect on a record the decision is not about: with no submission in
    /// between, that is the record `refers_to` names, or one it refers to in
    /// turn.
    ///
    /// A decision taken ex officio is not replayed: [`Cell::explain`] and a
    /// copy of it need the submission it was taken on.
    #[allow(clippy::too_many_arguments)]
    pub fn decide_ex_officio(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        law_id: &str,
        article: &str,
        refers_to: Option<&str>,
        supplied: &Map<String, serde_json::Value>,
        findings: &Map<String, serde_json::Value>,
        on: NaiveDate,
    ) -> Result<Vec<Gram>> {
        if let Some(about) = refers_to
            && !self.grams().iter().any(|g| g.id == about)
        {
            return Err(refused(format!(
                "the decision of {law_id}#{article} refers to '{about}', which is no \
                     chronolexogram in the chronicle of '{}'",
                self.recording_actor
            )));
        }
        self.decide_on(
            service,
            sphere,
            law_id,
            article,
            Taken::ExOfficio { refers_to },
            supplied,
            findings,
            on,
        )
    }

    /// Record the announcement of the decision `decision` (Awb 3:40, 3:41):
    /// a record of its own, of the kind the stage after the decision
    /// performs, such as BEKENDMAKING, that refers to the decision (schema
    /// v0.10.0, RFC-062). The cell runs the deciding article at that stage on
    /// what the decision holds, so the hooks on the announcement fire, such
    /// as the notice of remedies (Awb 3:45) and the start of the objection
    /// period (Awb 6:8). The date of the act, such as `bekendmaking_datum`,
    /// is `on` unless `supplied` gives an earlier one. Whether the decision
    /// counts before its announcement is for the reduction that reads the
    /// chronicle, not for the cell. `supplied` holds the announcement's own
    /// inputs only: a finding a hook on the announcement asks of the deciding
    /// authority (`decided_per_case_by`) has no way in yet, and no Awb hook on
    /// BEKENDMAKING asks one.
    ///
    /// # Errors
    ///
    /// Refused when `decision` is no decision of this chronicle, when an
    /// announcement of it counts already (one a later record revoked does
    /// not), when a decision on an objection took it in turn
    /// (it is announced with that decision, Awb 7:12), when its procedure
    /// has no stage after the decision that performs an act (a procedure
    /// whose stages name no act records the announcement with the
    /// decision), and where `supplied` does not fit the announcement
    /// ([`decision::DecisionShape::refuse_announcement_supplied`]), such as
    /// a date of the act before the decision. Also when a record refers to
    /// or names an earlier announcement of it, so the cell plays the
    /// chronicle to see whether that one counts ([`announcement_in`]), and
    /// an article of a record in it is not loaded.
    pub fn announce(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        decision: &str,
        supplied: &Map<String, serde_json::Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        let (gram, applied, shape, announcement) =
            self.announced(service, decision, supplied, on)?;
        let (law_id, article) = (shape.law_id.as_str(), shape.article.as_str());
        let (mut findings, mut parameters) =
            self.decision_ran_with(service, sphere, &shape, &gram, applied.as_ref(), on)?;
        let (fields, supplied_dates) =
            announcement_fields(&shape, &announcement, &gram, applied.as_ref(), supplied, on)?;
        for (name, value) in &fields {
            parameters.insert(name.clone(), value.clone());
        }
        // The announcement concerns the decision as it was recorded: a hook
        // on it narrowed by `variant` reads the variant from the output the
        // decision gave it, also before the article's actions run (RFC-062).
        // Only such an output, of an act of the decision's kind: another
        // would reach a hook that declares a parameter of the same name. An
        // article may hold two decisions of a kind, such as an advance and
        // a settlement, so every one of them counts.
        let variant_outputs: Vec<&str> =
            shape::article_on(service, law_id, article, gram.recorded_on)
                .map(|found| found.get_produced())
                .unwrap_or_default()
                .into_iter()
                .filter(|p| {
                    p.kind()
                        .is_some_and(|kind| same_kind(short_kind(kind), short_kind(&gram.kind)))
                })
                .filter_map(|p| p.variant_spec()?.output())
                .collect();
        for name in variant_outputs {
            if let Some(value) = gram.outputs.get(name).filter(|v| !v.is_null())
                && !parameters.contains_key(name)
            {
                parameters.insert(name.to_string(), value.clone());
            }
        }
        // The article runs as it ran for the decision: on the chronicle
        // before it, so the decision does not count itself.
        let reader = self.reader(self.grams_before(&gram.id), None);
        let others = known_on(sphere, on);
        let cited = RefCell::new(Vec::new());
        let own = Citing::new(&reader, &cited);
        let others: Vec<Box<dyn OpenTermAnswerer + '_>> = others
            .iter()
            .map(|other| Box::new(Citing::new(other.as_ref(), &cited)) as Box<dyn OpenTermAnswerer>)
            .collect();
        // As for the decision: one that may take a decision in the place of
        // the contested one runs for the authority that took that one.
        let replaces = decision_outputs(service, law_id, article, on);
        let answerers = Answerers::new(&own, &others)
            .deciding_for(
                applied
                    .as_ref()
                    .filter(|_| !replaces.is_empty())
                    .and_then(|a| decides_for(a, sphere)),
            )
            .taking_on(applied.as_ref().map(|a| a.basis.as_str()));
        let announcing = DecisionShape {
            stages: announcement.stages.clone(),
            inputs: announcement.inputs.clone(),
            ..shape.clone()
        };
        // Only what the hooks on the announcement give: the decision's own
        // outputs are recorded with it.
        let gives = gives(service, &announcing, on);
        let wanted: Vec<&str> = gives
            .iter()
            .map(String::as_str)
            .filter(|name| !gram.outputs.contains_key(*name))
            .collect();
        let mut law_versions = Vec::new();
        let mut once_more = true;
        let outputs = loop {
            let mut ran = fields.clone();
            match run_stages(
                service,
                &announcing,
                Some(&wanted),
                engine_values(&parameters)?,
                engine_values(&findings)?,
                &answerers,
                on,
                &mut ran,
                &mut law_versions,
            ) {
                Err(crate::error::Error::Engine(
                    regelrecht_engine::EngineError::FindingsNotAsked { findings: unasked },
                )) if once_more => {
                    findings.retain(|name, _| !unasked.contains(name));
                    law_versions.clear();
                    once_more = false;
                }
                result => break result?,
            }
        }
        .into_iter()
        .filter(|(name, _)| !gram.outputs.contains_key(name))
        .collect();
        drop(reader);
        let announced = Gram {
            id: uuid::Uuid::now_v7().to_string(),
            kind: announcement.kind.clone(),
            basis: gram.basis.clone(),
            fact: None,
            refers_to: Some(gram.id.clone()),
            received: None,
            after: None,
            recording_actor: self.recording_actor.clone(),
            sequence: 0,
            recorded_at: None,
            recorded_on: on,
            moment: None,
            fields,
            missing: Vec::new(),
            outputs,
            law_versions,
            sources: cited.take(),
            supplied_dates,
        };
        let grams = self.with_taken_in_turn(announced, &gram, &announcement, on);
        Ok(self.chronicle.append_all(grams)?[0].clone())
    }

    /// The findings and the parameters decision `gram` of `shape` ran with,
    /// with a decision it holds as its value again ([`Cell::announce`]).
    fn decision_ran_with(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        shape: &DecisionShape,
        gram: &Gram,
        applied: Option<&Gram>,
        on: NaiveDate,
    ) -> Result<(Map<String, serde_json::Value>, Values)> {
        // The parameters the decision ran with, a decision it holds as its
        // value again, and its findings apart.
        // Every other value it holds is a finding the authority gave, or a
        // value a policy filled. The record does not say which; the engine
        // names those it does not ask, and the run goes again without them.
        let findings: Map<String, serde_json::Value> = gram
            .fields
            .iter()
            .filter(|(name, value)| !value.is_null() && shape.input(name).is_none())
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        let decisions = match applied {
            Some(applied) => self.decision_values(service, sphere, shape, applied, on)?,
            None => BTreeMap::new(),
        };
        let mut parameters: Values = gram
            .fields
            .iter()
            .filter(|(name, _)| shape.input(name).is_some())
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        for (name, (_, value)) in &decisions {
            parameters.insert(name.clone(), value.clone());
        }
        Ok((findings, parameters))
    }

    /// The decision `decision` that [`Cell::announce`] announces, the
    /// submission it was taken on, its shape and the announcement its
    /// procedure has; refused as [`Cell::announce`] says.
    fn announced(
        &self,
        service: &LawExecutionService,
        decision: &str,
        supplied: &Map<String, serde_json::Value>,
        on: NaiveDate,
    ) -> Result<(Gram, Option<Gram>, DecisionShape, Announcement)> {
        let gram = self
            .grams()
            .iter()
            .find(|g| g.id == decision && !g.is_fact())
            .cloned()
            .ok_or_else(|| {
                refused(format!(
                    "there is no decision '{decision}' in the chronicle of '{}'",
                    self.recording_actor
                ))
            })?;
        let (law_id, article) = gram.basis.split_once('#').ok_or_else(|| {
            setup(format!(
                "chronolexogram '{}' has basis '{}', not <regulation>#<article>",
                gram.id, gram.basis
            ))
        })?;
        let applied = gram
            .refers_to
            .as_deref()
            .and_then(|id| self.grams().iter().find(|g| g.id == id))
            .cloned();
        let shape = match decision::derive(service, law_id, article, on) {
            Ok(shape) => shape,
            Err(_) => decision::derive_ex_officio(service, law_id, article, on)?,
        };
        if !same_kind(&shape.kind, &gram.kind) {
            return Err(refused(format!(
                "chronolexogram '{decision}' is a {}, not the {} that {} takes",
                gram.kind,
                shape.kind,
                shape.basis()
            )));
        }
        // A decision taken in turn is made known with the decision that
        // took it (Awb 7:12), when that one is announced.
        if let Some(taker) = self.taking(&gram) {
            return Err(refused(format!(
                "the decision '{decision}' was taken in turn by '{}' and is announced with it",
                taker.id
            )));
        }
        if let Some(earlier) = self.announcement_of(service, decision)? {
            return Err(refused(format!(
                "the decision '{decision}' is announced already, by '{}' on {}; a second \
                 announcement would move what counts from the day of announcement",
                earlier.id, earlier.recorded_on
            )));
        }
        let announcement = shape.announcement.clone().ok_or_else(|| {
            refused(format!(
                "the procedure of {} has no stage after the decision that performs an act; \
                 its decision holds its announcement",
                shape.basis()
            ))
        })?;
        shape.refuse_announcement_supplied(supplied, gram.recorded_on, on)?;
        Ok((gram, applied, shape, announcement))
    }

    /// The announcement `announced` of `gram`, followed by one of the same
    /// kind and date for each decision `gram` took in turn.
    fn with_taken_in_turn(
        &self,
        announced: Gram,
        gram: &Gram,
        announcement: &Announcement,
        on: NaiveDate,
    ) -> Vec<Gram> {
        // A decision it took in turn (Awb 7:11, second paragraph) is made
        // known with it (Awb 7:12): one act, of which each decision gets a
        // record of the same kind and date, so a reduction that counts a
        // decision once it is announced (Awb 3:40) reads every decision
        // alike. The hooks on the announcement fired on the decision that
        // took it.
        let dated: Values = announcement
            .inputs
            .iter()
            .filter(|i| i.source == Source::Cell)
            .filter_map(|i| {
                Some((
                    i.field.name.clone(),
                    announced.fields.get(&i.field.name)?.clone(),
                ))
            })
            .collect();
        let supplied_dates = announced.supplied_dates.clone();
        let mut grams = vec![announced];
        for taken in self
            .grams()
            .iter()
            .filter(|g| self.taking(g).is_some_and(|t| t.id == gram.id))
        {
            grams.push(Gram {
                id: uuid::Uuid::now_v7().to_string(),
                kind: announcement.kind.clone(),
                basis: taken.basis.clone(),
                fact: None,
                refers_to: Some(taken.id.clone()),
                received: None,
                after: None,
                recording_actor: self.recording_actor.clone(),
                sequence: 0,
                recorded_at: None,
                recorded_on: on,
                moment: None,
                fields: dated.clone(),
                missing: Vec::new(),
                outputs: Values::new(),
                law_versions: Vec::new(),
                sources: Vec::new(),
                supplied_dates: supplied_dates.clone(),
            });
        }
        grams
    }

    #[allow(clippy::too_many_arguments)]
    fn decide_on(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        law_id: &str,
        article: &str,
        taken_on: Taken<'_>,
        supplied: &Map<String, serde_json::Value>,
        findings: &Map<String, serde_json::Value>,
        on: NaiveDate,
    ) -> Result<Vec<Gram>> {
        let replaces = decision_outputs(service, law_id, article, on);
        let (shape, applied, after, refers_to) = match taken_on {
            Taken::On { application, after } => {
                let shape = decision::derive(service, law_id, article, on)?;
                let mut applied = self.application(&shape, application, after)?.clone();
                // What the submission gives, such as whether an objection
                // came in time (Awb 6:9), is not in its chronolexogram: the
                // decision takes it from the article executed again on what
                // the submission holds.
                applied.outputs = self.outputs_of_submission(service, sphere, &applied)?;
                let refers_to = Some(applied.id.clone());
                (shape, Some(applied), after, refers_to)
            }
            Taken::ExOfficio { refers_to } => {
                if !replaces.is_empty() {
                    return Err(refused(format!(
                        "the decision of {law_id}#{article} may take a decision in turn, which \
                         needs the submission it is taken on; it is not taken ex officio"
                    )));
                }
                let shape = decision::derive_ex_officio(service, law_id, article, on)?;
                (shape, None, None, refers_to.map(str::to_string))
            }
        };
        // A decision that may take one in the place of the decision its
        // submission refers to reads the chronicle without that one.
        let except = applied
            .as_ref()
            .and_then(|a| self.grams().iter().find(|g| g.id == a.id))
            .and_then(|g| g.refers_to.clone())
            .filter(|_| !replaces.is_empty());
        // The decision values it gets, from replays of those decisions.
        let decisions = match &applied {
            Some(applied) => self.decision_values(service, sphere, &shape, applied, on)?,
            None => BTreeMap::new(),
        };
        let grams = self.grams_but(except.as_deref());
        let reader = self.reader(grams, None);
        let others = known_on(sphere, on);
        // Every answer the decision takes is cited with it (P20).
        let cited = RefCell::new(Vec::new());
        let own = Citing::new(&reader, &cited);
        let others: Vec<Box<dyn OpenTermAnswerer + '_>> = others
            .iter()
            .map(|other| Box::new(Citing::new(other.as_ref(), &cited)) as Box<dyn OpenTermAnswerer>)
            .collect();
        // What the decision is taken on, as its decision value says it
        // later ([`Cell::taken_on`]): the article of the record it refers
        // to, which ex officio is the record it affects, if any.
        let taken_on = match &applied {
            Some(applied) => Some(applied.basis.clone()),
            None => refers_to
                .as_deref()
                .and_then(|id| self.grams().iter().find(|g| g.id == id))
                .map(|g| g.basis.clone()),
        };
        let answerers = Answerers::new(&own, &others)
            // Only a decision that may take one in the place of the
            // contested one is taken for another authority.
            .deciding_for(
                applied
                    .as_ref()
                    .filter(|_| !replaces.is_empty())
                    .and_then(|a| decides_for(a, sphere)),
            )
            .taking_on(taken_on.as_deref());
        if let Some(name) = supplied
            .keys()
            .find(|name| is_finding(&shape, name, &self.authority))
        {
            return Err(refused(format!(
                "'{name}' of the decision of {} is a finding of the deciding authority; it \
                 is given among the findings",
                shape.basis()
            )));
        }
        // A finding on an open term of the decision, of the deciding article
        // or of a policy that fills one of its terms, is checked as what is
        // supplied is; any other is for an article the decision calls. All
        // of them reach the engine as findings.
        for (name, value) in findings {
            refuse_decimal_key(name, value)?;
            if shape.input(name).is_some() {
                return Err(refused(format!(
                    "'{name}' of the decision of {} is no finding; it is supplied, or comes \
                     from elsewhere",
                    shape.basis()
                )));
            }
            if shape.filled(name) {
                return Err(refused(format!(
                    "'{name}' of the decision of {} is filled by the policy; no finding takes \
                     its place",
                    shape.basis()
                )));
            }
            refuse_finding_of_another(&shape, name, &self.authority)?;
            if let Some(term) = shape.finding(name, &self.authority) {
                let field = finding_field(term);
                if !shape::fits(&field, value) {
                    return Err(geweigerd(
                        Weigeringsoort::PastNiet,
                        name,
                        field.first_declared_by(),
                        format!(
                            "'{name}' is {value}, which does not fit a {:?} ({})",
                            field.type_,
                            field.first_declared_by()
                        ),
                    ));
                }
            }
        }
        // A finding the deciding article itself asks and cannot go without:
        // the cell refuses the decision without it, as for a value the
        // authority supplies. One a policy leaves to the authority for a
        // case the engine asks only when the case reaches it.
        if let Some(term) = shape.terms.iter().find(|t| {
            t.is_finding(&self.authority)
                && t.law_id == shape.law_id
                && t.article == shape.article
                && t.required
                && !t.has_default
                && !findings.contains_key(&t.id)
        }) {
            return Err(geweigerd(
                Weigeringsoort::BevindingOntbreekt,
                &term.id,
                &shape.basis(),
                format!(
                    "the decision of {} asks '{}' of the deciding authority ({})",
                    shape.basis(),
                    term.id,
                    term.declared_by()
                ),
            ));
        }
        check_decision_supplied(&shape, supplied)?;
        let inputs = asked(&shape, applied.as_ref(), &decisions, supplied, on)?;
        let mut law_versions = Vec::new();
        let (mut fields, mut outputs) = take(
            service,
            &shape,
            inputs,
            findings,
            &answerers,
            on,
            &mut law_versions,
        )?;
        for (name, (id, _)) in decisions {
            fields.insert(name, serde_json::Value::String(id));
        }
        let id = uuid::Uuid::now_v7().to_string();
        let mut in_turn: Vec<Gram> = Vec::new();
        for name in replaces {
            let Some(value) = outputs.get(&name).filter(|v| !v.is_null()) else {
                continue;
            };
            // A decision of another kind than the one the deciding article
            // takes is no decision this cell takes in turn: a court's
            // judgment may hold the decision it sets in the place of the
            // annulled one, which is still the administrative body's kind of
            // decision (RFC-053). The judgment holds it as its value.
            if of_another_kind(service, value, &shape.kind, on)? {
                continue;
            }
            let Some(applied) = applied.as_ref() else {
                continue;
            };
            // One act is one record: the decision taken in turn is part of
            // this decision, held as its value, and falls with it.
            let taken = self.decided(
                service,
                &shape,
                &name,
                value,
                applied,
                &answerers,
                on,
                &mut law_versions,
            )?;
            in_turn.push(self.taken_in_turn(service, &id, &taken, on)?);
            outputs.insert(name, taken);
        }
        // A decision may be replaced more than once (RFC-062): whether an
        // earlier replacement still stands is for whoever reads the
        // chronicle, as for a second decision on one application.
        drop(reader);
        let mut grams = vec![Gram {
            id,
            kind: shape.kind.clone(),
            basis: shape.basis(),
            fact: None,
            refers_to,
            received: None,
            after: after.map(str::to_string),
            recording_actor: self.recording_actor.clone(),
            sequence: 0,
            recorded_at: None,
            recorded_on: on,
            moment: None,
            fields,
            missing: Vec::new(),
            outputs,
            law_versions,
            sources: cited.take(),
            supplied_dates: Vec::new(),
        }];
        grams.extend(in_turn);
        revokes_only_what_it_is_about(service, self.chronicle.grams(), &grams)?;
        Ok(self.chronicle.append_all(grams)?.to_vec())
    }

    /// Why the decision `id` came out as it did: the decision taken again
    /// with tracing (`Cell::replay`), so the trace shows every article it ran
    /// and what each read. A decision taken in turn (a new decision in the
    /// place of a revoked one) is part of the decision that took it, whose
    /// trace holds the call that gave the new one.
    ///
    /// A term the cell answered is one node of that trace: the lexostatus,
    /// with the cell, the reduction and its version, and how far it read the
    /// chronicle. Under it hangs how the cell came to the answer: the run of
    /// the reduction, with the projection it played. [`Cell::explain_answer`]
    /// gives that run on its own.
    pub fn explain(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        id: &str,
    ) -> Result<ArticleResult> {
        Ok(self.replay(service, sphere, id, None)?.result)
    }

    /// How the cell came to its answer `answer` (its name) in the decision
    /// `id`: the decision taken again (`Cell::replay`), and the cell's
    /// reduction for that answer run with tracing on the chronicle as the
    /// decision read it, with the parameters the binding passed then. One
    /// result per time the decision asked the answer, in that order, each
    /// with the reduction's own trace; it is no part of the decision's trace,
    /// and nothing of it is stored. A silent answer (null), on which the
    /// policy says what holds, is explained too. Refused when the
    /// decision did not ask the cell for `answer`.
    pub fn explain_answer(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        id: &str,
        answer: &str,
    ) -> Result<Vec<ArticleResult>> {
        let explained: Vec<ArticleResult> = self
            .replay(service, sphere, id, Some(answer))?
            .asked
            .into_iter()
            .filter(|asked| asked.name == answer)
            .filter_map(|asked| asked.explained)
            .collect();
        if explained.is_empty() {
            return Err(refused(format!(
                "the decision '{id}' did not ask the cell of '{}' for '{answer}'",
                self.recording_actor
            )));
        }
        Ok(explained)
    }

    /// The parameters the answer `name` of the cell's catalogue takes on
    /// `on`, as its reduction declares them. `None` when the catalogue does
    /// not name it, or its reduction is not in force on `on`.
    ///
    /// # Errors
    ///
    /// When the reduction is not loaded or has no output `name`.
    pub fn answer_parameters(
        &self,
        service: &LawExecutionService,
        name: &str,
        on: NaiveDate,
    ) -> Result<Option<Vec<AnswerParameter>>> {
        self.reader(Vec::new(), None).takes(service, name, on)
    }

    /// The answer `name` of the cell's catalogue with `parameters`, as the
    /// cell knows things on `on`, asked directly rather than through a
    /// binding: what the cell tells a party about itself, such as a citizen
    /// asking which data the executor holds about them. Nothing is recorded.
    /// `None` when the cell is silent ([`crate::reading::Reader::give`]).
    ///
    /// A cell asks no other cell inside a reduction (RFC-048 §4), so this
    /// takes no sphere. Unlike [`Cell::consult`], which refuses a reduction
    /// as its source because a decision may take one only through a binding
    /// (RFC-056), this gives an answer and decides nothing.
    ///
    /// # Errors
    ///
    /// A parameter the reduction does not take, one it needs that is left
    /// out, and whatever the engine refuses.
    pub fn give_answer(
        &self,
        service: &LawExecutionService,
        name: &str,
        parameters: &BTreeMap<String, Value>,
        on: NaiveDate,
    ) -> Result<Option<GivenAnswer>> {
        self.reader_up_to(ReadUpTo::Day(on))
            .give(service, name, parameters, on)
    }

    /// What the output `source` (`<regulation>#<article>#<output>`) comes to
    /// on `on`, as the cell and the cells of `sphere` know things on that
    /// day, before anything is recorded: for a form that shows what the
    /// sources give before the applicant submits it. The engine asks the
    /// cells for the answers a binding takes (`source.reduction`, RFC-048) as
    /// in a decision, and the result carries the trace, in which each answer
    /// is a node with who gave it from what.
    ///
    /// `given` are values by name; the article gets those that are among its
    /// parameters. Where the article has one required date parameter that
    /// `given` leaves out, such as the day a policy reads its source on, it is
    /// the day `on`, as the cell fills a date a stage requires with the day of
    /// recording. With more than one left out, which is that day is not
    /// clear, and the cell refuses. An optional date left out stays out.
    ///
    /// The engine is asked for the output by its law, as every execution is;
    /// where it ran another article of that law for it, the cell refuses.
    ///
    /// # Errors
    ///
    /// Refused when `source` is no `<regulation>#<article>#<output>`, the
    /// regulation is a reduction or the policy of another authority than the
    /// cell's (RFC-056), the regulation has no such article in force on `on`,
    /// the article has no such output, more than one of its required date
    /// parameters is left out, or the engine ran another article for the
    /// output. An error of the engine, such as a required parameter that is
    /// missing, ends it as well.
    pub fn consult(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        source: &str,
        given: &Map<String, serde_json::Value>,
        on: NaiveDate,
    ) -> Result<ArticleResult> {
        self.consult_with_inputs(service, sphere, source, given, &BTreeSet::new(), on)
    }

    /// [`Cell::consult`], where the value `given` holds under the name of an
    /// input in `inputs` stands for that input's source, as a value passed
    /// under an input's name does in the engine: the article that source
    /// would run is not run. Only the inputs a caller names, never a form's
    /// own field that happens to share a name with an input.
    ///
    /// # Errors
    ///
    /// As [`Cell::consult`].
    pub fn consult_with_inputs(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        source: &str,
        given: &Map<String, serde_json::Value>,
        inputs: &BTreeSet<String>,
        on: NaiveDate,
    ) -> Result<ArticleResult> {
        let (basis, output) = shape::split_fact(source)?;
        let (law_id, article) = basis
            .split_once('#')
            .ok_or_else(|| refused(format!("'{basis}' is no <regulation>#<article>")))?;
        self.refuse_source_without_ground(service, law_id, on)?;
        let Some(found) = shape::article_on(service, law_id, article, on) else {
            return Err(refused(format!(
                "{law_id} has no article {article} in force on {on}"
            )));
        };
        if !found.get_output_names().contains(&output) {
            return Err(refused(format!("{basis} has no output '{output}'")));
        }
        let mut parameters = BTreeMap::new();
        let mut days: Vec<&str> = Vec::new();
        for parameter in found.get_parameters() {
            if let Some(value) = given.get(&parameter.name) {
                parameters.insert(parameter.name.clone(), stored::from_stored(value)?);
            } else if parameter.param_type == ParameterType::Date
                && parameter.required != Some(false)
            {
                days.push(&parameter.name);
            }
        }
        for input in found
            .get_inputs()
            .iter()
            .filter(|i| inputs.contains(&i.name))
        {
            if let Some(value) = given.get(&input.name) {
                parameters.insert(input.name.clone(), stored::from_stored(value)?);
            }
        }
        match days.as_slice() {
            [] => {}
            [day] => {
                parameters.insert((*day).to_string(), json_date(on));
            }
            more => {
                return Err(refused(format!(
                    "{basis} takes the dates {} and none is given; which is the day {on} is \
                     not clear",
                    more.join(", ")
                )));
            }
        }
        let reader = self.reader_up_to(ReadUpTo::Day(on));
        let others = known_on(sphere, on);
        let call = Answerers::new(&reader, &others).call(BTreeMap::new());
        let date = on.to_string();
        let result =
            service.evaluate_law_with_trace_in(law_id, &[output], parameters, call, &date)?;
        if result.article_number != article {
            return Err(refused(format!(
                "{law_id} gives '{output}' from article {}, not from article {article}",
                result.article_number
            )));
        }
        Ok(result)
    }

    /// Refuse to consult `law_id` when the cell has no ground to use what it
    /// gives (RFC-056): a reduction, which reads a chronicle, or the policy
    /// (`UITVOERINGSBELEID` or `BELEIDSREGEL`) of another authority. A law or
    /// regulation is a ground, and so is the cell's own policy, whose holder
    /// names the cell. What a binding in either takes from another cell, the
    /// engine checks on its own.
    fn refuse_source_without_ground(
        &self,
        service: &LawExecutionService,
        law_id: &str,
        on: NaiveDate,
    ) -> Result<()> {
        let Some(law) = service.resolver().get_law_for_date(law_id, Some(on)) else {
            // No version in force: the article lookup refuses it.
            return Ok(());
        };
        match law.regulatory_layer {
            RegulatoryLayer::Reductie => Err(refused(format!(
                "{law_id} is a reduction: a cell takes what a reduction gives only through a \
                 binding in a law or in its own policy (RFC-056)"
            ))),
            // A policy rule (Awb 4:81) is as much the policy of one body.
            RegulatoryLayer::Uitvoeringsbeleid | RegulatoryLayer::Beleidsregel => {
                let holder = law.holder();
                if self.authority.is_named_by(holder) {
                    return Ok(());
                }
                Err(refused(format!(
                    "{law_id} is the policy of {}, not of {}: the cell has no ground in a law \
                     or in its own policy to use what it gives (RFC-056)",
                    authorities(holder),
                    self.authority.name
                )))
            }
            _ => Ok(()),
        }
    }

    /// Whether the regulation versions the chronolexogram `id` was recorded
    /// under are still those the corpus of `service` holds in force on the
    /// day it was recorded ([`versions::since`]). This needs no replay: a
    /// regelwerk can change and the decision come out the same, which
    /// [`Cell::explain`] then takes again without complaint. Where the
    /// outcome differs, the replay fails and names the changes too.
    ///
    /// # Errors
    ///
    /// Refused when `id` is no chronolexogram of this chronicle.
    pub fn law_since(&self, service: &LawExecutionService, id: &str) -> Result<LawSince> {
        let gram = self.grams().iter().find(|g| g.id == id).ok_or_else(|| {
            refused(format!(
                "'{id}' is no chronolexogram in the chronicle of '{}'",
                self.recording_actor
            ))
        })?;
        Ok(versions::since(service, gram))
    }

    /// The fields of the decision `id` that hold a finding of the deciding
    /// authority (RFC-046): a field on an open term of the decision that
    /// nothing fills, of the deciding article or of a policy that fills one
    /// of its terms, and a field the decision's article does not ask, given
    /// for an article it called. A value a policy filled is none: no finding
    /// takes its place (RFC-048 §2). Nor is a finding on the open term of
    /// such a policy that the policy did not need for this case: the replay
    /// reports it filled its term without it. The decision is taken again
    /// first ([`Cell::replay`]), so a chronicle that does not give the
    /// decision fails here.
    pub fn findings(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        id: &str,
    ) -> Result<Vec<String>> {
        let gram = self.decision_gram(service, id)?.clone();
        let replayed = self.replay(service, sphere, id, None)?;
        Ok(self.findings_in(&gram, &replayed))
    }

    /// [`Cell::explain`] and [`Cell::findings`] from one replay: the
    /// decision taken again once, with tracing, where the two apart take it
    /// twice.
    ///
    /// # Errors
    ///
    /// As [`Cell::explain`]: refused when `id` is no decision of this
    /// chronicle, and a setup error when taken again it does not come out as
    /// recorded.
    pub fn explain_with_findings(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        id: &str,
    ) -> Result<(ArticleResult, Vec<String>)> {
        let gram = self.decision_gram(service, id)?.clone();
        let replayed = self.replay(service, sphere, id, None)?;
        let findings = self.findings_in(&gram, &replayed);
        Ok((replayed.result, findings))
    }

    /// [`Cell::findings`] of the decision `gram`, from its replay.
    fn findings_in(&self, gram: &Gram, replayed: &Replayed) -> Vec<String> {
        let shape = &replayed.shape;
        let report = &replayed.result.open_terms;
        candidates(shape, gram)
            .keys()
            .filter(|name| {
                // A finding on the open term of a policy that fills a term
                // of the decision, where that policy filled it for this case
                // without the finding, is none: the case did not reach it.
                let Some(term) = shape.terms.iter().find(|t| {
                    t.id == **name
                        && t.is_finding(&self.authority)
                        && !(t.law_id == shape.law_id && t.article == shape.article)
                }) else {
                    return true;
                };
                let read = report
                    .iter()
                    .any(|f| f.term == **name && matches!(f.filled_by, FilledBy::Finding));
                let filled_without = report.iter().any(|f| match &f.filled_by {
                    FilledBy::Regulation { law_id, article }
                    | FilledBy::Answer {
                        law_id, article, ..
                    } => *law_id == term.law_id && *article == term.article,
                    FilledBy::Finding => false,
                });
                read || !filled_without
            })
            .cloned()
            .collect()
    }

    /// Take the decision `id` again, with tracing, as [`Cell::decide`] took
    /// it. Returns the engine's result, what the decision `id` asks,
    /// and what the cell answered the engine, with the trace of its
    /// reduction for the term `explain`.
    ///
    /// It runs on the day of the decision, under the law in force that day,
    /// with the fields its chronolexogram holds, and with the cell answering
    /// from the chronicle as it stood before the decision, without the
    /// decision its submission refers to where the decision may replace that
    /// one. Its reductions run as they ran then, so they give the same
    /// lexostatus; an outcome that differs fails below. A
    /// field on a term the law leaves to the authority, or for an article the
    /// decision called, goes to the engine as a finding; where a regulation
    /// fills the term, it sets the finding aside, as it did then. What a
    /// policy filled, the engine fills again. The outputs of the decision
    /// item must come out as recorded; otherwise this is not the decision,
    /// and it fails.
    ///
    /// A decision it took in turn must come out with the outputs its value
    /// holds.
    ///
    /// The replay evaluates the outputs of the decision item at once, where
    /// `decide` runs the stages BESLUIT and BEKENDMAKING; the decision item's
    /// outputs are the same at each stage.
    ///
    /// This assumes every source the decision read can say what it knew on
    /// the day of the decision (RFC-046). The cell's own sources (the
    /// chronicle and the law in force on a day) can.
    fn replay(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        id: &str,
        explain: Option<&str>,
    ) -> Result<Replayed> {
        let decision = self.decision_gram(service, id)?.clone();
        // A decision taken in turn is part of the decision that took it,
        // whose run holds the call that gave it (Awb 7:11).
        // Its record holds what that decision holds as its value, or it is
        // not the decision that was taken.
        if let Some(taking) = self.taking(&decision) {
            let held = taking.outputs.values().find(|v| {
                v.get("basis").and_then(serde_json::Value::as_str) == Some(decision.basis.as_str())
            });
            let outputs: Option<Values> = held
                .and_then(|v| v.get("outputs"))
                .and_then(serde_json::Value::as_object)
                .map(|o| o.clone().into_iter().collect());
            if outputs.as_ref() != Some(&decision.outputs) {
                return Err(setup(format!(
                    "the decision '{}' does not hold what the decision '{}' took in turn: \
                     the replay is not this decision",
                    decision.id, taking.id
                )));
            }
            let taking = taking.id.clone();
            return self.replay(service, sphere, &taking, explain);
        }
        let submission_id = decision.refers_to.clone().ok_or_else(|| {
            setup(format!(
                "chronolexogram '{id}' refers to no submission, so it is no decision to replay"
            ))
        })?;
        let grams = self.grams();
        // `decision_gram` found it, so it is in the chronicle.
        let position = grams.iter().position(|g| g.id == id).unwrap_or(grams.len());
        let submission = grams[..position]
            .iter()
            .find(|g| g.id == submission_id)
            .ok_or_else(|| {
                setup(format!(
                    "the decision '{}' refers to '{submission_id}', no earlier submission in the \
                     chronicle of '{}'",
                    decision.id, self.recording_actor
                ))
            })?
            .clone();
        // A decision taken ex officio refers to the record it is about, not
        // to a submission, and has nothing to be taken on again.
        let referred = submission
            .basis
            .split_once('#')
            .and_then(|(law, number)| {
                shape::article_on(service, law, number, submission.recorded_on)
            })
            .ok_or_else(|| {
                setup(format!(
                    "'{submission_id}' rests on '{}', which names no article in force on {}",
                    submission.basis, submission.recorded_on
                ))
            })?;
        let (referred_law, _) = submission.basis.split_once('#').unwrap_or_default();
        let is_submission = service
            .article_roles(referred_law, referred, Some(submission.recorded_on))?
            .submission_kind_of_article()
            == Some(submission.kind.as_str());
        if !is_submission {
            return Err(setup(format!(
                "the decision '{}' was taken ex officio, about '{submission_id}', which is no \
                 submission; the cell does not replay it",
                decision.id
            )));
        }
        let (law_id, article) = decision.basis.split_once('#').ok_or_else(|| {
            setup(format!(
                "chronolexogram '{}' has basis '{}', not <regulation>#<article>",
                decision.id, decision.basis
            ))
        })?;
        let on = decision.recorded_on;
        // The decision values first: each replays its own decision.
        let shape = decision::derive(service, law_id, article, on)?;
        let decisions = self.decision_values(service, sphere, &shape, &submission, on)?;
        let replaces = decision_outputs(service, law_id, article, on);
        let except = submission
            .refers_to
            .as_deref()
            .filter(|_| !replaces.is_empty());
        let before: Vec<Gram> = grams[..position]
            .iter()
            .filter(|g| except != Some(g.id.as_str()))
            .cloned()
            .collect();
        let reader = self.reader(before, explain);
        // Each cell it cites reads what it read then: up to the sequence
        // number its answers name, whatever it recorded after it.
        let others = read_as_cited(sphere, on, &decision.sources);
        let given = candidates(&shape, &decision);
        let mut parameters = BTreeMap::new();
        let mut findings = BTreeMap::new();
        for (name, value) in &decision.fields {
            if given.contains_key(name) {
                findings.insert(name.clone(), stored::from_stored(value)?);
                continue;
            }
            if shape.input(name).is_none() {
                continue;
            }
            let value = decisions.get(name).map_or(value, |(_, v)| v);
            parameters.insert(name.clone(), stored::from_stored(value)?);
        }
        let outputs: Vec<&str> = shape.outputs.iter().map(String::as_str).collect();
        let date = on.to_string();
        let call = Answerers::new(&reader, &others)
            .deciding_for(
                Some(&submission)
                    .filter(|_| !replaces.is_empty())
                    .and_then(|s| decides_for(s, sphere)),
            )
            .taking_on(Some(&submission.basis))
            .call(findings);
        // A decision of a rulework on schema v0.10.0 is taken again at the
        // stage that performed it, so the hooks on that act run as they
        // did: a bare evaluation performs no act (RFC-062).
        let staged = service
            .resolver()
            .get_law_for_date(law_id, Some(on))
            .is_some_and(|law| law.derives_roles());
        let result = match shape.stages.first().filter(|_| staged) {
            Some(stage) => service.execute_stage_with_trace_in(
                law_id,
                article,
                &stage.stage,
                Some(&outputs),
                parameters,
                call,
                &date,
            )?,
            None => {
                service.evaluate_law_with_trace_in(law_id, &outputs, parameters, call, &date)?
            }
        };
        for name in &shape.outputs {
            let recorded = decision.outputs.get(name);
            let again = result
                .outputs
                .get(name)
                .map(stored::to_stored)
                .transpose()?;
            // A decision it took in turn holds, as recorded, every output
            // its stages gave; taken again, the value holds those of its
            // decision item, which must be the same.
            let same = match (recorded, &again) {
                (Some(serde_json::Value::Object(held)), Some(serde_json::Value::Object(value)))
                    if replaces.contains(name) =>
                {
                    let part = |o: &'_ Map<String, serde_json::Value>| {
                        o.get("outputs")
                            .and_then(serde_json::Value::as_object)
                            .cloned()
                            .unwrap_or_default()
                    };
                    let (held, value) = (part(held), part(value));
                    let mut same = !value.is_empty();
                    for (key, output) in &value {
                        same = same && stored::same_held(Some(output), held.get(key))?;
                    }
                    same
                }
                _ => stored::same_held(again.as_ref(), recorded)?,
            };
            if !same {
                // Whether the law changed since is a second finding, beside
                // the outcome: it names a cause, where there is one.
                let since = match versions::since(service, &decision) {
                    LawSince::Unchanged => String::new(),
                    LawSince::NotRecorded => {
                        "; the decision keeps no regulation versions, so whether the law \
                         changed since is not known"
                            .to_string()
                    }
                    changed @ LawSince::Changed(_) => format!("; {changed}"),
                };
                return Err(setup(format!(
                    "the decision '{}' recorded '{name}' as {}, but taken again it is {}; the \
                     replay is not this decision{since}",
                    decision.id,
                    recorded.cloned().unwrap_or(serde_json::Value::Null),
                    again.unwrap_or(serde_json::Value::Null)
                )));
            }
        }
        let asked = reader.asked();
        Ok(Replayed {
            result,
            shape,
            asked,
        })
    }

    /// For each field of type `decision` that the decision of `shape` takes
    /// from the submission `applied`, the id it holds and the decision value
    /// the engine gets, refreshed on `on` ([`refresh`]).
    fn decision_values(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        shape: &DecisionShape,
        applied: &Gram,
        on: NaiveDate,
    ) -> Result<BTreeMap<String, (String, serde_json::Value)>> {
        let mut values = BTreeMap::new();
        for input in shape
            .inputs
            .iter()
            .filter(|i| i.field.type_ == ParameterType::Decision && i.source == Source::Application)
        {
            let Some(serde_json::Value::String(id)) = applied.held(&input.field.name) else {
                continue;
            };
            let gram = self.decision_gram(service, id)?.clone();
            let mut value = self.decision_value(service, sphere, &gram)?;
            refresh(service, &gram, &mut value, on)?;
            values.insert(input.field.name.clone(), (id.clone(), value));
        }
        Ok(values)
    }

    /// The chronicle up to the chronolexogram `id`, without it: what the
    /// cell held when it recorded `id`. `id` is a chronolexogram of this
    /// chronicle: both callers of [`Cell::outputs_of_submission`] take it
    /// from [`Cell::grams`]. An id outside the chronicle would yield the
    /// whole of it.
    fn grams_before(&self, id: &str) -> Vec<Gram> {
        self.grams()
            .iter()
            .take_while(|g| g.id != id)
            .cloned()
            .collect()
    }

    /// The chronicle without the decision `except`, if one is given.
    fn grams_but(&self, except: Option<&str>) -> Vec<Gram> {
        self.grams()
            .iter()
            .filter(|g| except != Some(g.id.as_str()))
            .cloned()
            .collect()
    }

    /// The decision value `{basis, taken_on, fields, findings,
    /// outputs}` of the decision `gram`, as the engine builds one (RFC-045 §6),
    /// in the law in force on the day it was recorded: of its outputs those
    /// its decision item names, and of its fields:
    ///
    /// - under `findings`, the deciding authority's findings for this case
    ///   ([`Cell::findings`], from a replay) on the open terms of the
    ///   decision: of the deciding article, and of a policy that fills one of
    ///   its terms and leaves a case to the authority (RFC-048 §2);
    /// - no value a regulation filled: a call anew reads the regulation in
    ///   force on its own day;
    /// - no finding given for an article the decision called: that is
    ///   recorded with the decision that article produced, the new decision;
    /// - under `fields`, the parameters.
    ///
    /// Data derived for the decision is no part of it. A decision the fields
    /// or outputs hold stays its id.
    ///
    /// `taken_on` is the article of the submission the decision refers to:
    /// the one it was taken on. It is not stored; the chronicle gives it.
    /// The engine gives no `taken_on` in a value of `source.article`.
    fn decision_value(
        &self,
        service: &LawExecutionService,
        sphere: &[&dyn SphereCell],
        gram: &Gram,
    ) -> Result<serde_json::Value> {
        let used = self.findings(service, sphere, &gram.id)?;
        let found = gram
            .basis
            .split_once('#')
            .and_then(|(law_id, article)| {
                shape::article_on(service, law_id, article, gram.recorded_on)
            })
            .ok_or_else(|| {
                setup(format!(
                    "the decision '{}' is under {}, which has no version in force on {}",
                    gram.id, gram.basis, gram.recorded_on
                ))
            })?;
        let (law_id, _) = gram.basis.split_once('#').unwrap_or_default();
        let roles = service.article_roles(law_id, found, Some(gram.recorded_on))?;
        let decided = roles
            .concluding()
            .map(|decision| roles.outputs_of(decision))
            .unwrap_or_default();
        let shape = decision_shape_of(service, gram, gram.recorded_on)?;
        let mut fields = Map::new();
        let mut findings = Map::new();
        for (name, value) in &gram.fields {
            if shape.input(name).is_some() {
                fields.insert(name.clone(), value.clone());
            } else if used.contains(name) && shape.finding(name, &self.authority).is_some() {
                findings.insert(name.clone(), value.clone());
            }
        }
        let outputs: Map<String, serde_json::Value> = gram
            .outputs
            .iter()
            .filter(|(name, _)| decided.contains(&name.as_str()))
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect();
        Ok(serde_json::json!({
            "basis": gram.basis,
            "taken_on": self.taken_on(gram)?,
            "fields": fields,
            "findings": findings,
            "outputs": outputs,
        }))
    }

    /// The article of the submission the decision `gram` refers to, in this
    /// chronicle.
    fn taken_on(&self, gram: &Gram) -> Result<&str> {
        gram.refers_to
            .as_deref()
            .and_then(|id| self.grams().iter().find(|g| g.id == id))
            .map(|submission| submission.basis.as_str())
            .ok_or_else(|| {
                setup(format!(
                    "the decision '{}' refers to {:?}, no submission in the chronicle of '{}'",
                    gram.id, gram.refers_to, self.recording_actor
                ))
            })
    }

    /// The decision `value` that output `output` of the decision of
    /// `deciding` gave, taken by its own article on `on` on the submission
    /// `submission`, as the decision on that submission holds it. The cell
    /// records it as well, as a decision of its own that refers to the
    /// decision that took it and falls with it (Awb 8:72, second paragraph;
    /// [`Cell::taken_in_turn`]).
    ///
    /// The cell runs the stages of that article again with the value's
    /// `fields` and `findings`, and fills a date a stage requires with `on`,
    /// or with what an earlier stage gives anew ([`Source::Stage`]), so a hook
    /// at a later stage gives the new decision its own outcome (such as its
    /// own period from its own announcement). The outputs of its decision item must be
    /// those of the value, as a chronicle stores them; otherwise the value
    /// is not this article's decision on these fields. A value that holds
    /// `taken_on` must name the article of `submission`: the new decision
    /// is taken on it. Returns the decision value with what the stages gave:
    /// its `fields` with the dates they filled, its `findings`, and every
    /// output.
    #[allow(clippy::too_many_arguments)]
    fn decided(
        &self,
        service: &LawExecutionService,
        deciding: &DecisionShape,
        output: &str,
        value: &serde_json::Value,
        submission: &Gram,
        answerers: &Answerers<'_>,
        on: NaiveDate,
        law_versions: &mut Vec<RegulationRead>,
    ) -> Result<serde_json::Value> {
        let not_a_decision = || {
            setup(format!(
                "'{output}' of the decision of {} is {value}, no decision value \
                 {{basis, fields, findings, outputs}}",
                deciding.basis()
            ))
        };
        let object = value
            .as_object()
            .filter(|o| shape::is_decision_value(o))
            .ok_or_else(not_a_decision)?;
        let basis = object
            .get("basis")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(not_a_decision)?;
        let part = |key: &str| {
            object
                .get(key)
                .and_then(serde_json::Value::as_object)
                .ok_or_else(not_a_decision)
        };
        let (given_fields, given_findings) = (part("fields")?, part("findings")?);
        let expected = part("outputs")?;
        let (law_id, article) = basis.split_once('#').ok_or_else(not_a_decision)?;
        let shape = decision::derive(service, law_id, article, on)?;
        let mut fields = Values::new();
        for input in &shape.inputs {
            let name = &input.field.name;
            // A policy value of the day of the old decision is no input:
            // the stages read the policy in force on `on`, as for `decide`.
            let value = match input.source {
                Source::Cell => Some(serde_json::Value::String(on.to_string())),
                // A date an earlier stage gives (`Source::Stage`) is that
                // stage's to give anew, as for `decide`: seeded with the old
                // value, a later stage would run on it when the earlier one
                // gives none this time, where the decision is not taken.
                Source::Stage => None,
                _ => given_fields
                    .get(name)
                    .or_else(|| given_findings.get(name))
                    .cloned(),
            };
            if let Some(value) = value {
                fields.insert(name.clone(), value);
            }
        }
        // The value's findings reach the engine as findings, as in `decide`.
        let parameters = engine_values(
            fields
                .iter()
                .filter(|(name, _)| !given_findings.contains_key(*name)),
        )?;
        let mut stage_fields = fields.clone();
        for (name, finding) in given_findings {
            stage_fields
                .entry(name.clone())
                .or_insert_with(|| finding.clone());
        }
        // The new decision is taken on the submission the deciding one is.
        let answerers = answerers.clone().taking_on(Some(&submission.basis));
        let outputs = run_stages(
            service,
            &shape,
            None,
            parameters,
            engine_values(given_findings)?,
            &answerers,
            on,
            &mut stage_fields,
            law_versions,
        )?;
        // The new decision holds no decision it took in turn: the cell
        // keeps one level.
        if let Some(nested) = decision_outputs(service, &shape.law_id, &shape.article, on)
            .into_iter()
            .find(|name| outputs.get(name).is_some_and(|v| !v.is_null()))
        {
            return Err(setup(format!(
                "'{output}' of the decision of {} is a decision under {basis} that takes \
                 a decision in turn ('{nested}'); the cell records one level",
                deciding.basis()
            )));
        }
        // As a chronicle stores them, compared as the engine's `EQUALS`
        // compares records ([`stored::same_held`]).
        let mut same = expected.keys().all(|k| shape.outputs.contains(k));
        for o in &shape.outputs {
            same = same && stored::same_held(outputs.get(o), expected.get(o))?;
        }
        if !same {
            return Err(setup(format!(
                "'{output}' of the decision of {} is a decision under {basis} with outputs \
                 {}, but taken again on these fields that article decides {}",
                deciding.basis(),
                serde_json::Value::Object(expected.clone()),
                serde_json::json!(
                    shape
                        .outputs
                        .iter()
                        .filter_map(|o| Some((o.clone(), outputs.get(o)?.clone())))
                        .collect::<Map<_, _>>()
                )
            )));
        }
        if let Some(taken_on) = object
            .get("taken_on")
            .and_then(serde_json::Value::as_str)
            .filter(|t| *t != submission.basis)
        {
            return Err(setup(format!(
                "'{output}' of the decision of {} is a decision taken on {taken_on}, but the \
                 cell takes it on '{}', under {}",
                deciding.basis(),
                submission.id,
                submission.basis
            )));
        }
        // The findings stay apart from the fields, as in a decision value; a
        // field the value holds stays a field.
        let fields: Map<String, serde_json::Value> = stage_fields
            .into_iter()
            .filter(|(name, _)| {
                given_fields.contains_key(name) || !given_findings.contains_key(name)
            })
            .collect();
        Ok(serde_json::json!({
            "basis": shape.basis(),
            "taken_on": submission.basis,
            "fields": fields,
            "findings": given_findings,
            "outputs": outputs,
        }))
    }

    /// The decision that took `decision` in turn ([`Cell::taken_in_turn`]):
    /// the record it refers to, under another article, that holds a
    /// decision value under the article of `decision`.
    fn taking(&self, decision: &Gram) -> Option<&Gram> {
        let referred = self
            .grams()
            .iter()
            .find(|g| Some(g.id.as_str()) == decision.refers_to.as_deref())?;
        let holds = referred.outputs.values().any(|v| {
            v.get("basis").and_then(serde_json::Value::as_str) == Some(decision.basis.as_str())
        });
        (!referred.is_fact() && referred.basis != decision.basis && holds).then_some(referred)
    }

    /// The record of a decision taken in turn (Awb 7:11, second paragraph):
    /// a decision of its own, of the kind its article takes, with `basis`
    /// the article whose power it rests on and `refers_to` the decision
    /// `taking` that took it, which holds it as `value` too ([`Cell::decided`]).
    /// Its stages ran in `decided`, so the hooks on its act fired; as a
    /// record of its own, a hook that requires a fact on it, such as issuing
    /// what it grants, opens work on it.
    fn taken_in_turn(
        &self,
        service: &LawExecutionService,
        taking: &str,
        value: &serde_json::Value,
        on: NaiveDate,
    ) -> Result<Gram> {
        let part = |key: &str| {
            value
                .get(key)
                .and_then(serde_json::Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        let basis = value
            .get("basis")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_string();
        let (law_id, article) = basis
            .split_once('#')
            .ok_or_else(|| setup(format!("a decision taken in turn rests on '{basis}'")))?;
        let kind = shape::decision_kind_on(service, law_id, article, on)?.ok_or_else(|| {
            setup(format!(
                "{basis}, which a decision taken in turn rests on, takes no decision"
            ))
        })?;
        let mut fields: Values = part("fields").into_iter().collect();
        for (name, finding) in part("findings") {
            fields.entry(name).or_insert(finding);
        }
        Ok(Gram {
            id: uuid::Uuid::now_v7().to_string(),
            kind,
            basis,
            fact: None,
            refers_to: Some(taking.to_string()),
            received: None,
            after: None,
            recording_actor: self.recording_actor.clone(),
            sequence: 0,
            recorded_at: None,
            recorded_on: on,
            moment: None,
            fields,
            missing: Vec::new(),
            outputs: part("outputs").into_iter().collect(),
            law_versions: Vec::new(),
            sources: Vec::new(),
            supplied_dates: Vec::new(),
        })
    }

    /// The application chronolexogram `id` that the decision of `shape` is taken on:
    /// one in this chronicle, of this article and kind, not decided on yet,
    /// or, with `after`, decided on and named by `after` again
    /// ([`Cell::decide_after`]): `after` refers to the last decision on it.
    fn application<'g>(
        &'g self,
        shape: &DecisionShape,
        id: &str,
        after: Option<&str>,
    ) -> Result<&'g Gram> {
        let gram = self.grams().iter().find(|g| g.id == id).ok_or_else(|| {
            refused(format!(
                "there is no chronolexogram '{id}' in the chronicle of '{}'",
                self.recording_actor
            ))
        })?;
        if shape.submission_kind.as_deref() != Some(gram.kind.as_str())
            || shape.application.as_deref() != Some(gram.basis.as_str())
        {
            return Err(refused(format!(
                "chronolexogram '{id}' is a {} under {}, not an {} under {} that {} decides on",
                gram.kind,
                gram.basis,
                shape.submission_kind.as_deref().unwrap_or("application"),
                shape.application.as_deref().unwrap_or("any article"),
                shape.basis()
            )));
        }
        // Only a record of the decision's kind decides on the application;
        // another record that refers to it, such as its withdrawal, does not
        // (RFC-062).
        let last = decisions_on(self.grams(), id)
            .into_iter()
            .rfind(|g| same_kind(&g.kind, &shape.kind));
        match (last, after) {
            // A second decision on one application is recorded as well
            // (RFC-062): which decision stands is for whoever reads the
            // chronicle, not a refusal of the recording.
            (_, None) => Ok(gram),
            (None, Some(after)) => Err(refused(format!(
                "the application '{id}' is not decided on yet, so there is nothing to decide \
                 again after '{after}'"
            ))),
            (Some(decided), Some(after)) => {
                let later = self.grams().iter().find(|g| g.id == after).ok_or_else(|| {
                    refused(format!(
                        "there is no chronolexogram '{after}' in the chronicle of '{}'",
                        self.recording_actor
                    ))
                })?;
                if later.refers_to.as_deref() != Some(decided.id.as_str()) {
                    return Err(refused(format!(
                        "chronolexogram '{after}' refers to {:?}, not to '{}', the last \
                         decision on '{id}'",
                        later.refers_to, decided.id
                    )));
                }
                Ok(gram)
            }
        }
    }
}

/// The cell, in this process, as another cell of its sphere asks it
/// ([`crate::sphere`]): each answer comes from its own chronicle.
impl SphereCell for Cell {
    fn recording_actor(&self) -> &str {
        &self.recording_actor
    }

    fn authority(&self) -> &Authority {
        &self.authority
    }

    /// The cell from its chronicle up to `upto`. Each answer names the
    /// sequence number of the last record it read, so a question up to that
    /// number reads the same records again. A question by day reads what the
    /// cell recorded up to and including it, so a record made later, dated
    /// that day, enters a question asked again by that day (RFC-048 §6).
    fn known(&self, upto: ReadUpTo) -> Box<dyn OpenTermAnswerer + '_> {
        Box::new(self.reader_up_to(upto))
    }

    fn required_of(
        &self,
        service: &LawExecutionService,
        asker: &dyn SphereCell,
        beside: &[&dyn SphereCell],
    ) -> Result<Vec<Required>> {
        let sphere: Vec<&dyn SphereCell> = beside
            .iter()
            .copied()
            .chain(std::iter::once(asker))
            .collect();
        self.required_by_records(service, &sphere, asker.recording_actor())
    }

    fn fact_recorded_on(&self, fact: &str, from: &str, record: &str) -> Result<Option<NaiveDate>> {
        Ok(self.received_for(fact, from, record).map(|g| g.recorded_on))
    }
}

/// Refuse a chronicle in the form from before one act was one record: a
/// decision whose output holds, by its id, a decision it took in turn,
/// recorded as a chronolexogram of its own. Since then the decision holds
/// the decision it took in turn as its value ([`Cell::decide`]), and an
/// output holds no id of a chronolexogram. The cell records that value as a
/// record of its own as well, one that refers to the decision that took it. The cell does not convert such a
/// chronicle; it says what it is, so whoever keeps it can start again.
fn refuse_decision_recorded_in_turn(
    gram: &Gram,
    grams: &[Gram],
    recording_actor: &str,
) -> Result<()> {
    let taken = gram.outputs.iter().find_map(|(name, value)| {
        let id = value.as_str()?;
        grams
            .iter()
            .any(|g| g.id == id && g.id != gram.id)
            .then_some((name, id))
    });
    match taken {
        Some((name, id)) => Err(setup(format!(
            "the chronicle of '{recording_actor}' is in an older form: chronolexogram '{}' \
             holds '{id}' as '{name}', a decision taken in turn recorded as a chronolexogram of \
             its own; a decision now holds such a decision as its value, and the cell does not \
             convert an older chronicle",
            gram.id
        ))),
        None => Ok(()),
    }
}

/// The decisions taken on the submission `id` in `grams`, in their order:
/// those that refer to it. A fact that refers to it is no decision on it,
/// such as a fact the article of a hook on the submission requires
/// (RFC-060).
fn decisions_on<'g>(grams: &'g [Gram], id: &str) -> Vec<&'g Gram> {
    grams
        .iter()
        .filter(|g| !g.is_fact() && g.refers_to.as_deref() == Some(id))
        .collect()
}

/// Who answers the engine in a decision of a cell (RFC-048 §4): the cell itself,
/// and the other cells of the sphere, each as it knew things on the day.
#[derive(Clone)]
struct Answerers<'r> {
    own: &'r dyn OpenTermAnswerer,
    sphere: Vec<&'r dyn OpenTermAnswerer>,
    decides_for: Option<&'r Authority>,
    /// The article of the submission the decision is taken on, for a hook
    /// that reads the decision it fires on, as Awb 3:45 does.
    taken_on: Option<String>,
}

impl<'r> Answerers<'r> {
    fn new(own: &'r dyn OpenTermAnswerer, others: &'r [Box<dyn OpenTermAnswerer + '_>]) -> Self {
        Self {
            own,
            sphere: others
                .iter()
                .map(|r| r.as_ref() as &dyn OpenTermAnswerer)
                .collect(),
            decides_for: None,
            taken_on: None,
        }
    }

    /// These answerers, for a decision taken on a submission under
    /// `taken_on` (`<law>#<article>`); an ex officio decision is taken on
    /// the record it refers to, or on nothing.
    fn taking_on(self, taken_on: Option<&str>) -> Self {
        Self {
            taken_on: taken_on.map(str::to_string),
            ..self
        }
    }

    /// These answerers, for a decision the cell takes for `authority`
    /// ([`decides_for`]).
    fn deciding_for(self, authority: Option<&'r Authority>) -> Self {
        Self {
            decides_for: authority,
            ..self
        }
    }

    /// A call of the engine with `findings` and these answerers.
    fn call(&self, findings: BTreeMap<String, Value>) -> Call<'r> {
        Call {
            taken_on: self.taken_on.clone(),
            findings,
            answerer: Some(self.own),
            decides_for: self.decides_for,
            chronicle: None,
            sphere: self.sphere.clone(),
            refers_to: None,
        }
    }
}

/// The authority a decision on `submission` is taken for (RFC-056): where
/// the submission contests a decision of another cell of `sphere`, as an
/// appeal does (RFC-053), the authority of that cell. A court that decides
/// the case itself takes that authority's decision in its place (Awb 8:72
/// lid 3 onder b), with that authority's policy, and so with its ground to
/// use what other cells answer. The caller asks it only for a decision that
/// may take one in the place of another. `None` for any other submission,
/// and where the cell that took the contested decision is not in `sphere`.
fn decides_for<'c>(submission: &Gram, sphere: &[&'c dyn SphereCell]) -> Option<&'c Authority> {
    let from = &submission.received.as_ref()?.from;
    sphere
        .iter()
        .copied()
        .find(|cell| cell.recording_actor() == from)
        .map(|cell| cell.authority())
}

/// The cells of `sphere` as they answer a decision on `on`: each from
/// what it recorded up to and including that day.
fn known_on<'c>(
    sphere: &[&'c dyn SphereCell],
    on: NaiveDate,
) -> Vec<Box<dyn OpenTermAnswerer + 'c>> {
    sphere
        .iter()
        .map(|cell| cell.known(ReadUpTo::Day(on)))
        .collect()
}

/// A decision taken again ([`Cell::replay`]): the engine's result, what the
/// decision asked for which it was taken again, and what the cell answered.
struct Replayed {
    result: ArticleResult,
    shape: DecisionShape,
    asked: Vec<Asked>,
}

/// Values by name: the fields or the outputs of a chronolexogram.
type Values = BTreeMap<String, serde_json::Value>;

/// Values as the engine takes them ([`stored::from_stored`]).
fn engine_values<'v>(
    values: impl IntoIterator<Item = (&'v String, &'v serde_json::Value)>,
) -> Result<BTreeMap<String, Value>> {
    values
        .into_iter()
        .map(|(k, v)| Ok((k.clone(), stored::from_stored(v)?)))
        .collect()
}

/// What the cell fills in a submission itself, and what it refers to.
#[derive(Debug, Default)]
struct Filled {
    fields: Values,
    refers_to: Option<String>,
    received: Option<Received>,
    /// The record the submission refers to, as a hook on it reads it
    /// (`$act.refers_to`, [`held_of`]). Not stored: the chronicle gives it.
    referred: Option<Referred>,
}

/// A record as an act that refers to it reads it (`$act.refers_to`, schema
/// v0.10.0): its article, its outputs, and everything it and its
/// announcement hold by name ([`held_of`]).
#[derive(Debug)]
struct Referred {
    /// The article it was taken under (`<regulation>#<article>`).
    basis: String,
    /// What the record gave.
    outputs: BTreeMap<String, Value>,
    /// Every field and output of the record and of its announcement, by
    /// name; a value of the record goes before one of its announcement.
    held: BTreeMap<String, Value>,
    /// The variant of the record by its full name, or null when it has
    /// none ([`variant_read`]); `None` when it cannot be established.
    variant: Option<Value>,
}

/// Below schema v0.10.0: the fields of the submission `shape` that the
/// decision `referred` it holds as a field of type `decision`, or its
/// announcement `announced`, holds under the same name, put into `filled`.
/// Gives the names the submitter does not supply: `decisions`, those it
/// took over, and those the decision gives.
fn couple_by_name(
    service: &LawExecutionService,
    shape: &Shape,
    referred: &Gram,
    announced: Option<&Gram>,
    decisions: &[String],
    filled: &mut Filled,
) -> Result<Vec<String>> {
    // What the decision took and gave, in the law it was taken under.
    // The terms this cell answers count only for a decision of its own:
    // for a copy they are the other cell's, which this cell does not
    // hold.
    let taken_on = referred.recorded_on;
    let referred_shape = decision_shape_of(service, referred, taken_on)?;
    let gives = gives(service, &referred_shape, taken_on);
    // What its announcement holds, a record of its own (Awb 3:40,
    // RFC-062), such as the day it was announced and the end of the
    // objection period that runs from it (Awb 6:8).
    let mut from_referred = decisions.to_vec();
    for field in shape.fields.iter().filter(|f| !decisions.contains(&f.name)) {
        let held = referred
            .held(&field.name)
            .or_else(|| announced.and_then(|a| a.held(&field.name)));
        if let Some(value) = held {
            // Coupled by name, so checked as a supplied value is: the
            // two articles may mean another thing by it.
            if !shape::fits(field, value) {
                return Err(setup(format!(
                    "'{}' of the {} of {} comes from decision '{}' under {}, which holds \
                     {value}; that does not fit a {}{:?} ({})",
                    field.name,
                    shape.kind,
                    shape.basis(),
                    referred.id,
                    referred.basis,
                    if field.nullable { "" } else { "non-nullable " },
                    field.type_,
                    field.first_declared_by()
                )));
            }
            filled.fields.insert(field.name.clone(), value.clone());
        } else if !gives.contains(&field.name) {
            continue;
        }
        from_referred.push(field.name.clone());
    }
    Ok(from_referred)
}

/// Whether a hook on a submission of `shape`, under the law in force on
/// `on`, reads the record it refers to as `$act.refers_to`: from schema
/// v0.10.0 (RFC-062).
fn reads_referred(service: &LawExecutionService, shape: &Shape, on: NaiveDate) -> bool {
    service
        .resolver()
        .get_law_for_date(&shape.law_id, Some(on))
        .is_some_and(|law| law.derives_roles())
}

/// The records in `grams` that do not count, each with the records that
/// revoke it ([`LawExecutionService::undone_records`]): a record counts
/// unless a later record that itself counts revokes it.
pub(crate) fn undone_in(
    service: &LawExecutionService,
    grams: &[Gram],
) -> Result<BTreeMap<String, Vec<String>>> {
    Ok(service.undone_records(&crate::reading::chronicle_records(grams)?)?)
}

/// The announcement in `grams` of the decision `id` that counts
/// ([`Cell::announcement_of`]). An announcement a later record revoked no
/// longer makes the decision known (Awb 3:40), so the decision may be
/// announced again. Two count at once only when the revocation of the first
/// is itself revoked: then the first counts again and is the one, because
/// the day of announcement fixes what follows from it, such as the
/// objection period (Awb 6:8).
///
/// Which records count is played from `grams` ([`undone_in`]), and only when
/// a record could revoke an announcement: one that refers to it or names it
/// in a field. Without such a record every announcement counts, and the
/// articles of the other records need not be loaded.
fn announcement_in<'g>(
    service: &LawExecutionService,
    grams: &'g [Gram],
    id: &str,
) -> Result<Option<&'g Gram>> {
    let Some(decision) = grams.iter().find(|g| g.id == id) else {
        return Ok(None);
    };
    let mut announcements = grams.iter().filter(|g| {
        !g.is_fact()
            && g.refers_to.as_deref() == Some(id)
            && g.basis == decision.basis
            && !same_kind(&g.kind, &decision.kind)
    });
    let Some(first) = announcements.next() else {
        return Ok(None);
    };
    let ids: BTreeSet<&str> = [first.id.as_str()]
        .into_iter()
        .chain(announcements.map(|g| g.id.as_str()))
        .collect();
    if !grams.iter().any(|g| names_any(g, &ids)) {
        return Ok(Some(first));
    }
    let undone = undone_in(service, grams)?;
    Ok(grams
        .iter()
        .filter(|g| ids.contains(g.id.as_str()))
        .find(|g| !undone.contains_key(&g.id)))
}

/// Whether `gram` refers to one of `ids` or names one in a field: the only
/// ways a record can revoke another (`revokes: refers_to`, or `revokes:
/// $<parameter>`).
fn names_any(gram: &Gram, ids: &BTreeSet<&str>) -> bool {
    gram.refers_to
        .as_deref()
        .is_some_and(|referred| ids.contains(referred))
        || gram
            .fields
            .values()
            .any(|v| v.as_str().is_some_and(|named| ids.contains(named)))
}

/// The record `refers_to` names in `grams`, as the act that refers to it
/// concerns it: the article it was taken under, what it gave, and what it
/// and its announcement in `grams` hold ([`held_of`]). `grams` is what the
/// cell held when it recorded the act, so the act reads the same when it is
/// computed again.
fn concerned_in(
    service: &LawExecutionService,
    grams: &[Gram],
    refers_to: Option<&str>,
) -> Result<Option<Referred>> {
    refers_to
        .and_then(|id| grams.iter().find(|g| g.id == id))
        .map(|g| held_in(service, grams, g))
        .transpose()
}

/// [`Referred`] of `gram` among `grams`, with its announcement there that
/// counts. Only that one record: what `gram` refers to in turn is not part
/// of it (RFC-062).
fn held_in(service: &LawExecutionService, grams: &[Gram], gram: &Gram) -> Result<Referred> {
    held_of(service, gram, announcement_in(service, grams, &gram.id)?)
}

/// The variant of `record` as a hook reads it (`$act.refers_to.variant`):
/// its full name, or null when it has none. `None` when it cannot be
/// established: the record does not hold the output that gives it, or the
/// article it rests on is not loaded. An act may refer to such a record, and
/// only a hook that reads its variant misses it.
fn variant_read(service: &LawExecutionService, record: &ChronicleRecord) -> Option<Value> {
    service.referred_variant(record).ok().flatten()
}

/// The shape of the article `gram` was recorded under (its `basis`), in the
/// law in force on the day it was recorded.
fn recorded_shape(service: &LawExecutionService, gram: &Gram) -> Result<Shape> {
    let (law_id, article) = gram.basis.rsplit_once('#').ok_or_else(|| {
        setup(format!(
            "chronolexogram '{}' has no basis '<regulation>#<article>'",
            gram.id
        ))
    })?;
    shape::derive(service, law_id, article, gram.recorded_on)
}

/// [`Referred`] of `gram`, with its announcement `announcement` if it has
/// one (Awb 3:40): what the announcement holds, such as the end of the
/// objection period (Awb 6:8), beside what the record holds; a value of the
/// record itself goes before one of the same name.
fn held_of(
    service: &LawExecutionService,
    gram: &Gram,
    announcement: Option<&Gram>,
) -> Result<Referred> {
    let values = |map: &BTreeMap<String, serde_json::Value>| {
        map.iter()
            .map(|(k, v)| Ok((k.clone(), stored::from_stored(v)?)))
            .collect::<Result<BTreeMap<String, Value>>>()
    };
    let outputs = values(&gram.outputs)?;
    let mut held = BTreeMap::new();
    for record in announcement.into_iter().chain([gram]) {
        held.extend(values(&record.fields)?);
        held.extend(values(&record.outputs)?);
    }
    let variant = crate::reading::chronicle_records(std::slice::from_ref(gram))?
        .first()
        .and_then(|record| variant_read(service, record));
    Ok(Referred {
        basis: gram.basis.clone(),
        outputs,
        held,
        variant,
    })
}

/// Take the decision of `shape` on `on` in `service`, with the cell as
/// `answerer` for the terms its reductions fill ([`Reader`]). `fields` is what
/// [`asked`] gathered, and `findings` every finding the authority gave, also
/// for an article the decision calls. The engine gets the findings apart from
/// the parameters (RFC-045 §5), so one applies to every article in the decision
/// that leaves the term to the authority. Returns the fields, with what a
/// policy or a finding filled, and the outputs; adds the regulation versions
/// the stages ran to `law_versions`.
fn take(
    service: &LawExecutionService,
    shape: &DecisionShape,
    mut fields: Values,
    findings: &Map<String, serde_json::Value>,
    answerers: &Answerers<'_>,
    on: NaiveDate,
    law_versions: &mut Vec<RegulationRead>,
) -> Result<(Values, Values)> {
    let parameters = engine_values(
        fields
            .iter()
            .filter(|(name, _)| !findings.contains_key(*name)),
    )?;
    for (name, finding) in findings {
        fields
            .entry(name.clone())
            .or_insert_with(|| finding.clone());
    }
    let outputs = run_stages(
        service,
        shape,
        None,
        parameters,
        engine_values(findings)?,
        answerers,
        on,
        &mut fields,
        law_versions,
    )?;
    Ok((fields, outputs))
}

/// What holds a finding of the deciding authority in the decision `gram`
/// of `shape`: every field that is no parameter of the decision and no
/// value a policy filled. That is a finding on an open term of the decision
/// (of the deciding article, or of a policy that fills one of its terms),
/// or one given for an article it called. A null is none.
fn candidates(shape: &DecisionShape, gram: &Gram) -> Map<String, serde_json::Value> {
    gram.fields
        .iter()
        .filter(|(name, value)| {
            !value.is_null() && shape.input(name).is_none() && !shape.filled(name)
        })
        .map(|(name, value)| (name.clone(), value.clone()))
        .collect()
}

/// Answer the decision value `value` of `gram` again, on `on`, as its
/// article would take it that day: a date a stage of its decision requires
/// of the cell is `on`, as when the cell takes a decision
/// ([`Cell::decided`]). A deciding article that calls that article anew so
/// passes it the stage dates of the day of the decision, not of the day of
/// `gram`.
///
/// What a regulation filled is not in the value ([`Cell::decision_value`]),
/// so the call anew asks it again of the regulation in force that day, and
/// a term the cell answers of the cell, which answers it from the chronicle
/// as the decision reads it.
fn refresh(
    service: &LawExecutionService,
    gram: &Gram,
    value: &mut serde_json::Value,
    on: NaiveDate,
) -> Result<()> {
    let shape = decision_shape_of(service, gram, on)?;
    let fields = value
        .get_mut("fields")
        .and_then(serde_json::Value::as_object_mut)
        .ok_or_else(|| setup(format!("the decision value of '{}' has no fields", gram.id)))?;
    for input in shape.inputs.iter().filter(|i| i.source == Source::Cell) {
        fields.insert(
            input.field.name.clone(),
            serde_json::Value::String(on.to_string()),
        );
    }
    Ok(())
}

/// What the decision of `shape` on the application `applied` asks, from
/// where the law says it comes. What a regulation or the cell fills is left
/// to the engine. An application that lacks what
/// the decision needs (Awb 4:5) is not decided on here: the cell does not
/// guess the value.
fn asked(
    shape: &DecisionShape,
    applied: Option<&Gram>,
    decisions: &BTreeMap<String, (String, serde_json::Value)>,
    supplied: &Map<String, serde_json::Value>,
    on: NaiveDate,
) -> Result<Values> {
    let mut fields = BTreeMap::new();
    for input in &shape.inputs {
        let name = &input.field.name;
        let value = match &input.source {
            Source::Application if decisions.contains_key(name) => {
                decisions.get(name).map(|(_, value)| value.clone())
            }
            Source::Application => match applied.and_then(|a| a.held(name)) {
                Some(value) => Some(value.clone()),
                None => match applied {
                    Some(applied) if applied.missing.contains(name) => {
                        return Err(geweigerd(
                            Weigeringsoort::OntbreektInAanvraag,
                            name,
                            &shape.basis(),
                            format!(
                                "the application '{}' lacks '{name}', which the decision of {} \
                                 needs",
                                applied.id,
                                shape.basis()
                            ),
                        ));
                    }
                    // The moment is no field: the day the cell recorded it.
                    Some(applied) => applied
                        .moment_on(name)
                        .map(|day| serde_json::Value::String(day.to_string())),
                    None => None,
                },
            },
            Source::Supplied => match supplied.get(name) {
                Some(value) => Some(value.clone()),
                None if input.field.nullable => Some(serde_json::Value::Null),
                None => {
                    return Err(geweigerd(
                        Weigeringsoort::BevindingOntbreekt,
                        name,
                        &shape.basis(),
                        format!(
                            "the decision of {} asks '{name}' of the deciding authority ({})",
                            shape.basis(),
                            input.field.first_declared_by()
                        ),
                    ));
                }
            },
            Source::Cell => Some(serde_json::Value::String(on.to_string())),
            // An earlier stage gives it ([`run_stages`]).
            Source::Stage => None,
        };
        if let Some(value) = value {
            fields.insert(name.clone(), value);
        }
    }
    Ok(fields)
}

/// Run the stages of a decision on `on`, with the authority's `findings`
/// for the articles it calls and the cell as `answerer`: add what a policy
/// filled to `fields`, and return the outputs.
#[allow(clippy::too_many_arguments)]
fn run_stages(
    service: &LawExecutionService,
    shape: &DecisionShape,
    wanted: Option<&[&str]>,
    parameters: BTreeMap<String, Value>,
    findings: BTreeMap<String, Value>,
    answerers: &Answerers<'_>,
    on: NaiveDate,
    fields: &mut BTreeMap<String, serde_json::Value>,
    law_versions: &mut Vec<RegulationRead>,
) -> Result<BTreeMap<String, serde_json::Value>> {
    let date = on.to_string();
    let mut outputs: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    let mut parameters = parameters;
    for stage in &shape.stages {
        // A date this stage requires that an earlier stage gave, such as the
        // day of announcement (Awb 3:41): the stage runs with that value,
        // and the record keeps it among its fields. A null is no date: the
        // stage then lacks it, and the decision is not taken.
        for input in shape.inputs.iter().filter(|i| i.source == Source::Stage) {
            let name = &input.field.name;
            if let Some(value) = outputs.get(name).filter(|v| !v.is_null()) {
                parameters.insert(name.clone(), stored::from_stored(value)?);
                fields.insert(name.clone(), value.clone());
            }
        }
        // Every stage computes the decision's outputs, so a hook at a later
        // stage can read them; they are the same at each.
        let call = answerers.call(findings.clone());
        let result = service.execute_stage_in(
            &shape.law_id,
            &shape.article,
            &stage.stage,
            wanted,
            parameters.clone(),
            call,
            &date,
        )?;
        collect_outputs(&result, &mut outputs)?;
        note_versions(service, &result, law_versions)?;
        // What a policy filled of the deciding article's open terms: the
        // gram takes what the engine used.
        for filled in result.open_terms.iter().filter(|f| {
            f.law_id == shape.law_id
                && f.article == shape.article
                && !matches!(f.filled_by, FilledBy::Finding)
        }) {
            if let Some(value) = result.resolved_inputs.get(&filled.term) {
                fields.insert(filled.term.clone(), stored::to_stored(value)?);
            }
        }
    }
    Ok(outputs)
}

/// Whether `value` names an article whose decision, in the law in force on
/// `on`, is of another legal character than `kind`. A value that names no
/// such article is left to [`Cell::decided`], which refuses what is no
/// decision value.
fn of_another_kind(
    service: &LawExecutionService,
    value: &serde_json::Value,
    kind: &str,
    on: NaiveDate,
) -> Result<bool> {
    let Some((law_id, article)) = value
        .get("basis")
        .and_then(serde_json::Value::as_str)
        .and_then(|g| g.split_once('#'))
    else {
        return Ok(false);
    };
    Ok(shape::decision_kind_on(service, law_id, article, on)?
        .is_some_and(|character| !same_kind(&character, kind)))
}

/// The outputs of type `decision` of article `article` of `law_id`, in the
/// law in force on `on`.
fn decision_outputs(
    service: &LawExecutionService,
    law_id: &str,
    article: &str,
    on: NaiveDate,
) -> Vec<String> {
    shape::article_on(service, law_id, article, on)
        .and_then(|article| article.get_execution_spec())
        .and_then(|execution| execution.output.as_ref())
        .into_iter()
        .flatten()
        .filter(|output| output.output_type == ParameterType::Decision)
        .map(|output| output.name.clone())
        .collect()
}

/// What the decision of the article of `decision` asks, in the law in
/// force on `on`.
fn decision_shape_of(
    service: &LawExecutionService,
    decision: &Gram,
    on: NaiveDate,
) -> Result<DecisionShape> {
    let (law_id, article) = decision.basis.split_once('#').ok_or_else(|| {
        setup(format!(
            "chronolexogram '{}' has basis '{}', not <regulation>#<article>",
            decision.id, decision.basis
        ))
    })?;
    decision::derive(service, law_id, article, on)
}

/// The outputs of the articles that take part in the decision of `shape`:
/// what such a decision gives, whether a chronolexogram of it holds them or
/// not.
fn gives(service: &LawExecutionService, shape: &DecisionShape, on: NaiveDate) -> Vec<String> {
    let announcing = shape.announcement.iter().flat_map(|a| &a.stages);
    shape
        .stages
        .iter()
        .chain(announcing)
        .flat_map(|stage| &stage.articles)
        .filter_map(|part| shape::article_on(service, &part.law_id, &part.article_number, on))
        .filter_map(|article| article.get_execution_spec())
        .flat_map(|execution| execution.output.iter().flatten())
        .map(|output| output.name.clone())
        .collect()
}

fn json_date(on: NaiveDate) -> Value {
    Value::from(serde_json::Value::String(on.to_string()))
}

/// Add what an execution gave to `values`. An output an override voids is
/// not in `outputs`.
fn collect_outputs(
    result: &ArticleResult,
    values: &mut BTreeMap<String, serde_json::Value>,
) -> Result<()> {
    for (name, value) in &result.outputs {
        if matches!(
            result.output_provenance.get(name),
            Some(OutputProvenance::Voided { .. })
        ) {
            continue;
        }
        values.insert(name.clone(), stored::to_stored(value)?);
    }
    Ok(())
}

/// Add to `law_versions` what `result` ran that is not there yet: each
/// regulation version whose articles ran, and the version of each
/// reduction whose answer a binding took (RFC-048), which the cell ran
/// apart from the engine's execution. What such a reduction reads in turn
/// is not added. A reduction whose version the service does not hold is an
/// error, so no entry keeps an incomplete list.
fn note_versions(
    service: &LawExecutionService,
    result: &ArticleResult,
    law_versions: &mut Vec<RegulationRead>,
) -> Result<()> {
    let answers = result
        .open_terms
        .iter()
        .filter_map(|filled| match &filled.filled_by {
            FilledBy::Answer { answers, .. } => Some(answers),
            _ => None,
        })
        .flatten();
    let mut read = result.regulations_read.clone();
    for answer in answers {
        let law = service.get_law_version(&answer.law_id, Some(&answer.valid_from))?;
        read.push(RegulationRead::of(law));
    }
    for version in read {
        if !law_versions.contains(&version) {
            law_versions.push(version);
        }
    }
    Ok(())
}

/// Whether `name` is a finding of `authority` on the decision of `shape`:
/// an open term of the decision that nothing fills, judged per case
/// (`decided_per_case_by`) and answered by `authority`.
fn is_finding(shape: &DecisionShape, name: &str, authority: &Authority) -> bool {
    shape.finding(name, authority).is_some()
}

/// Refuse a finding on the open term `name` of the decision of `shape` that
/// another authority answers: the one the term names in its
/// `competent_authority`, or the one that executes its article. The cell
/// of `authority` gives only its own findings.
fn refuse_finding_of_another(
    shape: &DecisionShape,
    name: &str,
    authority: &Authority,
) -> Result<()> {
    let asked: Vec<_> = shape
        .terms
        .iter()
        .filter(|t| t.id == name && t.asks_finding())
        .collect();
    if asked.iter().any(|t| t.answers(authority)) {
        return Ok(());
    }
    let Some(term) = asked.first() else {
        return Ok(());
    };
    let names: Vec<String> = term
        .answered_by
        .iter()
        .map(|n| format!("'{}'", n.name))
        .collect();
    Err(refused(format!(
        "'{name}' of {} is answered by {}, and the cell is '{}'{}; a cell gives only its own \
         findings",
        term.declared_by(),
        names.join(" or "),
        authority.name,
        authority
            .category
            .as_deref()
            .map(|c| format!(" ({c})"))
            .unwrap_or_default()
    )))
}

/// Refuse what is no decision: a chronolexogram on a submission whose
/// article, in the law in force on the day it was recorded, takes a decision
/// of its kind.
fn check_decision(service: &LawExecutionService, gram: &Gram) -> Result<()> {
    let id = &gram.id;
    let found = gram
        .basis
        .split_once('#')
        .and_then(|(law_id, article)| shape::article_on(service, law_id, article, gram.recorded_on))
        .ok_or_else(|| {
            setup(format!(
                "chronolexogram '{id}' is under {}, which has no version in force on {}",
                gram.basis, gram.recorded_on
            ))
        })?;
    let (law_id, _) = gram.basis.split_once('#').unwrap_or_default();
    let roles = service.article_roles(law_id, found, Some(gram.recorded_on))?;
    let takes = roles
        .concluding()
        .and_then(|d| roles.kind(d))
        .is_some_and(|kind| same_kind(kind, &gram.kind));
    if !takes || gram.refers_to.is_none() {
        return Err(refused(format!(
            "chronolexogram '{id}' is a {} under {}, not a decision",
            gram.kind, gram.basis
        )));
    }
    Ok(())
}

/// Refuse what the deciding authority does not supply: a value the
/// decision takes from the application, the policy or the cell, a name the
/// decision does not ask, a value of the wrong type.
fn check_decision_supplied(
    shape: &DecisionShape,
    supplied: &Map<String, serde_json::Value>,
) -> Result<()> {
    let decision = shape.basis();
    for (name, value) in supplied {
        if shape.filled(name) {
            return Err(refused(format!(
                "'{name}' of the decision of {decision} comes from the policy"
            )));
        }
        let input = shape
            .input(name)
            .ok_or_else(|| refused(format!("the decision of {decision} does not ask '{name}'")))?;
        let from = match &input.source {
            Source::Supplied => None,
            Source::Application => Some("the application".to_string()),
            Source::Cell => Some("the cell: it is the day of the decision".to_string()),
            Source::Stage => Some("an earlier stage of the decision".to_string()),
        };
        if let Some(from) = from {
            return Err(refused(format!(
                "'{name}' of the decision of {decision} comes from {from}"
            )));
        }
        // A decision is one in the chronicle, which the cell fills from the
        // submission's `refers_to`; nobody supplies one as a value.
        if input.field.type_ == ParameterType::Decision {
            return Err(refused(format!(
                "'{name}' of the decision of {decision} is a decision; the cell fills it from \
                 the chronolexogram a submission refers to"
            )));
        }
        refuse_decimal_key(name, value)?;
        if !shape::fits(&input.field, value) {
            return Err(geweigerd(
                Weigeringsoort::PastNiet,
                name,
                input.field.first_declared_by(),
                format!(
                    "'{name}' is {value}, which does not fit a {:?} ({})",
                    input.field.type_,
                    input.field.first_declared_by()
                ),
            ));
        }
    }
    Ok(())
}

/// An executogram read back from the chronicle records a fact and nothing
/// else, as [`Cell::record_executogram`] records it: it names its fact, and
/// refers to no chronolexogram, holds no outputs, names no moment and misses
/// nothing. A chronolexogram of another kind names no fact.
/// Its fields are checked against the article that establishes it when it
/// is recorded; the cell opens without the law, so it does not check them
/// again here.
fn check_executogram(gram: &Gram, recording_actor: &str) -> Result<()> {
    // A fact recorded as an act of a kind (an act of a declared kind, schema
    // v0.10.0) holds what the hooks on that act gave; whether its article
    // requires the fact under that kind needs the law, which opening does
    // not have.
    if gram.kind != EXECUTOGRAM {
        return Ok(());
    }
    // The receipt of a copy refers to the decision of the cell it concerns
    // and holds what it received (RFC-053). A fact a record of another cell
    // requested holds that record as `received` and refers to nothing of
    // its own (RFC-061). Since schema v0.8.15 a fact with
    // effects may refer to the record they revoke; that it has effects needs
    // the law, which `Cell::record_executogram_referring` has and opening
    // does not, so opening checks only that the record is earlier.
    let refused_as = |what: &str| {
        Err(setup(format!(
            "executogram '{}' in the chronicle of '{recording_actor}' {what}; an executogram \
             records a fact and nothing else",
            gram.id
        )))
    };
    if gram.after.is_some() {
        return refused_as("names `after`, which only a decision taken again does");
    }
    if gram.fact.is_none()
        || !gram.outputs.is_empty()
        || gram.moment.is_some()
        || !gram.missing.is_empty()
    {
        return Err(setup(format!(
            "executogram '{}' in the chronicle of '{recording_actor}' holds outputs, names a \
             moment or misses a field, or names no fact; an executogram records a fact and \
             nothing else",
            gram.id
        )));
    }
    Ok(())
}

/// Refuse `gram` when it is a fact recorded on request of another cell
/// (RFC-061), holding a record as `received` and referring to nothing of its
/// own, and that record is of this cell itself, or an executogram before it
/// already answers the same record with the same fact: a request is answered
/// once.
fn refuse_request_answered_twice(
    gram: &Gram,
    before: &[Gram],
    recording_actor: &str,
) -> Result<()> {
    let (true, Some(received), None) = (
        gram.is_fact(),
        gram.received.as_ref(),
        gram.refers_to.as_deref(),
    ) else {
        return Ok(());
    };
    if received.from == recording_actor {
        return Err(setup(format!(
            "executogram '{}' in the chronicle of '{recording_actor}' answers its own record \
             '{}' as if another cell requested it",
            gram.id, received.id
        )));
    }
    let twice = before.iter().find(|g| {
        g.is_fact()
            && g.basis == gram.basis
            && g.fact == gram.fact
            && g.refers_to.is_none()
            && g.received.as_ref() == Some(received)
    });
    match twice {
        Some(first) => Err(setup(format!(
            "executogram '{}' in the chronicle of '{recording_actor}' answers '{}' of '{}' \
             again; '{}' answered it",
            gram.id, received.id, received.from, first.id
        ))),
        None => Ok(()),
    }
}

/// Split what whoever records the fact `fact` supplied into its fields and
/// the findings the hooks on its act ask of the deciding authority: for a
/// fact recorded as an act of a kind (RFC-062), every name that is no field
/// of the fact; an executogram holds only its fields.
fn split_findings(
    service: &LawExecutionService,
    fact: &str,
    declared: &[Field],
    supplied: Map<String, serde_json::Value>,
    on: NaiveDate,
) -> Result<(
    Map<String, serde_json::Value>,
    Map<String, serde_json::Value>,
)> {
    if shape::fact_act(service, fact, on)?.is_none() {
        return Ok((supplied, Map::new()));
    }
    Ok(supplied
        .into_iter()
        .partition(|(name, _)| declared.iter().any(|f| &f.name == name)))
}

/// The regelwerk, the article and the name of the fact `fact`
/// (`<regulation>#<article>#<fact>`).
fn fact_article(fact: &str) -> Result<(&str, &str, &str)> {
    let (basis, name) = shape::split_fact(fact)?;
    let (law_id, article) = basis.split_once('#').ok_or_else(|| {
        setup(format!(
            "the fact {fact} has no basis '<regulation>#<article>'"
        ))
    })?;
    Ok((law_id, article, name))
}

/// What the announcement `announcement` of a copied decision holds, as the
/// submission that contests the decision keeps it ([`Received::announced`]).
fn announcement_held(announcement: &Gram) -> BTreeMap<String, serde_json::Value> {
    let mut held = announcement.fields.clone();
    held.extend(announcement.outputs.clone());
    held
}

/// [`Referred`] of the copy of another cell's decision a submission of
/// `shape` holds in its field of type `decision`, from the decision value
/// it keeps (its `fields` and `outputs`) and what the copy's announcement
/// held as `received` keeps it. Its variant is read in the law of the day
/// the decision was taken, as for a decision of this cell.
fn received_referred(
    service: &LawExecutionService,
    shape: &Shape,
    fields: &Values,
    received: &Received,
) -> Result<Option<Referred>> {
    let Some(value) = shape
        .fields
        .iter()
        .filter(|f| f.type_ == ParameterType::Decision)
        .find_map(|f| fields.get(&f.name))
    else {
        return Ok(None);
    };
    let part = |key: &str| {
        value
            .get(key)
            .and_then(serde_json::Value::as_object)
            .into_iter()
            .flatten()
            .map(|(k, v)| Ok((k.clone(), stored::from_stored(v)?)))
            .collect::<Result<BTreeMap<String, Value>>>()
    };
    let outputs = part("outputs")?;
    let mut held = received
        .announced
        .iter()
        .flatten()
        .map(|(k, v)| Ok((k.clone(), stored::from_stored(v)?)))
        .collect::<Result<BTreeMap<String, Value>>>()?;
    held.extend(part("fields")?);
    held.extend(outputs.clone());
    let basis = value
        .get("basis")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| {
            setup(format!(
                "the copy of '{}' of '{}' holds a decision value without a basis",
                received.id, received.from
            ))
        })?
        .to_string();
    let variant = received.decision.as_ref().and_then(|decision| {
        let record = ChronicleRecord {
            id: received.id.clone(),
            kind: decision.kind.clone(),
            basis: basis.clone(),
            fact: None,
            recorded_on: decision.recorded_on,
            refers_to: None,
            fields: BTreeMap::new(),
            outputs: outputs.clone(),
        };
        variant_read(service, &record)
    });
    Ok(Some(Referred {
        basis,
        outputs,
        held,
        variant,
    }))
}

/// The record an act concerns ([`Cell::concerned`]) as the engine takes it.
fn concerning(referred: Option<&Referred>) -> Option<regelrecht_engine::Concerning<'_>> {
    referred.map(|r| regelrecht_engine::Concerning {
        basis: &r.basis,
        outputs: &r.outputs,
        held: &r.held,
        variant: r.variant.as_ref(),
    })
}

/// The values `supplied` for `fields`, whole: every name is a field, every
/// value fits its field, and every field that cannot be absent has a value;
/// one that can be absent and is left out is `null`. `what` names what is
/// recorded, for the errors.
fn whole(
    fields: &[Field],
    supplied: &Map<String, serde_json::Value>,
    what: &str,
) -> Result<Values> {
    for (name, value) in supplied {
        let field = fields
            .iter()
            .find(|f| &f.name == name)
            .ok_or_else(|| refused(format!("the {what} holds no '{name}'")))?;
        refuse_decimal_key(name, value)?;
        if !shape::fits(field, value) {
            return Err(geweigerd(
                Weigeringsoort::PastNiet,
                name,
                field.first_declared_by(),
                format!(
                    "'{name}' is {value}, which does not fit a {}{:?} ({})",
                    if field.nullable { "" } else { "non-nullable " },
                    field.type_,
                    field.first_declared_by()
                ),
            ));
        }
    }
    let mut values = Values::new();
    for field in fields {
        let value = match supplied.get(&field.name) {
            Some(value) => value.clone(),
            None if field.nullable => serde_json::Value::Null,
            None => {
                return Err(refused(format!(
                    "the {what} needs '{}', which is left out",
                    field.name
                )));
            }
        };
        values.insert(field.name.clone(), value);
    }
    Ok(values)
}

/// Refuse what the law does not ask of the submitter, and what comes from
/// the decision the submission refers to (`from_referred`).
fn check_supplied(
    shape: &Shape,
    supplied: &Map<String, serde_json::Value>,
    from_referred: &[String],
) -> Result<()> {
    let submission = shape.basis();
    for (name, value) in supplied {
        if from_referred.contains(name) {
            return Err(refused(format!(
                "'{name}' of the {} of {submission} comes from the decision it refers to",
                shape.kind
            )));
        }
        // The date of the act the cell fills by default; the submitter may
        // give an earlier day ([`act_date`]).
        if shape.dated.contains(name) {
            continue;
        }
        if let Some(moment) = shape.moment.as_ref().filter(|_| shape.is_moment(name)) {
            return Err(refused(format!(
                "'{name}' is the moment that counts ({}); the cell records it",
                moment.declared_by
            )));
        }
        let field = shape.field(name).ok_or_else(|| {
            crate::Error::Geweigerd(crate::Weigering {
                indiening: Some(shape.kind.to_string()),
                ..crate::Weigering::new(
                    Weigeringsoort::NietGevraagd,
                    name,
                    &submission,
                    format!(
                        "the law does not ask '{name}' in the {} of {submission}",
                        shape.kind
                    ),
                )
            })
        })?;
        refuse_decimal_key(name, value)?;
        if !shape::fits(field, value) {
            return Err(geweigerd(
                Weigeringsoort::PastNiet,
                name,
                field.first_declared_by(),
                format!(
                    "'{name}' is {value}, which does not fit a {}{:?} ({})",
                    if field.nullable { "" } else { "non-nullable " },
                    field.type_,
                    field.first_declared_by()
                ),
            ));
        }
    }
    Ok(())
}

/// The date of the act in the field `name` of a record of `what`
/// (`act_date: true` under `act_kinds`, RFC-062): the day the recorder
/// `supplied`, which may not be after `on`, or else `on`, the day the cell
/// records the act. Whether the recorder supplied it.
fn act_date(
    name: &str,
    what: &str,
    supplied: Option<&serde_json::Value>,
    on: NaiveDate,
) -> Result<(serde_json::Value, bool)> {
    let Some(value) = supplied.filter(|v| !v.is_null()) else {
        return Ok((serde_json::Value::String(on.to_string()), false));
    };
    // Stored written out in full, so a date compares as text as well.
    let day = act_day(name, what, value, on)?;
    Ok((serde_json::Value::String(day.to_string()), true))
}

/// The day `value` names as the date `name` of an act of `what`, refused
/// when it is no date or is after `on`, the day the act is recorded.
pub(crate) fn act_day(
    name: &str,
    what: &str,
    value: &serde_json::Value,
    on: NaiveDate,
) -> Result<NaiveDate> {
    let day = value
        .as_str()
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .ok_or_else(|| {
            geweigerd(
                Weigeringsoort::PastNiet,
                name,
                what,
                format!("'{name}' is {value}, which is no date ({what})"),
            )
        })?;
    if day > on {
        return Err(refused(format!(
            "'{name}' of {what} is {day}, after {on}, the day the act is recorded; the date \
             of an act is never later than its recording"
        )));
    }
    Ok(day)
}

/// The dates of the act a recorder supplied for the fact `fact` (see
/// [`act_date`]), apart from the rest of `supplied`. Empty for a fact that
/// performs no act of a kind.
fn split_act_dates(
    service: &LawExecutionService,
    fact: &str,
    supplied: &Map<String, serde_json::Value>,
    on: NaiveDate,
) -> Result<(
    Map<String, serde_json::Value>,
    Map<String, serde_json::Value>,
)> {
    let dated = shape::fact_act(service, fact, on)?.map(|(_, dated)| dated);
    let (dates, rest) = supplied
        .clone()
        .into_iter()
        .partition(|(name, _)| dated.as_ref().is_some_and(|d| d.contains(name)));
    Ok((dates, rest))
}

/// Refuse a supplied value that holds a key the chronicle writes a number
/// under ([`stored::DECIMAL_KEY`], [`stored::FRACTION_KEY`]): read back, it
/// would be a number the submitter never sent.
pub(crate) fn refuse_decimal_key(name: &str, value: &serde_json::Value) -> Result<()> {
    if stored::holds_reserved_key(value) {
        return Err(refused(format!(
            "'{name}' holds the key '{}' or '{}', which the chronicle keeps for a number",
            stored::DECIMAL_KEY,
            stored::FRACTION_KEY
        )));
    }
    Ok(())
}

/// Whether `law` declares schema `version` or later, or names no version
/// (and so is held to the newest).
fn from_version(law: &regelrecht_engine::ArticleBasedLaw, version: (u32, u32, u32)) -> bool {
    law.schema_version()
        .and_then(regelrecht_law_model::parse_schema_version)
        .is_none_or(|v| v >= version)
}

/// Refuse a decision of `grams`, about to follow `earlier` in a chronicle,
/// that revokes a record it is not about (schema v0.8.17): the record an
/// effect of its article names must be one its `refers_to` reaches,
/// directly or through the records it refers to in turn (decision,
/// submission, the decision the submission contests, ...). The cell counts
/// no fixed number of steps and knows no procedure, so a decision on an
/// objection (Awb 7:11) and a decision the court puts in place (Awb 8:72)
/// are held to the same rule. A law under v0.8.16 or earlier keeps what that version
/// allowed.
fn revokes_only_what_it_is_about(
    service: &LawExecutionService,
    earlier: &[Gram],
    grams: &[Gram],
) -> Result<()> {
    for (i, gram) in grams.iter().enumerate() {
        let Some((law_id, number)) = gram.basis.split_once('#') else {
            continue;
        };
        let Some(law) = service
            .resolver()
            .get_law_for_date(law_id, Some(gram.recorded_on))
        else {
            continue;
        };
        if !from_version(law, (0, 8, 17)) {
            continue;
        }
        // The item of the record's kind carries the effects, whatever its
        // role in its procedure.
        let Some(decision) = law
            .find_article_by_number(number)
            .into_iter()
            .flat_map(|a| a.get_produced())
            .find(|p| p.names_kind(&gram.kind))
        else {
            continue;
        };
        let before: Vec<&Gram> = earlier.iter().chain(&grams[..i]).collect();
        for effect in decision.effects() {
            let Some(serde_json::Value::String(target)) = gram.fields.get(effect.revoked()) else {
                continue;
            };
            if !reaches(gram, target, &before) {
                return Err(refused(format!(
                    "the decision of {} revokes '{target}' ({}), which its refers_to does \
                     not reach: a decision revokes only a record it is about",
                    gram.basis, effect.revokes
                )));
            }
        }
    }
    Ok(())
}

/// Whether the `refers_to` of `gram` names `target`, or names a record of
/// `before` that refers to it in turn, and so on.
fn reaches(gram: &Gram, target: &str, before: &[&Gram]) -> bool {
    let mut next = gram.refers_to.as_deref();
    // A chain is at most as long as what was recorded before the record.
    for _ in 0..=before.len() {
        match next {
            Some(id) if id == target => return true,
            Some(id) => {
                next = before
                    .iter()
                    .find(|g| g.id == id)
                    .and_then(|g| g.refers_to.as_deref());
            }
            None => return false,
        }
    }
    false
}

/// The fields of the announcement of decision `gram`, each from where its
/// input says, and the act dates whoever records it gave
/// ([`Cell::announce`]).
fn announcement_fields(
    shape: &DecisionShape,
    announcement: &Announcement,
    gram: &Gram,
    applied: Option<&Gram>,
    supplied: &Map<String, serde_json::Value>,
    on: NaiveDate,
) -> Result<(Values, Vec<String>)> {
    let mut fields: Values = BTreeMap::new();
    let mut supplied_dates = Vec::new();
    for input in &announcement.inputs {
        let name = &input.field.name;
        let value = match input.source {
            Source::Cell => {
                let (value, given) = act_date(name, &shape.basis(), supplied.get(name), on)?;
                if given {
                    supplied_dates.push(name.clone());
                }
                Some(value)
            }
            Source::Application => applied.and_then(|a| a.held(name)).cloned(),
            Source::Stage => gram.outputs.get(name).cloned(),
            // What the authority must give is there
            // ([`DecisionShape::refuse_announcement_supplied`]).
            Source::Supplied => Some(
                supplied
                    .get(name)
                    .cloned()
                    .unwrap_or(serde_json::Value::Null),
            ),
        };
        if let Some(value) = value {
            fields.insert(name.clone(), value);
        }
    }
    Ok((fields, supplied_dates))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;

    fn gram(
        id: &str,
        kind: &str,
        basis: &str,
        refers_to: Option<&str>,
        fields: serde_json::Value,
    ) -> Gram {
        Gram {
            law_versions: Vec::new(),
            id: id.to_string(),
            kind: kind.to_string(),
            basis: basis.to_string(),
            fact: None,
            refers_to: refers_to.map(str::to_string),
            received: None,
            after: None,
            recording_actor: "test_cel".to_string(),
            sequence: 0,
            recorded_at: None,
            sources: Vec::new(),
            recorded_on: NaiveDate::from_ymd_opt(2025, 3, 1).unwrap(),
            moment: None,
            fields: serde_json::from_value(fields).unwrap(),
            missing: Vec::new(),
            outputs: BTreeMap::new(),
            supplied_dates: Vec::new(),
        }
    }

    fn service(version: &str) -> LawExecutionService {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("bdd/fixtures/regulation/test_chronicle_effects/2025-01-01.yaml");
        let yaml = std::fs::read_to_string(path)
            .unwrap()
            .replace("v0.8.17", version);
        let mut service = LawExecutionService::new();
        service.load_law(&yaml).unwrap();
        service
    }

    /// The decision on an objection about x's grant (article 2) may revoke
    /// that grant, but not y's: from v0.8.17 it revokes only a record it is
    /// about, through the objection it was taken on. Under v0.8.16 it may.
    #[test]
    fn a_decision_revokes_only_a_record_its_refers_to_reaches() {
        let earlier = [
            gram(
                "verlening_x",
                "BESCHIKKING",
                "test_chronicle_effects#1",
                None,
                serde_json::json!({}),
            ),
            gram(
                "verlening_y",
                "BESCHIKKING",
                "test_chronicle_effects#1",
                None,
                serde_json::json!({}),
            ),
            gram(
                "bezwaar",
                "BEZWAAR",
                "test_chronicle_effects#2",
                Some("verlening_x"),
                serde_json::json!({}),
            ),
        ];
        let decision = |contested: &str| {
            gram(
                "herroeping",
                "BESCHIKKING",
                "test_chronicle_effects#2",
                Some("bezwaar"),
                serde_json::json!({"bestreden_besluit": contested}),
            )
        };
        let now = service("v0.8.17");
        revokes_only_what_it_is_about(&now, &earlier, &[decision("verlening_x")]).unwrap();
        let err = revokes_only_what_it_is_about(&now, &earlier, &[decision("verlening_y")])
            .expect_err("not about y's grant");
        assert!(
            err.to_string().contains(
                "the decision of test_chronicle_effects#2 revokes 'verlening_y' \
                 (bestreden_besluit), which its refers_to does not reach"
            ),
            "{err}"
        );
        // Among the grams recorded together, an earlier one counts too.
        revokes_only_what_it_is_about(
            &now,
            &earlier[..2],
            &[earlier[2].clone(), decision("verlening_x")],
        )
        .unwrap();
        // A decision without refers_to reaches nothing.
        let mut loose = decision("verlening_x");
        loose.refers_to = None;
        assert!(revokes_only_what_it_is_about(&now, &earlier, &[loose]).is_err());
        // v0.8.16 keeps what it allowed.
        revokes_only_what_it_is_about(&service("v0.8.16"), &earlier, &[decision("verlening_y")])
            .unwrap();
    }
}
