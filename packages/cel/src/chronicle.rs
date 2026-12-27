//! The chronolexogram, and the chronicle a cell appends chronolexograms to.
//!
//! A chronicle is append-only. It lives in memory, or in a JSON Lines file with
//! one chronolexogram per line, written (and synced) before the chronolexogram
//! is added in memory. A chronicle has one writer: two cells open on the same
//! file do not see each other's chronolexograms.
//!
//! The order of a chronicle lies in the sequence number of each
//! chronolexogram, and beside each number stands the time it was recorded
//! ("De volgorde in een kroniek ligt vast in het volgnummer; bij elk nummer
//! staat de vastleggingstijd. Die loopt niet terug.", *Chronolexografie als
//! staatsboekhouding* §3.5). The chronicle gives both when it appends a
//! chronolexogram, not the caller. A question about a moment reads up to the
//! last sequence number of that moment ([`Chronicle::last_on`]).

use std::collections::BTreeMap;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, NaiveDate, SubsecRound, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::error::{Result, refused, setup};
use crate::sources::CitedSource;
use regelrecht_engine::RegulationRead;
use regelrecht_law_model::stored;

/// The `kind` of an executogram: the record of a fact an article requires
/// (RFC-051). The fact itself is named under `fact`.
pub const EXECUTOGRAM: &str = "EXECUTOGRAM";

/// A chronolexogram (`Gram` for short): one recorded application or
/// objection, the decision on one, or an executogram (RFC-051), as the law
/// describes it.
///
/// The chronolexogram does not repeat the law. Its establishing article and the
/// day it was recorded name the law version in force; the provisions each field
/// and output rest on follow from that version. A submission or a decision
/// also refers to each regulation version it was taken under, by `$id`,
/// `valid_from` and content hash (`law_versions`), so a replay can tell that
/// the corpus changed since.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Gram {
    /// Its own id, a uuid v7.
    pub id: String,
    /// What the law says arises, in its own word: the kind of act, by its
    /// short name. Under `acts` (schema v0.10.0, RFC-062) that is the kind
    /// of the item, such as `AANVRAAG`, `BEZWAAR` or `BESLUIT`. A
    /// beschikking is no kind: it is a `BESLUIT` with `legal_character:
    /// BESCHIKKING`. Below v0.10.0 it is the kind of the submission
    /// (`produces.submission.kind`), the legal character of a decision
    /// (`produces.legal_character`), or the `type` of a list item, as that
    /// version names it; or [`EXECUTOGRAM`] for an executogram.
    pub kind: String,
    /// The article that establishes it or decides, `<regulation>#<article>`
    /// (RFC-022 `basis`); for an executogram, the article that requires
    /// the fact it records (RFC-051).
    pub basis: String,
    /// For an executogram, the fact it records, by the name the article
    /// gives it in `requires` (schema v0.8.7, RFC-051). Absent otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fact: Option<String>,
    /// The chronolexogram it refers to: for a decision, the application or
    /// objection it is taken on (RFC-045 §7); for an objection, the
    /// decision it contests; for the receipt of a copy, the decision of this
    /// cell the copy concerns (RFC-053). Absent for any other executogram
    /// (RFC-051), and for a submission that refers to a copy: that one
    /// holds `received`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refers_to: Option<String>,
    /// What came in from another cell (RFC-053): for a submission that
    /// contests a decision of another cell, the decision of which it holds
    /// a copy; for the receipt of a copy, the chronolexogram the copy is
    /// of. The cell keeps what it received, not a live link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub received: Option<Received>,
    /// For a decision taken again on a submission already decided on, the
    /// later chronolexogram that refers to the earlier decision and lets
    /// the cell decide again, such as the receipt of a judgment that
    /// annulled it (RFC-053).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<String>,
    /// The cell that recorded it (RFC-022 `recording_actor`).
    pub recording_actor: String,
    /// Its place in the order of the chronicle (volgnummer): 1 for the
    /// first chronolexogram, one more for each after it. The chronicle
    /// numbers it when it appends it ([`Chronicle::append`]), whatever the
    /// caller held; 0 only for a chronolexogram in no chronicle yet. One
    /// kept before chronicles numbered theirs gets its number when the
    /// chronicle is read back ([`Chronicle::open`]).
    #[serde(default, skip_serializing_if = "is_unnumbered")]
    pub sequence: u64,
    /// The moment the chronicle wrote it (vastleggingstijd), to the
    /// microsecond. The chronicle takes its clock when it appends, and never
    /// a moment before the last one it recorded. Absent for one kept before
    /// chronicles recorded the moment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorded_at: Option<DateTime<Utc>>,
    /// The day the cell recorded it.
    pub recorded_on: NaiveDate,
    /// The moment that counts, when the law names one (`produces.moment`).
    /// It is not part of what the application holds (RFC-045).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub moment: Option<GramMoment>,
    /// What the application holds: the values supplied, and `null` for a
    /// field left out that can be absent, as the engine received them.
    pub fields: BTreeMap<String, Value>,
    // Which fields hold a finding of the deciding authority is not stored:
    // a replay of the decision says so ([`crate::Cell::findings`]).
    /// Fields that cannot be absent and that the application left out. An
    /// incomplete application is still recorded (Awb 4:5).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing: Vec<String>,
    /// The outputs of a decision. A submission holds none: what its article
    /// and the hooks on it give, such as the last day of the decision period
    /// (Awb 4:13), follows from its fields and the law of its day, and the
    /// cell computes it when asked ([`crate::Cell::submission_outputs`]).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub outputs: BTreeMap<String, Value>,
    /// The regulation versions whose articles ran when the cell recorded
    /// it, each once, and the reductions that answered it: a reference to
    /// the law it rests on, not a copy of it. Empty for an executogram and a
    /// receipt, which run no article, and for a record from before the cell
    /// kept them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub law_versions: Vec<RegulationRead>,
    /// For a decision, every answer it took, as it cites it
    /// ([`crate::sources`]): which cell answered from which of its
    /// chronicles and what reduction, with which parameters, up to which
    /// sequence number, and what. Empty for any
    /// other record, for a decision that took no answer, and for one from
    /// before the cell kept them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<CitedSource>,
    /// The fields holding the date of the act (`act_date: true` under
    /// `act_kinds`, RFC-062) that the recorder supplied: a day no later than
    /// [`Gram::recorded_on`], such as the Friday an application came in
    /// that the cell records on Monday. Any other such field holds the day
    /// the cell recorded the act, its default (P14: every date but the
    /// moment of recording is content).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supplied_dates: Vec<String>,
}

/// Whether `sequence` is the number of a chronolexogram in no chronicle.
fn is_unnumbered(sequence: &u64) -> bool {
    *sequence == 0
}

impl Gram {
    /// Whether it records a fact an article requires (RFC-051): an
    /// executogram, or a fact recorded as an act of the kind its
    /// requirement names (an act of a declared kind, schema v0.10.0).
    pub fn is_fact(&self) -> bool {
        self.fact.is_some()
    }

    /// The value it holds under `name`: a field, or else an output.
    pub fn held(&self, name: &str) -> Option<&Value> {
        self.fields.get(name).or_else(|| self.outputs.get(name))
    }

    /// The day of its moment, if `name` is the parameter the law names for
    /// it (RFC-045).
    pub fn moment_on(&self, name: &str) -> Option<NaiveDate> {
        self.moment
            .as_ref()
            .filter(|m| m.parameter.as_deref() == Some(name))
            .map(|m| m.on)
    }
}

/// A chronolexogram of another cell, as a cell that received a copy of it
/// names it (RFC-053).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Received {
    /// The cell that recorded it (its `recording_actor`).
    pub from: String,
    /// Its id in the chronicle of that cell.
    pub id: String,
    /// What the announcement of that decision held (Awb 3:40), as the copy
    /// carried it: its fields and its outputs, such as the end of the
    /// objection period (Awb 6:8). A submission that contests the decision
    /// keeps it, because a hook on the submission reads it as
    /// `$act.refers_to` (schema v0.10.0, RFC-062) and this cell holds no
    /// copy of the announcement itself. `None` for a decision without one,
    /// and for a record that contests nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub announced: Option<BTreeMap<String, Value>>,
    /// The kind of that decision and its day, when a submission contests it:
    /// a hook on the submission reads the variant of the decision
    /// (`$act.refers_to.variant`), which its article gives in the law of the
    /// day it was taken. `None` for a record that contests nothing, and for
    /// one recorded before the cell kept it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decision: Option<ReceivedDecision>,
}

/// What a cell keeps of the decision a copy is of, beside its value
/// ([`Received::decision`]).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceivedDecision {
    /// The kind of the decision, as its own cell recorded it.
    pub kind: String,
    /// The day its own cell recorded it.
    pub recorded_on: NaiveDate,
}

/// A copy of a decision that a cell hands to another (RFC-053): the
/// chronolexogram as the source recorded it, its decision value as the
/// source builds it from a replay in its own cell, and what the
/// submission it was taken on had received, if anything. Only the source
/// makes one ([`crate::Cell::afschrift`]); the receiving cell cannot replay
/// the decision and keeps the copy as the document it got.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Afschrift {
    /// The cell that made the copy, which recorded the decision.
    pub from: String,
    /// The decision as recorded.
    pub gram: Gram,
    /// Its decision value `{basis, taken_on, fields, findings,
    /// outputs}` (RFC-045 §6).
    pub value: Value,
    /// The decision of another cell that the submission it was taken on
    /// contests, as that submission received it: for a judgment, the
    /// decision of the administrative body the appeal was against.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub about: Option<Received>,
    /// The announcement of the decision, a record of its own that refers
    /// to it (Awb 3:40, RFC-062), when the cell recorded one: a submission
    /// against the decision takes what it holds, such as the end of the
    /// period (Awb 6:8).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub announcement: Option<Gram>,
}

/// The moment that counts for a chronolexogram, as recorded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GramMoment {
    /// The parameter the law names for it, which the engine received the
    /// moment in. Absent when the law names none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameter: Option<String>,
    /// The day it fell on. The cell takes the day it records the
    /// chronolexogram.
    pub on: NaiveDate,
    /// The article that names the moment.
    pub declared_by: String,
}

/// The chronolexograms of one cell, in the order they were recorded.
#[derive(Debug, Default)]
pub struct Chronicle {
    /// The file it is kept in; `None` for a chronicle in memory.
    path: Option<PathBuf>,
    grams: Vec<Gram>,
}

/// Whether the values `gram` holds read back as engine values
/// ([`stored::from_stored`]): a damaged decimal is an error.
fn readable(gram: &Gram) -> Result<()> {
    for value in gram.fields.values().chain(gram.outputs.values()) {
        stored::from_stored(value)
            .map_err(|e| setup(format!("chronolexogram '{}': {e}", gram.id)))?;
    }
    Ok(())
}

impl Chronicle {
    /// An empty chronicle in memory.
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Open the chronicle in the JSON Lines file at `path`, reading the
    /// chronolexograms already there. A missing file is an empty chronicle. The
    /// chronolexograms in the file must keep the rules of
    /// [`Chronicle::append`].
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e.into()),
        };
        let mut chronicle = Self::in_memory();
        for (i, line) in text.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let mut gram: Gram = serde_json::from_str(line)
                .map_err(|e| setup(format!("{} line {}: {e}", path.display(), i + 1)))?;
            readable(&gram)
                .map_err(|e| setup(format!("{} line {}: {e}", path.display(), i + 1)))?;
            chronicle.place(&mut gram);
            chronicle.check(&gram)?;
            chronicle.grams.push(gram);
        }
        chronicle.path = Some(path);
        Ok(chronicle)
    }

    /// A chronicle in memory that holds `grams`, in order. They must keep
    /// the rules of [`Chronicle::append`], and their values read back as
    /// [`Chronicle::open`] reads them. A chronolexogram without a sequence
    /// number gets the next one, as [`Chronicle::open`] gives it.
    pub fn in_memory_with(grams: Vec<Gram>) -> Result<Self> {
        let mut chronicle = Self::in_memory();
        for mut gram in grams {
            readable(&gram)?;
            chronicle.place(&mut gram);
            chronicle.check(&gram)?;
            chronicle.grams.push(gram);
        }
        Ok(chronicle)
    }

    pub fn grams(&self) -> &[Gram] {
        &self.grams
    }

    /// The decisions that rest on what the cell `cell` recorded in its
    /// chronicle up to and including `sequence`: each cites an answer of that
    /// cell that read up to that number or further in that chronicle
    /// ([`Gram::sources`]). A correction of the record with that number thus
    /// shows which decisions may have used it; a decision that read past a
    /// record need not have counted it, which its replay tells. A decision
    /// that keeps no sources is not among them. The chronicle keeps no index
    /// of this: it reads it from the decisions.
    pub fn citing<'g, 'c>(
        &'g self,
        cell: &'c str,
        sequence: u64,
    ) -> impl Iterator<Item = &'g Gram> + use<'g, 'c> {
        self.grams.iter().filter(move |gram| {
            gram.sources.iter().any(|s| {
                s.of_chronicle_of(cell)
                    && s.provenance
                        .last_sequence
                        .is_some_and(|read| read >= sequence)
            })
        })
    }

    /// The chronolexograms up to and including the sequence number
    /// `sequence`: all of them when the chronicle holds fewer. A question
    /// that reads up to the same number reads the same chronolexograms,
    /// whatever the chronicle recorded after it.
    pub fn up_to(&self, sequence: u64) -> &[Gram] {
        let end = usize::try_from(sequence).map_or(self.grams.len(), |n| n.min(self.grams.len()));
        &self.grams[..end]
    }

    /// The sequence number of the last chronolexogram recorded on or before
    /// `on`, 0 when there is none: a question about a day reads up to it
    /// ("Een vraag naar een moment wordt vertaald naar het laatste
    /// volgnummer tot dat moment", SB §3.5). The day is `recorded_on`,
    /// which does not go back either.
    pub fn last_on(&self, on: NaiveDate) -> u64 {
        let count = self.grams.partition_point(|g| g.recorded_on <= on);
        self.grams[..count].last().map_or(0, |g| g.sequence)
    }

    /// The same chronolexograms, in a chronicle in memory: what is appended
    /// to the copy stays out of this chronicle and its file.
    pub(crate) fn in_memory_copy(&self) -> Self {
        Self {
            path: None,
            grams: self.grams.clone(),
        }
    }

    /// Append a chronolexogram: to the file first (if there is one), then to
    /// memory. The chronicle gives it the next sequence number and the
    /// moment it records it ([`Gram::sequence`], [`Gram::recorded_at`]).
    ///
    /// The chronicle has one clock and it only moves forward: a chronolexogram
    /// dated before the last chronolexogram is refused. The same day is fine.
    pub fn append(&mut self, gram: Gram) -> Result<&Gram> {
        self.append_all(vec![gram])?;
        Ok(&self.grams[self.grams.len() - 1])
    }

    /// Append `grams` together: all of them, or none, so a batch half
    /// written never reaches the file. They take the next sequence numbers,
    /// in order, and one moment of recording.
    ///
    /// # Errors
    ///
    /// A chronolexogram the chronicle refuses ([`Chronicle::append`]), a
    /// value that does not read back, and a file that cannot be written.
    pub fn append_all(&mut self, mut grams: Vec<Gram>) -> Result<&[Gram]> {
        let before = self.grams.len();
        let at = self.next_moment();
        for (sequence, gram) in (self.next_sequence()..).zip(grams.iter_mut()) {
            gram.sequence = sequence;
            gram.recorded_at = Some(at);
        }
        for gram in &grams {
            // Checked against the chronicle and the ones before it, and
            // read back as `open` reads it, so no file is written that does
            // not open again.
            if let Err(e) = readable(gram).and_then(|()| self.check(gram)) {
                self.grams.truncate(before);
                return Err(e);
            }
            self.grams.push(gram.clone());
        }
        self.grams.truncate(before);
        if let Some(path) = &self.path {
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let mut line = String::new();
            for gram in &grams {
                line.push_str(&serde_json::to_string(gram).map_err(|e| setup(e.to_string()))?);
                line.push('\n');
            }
            let mut file = OpenOptions::new().create(true).append(true).open(path)?;
            // All or nothing: a write that fails halfway is cut off again, so
            // no half line is left for the next chronolexogram or the next
            // `open`.
            let before = file.metadata()?.len();
            if let Err(e) = file
                .write_all(line.as_bytes())
                .and_then(|()| file.sync_data())
            {
                let _ = file.set_len(before);
                return Err(e.into());
            }
        }
        self.grams.extend(grams);
        Ok(&self.grams[before..])
    }

    /// The sequence number the next chronolexogram gets.
    fn next_sequence(&self) -> u64 {
        self.grams.last().map_or(1, |g| g.sequence + 1)
    }

    /// The moment of recording for what is appended now: the clock, or the
    /// last moment recorded where the clock stands before it, so the moment
    /// does not go back. To the microsecond, as a store such as PostgreSQL
    /// keeps it.
    fn next_moment(&self) -> DateTime<Utc> {
        let now = Utc::now().trunc_subsecs(6);
        self.last_moment().map_or(now, |last| now.max(last))
    }

    /// The moment of the last chronolexogram that holds one.
    fn last_moment(&self) -> Option<DateTime<Utc>> {
        self.grams.iter().rev().find_map(|g| g.recorded_at)
    }

    /// Give `gram`, read back from where the chronicle is kept, its
    /// sequence number if it holds none: the next one. A chronolexogram kept
    /// before chronicles numbered theirs takes its place in the order so.
    fn place(&self, gram: &mut Gram) {
        if gram.sequence == 0 {
            gram.sequence = self.next_sequence();
        }
    }

    fn check(&self, gram: &Gram) -> Result<()> {
        let next = self.next_sequence();
        if gram.sequence != next {
            return Err(refused(format!(
                "chronolexogram '{}' has sequence number {}, where the chronicle is at {next}: \
                 the numbers follow each other",
                gram.id, gram.sequence
            )));
        }
        if let (Some(at), Some(last)) = (gram.recorded_at, self.last_moment())
            && at < last
        {
            return Err(refused(format!(
                "chronolexogram '{}' was recorded at {at}, before the last moment of the \
                 chronicle ({last}): the moment of recording does not go back",
                gram.id
            )));
        }
        if self.grams.iter().any(|g| g.id == gram.id) {
            return Err(refused(format!(
                "chronolexogram '{}' is already in the chronicle",
                gram.id
            )));
        }
        match self.grams.last() {
            Some(last) if gram.recorded_on < last.recorded_on => Err(refused(format!(
                "chronolexogram '{}' is dated {}, before the last chronolexogram of the chronicle ('{}', {}): \
                 the chronicle does not go back in time",
                gram.id, gram.recorded_on, last.id, last.recorded_on
            ))),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn day(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    /// A fictional executogram with id `id`, recorded on `on`.
    fn gram(id: &str, on: &str) -> Gram {
        Gram {
            id: id.into(),
            kind: EXECUTOGRAM.into(),
            basis: "test_wet#1".into(),
            fact: Some("feit".into()),
            refers_to: None,
            received: None,
            after: None,
            recording_actor: "test_cel".into(),
            sequence: 0,
            recorded_at: None,
            sources: Vec::new(),
            recorded_on: day(on),
            moment: None,
            fields: BTreeMap::new(),
            missing: Vec::new(),
            outputs: BTreeMap::new(),
            law_versions: Vec::new(),
            supplied_dates: Vec::new(),
        }
    }

    #[test]
    fn the_chronicle_numbers_each_record_and_gives_its_moment() {
        let mut chronicle = Chronicle::in_memory();
        // What the caller holds does not count: the chronicle numbers.
        let mut first = gram("a", "2026-03-01");
        first.sequence = 7;
        let a = chronicle.append(first).unwrap().clone();
        assert_eq!(a.sequence, 1);
        let batch = chronicle
            .append_all(vec![gram("b", "2026-03-01"), gram("c", "2026-03-02")])
            .unwrap()
            .to_vec();
        assert_eq!(batch.iter().map(|g| g.sequence).collect::<Vec<_>>(), [2, 3]);
        // One act, one moment; and the moment does not go back.
        assert_eq!(batch[0].recorded_at, batch[1].recorded_at);
        assert!(a.recorded_at.unwrap() <= batch[0].recorded_at.unwrap());
        // The number is kept with the record.
        assert_eq!(serde_json::to_value(&a).unwrap()["sequence"], 1);
    }

    #[test]
    fn a_record_kept_without_a_number_takes_its_place_when_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kroniek.jsonl");
        // Two lines as a chronicle wrote them before it numbered records.
        let mut text = String::new();
        for g in [gram("a", "2026-03-01"), gram("b", "2026-03-02")] {
            let line = serde_json::to_value(&g).unwrap();
            assert!(line.get("sequence").is_none() && line.get("recorded_at").is_none());
            text.push_str(&format!("{line}\n"));
        }
        std::fs::write(&path, text).unwrap();
        let mut chronicle = Chronicle::open(&path).unwrap();
        let read: Vec<(u64, Option<DateTime<Utc>>)> = chronicle
            .grams()
            .iter()
            .map(|g| (g.sequence, g.recorded_at))
            .collect();
        assert_eq!(read, [(1, None), (2, None)]);
        // What is appended after them counts on, and opens again so.
        chronicle.append(gram("c", "2026-03-03")).unwrap();
        let again = Chronicle::open(&path).unwrap();
        assert_eq!(again.grams()[2].sequence, 3);
        assert!(again.grams()[2].recorded_at.is_some());
    }

    #[test]
    fn numbers_that_do_not_follow_each_other_do_not_open() {
        let mut second = gram("b", "2026-03-01");
        second.sequence = 3;
        let e = Chronicle::in_memory_with(vec![gram("a", "2026-03-01"), second]).unwrap_err();
        assert!(
            e.to_string().contains("the numbers follow each other"),
            "{e}"
        );
    }

    #[test]
    fn a_moment_of_recording_before_the_last_does_not_open() {
        let mut first = gram("a", "2026-03-01");
        first.recorded_at = Some("2026-03-01T10:00:00Z".parse().unwrap());
        let mut second = gram("b", "2026-03-01");
        second.recorded_at = Some("2026-03-01T09:00:00Z".parse().unwrap());
        let e = Chronicle::in_memory_with(vec![first, second]).unwrap_err();
        assert!(e.to_string().contains("does not go back"), "{e}");
    }

    #[test]
    fn read_up_to_sequence_number() {
        let chronicle = Chronicle::in_memory_with(vec![
            gram("a", "2026-03-01"),
            gram("b", "2026-03-01"),
            gram("c", "2026-03-03"),
        ])
        .unwrap();
        let ids = |grams: &[Gram]| grams.iter().map(|g| g.id.clone()).collect::<Vec<_>>();
        assert_eq!(ids(chronicle.up_to(2)), ["a", "b"]);
        assert_eq!(ids(chronicle.up_to(0)), Vec::<String>::new());
        assert_eq!(ids(chronicle.up_to(9)), ["a", "b", "c"]);
        // A day reads up to the last number recorded on or before it.
        assert_eq!(chronicle.last_on(day("2026-02-28")), 0);
        assert_eq!(chronicle.last_on(day("2026-03-01")), 2);
        assert_eq!(chronicle.last_on(day("2026-03-02")), 2);
        assert_eq!(chronicle.last_on(day("2026-03-03")), 3);
    }
}
