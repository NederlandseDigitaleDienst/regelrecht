//! What the cell records a decision on an application with, derived from
//! the law (RFC-045 §5).
//!
//! An article that establishes an application and decides on it follows a
//! procedure (RFC-008). The decision runs at the stage that performs it and
//! is made known at the stage after it that performs the announcement, as
//! the stages name their act (schema v0.10.0, RFC-062), or at BESLUIT and
//! BEKENDMAKING in a procedure written earlier; at each, the engine names the articles
//! that take part ([`LawExecutionService::procedure_stage`]). The cell runs
//! them with, in this order of preference:
//!
//! 1. the application: a parameter of the deciding article, or one the
//!    application holds or gives (a hook's output) by the same name, or the
//!    parameter of its moment, such as the receipt (Awb 4:13);
//! 2. what the deciding authority supplies, such as a parameter of a hook the
//!    application does not hold;
//! 3. for a date a later stage requires, what an earlier stage gave by that
//!    name, such as the day of announcement that a hook gives from the
//!    executor's policy (Awb 3:41); otherwise the day of the decision.
//!
//! A field the kind of act of a stage marks with `act_date: true` (under
//! `act_kinds`) gets the date of the act: the day the cell records the
//! decision. In a procedure whose stages name their act,
//! a requirement that is neither such a date nor given by an earlier stage
//! is the deciding authority's to supply; the fallback to the day of the
//! decision holds only for a procedure written before v0.10.0.
//!
//! The cell takes no day of announcement of its own where the law gives
//! one: a decision whose earlier stage gives no such day is not taken.
//!
//! An open term is no input. A policy that fills it (`implements`) is the
//! engine's to run, and its value is the term's (RFC-048 §2). A term that
//! nothing fills and that the law or policy marks as judged per case
//! (`decided_per_case_by`) is a finding, which the cell keeps among the
//! fields. It is the finding of the authority that answers the term: the
//! one its `competent_authority` names, else the one that executes the
//! article. Which terms those are, and who answers each, the engine says
//! ([`LawExecutionService::decision_terms`]). What a process asks of whom,
//! and when, is not the cell's.

use chrono::NaiveDate;
use regelrecht_engine::{
    Authority, DecisionTerm, LawExecutionService, ParameterType, ProcedureDefinition,
    ProcedureStage,
};
use regelrecht_law_model::same_kind;
use regelrecht_law_model::{Article, legacy_submission_kind};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::HashMap;

use crate::error::{Result, Weigeringsoort, geweigerd, refused, setup};
use crate::shape::{self, Field, add_field, article_on};

/// The stages a decision runs in a procedure whose stages name no act
/// (written before schema v0.10.0), in order: the first of these pairs that
/// the procedure of its article holds. A procedure whose stages name their
/// act says it itself ([`decision_stages`]). For a beschikking the decision itself
/// (Awb 1:3) and the announcement without which it has no effect (Awb 3:40);
/// for the judgment of an administrative court the judgment (Awb 8:70) and
/// the copy that the clerk makes available to the parties (Awb 8:79, RFC-053).
/// A date the first stage requires is the day of the decision. A date a
/// later stage requires is what an earlier stage gave under that name
/// ([`Source::Stage`]), where one of its hooks gives it, such as the day of
/// announcement from the executor's policy (Awb 3:41). Where such a hook
/// gives no value, the later stage lacks the date and the decision is not
/// taken. Only where no hook of an earlier stage declares it, the cell takes
/// the day of the decision: an assumption of the cell, not of the law, that
/// a rulework without such a hook leaves to it. A later stage that requires a date by a name an
/// earlier stage requires too, while a hook from that earlier stage on gives
/// it, is a setup error: those are two dates, which the rulework must give
/// two names.
pub const STAGES: [[&str; 2]; 2] = [["BESLUIT", "BEKENDMAKING"], ["UITSPRAAK", "TOEZENDING"]];

/// The names of the stages a decision of kind `kind` runs in `procedure`, in
/// order, and how many of them are the decision itself. Where the stages
/// name their act (schema v0.10.0, RFC-062): the stage that performs an act
/// of `kind` under `reference` (`<law>#<article>`), which is the decision,
/// then every later stage that performs an act of another kind, such as its
/// announcement, which the cell records apart
/// ([`DecisionShape::announcement`]). From schema v0.10.0 an objection
/// follows a template of its own (RFC-062); a procedure below that version
/// (`legacy`) is lifted by ending the run at a stage that performs a
/// submission, which started a run of its own there. A stage without an act, such
/// as a waiting period, is passed over. The cell records them as one record
/// of the decision. Otherwise the first pair of [`STAGES`] the procedure
/// holds, or the first pair outside a procedure.
fn decision_stages(
    procedure: Option<&ProcedureDefinition>,
    kind: &str,
    reference: &str,
    legacy: bool,
) -> Result<(Vec<String>, usize)> {
    let Some(procedure) = procedure else {
        return Ok((STAGES[0].iter().map(|s| (*s).to_string()).collect(), 2));
    };
    if !procedure.names_acts() {
        let held: Vec<&str> = procedure.stages.iter().map(|s| s.name.as_str()).collect();
        let pair = STAGES
            .iter()
            .find(|pair| pair.iter().all(|stage| held.contains(stage)))
            .unwrap_or(&STAGES[0]);
        return Ok((pair.iter().map(|s| (*s).to_string()).collect(), 2));
    }
    // A procedure may hold two decisions of one kind, each the item of its
    // own article (RFC-062): the stage of this one is the one under
    // `reference`.
    let performs =
        |s: &regelrecht_engine::Stage| s.kind.as_deref().is_some_and(|act| same_kind(act, kind));
    let at = procedure
        .stage_performing(reference, performs)
        .and_then(|own| procedure.stages.iter().position(|s| std::ptr::eq(s, own)))
        .ok_or_else(|| {
            setup(format!(
                "{reference} follows procedure '{}', which has no stage that performs \
                 an act of kind {kind}",
                procedure.id
            ))
        })?;
    let mut names = vec![procedure.stages[at].name.clone()];
    for stage in &procedure.stages[at + 1..] {
        match stage.kind.as_deref() {
            Some(act) if legacy && legacy_submission_kind(act) => break,
            // Another decision of the procedure, of another article, is
            // taken in a run of its own.
            Some(act) if !legacy && same_kind(act, kind) => {}
            Some(_) => names.push(stage.name.clone()),
            None => {}
        }
    }
    Ok((names, 1))
}

/// Whether the stages of `procedure` name the act they perform (schema
/// v0.10.0, RFC-062).
fn names_acts(procedure: Option<&ProcedureDefinition>) -> bool {
    procedure.is_some_and(|p| p.names_acts())
}

/// The names of the outputs the hooks of `stage` give, in the law in force
/// on `day`.
fn hook_outputs(
    service: &LawExecutionService,
    stage: &ProcedureStage,
    day: NaiveDate,
) -> Vec<String> {
    stage
        .articles
        .iter()
        .filter(|part| part.hook_point.is_some())
        .filter_map(|part| article_on(service, &part.law_id, &part.article_number, day))
        .flat_map(|article| article.get_outputs().iter().map(|o| o.name.clone()))
        .collect()
}

/// Where the cell takes the value of a parameter of a decision from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "from", rename_all = "snake_case")]
pub enum Source {
    /// The application the decision is taken on (the chronolexogram's `refers_to`).
    Application,
    /// What the deciding authority supplies when it takes the decision.
    Supplied,
    /// The cell: the day it records the decision, for a field the kind of
    /// act of a stage marks with `act_date: true` (schema v0.10.0, RFC-062).
    Cell,
    /// An earlier stage of the decision: the output of that name a hook of
    /// it gave, such as the day of announcement (Awb 3:41).
    Stage,
}

/// A parameter of the decision, with where the cell takes it from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Input {
    #[serde(flatten)]
    pub field: Field,
    pub source: Source,
}

/// What a decision on an application holds, as the law in force on a day
/// says.
#[derive(Debug, Clone, PartialEq)]
pub struct DecisionShape {
    /// The kind of the record of the decision: the kind of act of its item,
    /// such as `BESLUIT` (schema v0.10.0, RFC-062), or below v0.10.0 the
    /// legal character (`produces.legal_character`), such as `BESCHIKKING`.
    pub kind: String,
    pub law_id: String,
    pub article: String,
    /// The kind of application it decides on, such as `AANVRAAG`; none for
    /// a decision taken ex officio ([`derive_ex_officio`]).
    pub submission_kind: Option<String>,
    /// The article that establishes that application, `<regulation>#<article>`:
    /// the one whose submission asks for this decision (`requests`), or this
    /// article in the object form; none for a decision taken ex officio.
    pub application: Option<String>,
    /// The stages the decision runs, as the engine names them: the stage
    /// that performs it, and in a procedure whose stages name no act the
    /// announcement after it ([`STAGES`]).
    pub stages: Vec<ProcedureStage>,
    /// The parameters the stages ask, the deciding article first.
    pub inputs: Vec<Input>,
    /// Where the stages name their act (schema v0.10.0, RFC-062): the
    /// announcement of the decision, a record of its own that refers to it
    /// ([`Cell::announce`]). Empty in a procedure whose stages name no act,
    /// where the decision holds its announcement.
    ///
    /// [`Cell::announce`]: crate::Cell::announce
    pub announcement: Option<Announcement>,
    /// The outputs of the decision (its item in `produces`): what it decides.
    pub outputs: Vec<String>,
    /// The open terms the decision may need, as the engine names them
    /// ([`LawExecutionService::decision_terms`]): of the deciding article,
    /// and of each article that fills one of them.
    pub terms: Vec<DecisionTerm>,
}

/// What the announcement of a decision runs and asks: the stages after the
/// decision that perform an act, such as BEKENDMAKING (Awb 3:40, 3:41), and
/// the parameters those ask that the decision does not hold.
#[derive(Debug, Clone, PartialEq)]
pub struct Announcement {
    /// The kind of act, the act of its first stage, such as `BEKENDMAKING`.
    pub kind: String,
    pub stages: Vec<ProcedureStage>,
    pub inputs: Vec<Input>,
}

impl Announcement {
    pub fn input(&self, name: &str) -> Option<&Input> {
        self.inputs.iter().find(|i| i.field.name == name)
    }
}

impl DecisionShape {
    /// The deciding article, `<regulation>#<article>`.
    pub fn basis(&self) -> String {
        format!("{}#{}", self.law_id, self.article)
    }

    /// Refuse what the deciding authority gives the announcement of this
    /// decision ([`Cell::announce`](crate::Cell::announce)) where it does
    /// not fit: a name that is no parameter of the announcement, a
    /// parameter the authority must give and does not, or a date of the
    /// act that is no date, is after `on`, the day it is recorded, or is
    /// before `decided_on`, the day of the decision. A caller that
    /// decides and announces at once checks this before it decides, so a
    /// refused announcement leaves no decision behind that never counts
    /// (Awb 3:40).
    ///
    /// # Errors
    ///
    /// The first misfit, as [`Cell::announce`](crate::Cell::announce)
    /// refuses it; none when the procedure records no announcement apart.
    pub fn refuse_announcement_supplied(
        &self,
        supplied: &Map<String, Value>,
        decided_on: NaiveDate,
        on: NaiveDate,
    ) -> Result<()> {
        let Some(announcement) = &self.announcement else {
            return Ok(());
        };
        // Nothing is announced before it exists.
        for input in announcement
            .inputs
            .iter()
            .filter(|i| i.source == Source::Cell)
        {
            let name = &input.field.name;
            let Some(value) = supplied.get(name).filter(|v| !v.is_null()) else {
                continue;
            };
            let day = crate::cell::act_day(name, &self.basis(), value, on)?;
            if day < decided_on {
                return Err(refused(format!(
                    "'{name}' of the {} of the decision of {} is {day}, before {decided_on}, \
                     the day of the decision it announces",
                    announcement.kind,
                    self.basis()
                )));
            }
        }
        if let Some(name) = supplied.keys().find(|n| announcement.input(n).is_none()) {
            return Err(refused(format!(
                "'{name}' is no parameter of the {} of the decision of {}",
                announcement.kind,
                self.basis()
            )));
        }
        let missing = announcement.inputs.iter().find(|i| {
            i.source == Source::Supplied
                && !i.field.nullable
                && !supplied.contains_key(&i.field.name)
        });
        match missing {
            Some(input) => Err(geweigerd(
                Weigeringsoort::BevindingOntbreekt,
                &input.field.name,
                &self.basis(),
                format!(
                    "the {} of the decision of {} asks '{}' of the deciding authority ({})",
                    announcement.kind,
                    self.basis(),
                    input.field.name,
                    input.field.first_declared_by()
                ),
            )),
            None => Ok(()),
        }
    }

    pub fn input(&self, name: &str) -> Option<&Input> {
        self.inputs.iter().find(|i| i.field.name == name)
    }

    /// The finding `name` the decision may take from `authority`: an open
    /// term that nothing fills, of the deciding article or of a policy that
    /// fills one of its terms, judged per case and answered by `authority`
    /// ([`DecisionTerm::is_finding`]).
    pub fn finding(&self, name: &str, authority: &Authority) -> Option<&DecisionTerm> {
        self.terms
            .iter()
            .find(|t| t.id == name && t.is_finding(authority))
    }

    /// Split what the deciding authority gives when it takes the decision
    /// into what it supplies and its findings, as [`Cell::decide`] takes
    /// them: a parameter of the decision is supplied, anything else is a
    /// finding. Who may give each, and whether it fits, `decide` checks
    /// after the split, so `decide` still refuses a parameter the
    /// application holds, and a finding of another authority.
    ///
    /// [`Cell::decide`]: crate::Cell::decide
    pub fn split(&self, given: &Map<String, Value>) -> (Map<String, Value>, Map<String, Value>) {
        given
            .clone()
            .into_iter()
            .partition(|(name, _)| self.input(name).is_some())
    }

    /// Split what the deciding authority gives into what the decision takes
    /// and what its announcement asks ([`Announcement::input`]), as
    /// [`Cell::decide`] and [`Cell::announce`] take them. Without an
    /// announcement of its own, everything is the decision's.
    ///
    /// [`Cell::decide`]: crate::Cell::decide
    /// [`Cell::announce`]: crate::Cell::announce
    pub fn split_announcement(
        &self,
        given: &Map<String, Value>,
    ) -> (Map<String, Value>, Map<String, Value>) {
        given.clone().into_iter().partition(|(name, _)| {
            self.input(name).is_some()
                || self
                    .announcement
                    .as_ref()
                    .is_none_or(|a| a.input(name).is_none())
        })
    }

    /// Whether a regulation fills the open term `name` of the deciding
    /// article (`implements`): the engine resolves it, and the cell records
    /// the value it used.
    pub fn filled(&self, name: &str) -> bool {
        self.terms.iter().any(|t| {
            t.id == name
                && t.law_id == self.law_id
                && t.article == self.article
                && !t.filled_by.is_empty()
        })
    }
}

/// The field a finding on `term` takes: of its type, absent only where the
/// term is not required and has no default, declared by its article.
pub fn finding_field(term: &DecisionTerm) -> Field {
    Field {
        name: term.id.clone(),
        type_: term.term_type,
        nullable: !term.required && !term.has_default,
        declared_by: vec![term.declared_by()],
        columns: None,
    }
}

/// Derive what the decision of article `article` of `law_id` on its
/// application asks, in the law in force on `day`.
pub fn derive(
    service: &LawExecutionService,
    law_id: &str,
    article: &str,
    day: NaiveDate,
) -> Result<DecisionShape> {
    derive_shape(service, law_id, article, day, true)
}

/// [`derive`] for a decision taken on no application (ex officio), such as
/// a withdrawal: the authority supplies every parameter, and the cell the
/// dates its stages require.
pub fn derive_ex_officio(
    service: &LawExecutionService,
    law_id: &str,
    article: &str,
    day: NaiveDate,
) -> Result<DecisionShape> {
    derive_shape(service, law_id, article, day, false)
}

fn derive_shape(
    service: &LawExecutionService,
    law_id: &str,
    article: &str,
    day: NaiveDate,
    on_application: bool,
) -> Result<DecisionShape> {
    let reference = format!("{law_id}#{article}");
    let deciding = article_on(service, law_id, article, day)
        .ok_or_else(|| refused(format!("{reference} has no version in force on {day}")))?;
    let roles = service.article_roles(law_id, deciding, Some(day))?;
    // The item the article concludes with is the decision; its kind of act,
    // such as BESLUIT, is the kind of the record (RFC-062).
    let decision = roles.concluding();
    if decision.is_none() {
        // An article whose items do not compose into a procedure, such as
        // one with two starts, says why (RFC-062).
        service.decision_requested_by(law_id, deciding, Some(day))?;
    }
    let kind = decision
        .and_then(|p| roles.kind(p))
        .map(str::to_string)
        .ok_or_else(|| refused(format!("{reference} takes no decision")))?;
    // The application it decides on: the submission that asks for this
    // decision with `requests` (RFC-045 §1), in this article or another.
    let date = day.to_string();
    let application = if on_application {
        let applications = service.applications_for(law_id, article, &date)?;
        let application_reference = match applications.as_slice() {
            [one] => one.clone(),
            [] => {
                return Err(refused(format!(
                    "{reference}: no application asks for this decision (produces requests)"
                )));
            }
            several => {
                return Err(refused(format!(
                    "{reference}: several applications ask for this decision ({}); the cell \
                     decides on one kind of application per decision",
                    several.join(", ")
                )));
            }
        };
        let (application_law, application_article) = application_reference
            .split_once('#')
            .ok_or_else(|| setup(format!("'{application_reference}' is no article reference")))?;
        let shape = shape::derive(service, application_law, application_article, day)?;
        Some((application_reference, shape))
    } else {
        None
    };
    let procedure = service.procedure_of(law_id, deciding, Some(day))?;
    let by_act = names_acts(procedure.as_ref());
    let legacy = service
        .resolver()
        .get_law_for_date(law_id, Some(day))
        .is_some_and(|law| !law.derives_roles());
    let (names, deciding_stages) = decision_stages(procedure.as_ref(), &kind, &reference, legacy)?;
    let mut stages = names
        .iter()
        .map(|stage| service.procedure_stage(law_id, article, stage, &date))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    // The decision's outputs: what it decides.
    let outputs: Vec<&str> = decision.map(|d| roles.outputs_of(d)).unwrap_or_default();
    // What the execution supplies at every stage of the decision: those, and
    // the data derived for it (RFC-045 §1). A hook may read either as a
    // parameter; it is no field of the decision.
    let computed: Vec<&str> = outputs
        .iter()
        .copied()
        .chain(decision.map(|d| roles.derived_of(d)).unwrap_or_default())
        .collect();

    let mut fields: Vec<Field> = Vec::new();
    let mut sources: HashMap<String, Source> = HashMap::new();
    // What the hooks of the stages run so far give, with the stage that
    // gave it: a later stage takes a date it requires from these when one of
    // them has that name.
    let mut given_before: Vec<(String, usize)> = Vec::new();
    // Per date a stage required, the first stage that required it.
    let mut required_at: HashMap<String, (usize, String)> = HashMap::new();
    // Per field, the first stage that asked it.
    let mut asked_at: HashMap<String, usize> = HashMap::new();
    for (at, stage) in stages.iter().enumerate() {
        for part in &stage.articles {
            let declared_by = format!("{}#{}", part.law_id, part.article_number);
            let found = article_on(service, &part.law_id, &part.article_number, day)
                .ok_or_else(|| setup(format!("{declared_by} has no version in force on {day}")))?;
            let of_an_act = if part.hook_point.is_some() {
                act_fields(service, &declared_by, found, day)?
            } else {
                Vec::new()
            };
            for p in found
                .get_execution_spec()
                .and_then(|e| e.parameters.as_ref())
                .into_iter()
                .flatten()
            {
                if part.hook_point.is_some() && computed.contains(&p.name.as_str()) {
                    continue;
                }
                // A hook's decision is the decision it fires on, which the
                // engine hands it: no field of the decision.
                if part.hook_point.is_some()
                    && p.param_type == ParameterType::Decision
                    && fires_on_a_decision(found)
                {
                    continue;
                }
                let source = if application.as_ref().is_some_and(|(_, a)| {
                    a.field(&p.name).is_some()
                        || a.given.contains(&p.name)
                        || a.dated.contains(&p.name)
                        || a.is_moment(&p.name)
                }) {
                    Source::Application
                } else {
                    Source::Supplied
                };
                // What a hook leaves to a required fact of a declared kind,
                // whoever records that act supplies (RFC-062); the deciding
                // authority is not asked it. Only a nullable parameter: the
                // hook runs at the decision without it.
                if source == Source::Supplied
                    && p.nullable == Some(true)
                    && of_an_act.contains(&p.name.as_str())
                {
                    continue;
                }
                add_field(&mut fields, Field::of(p, declared_by.clone()), &reference)?;
                sources.entry(p.name.clone()).or_insert(source);
                asked_at.entry(p.name.clone()).or_insert(at);
            }
        }
        let required_by = format!("{} stage {}", stage.procedure_id, stage.stage);
        for req in &stage.requires {
            // Where the value comes from: the cell for a field marked
            // `act_date` on the stage's kind of act (RFC-062); else what an earlier stage gave by that
            // name, also where a hook asks it as a parameter (Awb 6:8); else,
            // in a procedure whose stages name their act, the deciding
            // authority.
            // Only in a procedure written before v0.10.0 does the cell take
            // the day of the decision for a date nothing gives.
            let source = if stage.act_date.contains(&req.name) {
                Source::Cell
            } else if given_before.iter().any(|(name, _)| *name == req.name) {
                Source::Stage
            } else if by_act {
                Source::Supplied
            } else {
                Source::Cell
            };
            if source != Source::Supplied && req.req_type != ParameterType::Date {
                return Err(setup(format!(
                    "{required_by} requires '{}', a {:?}; the cell fills only a date \
                     (the day of the decision)",
                    req.name, req.req_type
                )));
            }
            let field = Field {
                name: req.name.clone(),
                type_: req.req_type,
                nullable: false,
                declared_by: vec![required_by.clone()],
                columns: None,
            };
            add_field(&mut fields, field, &reference)?;
            asked_at.entry(req.name.clone()).or_insert(at);
            // A date an earlier stage required and a hook from that stage on
            // gives is two dates under one name: the hook's would silently
            // replace the earlier stage's.
            if let Some((first, first_by)) = required_at.get(&req.name)
                && given_before
                    .iter()
                    .any(|(name, by)| *name == req.name && by >= first)
            {
                return Err(setup(format!(
                    "{required_by} and {first_by} both require '{}', and a hook of \
                     {first_by} or of a later stage gives it: those are two different \
                     dates, which the rulework must give two names",
                    req.name
                )));
            }
            required_at
                .entry(req.name.clone())
                .or_insert_with(|| (at, required_by.clone()));
            sources.insert(req.name.clone(), source);
        }
        given_before.extend(
            hook_outputs(service, stage, day)
                .into_iter()
                .map(|name| (name, at)),
        );
    }
    // For no instance in particular: the cell does not pass its identity to
    // the law, so a policy scoped by `gemeente_code` is not found (an open
    // point of RFC-048).
    let terms = service.decision_terms(law_id, article, &date, &HashMap::new())?;
    let (inputs, announced): (Vec<Input>, Vec<Input>) = fields
        .into_iter()
        .map(|field| {
            let source = sources.remove(&field.name).unwrap_or(Source::Supplied);
            Input { field, source }
        })
        .partition(|input| asked_at.get(&input.field.name).copied().unwrap_or(0) < deciding_stages);
    let announcing = stages.split_off(deciding_stages.min(stages.len()));
    let announcement = announcing.first().and_then(|first| {
        let act = procedure?
            .stages
            .iter()
            .find(|s| s.name == first.stage)?
            .kind
            .clone()?;
        Some(Announcement {
            kind: act,
            stages: announcing.clone(),
            inputs: announced.clone(),
        })
    });
    Ok(DecisionShape {
        kind,
        law_id: law_id.to_string(),
        article: article.to_string(),
        submission_kind: application.as_ref().map(|(_, a)| a.kind.clone()),
        application: application.map(|(reference, _)| reference),
        stages,
        inputs,
        announcement,
        outputs: outputs.iter().map(|o| (*o).to_string()).collect(),
        terms,
    })
}

/// The parameters `article` (`declared_by`) names on a fact it requires
/// that is an act of a declared kind ([`shape::fact_act`]): whoever records
/// that act supplies them.
///
/// # Errors
///
/// Refused as [`shape::fact_act`] is.
fn act_fields<'a>(
    service: &LawExecutionService,
    declared_by: &str,
    article: &'a Article,
    day: NaiveDate,
) -> Result<Vec<&'a str>> {
    let mut names = Vec::new();
    let (law_id, number) = declared_by.split_once('#').unwrap_or((declared_by, ""));
    for required in article.get_facts() {
        let Some(fact) = required.fact_reference(law_id, number) else {
            continue;
        };
        // A kind recorded by its kind alone carries no parameters; asking
        // for it could only fail where another regelwerk computes the kind.
        if required.kind.is_none()
            || required.by_kind_alone
            || shape::fact_act(service, &fact, day)?.is_none()
        {
            continue;
        }
        names.extend(required.parameters.iter().flatten().map(String::as_str));
    }
    Ok(names)
}

/// Whether `article` is a hook that reads the record it fires on: the engine
/// hands its parameter of type `decision` the decision it fires on, and a
/// hook on an act (RFC-062) the record of that act.
fn fires_on_a_decision(article: &regelrecht_law_model::Article) -> bool {
    article.get_hooks().is_some_and(|hooks| {
        hooks
            .iter()
            .any(|h| h.applies_to.legal_character.is_some() || h.applies_to.kind.is_some())
    })
}

#[cfg(test)]
mod hook_decision_tests {
    use super::fires_on_a_decision;
    use regelrecht_law_model::Article;

    fn article(applies_to: &str) -> Article {
        let yaml = format!(
            "number: '1'\ntext: Een hook.\nmachine_readable:\n  hooks:\n    - hook_point: pre_actions\n      applies_to: {applies_to}\n"
        );
        serde_yaml_ng::from_str(&yaml).unwrap_or_else(|e| panic!("{e}"))
    }

    /// A hook on a decision asks its other parameters as fields of the
    /// decision; only its parameter of type `decision` is handed it.
    #[test]
    fn a_hook_on_a_decision_asks_its_other_parameters() {
        let law = r#"
$id: hook_fields_law
regulatory_layer: WET
publication_date: '2025-01-01'
procedure:
  - id: besluit
    default: true
    applies_to: {legal_character: BESCHIKKING}
    stages:
      - {name: BESLUIT}
      - {name: BEKENDMAKING}
articles:
  - number: '1'
    text: Het besluit.
    machine_readable:
      execution:
        produces: {legal_character: BESCHIKKING}
        output: [{name: toegekend, type: boolean}]
        actions: [{output: toegekend, value: true}]
  - number: '2'
    text: Een eis bij het besluit.
    machine_readable:
      hooks: [{hook_point: post_actions, applies_to: {legal_character: BESCHIKKING, stage: BESLUIT}}]
      execution:
        parameters:
          - {name: besluit, type: decision, required: false}
          - {name: grond, type: string, required: false}
        output: [{name: vermeld, type: string, nullable: true}]
        actions: [{output: vermeld, value: $grond}]
"#;
        let mut service = regelrecht_engine::LawExecutionService::new();
        service.load_law(law).unwrap_or_else(|e| panic!("{e}"));
        let day = chrono::NaiveDate::from_ymd_opt(2025, 6, 1).unwrap();
        let shape = super::derive_ex_officio(&service, "hook_fields_law", "1", day)
            .unwrap_or_else(|e| panic!("{e}"));
        let names: Vec<&str> = shape.inputs.iter().map(|i| i.field.name.as_str()).collect();
        assert!(names.contains(&"grond"), "{names:?}");
        assert!(!names.contains(&"besluit"), "{names:?}");
    }

    /// Only a hook on a decision gets the decision it fires on, and a hook on
    /// an act the record of that act (RFC-062), so only their parameter of
    /// type `decision` is no field of the decision.
    #[test]
    fn only_a_hook_on_a_decision_fires_on_a_decision() {
        assert!(fires_on_a_decision(&article(
            "{legal_character: BESCHIKKING}"
        )));
        assert!(!fires_on_a_decision(&article("{submission: AANVRAAG}")));
        assert!(fires_on_a_decision(&article("{kind: AANVRAAG}")));
    }
}
