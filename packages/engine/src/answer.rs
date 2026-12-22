//! The answers of cells that the caller supplies (RFC-048 §2).
//!
//! Who runs an execution may know a value the engine does not: a keeper of
//! records that reads them back with rulework of its own, a cell with its
//! reductions. Such a cell gives named answers. The caller passes it with
//! the call ([`Call`]), as the answerer of the call and as the other
//! answerers it takes along ([`Call::sphere`]).
//!
//! The law asks no cell. The policy of the authority that decides binds an
//! open term of the law to an answer: an article of that policy fills the
//! term (`implements`) and takes the answer as an input
//! (`source: {reduction: <answer>, parameters: {...}}`, schema v0.8.9). The
//! engine resolves that input by asking the answerers of the call for the
//! answer by its name ([`OpenTermAnswerer::answer`]), with the parameters the
//! binding passes. It asks the one the filled term names in its
//! `competent_authority` (RFC-048 §4), and else the one the policy names as
//! its holder. It compares names; what an answerer is, it does not know. One
//! question goes to one answerer: where the call holds several that the term
//! names, the input is an error, and the engine merges no answers. An
//! answerer that gives no answer of that name, or a null one, is silent.
//! The article that binds may take answers of different cells for different
//! questions and make one outcome of them: that is synthesis.
//!
//! Without an answerer that answers, the input is null: the binding then
//! fills nothing, so the term is what it is without a filling regulation,
//! such as the finding of the deciding authority.
//!
//! The cell that runs the execution receives the answer, and needs a
//! ground for it (RFC-056): the binding is in its own policy, or in that of
//! the authority it decides for ([`Call::decides_for`]), or a law gives the
//! term to the holder of the policy (the term names the holder in its
//! `competent_authority`, and the cell asked is the holder's). Without a
//! ground the engine refuses the input before it asks any cell.
//!
//! The engine does not judge how an answer came about. It records who gave it
//! and from what ([`AnswerProvenance`]) in the report of the execution
//! (`ArticleResult::open_terms`, with the binding article) and as one node
//! per answer in the trace. When the execution traces, the request says so
//! ([`AnswerRequest::trace`]); the answerer may then give how it came to the
//! answer ([`Answer::trace`]), and the engine nests that trace under the
//! node of the answer: for a cell, the run of its reduction, with the
//! projection it played. An answerer that does not explain itself gives
//! none.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::article::{ArticleBasedLaw, AuthorityType, NamedAuthority};
use crate::error::Result;
use crate::service::LawExecutionService;
use crate::trace::PathNode;
use crate::types::Value;

/// A named answer the engine asks an answerer for.
#[derive(Debug, Clone, Copy)]
pub struct AnswerRequest<'r> {
    /// The name of the answer (`source.reduction`).
    pub name: &'r str,
    /// The values the binding passes (`source.parameters`), under the names
    /// the answer takes them by.
    pub parameters: &'r BTreeMap<String, Value>,
    /// The date of the execution (YYYY-MM-DD).
    pub calculation_date: &'r str,
    /// Whether the execution traces: the answerer may then say how it came
    /// to the answer ([`Answer::trace`]).
    pub trace: bool,
}

/// An answer to an [`AnswerRequest`]: the value, who gave it from what,
/// and, when the request traces, how the answerer came to it as a trace,
/// which the engine nests under the node of the answer. `None` from an
/// answerer that does not explain itself.
///
/// `signed` is the answer as its answerer signed it, where it came from
/// elsewhere signed, such as a compact JWS over a link between servers. The
/// engine does not read it; the caller that records a decision keeps it
/// with the decision as proof of what it was given.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub value: Value,
    pub provenance: AnswerProvenance,
    pub trace: Option<PathNode>,
    pub signed: Option<String>,
}

/// The name of the chronicle of a cell, while a cell keeps one: every
/// answer names it ([`AnswerProvenance::chronicle`]), and an answer recorded
/// before it named a chronicle reads as one from it. *Chronolexografie als
/// staatsboekhouding* (§5.6) has a decision state "uit welke kroniek" each
/// of its data came; a cell that keeps more chronicles names each its own.
pub const CELL_CHRONICLE: &str = "chronicle";

fn cell_chronicle() -> String {
    CELL_CHRONICLE.to_string()
}

/// Who gave a named answer and from what, as the answerer says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerProvenance {
    /// Who answered, as it names itself.
    pub answerer: String,
    /// The chronicle of the answerer it read for the answer, the one its
    /// `last_sequence` counts in. [`CELL_CHRONICLE`] when absent, as in an
    /// answer recorded before answers named their chronicle.
    #[serde(default = "cell_chronicle")]
    pub chronicle: String,
    /// The name of the answer it gave.
    pub answer: String,
    /// The rulework whose result the answer is, by `$id`, the article in it
    /// that gave the answer, and the `valid_from` of its version. For a cell
    /// that is its reduction and the reduction's article.
    pub law_id: String,
    pub article: String,
    pub valid_from: String,
    /// How far the answerer read its own records for the answer: how many,
    /// and the id of the last. `None` when it read none.
    pub records_read: usize,
    pub last_record: Option<String>,
    /// The sequence number of the last record it read, in the order of its
    /// records. For a cell asked as a cell of the sphere, which reads its
    /// chronicle from the start, the same question up to that number gives
    /// the same answer. A cell answering its own decision may leave a record
    /// out, so there the number says only how far it read. `None` when it
    /// read none, or numbers no records.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sequence: Option<u64>,
}

impl std::fmt::Display for AnswerProvenance {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "answer '{}' of {} (chronicle '{}') with {} article {} (valid from {}), over {} records",
            self.answer,
            self.answerer,
            self.chronicle,
            self.law_id,
            self.article,
            self.valid_from,
            self.records_read
        )?;
        if let Some(last) = &self.last_record {
            write!(f, " up to '{last}'")?;
        }
        if let Some(sequence) = self.last_sequence {
            write!(f, " (sequence number {sequence})")?;
        }
        Ok(())
    }
}

/// Who an answerer is, as the law can name it (RFC-051): its name, and the
/// category of authorities it belongs to, if any. The engine matches this
/// against a `competent_authority`: an `INSTANCE` by `name`, a `CATEGORY`
/// by `category`, as exact text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Authority {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

impl Authority {
    /// Whether one of `named` names this authority: an `INSTANCE` by its
    /// name, a `CATEGORY` by its category.
    pub fn is_named_by(&self, named: &[NamedAuthority]) -> bool {
        named.iter().any(|authority| match authority.kind() {
            AuthorityType::Instance => authority.name == self.name,
            AuthorityType::Category => self.category.as_deref() == Some(authority.name.as_str()),
        })
    }
}

/// The authorities `named`, for a message: "'a' or 'b'", or "no one" when
/// it names none.
pub fn authorities(named: &[NamedAuthority]) -> String {
    if named.is_empty() {
        return "no one".to_string();
    }
    named
        .iter()
        .map(|authority| format!("'{}'", authority.name))
        .collect::<Vec<_>>()
        .join(" or ")
}

/// What gives named answers for the caller of an execution: a cell.
pub trait OpenTermAnswerer {
    /// Who this answerer is, for the engine to tell whether a binding asks
    /// it ([`Authority`]).
    fn authority(&self) -> &Authority;

    /// Give the answer `request` names, or `None` when this answerer gives
    /// no answer of that name. `service` is the service that runs the
    /// execution: an answerer may run rulework of its own on it, in an
    /// execution of its own. An error ends the execution, such as a
    /// parameter the answer takes that the request lacks.
    fn answer(
        &self,
        service: &LawExecutionService,
        request: &AnswerRequest<'_>,
    ) -> Result<Option<Answer>>;
}

/// What a reduction reads from a chronicle (RFC-048): the decisions taken
/// under an article (`source.decisions`, `<regulation>#<article>`), or the
/// recorded instances of a fact an article requires (`source.facts`,
/// `<regulation>#<article>#<fact>`, RFC-051).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChronicleRead<'r> {
    Decisions(&'r str),
    Facts(&'r str),
}

impl std::fmt::Display for ChronicleRead<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Decisions(basis) => write!(f, "the decisions taken under {basis}"),
            Self::Facts(fact) => write!(f, "the recorded facts {fact}"),
        }
    }
}

/// The chronicle a reduction is applied to: that of the cell that runs it
/// (RFC-048). A reduction reads it through its inputs that read decisions
/// or facts, and so does every reduction it calls: a reduction without a
/// holder, such as that of the Awb, has no chronicle of its own and reads
/// the chronicle of the executing cell.
pub trait Chronicle {
    /// Who keeps the chronicle, as the trace names the provider of the rows.
    fn keeper(&self) -> &str;

    /// The rows `read` gives for an input of `law`, on `calculation_date`
    /// (YYYY-MM-DD): one per decision or recorded instance, in the order of
    /// the chronicle. `None` when
    /// this chronicle does not answer it; the input is then an error, never
    /// an empty list. An error ends the execution, such as a reduction of
    /// another holder than the keeper.
    fn rows(
        &self,
        service: &LawExecutionService,
        law: &ArticleBasedLaw,
        read: ChronicleRead<'_>,
        calculation_date: &str,
    ) -> Result<Option<Value>>;

    /// The records of the chronicle, in order, for a reduction that reads
    /// the aggregates of another (`source.projections`, schema v0.8.17).
    /// `None` when this chronicle gives no records; the input is then an
    /// error.
    fn records(&self) -> Result<Option<Vec<crate::projection::ChronicleRecord>>> {
        Ok(None)
    }
}

/// What a caller gives an execution apart from its parameters: the
/// findings for the case (RFC-045), the answerer of the call and the other
/// answerers it takes along (RFC-048 §4), and the chronicle a reduction is
/// applied to.
#[derive(Default)]
pub struct Call<'a> {
    pub findings: BTreeMap<String, Value>,
    /// The cell that runs the execution: asked for the answers a binding of
    /// its policy takes (RFC-048).
    pub answerer: Option<&'a dyn OpenTermAnswerer>,
    /// The authority whose decision the running cell takes in its place, if
    /// any: a court that decides the case itself takes the decision of the
    /// administrative body (Awb 8:72 lid 3 onder b). The binding of that
    /// body's policy then gives its answer with the body's ground (RFC-056).
    pub decides_for: Option<&'a Authority>,
    /// The chronicle of the cell that runs a reduction (RFC-048): it gives
    /// the rows every reduction in the execution reads. Only a cell that
    /// runs one of its reductions passes it; a decision is taken without.
    pub chronicle: Option<&'a dyn Chronicle>,
    /// The other cells the call takes along, asked instead of
    /// [`Self::answerer`] where a binding fills a term that names them in
    /// `competent_authority` (RFC-048 §4), or where the binding's policy
    /// names them as its holder.
    pub sphere: Vec<&'a dyn OpenTermAnswerer>,
    /// The article of the submission the decision of this execution is taken
    /// on (`<law>#<article>`), as the runtime that records the decision knows
    /// it. A hook that reads the decision it fires on gets it as the
    /// `taken_on` of that decision value. `None` when the caller
    /// does not say; such a hook then gets no decision. It pairs with every
    /// deciding article the call runs at the top, so a call that asks the
    /// outputs of two such articles gives both the same `taken_on`.
    pub taken_on: Option<String>,
    /// The record the submission of this execution refers to, as the
    /// runtime that records it knows it (schema v0.10.0, RFC-062): the
    /// decision an objection contests, with what that decision and its
    /// announcement hold. A hook on the submission reads it as
    /// `$act.refers_to`. `None` when the submission refers to no record, or
    /// the caller does not say; `$act.refers_to` is then null.
    pub refers_to: Option<crate::hook_act::Concerning<'a>>,
}

impl Call<'_> {
    /// A call with `findings` and no answerer.
    pub fn with_findings(findings: BTreeMap<String, Value>) -> Self {
        Self {
            findings,
            ..Self::default()
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn an_answer_recorded_before_answers_named_their_chronicle_reads_from_the_chronicle_of_the_cell()
     {
        let provenance: AnswerProvenance = serde_json::from_value(serde_json::json!({
            "answerer": "fictieve_ggd",
            "answer": "onderzoek_heeft_plaatsgehad",
            "law_id": "reductie_onderzoek",
            "article": "1",
            "valid_from": "2026-01-01",
            "records_read": 1,
            "last_record": null,
        }))
        .unwrap();
        assert_eq!(provenance.chronicle, CELL_CHRONICLE);
        assert!(!provenance.chronicle.is_empty());
    }
}
