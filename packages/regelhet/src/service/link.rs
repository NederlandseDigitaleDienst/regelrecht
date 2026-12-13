//! What this server's own cell answers a cell that runs elsewhere and asks
//! it over the link ([`crate::link`]), and whether that cell has a ground
//! to ask.
//!
//! The asking server's engine checks the ground of an answer it uses
//! (RFC-056); this server does not rely on that and checks again, from the
//! regelwerken it loaded itself:
//!
//! - `antwoord`: a policy in force on the day of the execution binds a term
//!   to the answer, the term names this cell as competent, and the policy
//!   is the asking cell's own, or the law gives the term to the holder of a
//!   policy of this cell (RFC-056, ground 2);
//! - `vereist`: a fact a regelwerk in force today requires names the asking
//!   cell as competent; what this cell gives are only the facts that wait
//!   for it;
//! - `vastgelegd`: the records asked after are the asking cell's own; this
//!   cell only says when it recorded a fact holding such a record as
//!   `received`;
//! - `klok`: any linked cell may ask the day of the test clock, unless this
//!   server's clock follows another itself ([`crate::link::clock`]).

use std::sync::Arc;

use chrono::NaiveDate;
use regelrecht_cel::pending::RecordedBy;
use regelrecht_cel::{ReadUpTo, SphereCell, reading};
use regelrecht_engine::article::AuthorityType;
use regelrecht_engine::{AnswerRequest, Authority, LawExecutionService};

use super::{Service, ServiceError, blocking, restore};
use crate::link::wire::{
    AskedFact, Given, Question, RecordedFact, Reply, RequiredFact, read_up_to,
};

/// Why a question of a cell elsewhere gets no answer.
#[derive(Debug, thiserror::Error)]
pub enum AnswerError {
    /// The asking cell has no ground for the question; the reason is for
    /// the log, not for the asking cell.
    #[error("no ground: {0}")]
    Ungrounded(String),
    #[error(transparent)]
    Service(#[from] ServiceError),
}

impl Service {
    /// Whether a cell that runs elsewhere requests a fact of the executor
    /// for its record `record`: then an employee of the executor may refer
    /// to that record, which the executor has not seen, to record the fact
    /// (`received`).
    ///
    /// # Errors
    ///
    /// When the store fails, or the executor cannot derive what the other
    /// cells request of it, as when a cell elsewhere does not answer.
    pub async fn requested_from_elsewhere(&self, record: &str) -> Result<bool, ServiceError> {
        if self.elders.is_empty() {
            return Ok(false);
        }
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let own = self.own.clone();
        let link = self.link.clone();
        let record = record.to_string();
        blocking(move || {
            let cellen = restore(&corpus, read)?;
            let work = regelrecht_poc_chronolexografie::open_work::open_work(
                corpus.service()?,
                &cellen,
                &own,
            )?;
            Ok(work.iter().any(|w| {
                w.record == record
                    && w.from.as_deref().is_some_and(|from| {
                        link.as_ref().is_some_and(|l| l.cells().any(|c| c == from))
                    })
            }))
        })
        .await
    }

    /// What this server's own cell answers the cell `asker`, which runs
    /// elsewhere and asks `question` over the link, from its own chronicle
    /// as it is now.
    ///
    /// # Errors
    ///
    /// [`AnswerError::Ungrounded`] when `asker` has no ground for the
    /// question, and a [`ServiceError`] when the store fails or the cell
    /// cannot derive the answer.
    pub async fn answer_peer(&self, asker: &str, question: Question) -> Result<Reply, AnswerError> {
        // The day reads no chronicle and takes no turn of the heavy work.
        if question == (Question::Klok {}) {
            return match self.clock_follows() {
                Some(other) => Err(AnswerError::Ungrounded(format!(
                    "the clock of this server follows that of '{other}', and is not followed"
                ))),
                None => Ok(Reply::Klok {
                    vandaag: self.today().await?,
                }),
            };
        }
        // The day first: on a server that follows another clock it is a
        // question over the link, which must not hold a turn while it waits.
        let today = self.today().await?;
        let turn = self.heavy.take().await?;
        let read = self.read().await?;
        let corpus = Arc::clone(&self.corpus);
        let own = self.own.clone();
        let asker = asker.to_string();
        blocking(move || {
            let _turn = turn;
            let cellen = restore(&corpus, read)?;
            let service = corpus.service()?;
            let (cell, sphere) = cellen.voor(&own)?;
            let asking = sphere
                .iter()
                .copied()
                .find(|c| c.recording_actor() == asker)
                .ok_or_else(|| ServiceError::UnknownCell(asker.clone()))?;
            let asked = Asked {
                service,
                cell,
                asking,
                sphere: &sphere,
            };
            match question {
                Question::Antwoord {
                    naam,
                    parameters,
                    rekendatum,
                    bekend_op,
                    up_to_sequence,
                    uitleg,
                } => {
                    let Some(upto) = read_up_to(bekend_op, up_to_sequence) else {
                        return Ok(Err(format!(
                            "the question for the answer '{naam}' names neither a sequence \
                             number nor a day to read up to"
                        )));
                    };
                    let date = rekendatum.to_string();
                    let request = AnswerRequest {
                        name: &naam,
                        parameters: &parameters,
                        calculation_date: &date,
                        trace: uitleg,
                    };
                    asked.answer(&request, rekendatum, upto)
                }
                Question::Vereist {} => asked.required(today),
                Question::Vastgelegd { feiten } => asked.recorded(feiten),
                // Answered above, without a turn.
                Question::Klok {} => Err(ServiceError::Internal(
                    "the clock question reached the heavy work".into(),
                )),
            }
        })
        .await?
        .map_err(AnswerError::Ungrounded)
    }
}

/// What a question over the link is put to: this server's own cell
/// `cell`, in its sphere, asked by the cell elsewhere `asking`. Each answer
/// is `Err` with the reason when `asking` has no ground for the question.
struct Asked<'a> {
    service: &'a LawExecutionService,
    cell: &'a dyn SphereCell,
    asking: &'a dyn SphereCell,
    sphere: &'a [&'a dyn SphereCell],
}

/// An answer to a question over the link, or why there is no ground for it.
type Grounded = Result<Result<Reply, String>, ServiceError>;

impl Asked<'_> {
    /// The answer `request` names, from the cell's chronicle read up to
    /// `upto`, for an execution on `rekendatum`.
    fn answer(
        &self,
        request: &AnswerRequest<'_>,
        rekendatum: NaiveDate,
        upto: ReadUpTo,
    ) -> Grounded {
        if let Err(why) = answer_ground(
            self.service,
            self.asking.authority(),
            self.cell.authority(),
            request.name,
            rekendatum,
        ) {
            return Ok(Err(why));
        }
        let answer = self
            .cell
            .known(upto)
            .answer(self.service, request)
            .map_err(regelrecht_cel::Error::Engine)?;
        Ok(Ok(Reply::Antwoord(Box::new(match answer {
            None => Given {
                geen_antwoord: true,
                ..Given::default()
            },
            Some(answer) => Given {
                geen_antwoord: false,
                waarde: answer.value,
                herkomst: Some(answer.provenance),
                spoor: answer.trace,
            },
        }))))
    }

    /// The facts the records of the cell require of the asking one and
    /// wait for, on `today`.
    fn required(&self, today: NaiveDate) -> Grounded {
        if let Err(why) = required_ground(self.service, self.asking.authority(), today) {
            return Ok(Err(why));
        }
        let asker = self.asking.recording_actor();
        let beside: Vec<&dyn SphereCell> = self
            .sphere
            .iter()
            .copied()
            .filter(|c| c.recording_actor() != asker)
            .collect();
        let feiten = self
            .cell
            .required_of(self.service, self.asking, &beside)?
            .into_iter()
            .filter_map(|r| match r.pending.recorded_by {
                RecordedBy::Elsewhere(awaited) => Some(RequiredFact {
                    feit: r.pending.fact,
                    record: r.pending.refers_to,
                    sinds: r.pending.since,
                    velden: r.pending.fields,
                    bevoegde: awaited.authority,
                    na: r.after,
                }),
                // A fact this cell records itself does not wait for the
                // asking cell.
                RecordedBy::Here(_) => None,
            })
            .collect();
        Ok(Ok(Reply::Vereist { feiten }))
    }

    /// The day the cell recorded each of `feiten` for a record of the
    /// asking cell; a record of another cell has no ground.
    fn recorded(&self, feiten: Vec<AskedFact>) -> Grounded {
        let asker = self.asking.recording_actor();
        if let Some(other) = feiten.iter().find(|f| f.cel != asker) {
            return Ok(Err(format!(
                "'{asker}' asks after the record '{}' of '{}'",
                other.record, other.cel
            )));
        }
        let feiten = feiten
            .into_iter()
            .map(|f| {
                let day = self.cell.fact_recorded_on(&f.feit, asker, &f.record)?;
                Ok(RecordedFact {
                    feit: f.feit,
                    cel: f.cel,
                    record: f.record,
                    vastgelegd_op: day,
                })
            })
            .collect::<Result<Vec<_>, ServiceError>>()?;
        Ok(Ok(Reply::Vastgelegd { feiten }))
    }
}

/// Whether the cell `asker` has a ground to take the answer `name` from the
/// cell `own` in an execution on `day` (RFC-056): a policy in force then
/// binds a term to it, the term names `own` as competent, and the policy is
/// `asker`'s own, or one of `own` by name, which the law gives the term.
///
/// # Errors
///
/// Why there is none, for the log.
fn answer_ground(
    service: &LawExecutionService,
    asker: &Authority,
    own: &Authority,
    name: &str,
    day: NaiveDate,
) -> Result<(), String> {
    let resolver = service.resolver();
    for binding in reading::bindings(service, day)
        .iter()
        .filter(|b| b.answer == name)
    {
        let Some(policy) = resolver.get_law_for_date(&binding.law_id, Some(day)) else {
            continue;
        };
        let competent = resolver
            .get_law_for_date(&binding.term.law, Some(day))
            .and_then(|law| law.find_article_by_number(&binding.term.article))
            .and_then(|article| article.get_open_terms())
            .and_then(|terms| terms.iter().find(|t| t.id == binding.term.open_term))
            .and_then(|term| term.competent_authority.as_ref())
            .and_then(|c| c.named());
        if !competent.is_some_and(|named| own.is_named_by(named)) {
            continue;
        }
        let holder = policy.holder();
        let own_policy = asker.is_named_by(holder);
        let by_law = holder
            .iter()
            .any(|named| named.kind() == AuthorityType::Instance && named.name == own.name);
        if own_policy || by_law {
            return Ok(());
        }
    }
    Err(format!(
        "no policy in force on {day} gives '{}' a ground to take the answer '{name}' of '{}'",
        asker.name, own.name
    ))
}

/// Whether a regelwerk in force on `day` requires a fact that names
/// `asker` as competent: only then may it ask which facts the records of
/// this cell require of it.
///
/// # Errors
///
/// Why it may not, for the log.
fn required_ground(
    service: &LawExecutionService,
    asker: &Authority,
    day: NaiveDate,
) -> Result<(), String> {
    let resolver = service.resolver();
    let competent = service
        .list_laws()
        .into_iter()
        .filter_map(|id| resolver.get_law_for_date(id, Some(day)))
        .flat_map(|law| &law.articles)
        .flat_map(|article| article.get_requires())
        .filter(|required| required.fact.is_some())
        .filter_map(|required| required.competent_authority.as_ref()?.named())
        .any(|named| asker.is_named_by(named));
    if competent {
        Ok(())
    } else {
        Err(format!(
            "no regelwerk in force on {day} requires a fact of '{}'",
            asker.name
        ))
    }
}
