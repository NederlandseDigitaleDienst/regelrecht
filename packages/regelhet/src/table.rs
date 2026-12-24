//! A table from the chronicle: what a table element of the UI spec
//! ([`Tabel`]) shows beside one submission, with per row where it comes from.
//!
//! The rows are records: an array of records the submission holds (a field,
//! or an output), an array its article gives on the records as they are now,
//! or every record of a fact the executor has seen. The columns are the keys
//! the UI spec names. Per row the table says where it comes from: the record
//! that holds it (the submission, or the executogram of the fact), and for
//! each fact the UI spec names under `provenance` the last record of it that
//! the executor has seen, whose fields equal the row on the keys of `match`; with
//! no `match`, on every key the row and the record share whose value is no
//! list or record. That is how a screen shows, beside a number the
//! submission holds, the record of another cell it was taken from, and on
//! which day that cell recorded it. A row that no such record matches says
//! so, rather than leaving it out.
//!
//! Rows from a fact are the records of that fact that belong to the
//! submission: those whose fields equal, on the keys they share, a row of a
//! list of records the submission holds, or else a field of the submission
//! itself. A fact that shares no key with the submission gives every record
//! of it the executor has seen.
//!
//! What the executor has seen is the back office's one rule of visibility
//! ([`crate::service::Service::seen_by_executor`]): the records of its own
//! chronicle, and those of another cell that reached it. A record another
//! cell made and never sent stays out of every row and every source, also
//! when its fact is the table's.
//!
//! A table of a fact with `each` makes a row per item of the list of records
//! that field of a record holds: the item's keys are columns beside those of
//! the record, and the record's own values, with where it comes from, stand
//! in the first row of its items only; the rows after it continue it
//! (`vervolg`). A record whose list is empty is one row.
//!
//! A column with `lookup` ([`TableLookup`]) takes its value from another
//! record: the last record of the fact it names, in any cell's chronicle,
//! that equals the row on the fields of `match`. That is the one exception
//! to the rule of visibility: whoever has a ground to need data has a right
//! to it, and the server starts only with a lookup of a fact an article of
//! the executor requires (`kern::opzoekingen_zonder_veld`). With `each`, an
//! item of that list of the record does, and a field the item lacks is the
//! record's own.
//! Per such cell the row says which record gave the value (`opgezocht`): the
//! cell, the fact, the record and the day. A row nothing matches leaves the
//! cell empty and names no record. Values are compared as they are recorded:
//! the number `1` is not the text `"1"`.

use std::collections::{BTreeMap, BTreeSet};

use regelrecht_cel::chronicle::Gram;
use regelrecht_poc_chronolexografie::ui_spec::{Tabel, TableLookup};
use serde::Serialize;
use serde_json::{Map, Value};

/// One record a row comes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Source {
    /// The cell that recorded it.
    #[serde(rename = "cel")]
    pub cell: String,
    /// The fact it records, `<regelwerk>#<article>#<fact>`, or the article
    /// of a submission.
    #[serde(rename = "wat")]
    pub what: String,
    /// The record itself, by id.
    #[serde(rename = "stuk")]
    pub record: String,
    /// The day the cell recorded it.
    #[serde(rename = "op")]
    pub on: String,
}

/// Where the value of a column links to (`link: {url, title}` on the
/// column): the web address a field of the row holds, and what it leads to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// Per column of `table` whose value links to an address in another field
/// (`link.url`), that address as the row with `fields` holds it, with what
/// `link.title` says of it. Only an `http(s)` address: anything else a
/// field holds is no link on a screen, so the column stays text there.
pub fn links(table: &Tabel, fields: &Map<String, Value>) -> BTreeMap<String, Link> {
    let text = |field: &str| match fields.get(field) {
        Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    };
    table
        .kolommen
        .iter()
        .filter_map(|k| {
            let to = k.link.to()?;
            let url =
                text(&to.url).filter(|u| u.starts_with("https://") || u.starts_with("http://"))?;
            let title = to.title.as_deref().and_then(text);
            Some((k.name.clone(), Link { url, title }))
        })
        .collect()
}

/// One row of a table, with where it comes from.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// Per column its value; a key the row does not hold is `null`.
    #[serde(rename = "waarden")]
    pub values: Map<String, Value>,
    /// The records it comes from: the one that holds it first.
    #[serde(rename = "herkomst")]
    pub sources: Vec<Source>,
    /// The facts of `provenance` no record of which matched the row.
    #[serde(rename = "zonder_herkomst", skip_serializing_if = "Vec::is_empty")]
    pub unmatched: Vec<String>,
    /// Per column with `lookup` that found a record: the record its value
    /// comes from.
    #[serde(rename = "opgezocht", skip_serializing_if = "BTreeMap::is_empty")]
    pub looked_up: BTreeMap<String, Source>,
    /// Per column whose value links to an address in another field of the
    /// row (`link.url`): that address and what it leads to ([`links`]).
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub links: BTreeMap<String, Link>,
    /// Set on a row that continues the record of the row above it: a
    /// further item of its list (`each`), without the record's own values.
    #[serde(rename = "vervolg", skip_serializing_if = "std::ops::Not::not")]
    pub continues: bool,
}

/// A table as a screen shows it beside one submission.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Table {
    /// The table element of the UI spec.
    #[serde(rename = "tabel")]
    pub spec: Tabel,
    #[serde(rename = "rijen")]
    pub rows: Vec<Row>,
    /// Why the table has no rows where it should have: the submission holds
    /// no array under the field, say.
    #[serde(rename = "leeg", skip_serializing_if = "Option::is_none")]
    pub empty: Option<String>,
}

/// The fact a record records, `<regelwerk>#<article>#<fact>`, if it records
/// one: an executogram, or an act of a kind a required fact names (RFC-062).
fn fact_of(gram: &Gram) -> Option<String> {
    gram.fact.as_ref().map(|f| format!("{}#{}", gram.basis, f))
}

fn source(gram: &Gram, what: String) -> Source {
    Source {
        cell: gram.recording_actor.clone(),
        what,
        record: gram.id.clone(),
        on: gram.recorded_on.to_string(),
    }
}

/// What a lookup found: the value, and the record that holds it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    #[serde(rename = "waarde")]
    pub value: Value,
    #[serde(rename = "herkomst")]
    pub source: Source,
}

/// What `gram`, a record of the fact of `lookup`, gives for `row`: the value
/// when it (or with `each` an item of its list, the last that does) equals
/// the row on every field of `match`. A field of `match` the row does not
/// hold matches nothing.
fn hit(lookup: &TableLookup, row: &Map<String, Value>, gram: &Gram) -> Option<Value> {
    let wanted: Vec<(&String, &Value)> = lookup
        .on
        .iter()
        .map(|(theirs, ours)| Some((theirs, row.get(ours).filter(|v| !v.is_null())?)))
        .collect::<Option<_>>()?;
    let own = |k: &String| gram.fields.get(k);
    let Some(each) = &lookup.each else {
        return wanted
            .iter()
            .all(|(k, v)| own(k) == Some(*v))
            .then(|| own(&lookup.value).cloned().unwrap_or(Value::Null));
    };
    records(own(each)?)
        .into_iter()
        .rev()
        .find(|item| {
            wanted
                .iter()
                .all(|(k, v)| item.get(*k).or_else(|| own(k)) == Some(*v))
        })
        .map(|item| {
            item.get(&lookup.value)
                .or_else(|| own(&lookup.value))
                .cloned()
                .unwrap_or(Value::Null)
        })
}

/// The last of `grams` (by the day it was recorded, then by its place) that
/// gives a value for `row`.
fn last_hit<'a>(
    lookup: &TableLookup,
    row: &Map<String, Value>,
    grams: impl Iterator<Item = &'a Gram>,
) -> Option<Found> {
    grams
        .filter_map(|g| Some((g, hit(lookup, row, g)?)))
        .max_by(|(a, _), (b, _)| a.recorded_on.cmp(&b.recorded_on))
        .map(|(g, value)| Found {
            value,
            source: source(g, lookup.fact.clone()),
        })
}

/// The ids the executor has seen in `own`, its chronicle: each record's own,
/// and of a record of another cell it received, that record's. This is the
/// back office's one rule of visibility; a record another cell made and
/// never sent is not among them. A lookup is the one exception (see the
/// module documentation).
pub fn seen<'a>(own: impl IntoIterator<Item = &'a Gram>) -> BTreeSet<String> {
    own.into_iter()
        .flat_map(|g| {
            std::iter::once(g.id.clone()).chain(g.received.as_ref().map(|r| r.id.clone()))
        })
        .collect()
}

/// What `lookup` finds for `row` in `chronicles` (every cell's records): the
/// value of the last record that matches, and that record. Every cell's,
/// not only what the executor has seen ([`seen`]): the server only starts
/// with a lookup of a fact an article of the executor requires, so the
/// executor has a ground to need it.
pub fn look_up(
    lookup: &TableLookup,
    row: &Map<String, Value>,
    chronicles: &[Vec<Gram>],
) -> Option<Found> {
    let of_fact = chronicles
        .iter()
        .flatten()
        .filter(|g| fact_of(g).as_deref() == Some(lookup.fact.as_str()));
    last_hit(lookup, row, of_fact)
}

/// The columns of a table that look their value up, each with the records
/// of its fact, read once for every row.
pub struct Lookups<'a> {
    columns: Vec<(&'a str, &'a TableLookup, Vec<&'a Gram>)>,
}

impl<'a> Lookups<'a> {
    /// The lookups of `spec` on `chronicles` (every cell's records).
    pub fn of(spec: &'a Tabel, chronicles: &'a [Vec<Gram>]) -> Self {
        let columns = spec
            .kolommen
            .iter()
            .filter_map(|k| Some((k.name.as_str(), k.lookup.as_ref()?)))
            .map(|(name, lookup)| {
                let grams = chronicles
                    .iter()
                    .flatten()
                    .filter(|g| fact_of(g).as_deref() == Some(lookup.fact.as_str()))
                    .collect();
                (name, lookup, grams)
            })
            .collect();
        Self { columns }
    }

    /// Put in `values` what each lookup finds for `row`, and say per column
    /// that found a record which one. A column that found none is `null`,
    /// also when the row holds a field of that name.
    pub fn fill(
        &self,
        row: &Map<String, Value>,
        values: &mut Map<String, Value>,
    ) -> BTreeMap<String, Source> {
        let mut sources = BTreeMap::new();
        for (name, lookup, grams) in &self.columns {
            let found = last_hit(lookup, row, grams.iter().copied());
            let (value, source) = match found {
                Some(f) => (f.value, Some(f.source)),
                None => (Value::Null, None),
            };
            values.insert((*name).to_string(), value);
            if let Some(source) = source {
                sources.insert((*name).to_string(), source);
            }
        }
        sources
    }
}

/// The values of `row` per column of `spec`; every key of the row when the
/// spec names no column.
fn values(spec: &Tabel, row: &Map<String, Value>) -> Map<String, Value> {
    if spec.kolommen.is_empty() {
        return row.clone();
    }
    spec.kolommen
        .iter()
        .map(|k| {
            (
                k.name.clone(),
                row.get(&k.name).cloned().unwrap_or(Value::Null),
            )
        })
        .collect()
}

/// The rows of `array`, each a record: anything else in it is left out.
fn records(array: &Value) -> Vec<&Map<String, Value>> {
    array
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .collect()
}

/// Whether `v` is a single value: no list and no record.
fn scalar(v: &Value) -> bool {
    !v.is_array() && !v.is_object()
}

/// The keys `row` and `gram` share with a single value in both.
fn shared(row: &Map<String, Value>, gram: &Gram) -> Vec<String> {
    row.iter()
        .filter(|(k, v)| scalar(v) && gram.fields.get(*k).is_some_and(scalar))
        .map(|(k, _)| k.clone())
        .collect()
}

/// Whether `gram` equals `row` on `keys`, of which there is at least one.
fn equal_on(row: &Map<String, Value>, gram: &Gram, keys: &[String]) -> bool {
    !keys.is_empty()
        && keys
            .iter()
            .all(|k| row.get(k).is_some_and(|v| gram.fields.get(k) == Some(v)))
}

/// Whether the record `gram` is a row of the table `spec` beside
/// `submission`. With `bij_indiening` (`rows.submission` of the UI spec):
/// each key of the record equals the field of the submission it names, and a
/// field the submission does not hold lets nothing through. Without it: the
/// record does not differ from the submission ([`belongs`]).
fn of_submission(spec: &Tabel, gram: &Gram, submission: &Gram) -> bool {
    if spec.bij_indiening.is_empty() {
        return belongs(gram, submission) != Some(false);
    }
    spec.bij_indiening.iter().all(|(key, field)| {
        match (gram.fields.get(key), submission.fields.get(field)) {
            (Some(a), Some(b)) => !b.is_null() && a == b,
            _ => false,
        }
    })
}

/// Whether the record `gram` belongs to `submission`: it equals a row of a
/// list of records the submission holds on the keys they share, or else the
/// submission itself on the fields they share; `None` when they share no
/// key at all, and nothing tells.
fn belongs(gram: &Gram, submission: &Gram) -> Option<bool> {
    let rows: Vec<&Map<String, Value>> = submission
        .fields
        .values()
        .filter_map(Value::as_array)
        .flatten()
        .filter_map(Value::as_object)
        .collect();
    let mut told = false;
    for row in rows {
        let keys = shared(row, gram);
        if keys.is_empty() {
            continue;
        }
        told = true;
        if equal_on(row, gram, &keys) {
            return Some(true);
        }
    }
    if told {
        return Some(false);
    }
    let own: Map<String, Value> = submission
        .fields
        .clone()
        .into_iter()
        .filter(|(_, v)| !v.is_null())
        .collect();
    let keys = shared(&own, gram);
    (!keys.is_empty()).then(|| equal_on(&own, gram, &keys))
}

/// Where `row` comes from besides the record that holds it: per fact of
/// `provenance`, the last record in `grams` whose fields equal the row on
/// the keys of `match`, or on the keys they share when it names none.
fn provenance(
    spec: &Tabel,
    row: &Map<String, Value>,
    grams: &[&Gram],
) -> (Vec<Source>, Vec<String>) {
    let mut found = Vec::new();
    let mut unmatched = Vec::new();
    for h in &spec.herkomst {
        let last = grams
            .iter()
            .copied()
            .filter(|g| fact_of(g).as_deref() == Some(h.fact.as_str()))
            .filter(|g| {
                let keys = if h.on.is_empty() {
                    shared(row, g)
                } else {
                    h.on.clone()
                };
                equal_on(row, g, &keys)
            })
            .max_by(|a, b| a.recorded_on.cmp(&b.recorded_on));
        match last {
            Some(g) => found.push(source(g, h.fact.clone())),
            None => unmatched.push(h.fact.clone()),
        }
    }
    (found, unmatched)
}

/// The rows of the table `spec` that takes a list of rows from a field of
/// `submission` or from an outcome of its article (`outcomes`), each with
/// the records it comes from among `grams`; or why there are none.
fn rows_of_value(
    spec: &Tabel,
    submission: &Gram,
    outcomes: &Value,
    grams: &[&Gram],
) -> (Vec<Row>, Option<String>) {
    let mut rows = Vec::new();
    let mut empty = None;
    let (array, held_by) = match (&spec.veld, &spec.uitkomst) {
        (Some(field), _) => (submission.held(field), submission.basis.clone()),
        (None, Some(outcome)) => (outcomes.get(outcome), submission.basis.clone()),
        (None, None) => (None, submission.basis.clone()),
    };
    match array {
        Some(a) if a.is_array() => {
            for row in records(a) {
                let (mut sources, unmatched) = provenance(spec, row, grams);
                sources.insert(0, source(submission, held_by.clone()));
                rows.push(Row {
                    values: values(spec, row),
                    sources,
                    unmatched,
                    looked_up: BTreeMap::new(),
                    links: BTreeMap::new(),
                    continues: false,
                });
            }
        }
        Some(Value::Null) | None => {
            empty = Some(format!(
                "de indiening houdt niets onder '{}'",
                spec.veld
                    .as_deref()
                    .or(spec.uitkomst.as_deref())
                    .unwrap_or_default()
            ));
        }
        Some(_) => {
            empty = Some(format!(
                "'{}' is geen lijst van rijen",
                spec.veld
                    .as_deref()
                    .or(spec.uitkomst.as_deref())
                    .unwrap_or_default()
            ));
        }
    }
    (rows, empty)
}

/// The table `spec` beside the submission `submission`, on the records of
/// `chronicles` (every cell's) whose id is in `seen`, what the executor has
/// seen ([`crate::service::Service::seen_by_executor`]), with `outcomes`
/// what its article gives on them (for rows from an `outcome`). Rows from a
/// fact and the records of `provenance` come only from those.
pub fn table(
    spec: &Tabel,
    submission: &Gram,
    outcomes: &Value,
    chronicles: &[Vec<Gram>],
    seen: &BTreeSet<String>,
) -> Table {
    let grams: Vec<&Gram> = chronicles
        .iter()
        .flatten()
        .filter(|g| seen.contains(&g.id))
        .collect();
    let mut rows = Vec::new();
    let mut empty = None;
    let lookups = Lookups::of(spec, chronicles);
    if let Some(fact) = &spec.feit {
        for &g in &grams {
            if fact_of(g).as_deref() != Some(fact.as_str()) || !of_submission(spec, g, submission) {
                continue;
            }
            let fields: Map<String, Value> = g.fields.clone().into_iter().collect();
            let (mut sources, unmatched) = provenance(spec, &fields, &grams);
            sources.insert(0, source(g, fact.clone()));
            // A row of the table: what it shows of `shown`, with what its
            // lookups find for `whole`, every field it holds.
            let row = |shown: &Map<String, Value>, whole: &Map<String, Value>, first: bool| {
                let mut values = values(spec, shown);
                let looked_up = lookups.fill(whole, &mut values);
                Row {
                    links: links(spec, whole),
                    values,
                    sources: if first { sources.clone() } else { Vec::new() },
                    unmatched: if first { unmatched.clone() } else { Vec::new() },
                    looked_up,
                    continues: !first,
                }
            };
            let Some(each) = &spec.elk else {
                rows.push(row(&fields, &fields, true));
                continue;
            };
            let items = fields.get(each).map(records).unwrap_or_default();
            let mut own = fields.clone();
            own.remove(each);
            if items.is_empty() {
                rows.push(row(&own, &own, true));
                continue;
            }
            for (i, item) in items.into_iter().enumerate() {
                // A key of the record goes before one of the item; the record's
                // values stand in its first row only.
                let mut whole = own.clone();
                for (k, v) in item {
                    whole.entry(k.clone()).or_insert_with(|| v.clone());
                }
                let shown: Map<String, Value> = if i == 0 {
                    whole.clone()
                } else {
                    whole
                        .iter()
                        .map(|(k, v)| {
                            let v = if own.contains_key(k) {
                                Value::Null
                            } else {
                                v.clone()
                            };
                            (k.clone(), v)
                        })
                        .collect()
                };
                rows.push(row(&shown, &whole, i == 0));
            }
        }
    } else {
        (rows, empty) = rows_of_value(spec, submission, outcomes, &grams);
    }
    Table {
        spec: spec.clone(),
        rows,
        empty,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use regelrecht_cel::chronicle::EXECUTOGRAM;
    use regelrecht_cel::chronicle::Received;
    use regelrecht_poc_chronolexografie::ui_spec::{TableColumn, TableProvenance};
    use serde_json::json;

    /// Every record of `chronicles`, as if the executor had seen them all.
    fn every(chronicles: &[Vec<Gram>]) -> BTreeSet<String> {
        chronicles.iter().flatten().map(|g| g.id.clone()).collect()
    }

    fn gram(
        id: &str,
        kind: &str,
        basis: &str,
        fact: Option<&str>,
        cell: &str,
        on: &str,
        fields: Value,
    ) -> Gram {
        Gram {
            id: id.into(),
            kind: kind.into(),
            basis: basis.into(),
            fact: fact.map(str::to_string),
            refers_to: None,
            received: None,
            after: None,
            recording_actor: cell.into(),
            sequence: 0,
            recorded_at: None,
            sources: Vec::new(),
            recorded_on: NaiveDate::parse_from_str(on, "%Y-%m-%d").unwrap(),
            moment: None,
            fields: serde_json::from_value::<BTreeMap<String, Value>>(fields).unwrap(),
            missing: Vec::new(),
            outputs: BTreeMap::new(),
            law_versions: Vec::new(),
            supplied_dates: Vec::new(),
        }
    }

    fn spec() -> Tabel {
        Tabel {
            naam: "T1".into(),
            element: Some("plaatsen_per_wijk".into()),
            rol: Some("behandelaar".into()),
            rol_generiek: None,
            veld: Some("plaatsen".into()),
            uitkomst: None,
            feit: None,
            kolommen: vec![
                TableColumn {
                    name: "wijk".into(),
                    label: Some("Wijk".into()),
                    link: Default::default(),
                    columns: Vec::new(),
                    lookup: None,
                },
                TableColumn {
                    name: "aantal".into(),
                    label: Some("Aantal".into()),
                    link: Default::default(),
                    columns: Vec::new(),
                    lookup: None,
                },
            ],
            elk: None,
            herkomst: vec![TableProvenance {
                fact: "telling#3#telling_ontvangen".into(),
                on: vec!["wijk".into()],
            }],
            bij_indiening: BTreeMap::new(),
            groep: None,
            label: None,
            help: None,
        }
    }

    #[test]
    fn a_row_names_the_submission_and_the_last_matching_record_of_another_cell() {
        let aanvraag = gram(
            "a1",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({"plaatsen": [{"wijk": "Noord", "aantal": 3, "extra": 1}, {"wijk": "Zuid", "aantal": 2}]}),
        );
        let telling = |id: &str, wijk: &str, on: &str| {
            gram(
                id,
                EXECUTOGRAM,
                "telling#3",
                Some("telling_ontvangen"),
                "bureau",
                on,
                json!({"wijk": wijk}),
            )
        };
        let chronicles = vec![
            vec![aanvraag.clone()],
            vec![
                telling("t1", "Noord", "2026-01-02"),
                telling("t2", "Noord", "2026-02-02"),
            ],
        ];
        let t = table(
            &spec(),
            &aanvraag,
            &Value::Null,
            &chronicles,
            &every(&chronicles),
        );
        assert_eq!(t.rows.len(), 2);
        assert_eq!(
            t.rows[0].values,
            json!({"wijk": "Noord", "aantal": 3})
                .as_object()
                .unwrap()
                .clone()
        );
        assert_eq!(t.rows[0].sources[0].record, "a1");
        assert_eq!(
            t.rows[0].sources[1].record, "t2",
            "the last record that matches"
        );
        assert_eq!(t.rows[0].sources[1].on, "2026-02-02");
        // Zuid has no count: the row stays, and says so.
        assert_eq!(t.rows[1].sources.len(), 1);
        assert_eq!(
            t.rows[1].unmatched,
            vec!["telling#3#telling_ontvangen".to_string()]
        );
    }

    #[test]
    fn rows_from_a_fact_leave_out_what_the_executor_has_not_seen() {
        let mut s = spec();
        s.veld = None;
        s.feit = Some("telling#3#telling_ontvangen".into());
        s.herkomst.clear();
        let aanvraag = gram(
            "a1",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({}),
        );
        let chronicles = vec![vec![gram(
            "t1",
            EXECUTOGRAM,
            "telling#3",
            Some("telling_ontvangen"),
            "bureau",
            "2026-01-02",
            json!({"wijk": "Oost", "aantal": 4}),
        )]];
        // The bureau recorded the count but never sent it: the executor has
        // only its own submission.
        let seen = BTreeSet::from(["a1".to_string()]);
        let t = table(&s, &aanvraag, &Value::Null, &chronicles, &seen);
        assert!(
            t.rows.is_empty(),
            "a record that never reached the executor"
        );
    }

    #[test]
    fn a_record_the_executor_received_is_a_row_and_one_it_did_not_is_not() {
        let mut s = spec();
        s.veld = None;
        s.feit = Some("telling#3#telling_ontvangen".into());
        let aanvraag = gram(
            "a1",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({}),
        );
        // What the executor recorded on receiving t1 from the bureau.
        let mut ontvangst = gram(
            "o1",
            EXECUTOGRAM,
            "regeling#4",
            Some("telling_verwerkt"),
            "gemeente",
            "2026-01-03",
            json!({}),
        );
        ontvangst.received = Some(Received {
            from: "bureau".into(),
            id: "t1".into(),
            announced: None,
            decision: None,
        });
        let telling = |id: &str, wijk: &str, on: &str| {
            gram(
                id,
                EXECUTOGRAM,
                "telling#3",
                Some("telling_ontvangen"),
                "bureau",
                on,
                json!({"wijk": wijk, "aantal": 4}),
            )
        };
        let chronicles = vec![
            vec![aanvraag.clone(), ontvangst],
            vec![
                telling("t1", "Oost", "2026-01-02"),
                telling("t2", "Oost", "2026-01-05"),
            ],
        ];
        // What `seen_by_executor` gives: its own records and the one it received.
        let seen = BTreeSet::from(["a1".into(), "o1".into(), "t1".into()]);
        let t = table(&s, &aanvraag, &Value::Null, &chronicles, &seen);
        assert_eq!(t.rows.len(), 1, "only the received count");
        assert_eq!(t.rows[0].sources[0].record, "t1");
        assert_eq!(t.rows[0].sources[0].cell, "bureau");
        // The provenance keeps to it too: the later, unreceived t2 for the
        // same district is not the record the row is taken from.
        assert_eq!(t.rows[0].sources[1].record, "t1");
    }

    #[test]
    fn provenance_names_no_record_the_executor_has_not_seen() {
        let aanvraag = gram(
            "a1",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({"plaatsen": [{"wijk": "Noord", "aantal": 3}]}),
        );
        let telling = gram(
            "t1",
            EXECUTOGRAM,
            "telling#3",
            Some("telling_ontvangen"),
            "bureau",
            "2026-01-02",
            json!({"wijk": "Noord"}),
        );
        let chronicles = vec![vec![aanvraag.clone()], vec![telling]];
        let seen = BTreeSet::from(["a1".to_string()]);
        let t = table(&spec(), &aanvraag, &Value::Null, &chronicles, &seen);
        assert_eq!(t.rows[0].sources.len(), 1, "only the submission");
        assert_eq!(
            t.rows[0].unmatched,
            vec!["telling#3#telling_ontvangen".to_string()]
        );
    }

    #[test]
    fn a_table_with_each_makes_a_row_per_item_of_the_list_of_a_record() {
        let mut s = spec();
        s.veld = None;
        s.feit = Some("telling#3#uitslag_vastgesteld".into());
        s.elk = Some("lijsten".into());
        s.herkomst.clear();
        s.kolommen = ["orgaan", "aanduiding", "aantal"]
            .into_iter()
            .map(|n| TableColumn {
                name: n.into(),
                label: None,
                link: Default::default(),
                columns: Vec::new(),
                lookup: None,
            })
            .collect();
        let aanvraag = gram(
            "a1",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({}),
        );
        let uitslag = |id: &str, orgaan: &str, lijsten: Value| {
            gram(
                id,
                EXECUTOGRAM,
                "telling#3",
                Some("uitslag_vastgesteld"),
                "bureau",
                "2026-01-02",
                json!({"orgaan": orgaan, "lijsten": lijsten}),
            )
        };
        let chronicles = vec![vec![
            uitslag(
                "u1",
                "Raad",
                json!([{"aanduiding": "Noord", "aantal": 2}, {"aanduiding": "Zuid", "aantal": 3}]),
            ),
            uitslag("u2", "Bestuur", json!([])),
        ]];
        let t = table(
            &s,
            &aanvraag,
            &Value::Null,
            &chronicles,
            &every(&chronicles),
        );
        let waarden: Vec<Value> = t.rows.iter().map(|r| json!(r.values)).collect();
        assert_eq!(
            waarden,
            [
                json!({"orgaan": "Raad", "aanduiding": "Noord", "aantal": 2}),
                json!({"orgaan": null, "aanduiding": "Zuid", "aantal": 3}),
                json!({"orgaan": "Bestuur", "aanduiding": null, "aantal": null}),
            ]
        );
        // Where it comes from stands with the record's first row.
        assert_eq!(t.rows[0].sources[0].record, "u1");
        assert!(t.rows[1].sources.is_empty() && t.rows[1].continues);
        assert!(!t.rows[2].continues);
        assert_eq!(json!(t.rows[1])["vervolg"], json!(true));
        assert!(json!(t.rows[0]).get("vervolg").is_none());
    }

    #[test]
    fn without_match_a_row_and_a_record_match_on_the_keys_they_share() {
        let mut s = spec();
        s.herkomst[0].on.clear();
        let aanvraag = gram(
            "a1",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({"plaatsen": [{"wijk": "Noord", "aantal": 3}]}),
        );
        let telling = gram(
            "t1",
            EXECUTOGRAM,
            "telling#3",
            Some("telling_ontvangen"),
            "bureau",
            "2026-01-02",
            json!({"wijk": "Noord", "lijst": [1, 2]}),
        );
        let t = table(
            &s,
            &aanvraag,
            &Value::Null,
            &[vec![aanvraag.clone()], vec![telling.clone()]],
            &every(&[vec![aanvraag.clone()], vec![telling]]),
        );
        assert_eq!(t.rows[0].sources.len(), 2);
        assert!(t.rows[0].unmatched.is_empty());
    }

    #[test]
    fn rows_from_a_fact_keep_to_the_records_of_the_submission() {
        let mut s = spec();
        s.veld = None;
        s.feit = Some("telling#3#telling_ontvangen".into());
        s.herkomst.clear();
        let aanvraag = gram(
            "a1",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({"plaatsen": [{"wijk": "Noord", "aantal": 3}]}),
        );
        let telling = |id: &str, wijk: &str| {
            gram(
                id,
                EXECUTOGRAM,
                "telling#3",
                Some("telling_ontvangen"),
                "bureau",
                "2026-01-02",
                json!({"wijk": wijk, "geteld": 9}),
            )
        };
        let t = table(
            &s,
            &aanvraag,
            &Value::Null,
            &[vec![telling("t1", "Noord"), telling("t2", "Zuid")]],
            &every(&[vec![telling("t1", "Noord"), telling("t2", "Zuid")]]),
        );
        assert_eq!(t.rows.len(), 1, "only Noord belongs to the submission");
        assert_eq!(t.rows[0].values["wijk"], json!("Noord"));
        // A fact that shares nothing with the submission gives every record.
        let los = gram(
            "a2",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({"iets": 1}),
        );
        assert_eq!(
            table(
                &s,
                &los,
                &Value::Null,
                &[vec![telling("t1", "Noord"), telling("t2", "Zuid")]],
                &every(&[vec![telling("t1", "Noord"), telling("t2", "Zuid")]]),
            )
            .rows
            .len(),
            2
        );
    }

    #[test]
    fn rows_from_a_fact_matched_on_a_field_of_the_submission_keep_to_its_records() {
        let mut s = spec();
        s.veld = None;
        s.feit = Some("register#5#gekoppeld".into());
        s.herkomst.clear();
        s.kolommen.clear();
        s.bij_indiening = BTreeMap::from([(
            "nummer_vereniging".to_string(),
            "nummer_opgegeven".to_string(),
        )]);
        let koppeling = |id: &str, nummer: &str| {
            gram(
                id,
                EXECUTOGRAM,
                "register#5",
                Some("gekoppeld"),
                "autoriteit",
                "2026-01-02",
                json!({"nummer_vereniging": nummer, "aanduiding": id}),
            )
        };
        let register = vec![
            koppeling("k1", "111"),
            koppeling("k2", "222"),
            koppeling("k3", "111"),
        ];
        let aanvraag = |fields: Value| {
            gram(
                "a1",
                "AANVRAAG",
                "regeling#2",
                None,
                "gemeente",
                "2026-03-06",
                fields,
            )
        };
        // The record and the submission share no key, so without the match every record would show.
        let t = table(
            &s,
            &aanvraag(json!({"nummer_opgegeven": "111"})),
            &Value::Null,
            std::slice::from_ref(&register),
            &every(std::slice::from_ref(&register)),
        );
        let rijen: Vec<&Value> = t.rows.iter().map(|r| &r.values["aanduiding"]).collect();
        assert_eq!(
            rijen,
            [&json!("k1"), &json!("k3")],
            "only the records of the applicant"
        );
        // A submission without the field, or with it empty, shows none.
        for leeg in [json!({}), json!({"nummer_opgegeven": null})] {
            assert!(
                table(
                    &s,
                    &aanvraag(leeg),
                    &Value::Null,
                    std::slice::from_ref(&register),
                    &every(std::slice::from_ref(&register)),
                )
                .rows
                .is_empty()
            );
        }
    }

    fn lookup(fact: &str, each: Option<&str>, on: &[(&str, &str)], value: &str) -> TableLookup {
        TableLookup {
            fact: fact.into(),
            each: each.map(str::to_string),
            on: on
                .iter()
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect(),
            value: value.into(),
        }
    }

    fn column(name: &str, lookup: Option<TableLookup>) -> TableColumn {
        TableColumn {
            name: name.into(),
            label: None,
            link: Default::default(),
            columns: Vec::new(),
            lookup,
        }
    }

    /// A table of links between a member and a list, with the member's name
    /// from the register of another cell and the list's votes from an item
    /// of the result of a third.
    fn links() -> Tabel {
        let mut s = spec();
        s.veld = None;
        s.feit = Some("regeling#4#koppeling_vastgelegd".into());
        s.herkomst.clear();
        s.kolommen = vec![
            column("lid", None),
            column(
                "naam",
                Some(lookup(
                    "register#2#lid_ingeschreven",
                    None,
                    &[("lidnummer", "lid")],
                    "naam",
                )),
            ),
            column(
                "stemmen",
                Some(lookup(
                    "telling#3#uitslag_vastgesteld",
                    Some("lijsten"),
                    &[("aanduiding", "lijst"), ("gebied", "gebied")],
                    "aantal",
                )),
            ),
        ];
        s
    }

    fn link(id: &str, lid: &str, lijst: &str) -> Gram {
        gram(
            id,
            EXECUTOGRAM,
            "regeling#4",
            Some("koppeling_vastgelegd"),
            "gemeente",
            "2026-03-01",
            json!({"lid": lid, "lijst": lijst, "gebied": "Noord"}),
        )
    }

    fn member(id: &str, nummer: &str, naam: &str, on: &str) -> Gram {
        gram(
            id,
            EXECUTOGRAM,
            "register#2",
            Some("lid_ingeschreven"),
            "vereniging",
            on,
            json!({"lidnummer": nummer, "naam": naam}),
        )
    }

    fn result(id: &str, gebied: &str, on: &str, lijsten: Value) -> Gram {
        gram(
            id,
            EXECUTOGRAM,
            "telling#3",
            Some("uitslag_vastgesteld"),
            "bureau",
            on,
            json!({"gebied": gebied, "lijsten": lijsten}),
        )
    }

    #[test]
    fn a_column_looks_its_value_up_in_the_last_matching_record_of_any_cell() {
        let aanvraag = gram(
            "a1",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({}),
        );
        let chronicles = vec![
            vec![
                aanvraag.clone(),
                link("k1", "L-1", "Rood"),
                link("k2", "L-9", "Blauw"),
            ],
            vec![
                // The later day counts, not the later place in the chronicle.
                member("m2", "L-1", "Anna Voorbeeld-Jansen", "2026-02-01"),
                member("m1", "L-1", "Anna Voorbeeld", "2026-01-01"),
                member("m3", "L-2", "Bram Voorbeeld", "2026-02-02"),
            ],
            vec![
                result(
                    "u1",
                    "Noord",
                    "2026-01-05",
                    json!([{"aanduiding": "Rood", "aantal": 12}, {"aanduiding": "Blauw", "aantal": 7}]),
                ),
                // Another area: its lists do not match, whatever they are called.
                result(
                    "u2",
                    "Zuid",
                    "2026-01-06",
                    json!([{"aanduiding": "Rood", "aantal": 99}]),
                ),
            ],
        ];
        let t = table(
            &links(),
            &aanvraag,
            &Value::Null,
            &chronicles,
            &every(&chronicles),
        );
        assert_eq!(t.rows.len(), 2);
        let first = &t.rows[0];
        assert_eq!(
            json!(first.values),
            json!({"lid": "L-1", "naam": "Anna Voorbeeld-Jansen", "stemmen": 12})
        );
        // Each looked-up cell names its own record: cell, fact, record, day.
        assert_eq!(
            json!(first.looked_up),
            json!({
                "naam": {"cel": "vereniging", "wat": "register#2#lid_ingeschreven", "stuk": "m2", "op": "2026-02-01"},
                "stemmen": {"cel": "bureau", "wat": "telling#3#uitslag_vastgesteld", "stuk": "u1", "op": "2026-01-05"},
            })
        );
        assert_eq!(json!(first)["opgezocht"]["naam"]["stuk"], json!("m2"));
        // The row itself still comes from its own record.
        assert_eq!(first.sources[0].record, "k1");
        // No member L-9: the cell stays empty and names no record.
        let second = &t.rows[1];
        assert_eq!(second.values["naam"], Value::Null);
        assert_eq!(second.values["stemmen"], json!(7));
        assert!(!second.looked_up.contains_key("naam"));
        assert!(json!(t.rows[1])["opgezocht"].get("naam").is_none());
    }

    #[test]
    fn a_lookup_matches_as_recorded_and_not_on_a_field_the_row_lacks() {
        let l = lookup(
            "register#2#lid_ingeschreven",
            None,
            &[("lidnummer", "lid")],
            "naam",
        );
        let chronicles = vec![vec![
            member("m1", "7", "Anna Voorbeeld", "2026-01-01"),
            gram(
                "m2",
                EXECUTOGRAM,
                "register#2",
                Some("lid_ingeschreven"),
                "vereniging",
                "2026-01-02",
                json!({"naam": "Zonder Nummer"}),
            ),
        ]];
        let row = |v: Value| v.as_object().unwrap().clone();
        let found = look_up(&l, &row(json!({"lid": "7"})), &chronicles).unwrap();
        assert_eq!(found.value, json!("Anna Voorbeeld"));
        assert_eq!(found.source.record, "m1");
        // The number 7 is not the text "7"; an absent or empty field matches nothing,
        // also not a record that lacks the field too.
        for other in [json!({"lid": 7}), json!({}), json!({"lid": null})] {
            assert_eq!(look_up(&l, &row(other), &chronicles), None);
        }
        // A record that matches but holds no value is found, with nothing in it.
        let l = lookup(
            "register#2#lid_ingeschreven",
            None,
            &[("lidnummer", "lid")],
            "plaats",
        );
        let found = look_up(&l, &row(json!({"lid": "7"})), &chronicles).unwrap();
        assert_eq!(found.value, Value::Null);
    }

    #[test]
    fn a_lookup_in_a_table_with_each_reads_the_whole_row_of_every_item() {
        let mut s = spec();
        s.veld = None;
        s.feit = Some("telling#3#uitslag_vastgesteld".into());
        s.elk = Some("lijsten".into());
        s.herkomst.clear();
        s.kolommen = vec![
            column("gebied", None),
            column("aanduiding", None),
            column(
                "lid",
                Some(lookup(
                    "regeling#4#koppeling_vastgelegd",
                    None,
                    &[("lijst", "aanduiding"), ("gebied", "gebied")],
                    "lid",
                )),
            ),
        ];
        let aanvraag = gram(
            "a1",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({}),
        );
        let chronicles = vec![
            vec![link("k1", "L-1", "Rood"), link("k2", "L-2", "Blauw")],
            vec![result(
                "u1",
                "Noord",
                "2026-01-05",
                json!([{"aanduiding": "Rood"}, {"aanduiding": "Blauw"}, {"aanduiding": "Geel"}]),
            )],
        ];
        let t = table(
            &s,
            &aanvraag,
            &Value::Null,
            &chronicles,
            &every(&chronicles),
        );
        let leden: Vec<&Value> = t.rows.iter().map(|r| &r.values["lid"]).collect();
        // The second item matches on the area of its record, which its own row leaves empty.
        assert_eq!(leden, [&json!("L-1"), &json!("L-2"), &Value::Null]);
        assert_eq!(t.rows[1].values["gebied"], Value::Null);
        assert!(t.rows[1].continues);
        assert_eq!(t.rows[1].looked_up["lid"].record, "k2");
    }

    #[test]
    fn a_submission_without_the_array_says_why_the_table_is_empty() {
        let aanvraag = gram(
            "a1",
            "AANVRAAG",
            "regeling#2",
            None,
            "gemeente",
            "2026-03-06",
            json!({}),
        );
        let t = table(&spec(), &aanvraag, &Value::Null, &[], &BTreeSet::new());
        assert!(t.rows.is_empty());
        assert!(t.empty.is_some());
    }
}
