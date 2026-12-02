//! The answers a reader gives without a decision asking: the parameters an
//! answer takes, an answer given on the cell's own account, and the memo of
//! reduction runs that lets a repeated request give what the first gave.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use regelrecht_engine::{
    AnswerProvenance, AnswerRequest, ArticleResult, EngineError, LawExecutionService, PathNode,
    PathNodeType, Value,
};

use crate::error::{Result, setup};

use super::{Asked, Reader};

/// What makes two requests for an answer the same request: the answer, which
/// names the reduction; the date; whether the run is traced; and the
/// parameters, in their `Debug` form. That form is strict where `Value`'s
/// `PartialEq` is lenient: two unknowns that miss different facts compare
/// equal, and so do `1.0` and `1.00`, while the run would tell them apart.
/// `Value` has no `Ord` or `Hash` to key on instead. Formatting the
/// parameters costs far less than the reduction run a hit saves: they are a
/// few keys and values, against a run over the whole chronicle.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct MemoKey {
    name: String,
    calculation_date: String,
    traced: bool,
    parameters: String,
}

impl MemoKey {
    fn of(request: &AnswerRequest<'_>, traced: bool) -> Self {
        Self {
            name: request.name.to_string(),
            calculation_date: request.calculation_date.to_string(),
            traced,
            parameters: format!("{:?}", request.parameters),
        }
    }
}

/// A reduction run the reader keeps for a request it may get again
/// ([`Reader::guarded`]).
pub(super) struct Given {
    value: Value,
    provenance: AnswerProvenance,
    /// The run's result, without its trace.
    result: ArticleResult,
    /// The trace of the run, kept only for the answer the reader explains:
    /// each time the engine asks that one, its explanation is the whole run.
    /// For any other answer, a repeat refers to the first run instead.
    trace: Option<PathNode>,
    /// The answers the run asked the cell in turn, in order. A repeat asks
    /// them again, as the run would, so [`Reader::asked`] lists every answer
    /// as often as the engine got it.
    nested: Vec<Asked>,
}

impl Given {
    /// What the run gives a repeat of its request, with the trace `trace`.
    fn again(&self, trace: Option<PathNode>) -> Ran {
        let mut result = self.result.clone();
        result.trace = trace;
        Ran {
            value: self.value.clone(),
            provenance: self.provenance.clone(),
            result,
        }
    }
}

/// The trace a repeated answer gets in place of the run that gave it: one
/// node that says the run is in the trace already, where the cell first gave
/// this answer with these parameters.
pub(super) fn given_before(reduction: &str, name: &str, value: &Value) -> PathNode {
    PathNode::new(PathNodeType::Cached, format!("{reduction}#{name}"))
        .with_result(value.clone())
        .with_message(format!(
            "Same run of reduction '{reduction}' as the first time the cell gave the answer \
             '{name}' with these parameters on this date; its steps are under that answer"
        ))
}

/// A parameter an answer of the cell takes: the name its reduction gives it,
/// and whether the reduction can do without it ([`Reader::takes`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerParameter {
    pub name: String,
    pub required: bool,
}

/// An answer the cell gave on its own account, outside a decision
/// ([`crate::Cell::give_answer`]): the value, where it comes from, and the
/// versions of the rulework the reduction ran on.
#[derive(Debug, Clone, PartialEq)]
pub struct GivenAnswer {
    pub value: Value,
    pub provenance: AnswerProvenance,
    pub regulations_read: Vec<regelrecht_engine::RegulationRead>,
}

impl Reader<'_> {
    /// The parameters of the answer `name` on `day`, as the article of its
    /// reduction declares them. `None` when the catalogue does not name the
    /// answer, or before the first version of its reduction is in force.
    ///
    /// # Errors
    ///
    /// When the reduction is not loaded, is no reduction the cell keeps, or
    /// has no output `name`.
    pub fn takes(
        &self,
        service: &LawExecutionService,
        name: &str,
        day: NaiveDate,
    ) -> Result<Option<Vec<AnswerParameter>>> {
        let Some(reduction) = self.answers.get(name) else {
            return Ok(None);
        };
        let Some((_, article)) = self.reduction_article(service, reduction, name, day)? else {
            return Ok(None);
        };
        Ok(Some(
            article
                .get_parameters()
                .iter()
                .map(|p| AnswerParameter {
                    name: p.name.clone(),
                    required: p.required != Some(false),
                })
                .collect(),
        ))
    }

    /// The answer `name` with `parameters` on `day`, as the engine would get
    /// it through a binding, but asked directly: for a party the cell tells
    /// what it knows, not for a decision. `None` when the cell is silent:
    /// the catalogue does not name the answer, its reduction is not in force
    /// yet, or a required parameter is `null`.
    ///
    /// # Errors
    ///
    /// As a binding that asks it: a parameter the reduction does not take or
    /// one it needs that is left out, and whatever the engine refuses.
    pub fn give(
        &self,
        service: &LawExecutionService,
        name: &str,
        parameters: &BTreeMap<String, Value>,
        day: NaiveDate,
    ) -> Result<Option<GivenAnswer>> {
        let date = day.to_string();
        let request = AnswerRequest {
            name,
            parameters,
            calculation_date: &date,
            trace: false,
        };
        let Some(ran) = self.guarded(service, &request, day)? else {
            return Ok(None);
        };
        let reduction = ran.provenance.law_id.as_str();
        // The reduction ran, so the version in force on `day` is there.
        let mut regulations_read = ran.result.regulations_read;
        if let Some(law) = service.resolver().get_law_for_date(reduction, Some(day)) {
            let own = regelrecht_engine::RegulationRead::of(law);
            if !regulations_read.contains(&own) {
                regulations_read.insert(0, own);
            }
        }
        Ok(Some(GivenAnswer {
            value: ran.value,
            provenance: ran.provenance,
            regulations_read,
        }))
    }

    /// The answer of `request` on `day`, from the reduction the catalogue
    /// names for it: what a binding ([`OpenTermAnswerer::answer`](regelrecht_engine::OpenTermAnswerer::answer)) and a
    /// direct question ([`Reader::give`]) both get. The cell refuses an
    /// answer it is giving already, which a reduction that asks its own
    /// answer would ask without end. `None` when the cell is silent.
    ///
    /// A request the reader answered before gets the same answer without a
    /// second run ([`Given`]): the same value, provenance and result, and the
    /// answers that run asked are asked again. Its trace is one node that
    /// refers to the first run, except for the answer the reader explains.
    pub(super) fn guarded(
        &self,
        service: &LawExecutionService,
        request: &AnswerRequest<'_>,
        day: NaiveDate,
    ) -> Result<Option<Ran>> {
        let name = request.name;
        let Some(reduction) = self.answers.get(name) else {
            return Ok(None);
        };
        if self.answering.borrow().iter().any(|a| a == name) {
            let chain = self.answering.borrow().join(" -> ");
            return Err(EngineError::CircularReference(format!(
                "the cell of '{}' is asked the answer '{name}' while giving it ({chain}): its \
                 reduction '{reduction}' asks its own answer",
                self.recording_actor
            ))
            .into());
        }
        let explained = self.explain == Some(name);
        let key = MemoKey::of(request, request.trace || explained);
        if let Some(given) = self.given.borrow().get(&key) {
            self.asked.borrow_mut().extend(given.nested.iter().cloned());
            let trace = if explained {
                given.trace.clone()
            } else {
                key.traced
                    .then(|| given_before(reduction, name, &given.value))
            };
            return Ok(Some(given.again(trace)));
        }
        let asked_before = self.asked.borrow().len();
        self.answering.borrow_mut().push(name.to_string());
        let ran = self.run(service, reduction, request, day);
        self.answering.borrow_mut().pop();
        let Some((provenance, mut result)) = ran? else {
            return Ok(None);
        };
        let value = result.outputs.get(name).cloned().ok_or_else(|| {
            setup(format!(
                "reduction '{reduction}' of the cell of '{}' gave no '{name}'",
                self.recording_actor
            ))
        })?;
        let trace = result.trace.take();
        let given = Given {
            value,
            provenance,
            result,
            trace: if explained { trace.clone() } else { None },
            nested: self.asked.borrow()[asked_before..].to_vec(),
        };
        let ran = given.again(trace);
        self.given.borrow_mut().insert(key, given);
        Ok(Some(ran))
    }
}

/// What a reduction gave for one answer ([`Reader::guarded`]).
pub(super) struct Ran {
    pub(super) value: Value,
    pub(super) provenance: AnswerProvenance,
    pub(super) result: ArticleResult,
}
