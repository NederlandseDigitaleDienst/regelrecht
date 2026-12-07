//! Orders: what an article that fires as a hook says must now be done
//! (`orders`, schema v0.8.26, RFC-059), and who carries it out.
//!
//! An article on an application or a decision may say that something must
//! happen because of it: ask another body for advice, send a card to the
//! printer. The article records nothing itself. It names the fact that
//! follows once the order is carried out (`fact`, one of its `requires`) and
//! the boolean output that says whether the order stands (`when`). Whoever
//! carries the order out records that fact, referring to the record the hook
//! fired on, and only after it succeeded: a card counts as sent to the
//! printer once the printer took it.
//!
//! An order is open while no instance of its fact refers to that record.
//! There is no state beside the chronicle: [`Cell::open_orders`] derives the
//! open orders from it, and the record's id is what makes carrying an order
//! out happen once ([`Cell::carry_out`]).
//!
//! Who carries an order out is the cell's to say (`cel.yaml`, `executors`):
//! a person, who records the fact by hand, or a system the cell couples
//! ([`System`]). The law knows neither. [`Simulated`] is a system that lets
//! every order succeed, for a harness and for tests.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use regelrecht_engine::{LawExecutionService, ParameterType};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::cell::Cell;
use crate::chronicle::{EXECUTOGRAM, Gram};
use crate::decision;
use crate::error::{Result, refused, setup};
use crate::shape;

/// Who carries out an order (`cel.yaml`, `executors`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Executor {
    /// A person, who records the fact once the order is done, such as at a
    /// button the cell offers. Where the cell names no one.
    #[default]
    Person,
    /// A system the cell couples, which [`Cell::run_system_orders`] calls.
    System,
}

/// An order that stands for a record of the cell and that no fact closes
/// yet ([`Cell::open_orders`]).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Order {
    /// The fact that closes it, `<regulation>#<article>#<fact>`.
    pub fact: String,
    /// The record the hook fired on, which the fact will refer to.
    pub refers_to: String,
    /// The day that record was recorded.
    pub since: NaiveDate,
    /// The values the fact will hold, per field: from the outputs of the
    /// record, its fields, and the day of the record for its moment and the
    /// dates its stages require.
    pub fields: Map<String, Value>,
    /// Who carries it out, as the cell configures it.
    pub executor: Executor,
}

/// A system that carries out an order, such as a call to a printer. It
/// returns once the order succeeded, or says why it did not.
pub trait System {
    /// Carry out `order`.
    ///
    /// # Errors
    ///
    /// Why the order did not succeed; the order then stays open.
    fn carry_out(&mut self, order: &Order) -> std::result::Result<(), String>;
}

/// A system that lets every order succeed at once, without knowing what it
/// is: for a harness that has no real coupling, and for tests.
#[derive(Debug, Clone, Copy, Default)]
pub struct Simulated;

impl System for Simulated {
    fn carry_out(&mut self, _order: &Order) -> std::result::Result<(), String> {
        Ok(())
    }
}

/// What [`Cell::run_system_orders`] did: the facts it recorded, and the
/// orders whose system said no, with why. Those stay open.
#[derive(Debug, Default)]
pub struct SystemRun {
    pub recorded: Vec<Gram>,
    pub failed: Vec<(Order, String)>,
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
    /// The orders that stand for a record of this cell and that no fact
    /// closes yet, in the order of the records (RFC-059). For each
    /// application and decision in the chronicle, every hook that fired on
    /// it and gives orders is executed again as the record ran it (for an
    /// application [`Cell::submission_outputs`], asking the cells of
    /// `sphere`; for a decision what it holds); an order stands when its
    /// `when` output is `true`. It is open while no executogram of its fact
    /// refers to the record.
    ///
    /// # Errors
    ///
    /// When a record's article or a hook cannot be read or run again.
    pub fn open_orders(
        &self,
        service: &LawExecutionService,
        sphere: &[&Cell],
    ) -> Result<Vec<Order>> {
        let mut open = Vec::new();
        for gram in self.grams().iter().filter(|g| g.kind != EXECUTOGRAM) {
            let Some(fired) = self.fired_on(service, sphere, gram)? else {
                continue;
            };
            for (law_id, number) in &fired.hooks {
                let Some(article) = shape::article_on(service, law_id, number, gram.recorded_on)
                else {
                    continue;
                };
                for order in article.get_orders() {
                    if fired.outputs.get(order.when_output()) != Some(&Value::Bool(true)) {
                        continue;
                    }
                    let fact = format!("{law_id}#{number}#{}", order.fact);
                    if self.closes(&fact, &gram.id).is_some() {
                        continue;
                    }
                    open.push(Order {
                        fields: order_fields(service, &fact, &fired)?,
                        executor: self.executor(&fact),
                        refers_to: gram.id.clone(),
                        since: gram.recorded_on,
                        fact,
                    });
                }
            }
        }
        Ok(open)
    }

    /// Carry out `order` on `on`: record its fact, with its values, referring
    /// to the record the hook fired on. Who calls this did what the order
    /// says, and it succeeded: a person at a button, or a system
    /// ([`Cell::run_system_orders`]). `supplied` gives what the order cannot
    /// derive, such as the number the printer gave the job; a field the order
    /// derives is not supplied.
    ///
    /// # Errors
    ///
    /// Refused when the order is not open (anymore): its fact already refers
    /// to the record, so the order is carried out once, or the record gives
    /// no such order. Refused too when `supplied` holds a field the order
    /// derives, and whatever [`Cell::record_executogram_referring`] refuses.
    pub fn carry_out(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&Cell],
        order: &Order,
        supplied: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        self.refuse_closed(order)?;
        let stands = self
            .open_orders(service, sphere)?
            .into_iter()
            .find(|o| o.fact == order.fact && o.refers_to == order.refers_to)
            .ok_or_else(|| {
                refused(format!(
                    "no order of {} stands for '{}'",
                    order.fact, order.refers_to
                ))
            })?;
        self.record_order(service, &stands, supplied, on)
    }

    /// Refuse `order` when its fact already refers to its record.
    fn refuse_closed(&self, order: &Order) -> Result<()> {
        match self.closes(&order.fact, &order.refers_to) {
            Some(done) => Err(refused(format!(
                "the order of {} for '{}' is carried out already, by '{}'",
                order.fact, order.refers_to, done.id
            ))),
            None => Ok(()),
        }
    }

    /// Record the fact of `order`, which stands, with `supplied` beside what
    /// the order derives.
    fn record_order(
        &mut self,
        service: &LawExecutionService,
        order: &Order,
        supplied: &Map<String, Value>,
        on: NaiveDate,
    ) -> Result<Gram> {
        if let Some(name) = supplied.keys().find(|k| order.fields.contains_key(*k)) {
            return Err(refused(format!(
                "'{name}' of {} comes from the record the order is on; it is not supplied",
                order.fact
            )));
        }
        let mut fields = order.fields.clone();
        fields.extend(supplied.iter().map(|(k, v)| (k.clone(), v.clone())));
        self.record_executogram_referring(service, &order.fact, &fields, Some(&order.refers_to), on)
    }

    /// Carry out on `on`, through `system`, every open order the cell gives
    /// to a system (`executors`). An order that succeeds gets its fact; one
    /// that fails stays open and is reported.
    ///
    /// # Errors
    ///
    /// When the open orders cannot be derived or a fact cannot be recorded.
    pub fn run_system_orders(
        &mut self,
        service: &LawExecutionService,
        sphere: &[&Cell],
        system: &mut dyn System,
        on: NaiveDate,
    ) -> Result<SystemRun> {
        let mut run = SystemRun::default();
        let orders: Vec<Order> = self
            .open_orders(service, sphere)?
            .into_iter()
            .filter(|o| o.executor == Executor::System)
            .collect();
        // Each order was just derived as open, and the facts recorded here
        // close only their own order, so none needs deriving again.
        for order in orders {
            match system.carry_out(&order) {
                Ok(()) => {
                    self.refuse_closed(&order)?;
                    let gram = self.record_order(service, &order, &Map::new(), on)?;
                    run.recorded.push(gram);
                }
                Err(why) => run.failed.push((order, why)),
            }
        }
        Ok(run)
    }

    /// The executogram of `fact` that refers to `record`, if any: what
    /// closes the order of `fact` for that record.
    fn closes(&self, fact: &str, record: &str) -> Option<&Gram> {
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
    /// neither kind, or one on which no hook that gives orders fired.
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
        let on = gram.recorded_on;
        let date = on.to_string();
        let gives_orders = |law: &str, number: &str| {
            shape::article_on(service, law, number, on).is_some_and(|a| !a.get_orders().is_empty())
        };
        let submission = service
            .submission(law_id, article, &date)?
            .filter(|s| s.kind == gram.kind);
        if let Some(submission) = submission {
            let hooks: Vec<(String, String)> = submission
                .articles
                .iter()
                .filter(|a| a.hook_point.is_some())
                .filter(|a| gives_orders(&a.law_id, &a.article_number))
                .map(|a| (a.law_id.clone(), a.article_number.clone()))
                .collect();
            if hooks.is_empty() {
                return Ok(None);
            }
            let dates = match &submission.stage {
                Some(stage) => service
                    .procedure_stage(law_id, article, stage, &date)?
                    .requires
                    .into_iter()
                    .map(|r| r.name)
                    .collect(),
                None => Vec::new(),
            };
            let outputs = self.submission_outputs(service, sphere, &gram.id)?;
            return Ok(Some(Fired {
                gram,
                hooks,
                outputs,
                dates,
            }));
        }
        let decides = shape::article_on(service, law_id, article, on)
            .and_then(|a| a.get_decision())
            .and_then(|d| d.legal_character())
            .is_some_and(|character| character == gram.kind);
        if !decides {
            return Ok(None);
        }
        // A decision on a submission of this chronicle, or one taken ex
        // officio, which no submission asks for.
        let on_submission = gram
            .refers_to
            .as_deref()
            .and_then(|id| self.grams().iter().find(|g| g.id == id))
            .is_some_and(|g| g.kind != EXECUTOGRAM && g.kind != gram.kind);
        let shape = if on_submission {
            decision::derive(service, law_id, article, on)?
        } else {
            decision::derive_ex_officio(service, law_id, article, on)?
        };
        let hooks: Vec<(String, String)> = shape
            .stages
            .iter()
            .flat_map(|s| &s.articles)
            .filter(|a| a.hook_point.is_some())
            .filter(|a| gives_orders(&a.law_id, &a.article_number))
            .map(|a| (a.law_id.clone(), a.article_number.clone()))
            .collect();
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

/// The values of the fact `fact` for an order on the record of `fired`: per
/// field of the fact, by name, an output the record gave, else a field it
/// holds, else, for a date, the day of the record where the field is its
/// moment or a date its stages require. A field none of these has stays
/// out; recording the fact then refuses one that cannot be absent.
fn order_fields(
    service: &LawExecutionService,
    fact: &str,
    fired: &Fired<'_>,
) -> Result<Map<String, Value>> {
    let gram = fired.gram;
    let day = Value::String(gram.recorded_on.to_string());
    let mut values = Map::new();
    for field in shape::fact_fields(service, fact, gram.recorded_on, None)? {
        let is_day = field.type_ == ParameterType::Date
            && (fired.dates.contains(&field.name)
                || gram
                    .moment
                    .as_ref()
                    .is_some_and(|m| m.parameter.as_deref() == Some(field.name.as_str())));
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
