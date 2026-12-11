//! The sources a decision cites: per answer it took, who gave it from what,
//! with which parameters, up to which sequence number, and what it was.
//!
//! *Chronolexografie als staatsboekhouding* (§5.6): a decision can state
//! "op welke gegevens het is gebaseerd: welke lexostatussen, uit welke
//! kroniek, met welke afspeellogica in welke versie, met welke parameters en
//! tot en met welk volgnummer". The cell keeps that as the decision's
//! `sources` ([`CitedSource`]). The engine already says who answered from
//! what ([`AnswerProvenance`]); a citation adds the parameters, the value,
//! and for an answer that came signed from elsewhere, the signed answer.
//!
//! A replay reads each cited cell up to the sequence number its answer read
//! up to ([`read_as_cited`]), so it is asked the same question again and
//! gives the same answer, whatever it recorded after it. Which decisions
//! rest on what a cell recorded up to a number follows from the chronicle
//! itself ([`crate::Chronicle::citing`]); the cell keeps no index of it.

use std::cell::RefCell;
use std::collections::BTreeMap;

use chrono::NaiveDate;
use regelrecht_engine::{
    Answer, AnswerProvenance, AnswerRequest, Authority, EngineError, LawExecutionService,
    OpenTermAnswerer,
};
use regelrecht_law_model::stored;
use serde::{Deserialize, Serialize};

use crate::sphere::{ReadUpTo, SphereCell};

/// One answer a decision took, as the decision cites it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CitedSource {
    /// Who answered from what, as the answerer said it: the cell (and so
    /// its chronicle), the answer, the reduction by `$id`, article and
    /// `valid_from`, and how far it read, up to `last_sequence`.
    #[serde(flatten)]
    pub provenance: AnswerProvenance,
    /// The parameters the binding passed, as the chronicle stores values.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parameters: BTreeMap<String, serde_json::Value>,
    /// The answer it gave.
    pub value: serde_json::Value,
    /// The answer as its answerer signed it, where it came signed, such as
    /// a compact JWS over a link between servers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed: Option<String>,
}

impl CitedSource {
    /// Whether `other` cites the same answer: all but how it came signed.
    fn same_answer(&self, other: &Self) -> bool {
        self.provenance == other.provenance
            && self.parameters == other.parameters
            && self.value == other.value
    }

    /// The citation of `answer`, given to `request`.
    fn of(request: &AnswerRequest<'_>, answer: &Answer) -> crate::Result<Self> {
        let parameters = request
            .parameters
            .iter()
            .map(|(name, value)| Ok((name.clone(), stored::to_stored(value)?)))
            .collect::<crate::Result<_>>()?;
        Ok(Self {
            provenance: answer.provenance.clone(),
            parameters,
            value: stored::to_stored(&answer.value)?,
            signed: answer.signed.clone(),
        })
    }
}

/// An answerer that keeps a citation of every answer it gives
/// ([`CitedSource`]), once each, in `cited`.
pub(crate) struct Citing<'a> {
    inner: &'a dyn OpenTermAnswerer,
    cited: &'a RefCell<Vec<CitedSource>>,
}

impl<'a> Citing<'a> {
    pub(crate) fn new(
        inner: &'a dyn OpenTermAnswerer,
        cited: &'a RefCell<Vec<CitedSource>>,
    ) -> Self {
        Self { inner, cited }
    }
}

impl OpenTermAnswerer for Citing<'_> {
    fn authority(&self) -> &Authority {
        self.inner.authority()
    }

    fn answer(
        &self,
        service: &LawExecutionService,
        request: &AnswerRequest<'_>,
    ) -> regelrecht_engine::Result<Option<Answer>> {
        let answer = self.inner.answer(service, request)?;
        if let Some(answer) = &answer {
            let source = CitedSource::of(request, answer).map_err(|e| {
                EngineError::ResolutionError(format!(
                    "citing the answer '{}' of '{}': {e}",
                    request.name, answer.provenance.answerer
                ))
            })?;
            // Once each: the same answer asked twice over a link comes signed
            // twice, in two tokens, and is still one source.
            let mut cited = self.cited.borrow_mut();
            if !cited.iter().any(|c| c.same_answer(&source)) {
                cited.push(source);
            }
        }
        Ok(answer)
    }
}

/// The cells of `sphere` as they answer again a decision taken on `on` that
/// cites `sources`: a cited cell up to the last sequence number its answers
/// read, so it reads what it read then; a cell the decision cites no answer
/// of, as it knew things on `on`, as for a decision that keeps no sources.
pub(crate) fn read_as_cited<'c>(
    sphere: &[&'c dyn SphereCell],
    on: NaiveDate,
    sources: &[CitedSource],
) -> Vec<Box<dyn OpenTermAnswerer + 'c>> {
    sphere
        .iter()
        .map(|cell| {
            let read = sources
                .iter()
                .filter(|s| s.provenance.answerer == cell.recording_actor())
                .map(|s| s.provenance.last_sequence.unwrap_or(0))
                .max();
            cell.known(read.map_or(ReadUpTo::Day(on), ReadUpTo::Sequence))
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cited(parameter: &str, value: bool, last_sequence: u64, signed: &str) -> CitedSource {
        CitedSource {
            provenance: AnswerProvenance {
                answerer: "fictieve_keuringsdienst".into(),
                answer: "keuring_goedgekeurd".into(),
                law_id: "reductie_keuring".into(),
                article: "1".into(),
                valid_from: "2026-01-01".into(),
                records_read: 1,
                last_record: None,
                last_sequence: Some(last_sequence),
            },
            parameters: [("bsn_aanvrager".to_string(), json!(parameter))].into(),
            value: json!(value),
            signed: Some(signed.into()),
        }
    }

    #[test]
    fn the_same_answer_signed_twice_is_one_source() {
        let first = cited("999990032", true, 3, "token-1");
        // Asked again over a link, the same answer comes in another token.
        assert!(first.same_answer(&cited("999990032", true, 3, "token-2")));
        // Another person, another value, or read further is another answer.
        assert!(!first.same_answer(&cited("999990044", true, 3, "token-1")));
        assert!(!first.same_answer(&cited("999990032", false, 3, "token-1")));
        assert!(!first.same_answer(&cited("999990032", true, 4, "token-1")));
    }
}
