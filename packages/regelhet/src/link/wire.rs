//! What travels over the link: a question one cell asks another and the
//! answer, each the claim `vraag` or `antwoord` of a signed token. The keys
//! on the wire are Dutch, as the API of this server speaks; each kind
//! carries the question of [`regelrecht_cel::SphereCell`] it stands for.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use regelrecht_cel::ReadUpTo;
use regelrecht_engine::{AnswerProvenance, PathNode, Value};
use serde::{Deserialize, Serialize};
use serde_json::Map;

/// A question of one cell to another, by its kind (`soort`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "soort", rename_all = "snake_case", deny_unknown_fields)]
pub enum Question {
    /// What the asked cell answers from its chronicle read up to and
    /// including the sequence number `up_to_sequence`, or else as it knew
    /// things on `bekend_op` ([`regelrecht_cel::SphereCell::known`]), for
    /// the answer `naam` with the `parameters` a binding passes, in an
    /// execution on `rekendatum`; with `uitleg`, how it came to the answer.
    /// The answer names the chronicle it read (`herkomst.chronicle`) and the
    /// sequence number it read up to in it (`herkomst.last_sequence`).
    Antwoord {
        naam: String,
        #[serde(default)]
        parameters: BTreeMap<String, Value>,
        rekendatum: NaiveDate,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bekend_op: Option<NaiveDate>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        up_to_sequence: Option<u64>,
        #[serde(default)]
        uitleg: bool,
    },
    /// Which facts the records of the asked cell require of the asking one
    /// ([`regelrecht_cel::SphereCell::required_of`]).
    Vereist {},
    /// On which day the asked cell recorded each fact for a record of the
    /// cell `cel` ([`regelrecht_cel::SphereCell::fact_recorded_on`]).
    Vastgelegd { feiten: Vec<AskedFact> },
    /// What day it is on the asked server's test clock, for a server that
    /// takes its clock from there (`REGELHET_KLOK_VAN`): one admin then
    /// sets the day for both. Only this build's test mode has it.
    Klok {},
}

/// How far a [`Question::Antwoord`] reads: up to the sequence number
/// `up_to_sequence` where it is given, else as known on the day
/// `known_on`; `None` when it names neither.
pub fn read_up_to(known_on: Option<NaiveDate>, up_to_sequence: Option<u64>) -> Option<ReadUpTo> {
    match (up_to_sequence, known_on) {
        (Some(sequence), _) => Some(ReadUpTo::Sequence(sequence)),
        (None, Some(day)) => Some(ReadUpTo::Day(day)),
        (None, None) => None,
    }
}

impl Question {
    /// Its kind, as `soort` names it, for the log.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Antwoord { .. } => "antwoord",
            Self::Vereist {} => "vereist",
            Self::Vastgelegd { .. } => "vastgelegd",
            Self::Klok {} => "klok",
        }
    }
}

/// A fact asked after in a [`Question::Vastgelegd`]: `feit` for the record
/// `record` of the cell `cel`. Only the asking cell's own records may be
/// asked after, so `cel` is the asking cell; any other is refused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AskedFact {
    pub feit: String,
    pub cel: String,
    pub record: String,
}

/// The answer to a [`Question`], of the same kind.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "soort", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reply {
    /// Boxed: with its trace it is far larger than the other kinds.
    Antwoord(Box<Given>),
    Vereist {
        feiten: Vec<RequiredFact>,
    },
    Vastgelegd {
        feiten: Vec<RecordedFact>,
    },
    Klok {
        vandaag: NaiveDate,
    },
}

/// The answer to a [`Question::Antwoord`]: the value, who gave it from what
/// (`herkomst`) and, when asked, how (`spoor`); or `geen_antwoord` when the
/// asked cell gives no answer of that name.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Given {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub geen_antwoord: bool,
    #[serde(default)]
    pub waarde: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub herkomst: Option<AnswerProvenance>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoor: Option<PathNode>,
}

/// A fact a record of the asked cell requires of the asking one: its
/// `record` in the chronicle of the asked cell, the first day it can be
/// recorded (`sinds`), the values it takes from that record (`velden`), the
/// authority the declaration names (`bevoegde`), and the fact it waits for,
/// when the asked cell did not find that one (`na`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RequiredFact {
    pub feit: String,
    pub record: String,
    pub sinds: NaiveDate,
    #[serde(default)]
    pub velden: Map<String, serde_json::Value>,
    pub bevoegde: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub na: Option<String>,
}

/// A fact asked after in a [`Question::Vastgelegd`], with the day the asked
/// cell recorded it for that record, or none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordedFact {
    pub feit: String,
    pub cel: String,
    pub record: String,
    pub vastgelegd_op: Option<NaiveDate>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_question_reads_by_its_kind() {
        let q: Question = serde_json::from_value(json!({
            "soort": "antwoord",
            "naam": "keuring_goedgekeurd",
            "parameters": { "bsn_aanvrager": "999990032" },
            "rekendatum": "2026-03-02",
            "bekend_op": "2026-03-02",
        }))
        .unwrap();
        assert_eq!(q.kind(), "antwoord");
        let q: Question = serde_json::from_value(json!({ "soort": "vereist" })).unwrap();
        assert_eq!(q, Question::Vereist {});
        assert!(serde_json::from_value::<Question>(json!({ "soort": "invoer" })).is_err());
    }

    #[test]
    fn a_question_for_an_answer_reads_up_to_a_sequence_number_or_a_day() {
        let q: Question = serde_json::from_value(json!({
            "soort": "antwoord",
            "naam": "keuring_goedgekeurd",
            "rekendatum": "2026-03-02",
            "bekend_op": "2026-03-02",
            "up_to_sequence": 12,
        }))
        .unwrap();
        let Question::Antwoord {
            bekend_op,
            up_to_sequence,
            ..
        } = q
        else {
            panic!("{q:?}");
        };
        // The sequence number goes first: it reads the same records again.
        assert_eq!(
            read_up_to(bekend_op, up_to_sequence),
            Some(ReadUpTo::Sequence(12))
        );
        let day = NaiveDate::from_ymd_opt(2026, 3, 2).unwrap();
        assert_eq!(read_up_to(Some(day), None), Some(ReadUpTo::Day(day)));
        assert_eq!(read_up_to(None, None), None);
    }

    #[test]
    fn no_answer_is_said_so_and_not_as_a_null_value() {
        let none = Given {
            geen_antwoord: true,
            ..Given::default()
        };
        let text = serde_json::to_value(Reply::Antwoord(Box::new(none.clone()))).unwrap();
        assert_eq!(text["geen_antwoord"], json!(true));
        let back: Reply = serde_json::from_value(text).unwrap();
        assert_eq!(back, Reply::Antwoord(Box::new(none)));
    }
}
