//! A cell of the case that runs on another server, as this server asks it:
//! each question of [`SphereCell`] goes over the link
//! ([`Link::ask`]), and nothing of the other cell is kept here. An answer
//! is remembered only within one execution, by the answerer one call of
//! [`SphereCell::known`] gives, so one decision that asks the same answer
//! twice asks the other server once; the next step asks again.
//!
//! A cell elsewhere that does not answer gives an error, never an empty
//! answer: an empty answer would let a decision run as if the other cell
//! had said nothing. The step that asked records nothing, and the service
//! tells why ([`take_failure`]).
//!
//! The cell asks from a thread of `spawn_blocking`, where the engine runs:
//! it waits there for the answer on the runtime of the server.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use chrono::NaiveDate;
use regelrecht_cel::pending::{Awaited, PendingFact, RecordedBy};
use regelrecht_cel::{ReadUpTo, Required, SphereCell};
use regelrecht_engine::{
    Answer, AnswerProvenance, AnswerRequest, Authority, CELL_CHRONICLE, EngineError,
    LawExecutionService, OpenTermAnswerer,
};

use super::wire::{AskedFact, Question, Reply};
use super::{Link, LinkFailure, SignedReply};

thread_local! {
    /// The last question to a cell elsewhere that got no answer on this
    /// thread, for the step that asked it ([`take_failure`]).
    static FAILED: RefCell<Option<LinkFailure>> = const { RefCell::new(None) };
}

/// The question to a cell elsewhere that got no answer on this thread since
/// the last call, if any; the service asks it when a step fails, to say the
/// other server did not answer rather than that the step failed.
pub fn take_failure() -> Option<LinkFailure> {
    FAILED.with(|f| f.borrow_mut().take())
}

/// A cell of the case on the server of a peer.
#[derive(Debug)]
pub struct RemoteCell {
    cell: String,
    authority: Authority,
    link: Arc<Link>,
}

impl RemoteCell {
    /// The cell `cell`, who is `authority` (`cel.yaml`), asked over `link`.
    pub fn new(cell: String, authority: Authority, link: Arc<Link>) -> Self {
        Self {
            cell,
            authority,
            link,
        }
    }

    /// Ask the cell `question` and wait for its answer.
    fn ask(&self, question: &Question) -> Result<Reply, LinkFailure> {
        self.ask_signed(question).map(|signed| signed.reply)
    }

    /// Ask the cell `question` and wait for its answer, with the token the
    /// cell signed it in.
    fn ask_signed(&self, question: &Question) -> Result<SignedReply, LinkFailure> {
        let answered = match tokio::runtime::Handle::try_current() {
            Ok(runtime) => runtime.block_on(self.link.ask_signed(&self.cell, question)),
            Err(e) => Err(LinkFailure::Unreachable {
                cell: self.cell.clone(),
                name: self.link.name_of(&self.cell),
                reason: format!("no runtime to ask on: {e}"),
            }),
        };
        if let Err(failure) = &answered {
            tracing::warn!(error = %failure, kind = question.kind(), "a question over the link got no answer");
            FAILED.with(|f| *f.borrow_mut() = Some(failure.clone()));
        }
        answered
    }

    /// Refuse a question for `asker` when it is not the cell this server
    /// works for: the server signs as that cell, and the cell elsewhere
    /// checks the ground of that cell only.
    fn as_own(&self, asker: &str) -> regelrecht_cel::Result<()> {
        if asker != self.link.own() {
            return Err(regelrecht_cel::Error::Refused(format!(
                "'{asker}' asks '{}', which runs elsewhere; only '{}', the cell of this server, \
                 asks over the link",
                self.cell,
                self.link.own()
            )));
        }
        Ok(())
    }
}

/// The failure of a question as an error of the cell.
fn failed(failure: &LinkFailure) -> regelrecht_cel::Error {
    regelrecht_cel::Error::Refused(failure.to_string())
}

/// The answer that came back to a question of another kind: [`Link::ask`]
/// refuses that, so this is a fault of this server.
fn wrong_kind(cell: &str) -> regelrecht_cel::Error {
    regelrecht_cel::Error::Setup(format!(
        "'{cell}' answered another question than it was asked"
    ))
}

impl SphereCell for RemoteCell {
    fn recording_actor(&self) -> &str {
        &self.cell
    }

    fn authority(&self) -> &Authority {
        &self.authority
    }

    fn known(&self, upto: ReadUpTo) -> Box<dyn OpenTermAnswerer + '_> {
        Box::new(RemoteAnswerer {
            cell: self,
            upto,
            given: RefCell::new(BTreeMap::new()),
        })
    }

    fn required_of(
        &self,
        _service: &LawExecutionService,
        asker: &dyn SphereCell,
        _beside: &[&dyn SphereCell],
    ) -> regelrecht_cel::Result<Vec<Required>> {
        self.as_own(asker.recording_actor())?;
        let Reply::Vereist { feiten } = self.ask(&Question::Vereist {}).map_err(|e| failed(&e))?
        else {
            return Err(wrong_kind(&self.cell));
        };
        Ok(feiten
            .into_iter()
            .map(|f| Required {
                pending: PendingFact {
                    fact: f.feit,
                    refers_to: f.record,
                    since: f.sinds,
                    fields: f.velden,
                    recorded_by: RecordedBy::Elsewhere(Awaited {
                        authority: f.bevoegde,
                        cell: Some(asker.recording_actor().to_string()),
                    }),
                },
                after: f.na,
            })
            .collect())
    }

    fn fact_recorded_on(
        &self,
        fact: &str,
        from: &str,
        record: &str,
    ) -> regelrecht_cel::Result<Option<NaiveDate>> {
        self.as_own(from)?;
        let asked = AskedFact {
            feit: fact.to_string(),
            cel: from.to_string(),
            record: record.to_string(),
        };
        let question = Question::Vastgelegd {
            feiten: vec![asked.clone()],
        };
        let Reply::Vastgelegd { feiten } = self.ask(&question).map_err(|e| failed(&e))? else {
            return Err(wrong_kind(&self.cell));
        };
        Ok(feiten
            .into_iter()
            .find(|f| f.feit == asked.feit && f.cel == asked.cel && f.record == asked.record)
            .and_then(|f| f.vastgelegd_op))
    }
}

/// What a request asks, as the answerer remembers its answer within one
/// execution: the name, the parameters as JSON text, the date of the
/// execution and whether it traces.
type Asked = (String, String, String, bool);

/// The cell elsewhere as it answers from its chronicle read up to one
/// point, within one execution.
struct RemoteAnswerer<'c> {
    cell: &'c RemoteCell,
    upto: ReadUpTo,
    given: RefCell<BTreeMap<Asked, Option<Answer>>>,
}

impl OpenTermAnswerer for RemoteAnswerer<'_> {
    fn authority(&self) -> &Authority {
        &self.cell.authority
    }

    fn answer(
        &self,
        _service: &LawExecutionService,
        request: &AnswerRequest<'_>,
    ) -> regelrecht_engine::Result<Option<Answer>> {
        let calculation_date = NaiveDate::parse_from_str(request.calculation_date, "%Y-%m-%d")
            .map_err(|e| EngineError::InvalidDate(format!("{}: {e}", request.calculation_date)))?;
        let key: Asked = (
            request.name.to_string(),
            serde_json::to_string(request.parameters)?,
            request.calculation_date.to_string(),
            request.trace,
        );
        if let Some(given) = self.given.borrow().get(&key) {
            return Ok(given.clone());
        }
        let (known_on, up_to_sequence) = match self.upto {
            ReadUpTo::Day(day) => (Some(day), None),
            ReadUpTo::Sequence(sequence) => (None, Some(sequence)),
        };
        let question = Question::Antwoord {
            naam: request.name.to_string(),
            parameters: request.parameters.clone(),
            rekendatum: calculation_date,
            bekend_op: known_on,
            up_to_sequence,
            uitleg: request.trace,
        };
        let cell = &self.cell.cell;
        let SignedReply { reply, jws } = self
            .cell
            .ask_signed(&question)
            .map_err(|e| EngineError::ResolutionError(e.to_string()))?;
        let Reply::Antwoord(given) = reply else {
            return Err(EngineError::ResolutionError(format!(
                "'{cell}' answered another question than it was asked"
            )));
        };
        let given = *given;
        let answer = if given.geen_antwoord {
            None
        } else {
            let provenance = given.herkomst.ok_or_else(|| {
                EngineError::ResolutionError(format!(
                    "'{cell}' gave the answer '{}' without saying where it came from",
                    request.name
                ))
            })?;
            // The answer is of this cell and of the name asked, or it is
            // not the answer to this question.
            if provenance.answerer != *cell || provenance.answer != request.name {
                return Err(EngineError::ResolutionError(format!(
                    "'{cell}' gave an answer that says it is '{}' of '{}', not '{}' of '{cell}'",
                    provenance.answer, provenance.answerer, request.name
                )));
            }
            read_no_further(cell, self.upto, &provenance)?;
            // The signed answer goes with it: a decision that takes it
            // keeps it among its sources.
            Some(Answer {
                value: given.waarde,
                provenance,
                trace: given.spoor.filter(|_| request.trace),
                signed: Some(jws),
            })
        };
        self.given.borrow_mut().insert(key, answer.clone());
        Ok(answer)
    }
}

/// Refuse an answer of `cell` asked up to a sequence number that says it
/// read past it, or read another chronicle than the one a cell keeps
/// ([`CELL_CHRONICLE`]), the one the number counts in: it is not the answer
/// to the question asked.
fn read_no_further(
    cell: &str,
    upto: ReadUpTo,
    provenance: &AnswerProvenance,
) -> regelrecht_engine::Result<()> {
    let ReadUpTo::Sequence(upto) = upto else {
        return Ok(());
    };
    if provenance.chronicle != CELL_CHRONICLE {
        return Err(EngineError::ResolutionError(format!(
            "'{cell}' was asked up to sequence number {upto} in its chronicle '{CELL_CHRONICLE}' \
             and read the chronicle '{}'",
            provenance.chronicle
        )));
    }
    match provenance.last_sequence {
        Some(read) if read > upto => Err(EngineError::ResolutionError(format!(
            "'{cell}' was asked up to sequence number {upto} and read up to {read}"
        ))),
        _ => Ok(()),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod read_up_to_tests {
    use super::*;

    fn read_up_to(last_sequence: Option<u64>) -> AnswerProvenance {
        AnswerProvenance {
            answerer: "fictieve_keuringsdienst".into(),
            chronicle: CELL_CHRONICLE.into(),
            answer: "keuring_goedgekeurd".into(),
            law_id: "reductie_keuring".into(),
            article: "1".into(),
            valid_from: "2026-01-01".into(),
            records_read: 0,
            last_record: None,
            last_sequence,
        }
    }

    #[test]
    fn an_answer_that_read_past_the_number_asked_is_refused() {
        let cell = "fictieve_keuringsdienst";
        let e = read_no_further(cell, ReadUpTo::Sequence(3), &read_up_to(Some(4))).unwrap_err();
        assert!(
            e.to_string()
                .contains("asked up to sequence number 3 and read up to 4")
        );
        read_no_further(cell, ReadUpTo::Sequence(3), &read_up_to(Some(3))).unwrap();
        read_no_further(cell, ReadUpTo::Sequence(0), &read_up_to(None)).unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
        read_no_further(cell, ReadUpTo::Day(day), &read_up_to(Some(9))).unwrap();
    }

    #[test]
    fn an_answer_from_another_chronicle_than_the_number_counts_in_is_refused() {
        let cell = "fictieve_keuringsdienst";
        let other = AnswerProvenance {
            chronicle: "aangiften".into(),
            ..read_up_to(Some(2))
        };
        let e = read_no_further(cell, ReadUpTo::Sequence(3), &other).unwrap_err();
        assert!(e.to_string().contains("and read the chronicle 'aangiften'"));
    }
}
