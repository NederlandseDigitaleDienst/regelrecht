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

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use regelrecht_engine::LawExecutionService;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::cell::Cell;
use crate::chronicle::{EXECUTOGRAM, Gram};
use crate::decision;
use crate::error::{Result, refused, setup};
use crate::reading;
use crate::shape;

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
    /// The day that record was recorded.
    pub since: NaiveDate,
    /// The values the fact will hold, per field: from the outputs of the
    /// record, its fields, and the day of the record for its moment and the
    /// dates its stages require.
    pub fields: Map<String, Value>,
    /// Who records it, as the cell configures it.
    pub executor: Executor,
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
}

impl Cell {
    /// The facts required for a record of this cell and not recorded yet,
    /// record by record (RFC-060). For each application and decision in the
    /// chronicle that counts, every hook that fired on it and requires a fact
    /// `when` is executed again as the record ran it (for an application
    /// [`Cell::submission_outputs`], asking the cells of `sphere`; for a
    /// decision what it holds); the fact is required when its `when` output
    /// is `true`. For each recorded fact that counts, every article with a
    /// hook on that fact (`applies_to.fact`, RFC-061) is executed on the
    /// values the fact holds, and requires the facts it requires `when` that
    /// this cell establishes (or that name no one); a fact another cell
    /// establishes goes there as a copy ([`Cell::copies_due`]). A fact is
    /// pending while no executogram of it refers to the record.
    ///
    /// A record a later record revoked requires nothing, and neither does a
    /// record that rests on a revoked one through its `refers_to`, at any
    /// depth, such as the receipt of a card ordered for a decision that is
    /// withdrawn: the pending fact lapses with what it rests on. A revocation
    /// made by a record on the way down does not count: a withdrawal refers
    /// to the decision it revokes itself, and it and the facts that rest on it
    /// keep their pending facts.
    ///
    /// The hook runs under the corpus as it is now, in the version in force
    /// on the day of the record, not under the versions the record keeps
    /// (`law_versions`): a version that corrects the law with retroactive
    /// effect changes which facts are pending (RFC-060, open points).
    ///
    /// # Errors
    ///
    /// When a record's article or a hook cannot be read or run again, or the
    /// chronicle cannot be played to see which records count.
    pub fn pending_facts(
        &self,
        service: &LawExecutionService,
        sphere: &[&Cell],
    ) -> Result<Vec<PendingFact>> {
        let grams = self.grams();
        let undone = service.undone_records(&reading::chronicle_records(grams)?)?;
        let mut pending = Vec::new();
        for gram in grams.iter().filter(|g| !lapses(grams, &undone, g)) {
            let fired = if gram.kind == EXECUTOGRAM {
                self.fired_on_fact(service, sphere, gram)?
            } else {
                self.fired_on(service, sphere, gram)?
            };
            let Some(fired) = fired else {
                continue;
            };
            for (law_id, number) in &fired.hooks {
                let Some(article) = shape::article_on(service, law_id, number, gram.recorded_on)
                else {
                    continue;
                };
                for (name, when) in required_when(article) {
                    if fired.outputs.get(when) != Some(&Value::Bool(true)) {
                        continue;
                    }
                    // On a fact, a fact another cell establishes goes to that
                    // cell as a copy ([`Cell::copies_due`]); it is not pending
                    // here.
                    if gram.kind == EXECUTOGRAM
                        && !article
                            .required_fact(name)
                            .is_some_and(|r| establishes(r, self.authority()))
                    {
                        continue;
                    }
                    let fact = format!("{law_id}#{number}#{name}");
                    if self.recorded_for(&fact, &gram.id).is_some() {
                        continue;
                    }
                    pending.push(PendingFact {
                        fields: pending_fields(service, &fact, &fired)?,
                        executor: self.executor(&fact),
                        refers_to: gram.id.clone(),
                        since: gram.recorded_on,
                        fact,
                    });
                }
            }
        }
        Ok(pending)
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
    /// Refused too when `supplied` holds a field the pending fact derives, and
    /// whatever [`Cell::record_executogram_referring`] refuses.
    pub fn record_pending_fact(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&Cell],
        pending: &PendingFact,
        supplied: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        self.refuse_recorded(pending)?;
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
        self.record_fact_of(service, &required, supplied, on)
    }

    /// Refuse `pending` when its fact already refers to its record.
    fn refuse_recorded(&self, pending: &PendingFact) -> Result<()> {
        match self.recorded_for(&pending.fact, &pending.refers_to) {
            Some(done) => Err(refused(format!(
                "{} for '{}' is recorded already, as '{}'",
                pending.fact, pending.refers_to, done.id
            ))),
            None => Ok(()),
        }
    }

    /// Record the fact `pending`, which is required, with `supplied` beside
    /// what it derives.
    fn record_fact_of(
        &mut self,
        service: &LawExecutionService,
        pending: &PendingFact,
        supplied: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        if let Some(name) = supplied.keys().find(|k| pending.fields.contains_key(*k)) {
            return Err(refused(format!(
                "'{name}' of {} comes from the record it refers to; it is not supplied",
                pending.fact
            )));
        }
        let mut fields = pending.fields.clone();
        fields.extend(supplied.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.record_executogram_referring(
            service,
            &pending.fact,
            &fields,
            Some(&pending.refers_to),
            on,
        )
    }

    /// Record on `on`, through `system`, every pending fact the cell gives
    /// to a system (`executors`). Work that succeeds gets its fact; work that
    /// fails leaves the fact pending and is reported.
    ///
    /// # Errors
    ///
    /// When the pending facts cannot be derived.
    pub fn record_system_facts(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&Cell],
        system: &mut dyn System,
        on: NaiveDate,
    ) -> Result<SystemRun> {
        let mut run = SystemRun::default();
        let pending: Vec<PendingFact> = self
            .pending_facts(service, sphere)?
            .into_iter()
            .filter(|p| p.executor == Executor::System)
            .collect();
        // Each fact was just derived as pending, and none is derived again
        // after one is recorded. A fact whose requirement has `effects`
        // could revoke the record another pending fact rests on; that work is
        // still done in this run (RFC-060, tradeoffs).
        // A fact the cell cannot record stays pending and the run goes on:
        // the system succeeded, and the other facts are still required.
        for fact in pending {
            match system.do_work(&fact) {
                Ok(supplied) => match self.record_fact_of(service, &fact, &supplied, on) {
                    Ok(gram) => run.recorded.push(gram),
                    Err(e) => run.unrecorded.push((fact, supplied, e.to_string())),
                },
                Err(why) => run.failed.push((fact, why)),
            }
        }
        Ok(run)
    }

    /// The executogram of `fact` that refers to `record`, if any: the fact
    /// recorded for that record.
    fn recorded_for(&self, fact: &str, record: &str) -> Option<&Gram> {
        let (basis, name) = fact.rsplit_once('#')?;
        self.grams().iter().find(|g| {
            g.kind == EXECUTOGRAM
                && g.basis == basis
                && g.fact.as_deref() == Some(name)
                && g.refers_to.as_deref() == Some(record)
        })
    }

    /// The hooks that fired on `gram`, an application or a decision of this
    /// chronicle, with what the record gives them. `None` for a record of
    /// neither kind, or one on which no hook that requires a fact `when`
    /// fired.
    fn fired_on<'g>(
        &self,
        service: &LawExecutionService,
        sphere: &[&Cell],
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
            .filter(|s| s.kind == gram.kind);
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
        }))
    }

    /// The hooks that require a fact `when` on `gram`, an executogram of this
    /// chronicle (`applies_to.fact`, RFC-061), with what each gives when it
    /// runs on the values the fact holds, in the law in force on the day the
    /// fact was recorded. `None` when no such hook is in force.
    fn fired_on_fact<'g>(
        &self,
        service: &LawExecutionService,
        sphere: &[&Cell],
        gram: &'g Gram,
    ) -> Result<Option<Fired<'g>>> {
        let Some(name) = gram.fact.as_deref() else {
            return Ok(None);
        };
        let fact = format!("{}#{name}", gram.basis);
        // Only the articles that require a fact of this cell run here; a fact
        // another cell establishes goes there as a copy, and that cell runs
        // the article.
        let hooks: Vec<(String, String)> = hooks_on_fact(service, &fact, gram.recorded_on)
            .into_iter()
            .filter(|(law, number)| {
                shape::article_on(service, law, number, gram.recorded_on).is_some_and(|a| {
                    required_when(a).any(|(name, _)| {
                        a.required_fact(name)
                            .is_some_and(|r| establishes(r, self.authority()))
                    })
                })
            })
            .collect();
        if hooks.is_empty() {
            return Ok(None);
        }
        let mut outputs = BTreeMap::new();
        for (law_id, number) in &hooks {
            outputs.extend(self.hook_outputs(
                service,
                sphere,
                (law_id, number),
                &gram.fields,
                gram.recorded_on,
                self.grams_before(&gram.id),
            )?);
        }
        Ok(Some(Fired {
            gram,
            hooks,
            outputs,
            dates: Vec::new(),
        }))
    }

    /// The hooks that require a fact `when` on `gram`, a decision of article
    /// `article` of `law_id`, with what the decision gives them.
    fn fired_on_decision<'g>(
        &self,
        service: &LawExecutionService,
        gram: &'g Gram,
        law_id: &str,
        article: &str,
    ) -> Result<Option<Fired<'g>>> {
        let on = gram.recorded_on;
        let decides = shape::article_on(service, law_id, article, on)
            .and_then(|a| a.get_decision())
            .and_then(|d| d.legal_character())
            .is_some_and(|character| character == gram.kind);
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
        Ok(Some(Fired {
            gram,
            hooks,
            outputs: gram.outputs.clone(),
            dates,
        }))
    }
}

/// Whether `gram` no longer counts for what it requires: a later record
/// revoked it, or it rests through its `refers_to` chain on a record that
/// another record revoked. A revocation by `gram` itself, or by a record on
/// the chain between it and the revoked one, does not count: a withdrawal
/// refers to the decision it revokes, and keeps its own pending facts and
/// those of the facts that rest on it.
pub(crate) fn lapses(grams: &[Gram], undone: &BTreeMap<String, Vec<String>>, gram: &Gram) -> bool {
    if undone.contains_key(&gram.id) {
        return true;
    }
    let mut below: Vec<&str> = vec![gram.id.as_str()];
    let mut on = gram.refers_to.as_deref();
    // A record refers to an earlier one, so the chain ends; the bound keeps
    // a malformed chronicle from looping.
    while let Some(id) = on.filter(|_| below.len() <= grams.len()) {
        if undone
            .get(id)
            .is_some_and(|by| !by.iter().any(|b| below.contains(&b.as_str())))
        {
            return true;
        }
        below.push(id);
        on = grams
            .iter()
            .find(|g| g.id == id)
            .and_then(|g| g.refers_to.as_deref());
    }
    false
}

/// Whether `authority` establishes the fact of `required`: the entry names
/// it, or names no one, so that any cell may.
pub(crate) fn establishes(
    required: &regelrecht_law_model::ArticleRequirement,
    authority: &regelrecht_engine::Authority,
) -> bool {
    required.competent_authority.is_none() || shape::names(required, authority)
}

/// The articles with a hook on the recorded fact `fact`
/// (`<regulation>#<article>#<fact>`, `applies_to.fact`, RFC-061) that are in
/// force on `on`, still declare that hook and require a fact `when`, as
/// `(law_id, article)`, each once.
pub(crate) fn hooks_on_fact(
    service: &LawExecutionService,
    fact: &str,
    on: NaiveDate,
) -> Vec<(String, String)> {
    let entries = service.resolver().find_fact_hooks(fact);
    hooks_with_required_facts(
        service,
        on,
        entries
            .iter()
            .map(|e| (e.law_id(), e.article_number()))
            .filter(|(law, number)| {
                shape::article_on(service, law, number, on).is_some_and(|a| {
                    a.get_hooks()
                        .into_iter()
                        .flatten()
                        .any(|h| h.applies_to.fact.as_deref() == Some(fact))
                })
            }),
    )
}

/// The facts `article` requires `when` an output is true (schema v0.8.26):
/// per fact its name and the name of that output.
pub(crate) fn required_when(
    article: &regelrecht_engine::Article,
) -> impl Iterator<Item = (&str, &str)> {
    article
        .get_requires()
        .iter()
        .filter_map(|r| Some((r.fact.as_deref()?, r.when_output()?)))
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
                .is_some_and(|a| required_when(a).next().is_some())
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
            .cloned()
            .or_else(|| is_day.then(|| day.clone()));
        if let Some(value) = value {
            values.insert(field.name, value);
        }
    }
    Ok(values)
}
