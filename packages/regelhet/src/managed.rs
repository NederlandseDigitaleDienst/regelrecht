//! The executor's own data, as the role `gegevensbeheerder` keeps it: per
//! table of the UI spec with `edit` ([`Beheertabel`]) the current state of a
//! fact in the executor's chronicle.
//!
//! A row is the last record of the fact per value of its keys
//! (`latest_per`). To change a row the role records the fact anew with the
//! same keys; to add one, with keys of its own. The records before stay in
//! the chronicle, which is only ever added to, so it holds the history of
//! every row; the table shows what holds now. Rows keep the order in which
//! their keys first came in, so a change does not move a row.

use regelrecht_cel::chronicle::{EXECUTOGRAM, Gram};
use regelrecht_poc_chronolexografie::ui_spec::{Beheertabel, Tabel};
use serde::Serialize;
use serde_json::{Map, Value};

/// One row of the current state: the last record of its keys.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Row {
    /// Per column of the table its value; every field of the record when
    /// the table names no column.
    #[serde(rename = "waarden")]
    pub values: Map<String, Value>,
    /// Every field of the record, which a change starts from.
    #[serde(rename = "velden")]
    pub fields: Map<String, Value>,
    /// The record, by id.
    #[serde(rename = "stuk")]
    pub record: String,
    /// The day it was recorded.
    #[serde(rename = "op")]
    pub on: String,
    /// How many records of these keys came before it.
    #[serde(rename = "eerder")]
    pub earlier: usize,
}

/// A table of the executor's data as the panel Gegevens shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Managed {
    /// What the UI spec says of keeping it: the fact, its keys, whether a row
    /// may be added, and the grounds.
    #[serde(rename = "beheer")]
    pub spec: Beheertabel,
    /// The table element it is: its columns, label and help.
    #[serde(rename = "tabel")]
    pub table: Tabel,
    #[serde(rename = "rijen")]
    pub rows: Vec<Row>,
}

/// Whether `gram` records `fact`, `<regelwerk>#<article>#<fact>`.
fn records(gram: &Gram, fact: &str) -> bool {
    gram.kind == EXECUTOGRAM
        && gram
            .fact
            .as_ref()
            .is_some_and(|f| format!("{}#{f}", gram.basis) == fact)
}

/// The current state of `spec`, shown as `table`, in `chronicle`, the
/// executor's records in the order it made them.
pub fn current(spec: &Beheertabel, table: &Tabel, chronicle: &[Gram]) -> Managed {
    let mut rows: Vec<(Vec<Value>, Row)> = Vec::new();
    for g in chronicle.iter().filter(|g| records(g, &spec.feit)) {
        let fields: Map<String, Value> = g.fields.clone().into_iter().collect();
        let key: Vec<Value> = spec
            .sleutels
            .iter()
            .map(|k| fields.get(k).cloned().unwrap_or(Value::Null))
            .collect();
        let values = if table.kolommen.is_empty() {
            fields.clone()
        } else {
            table
                .kolommen
                .iter()
                .map(|k| {
                    let v = fields.get(&k.name).cloned().unwrap_or(Value::Null);
                    (k.name.clone(), v)
                })
                .collect()
        };
        let mut row = Row {
            values,
            fields,
            record: g.id.clone(),
            on: g.recorded_on.to_string(),
            earlier: 0,
        };
        match rows.iter_mut().find(|(k, _)| *k == key) {
            Some((_, held)) => {
                row.earlier = held.earlier + 1;
                *held = row;
            }
            None => rows.push((key, row)),
        }
    }
    Managed {
        spec: spec.clone(),
        table: table.clone(),
        rows: rows.into_iter().map(|(_, r)| r).collect(),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use regelrecht_poc_chronolexografie::ui_spec::TableColumn;
    use serde_json::json;
    use std::collections::BTreeMap;

    const FEIT: &str = "regeling_x#3#lid_ingeschreven";

    fn gram(id: &str, fact: &str, on: &str, fields: Value) -> Gram {
        let (basis, fact) = fact.rsplit_once('#').unwrap();
        Gram {
            id: id.into(),
            kind: EXECUTOGRAM.into(),
            basis: basis.into(),
            fact: Some(fact.into()),
            refers_to: None,
            received: None,
            after: None,
            recording_actor: "vereniging".into(),
            recorded_on: NaiveDate::parse_from_str(on, "%Y-%m-%d").unwrap(),
            moment: None,
            fields: serde_json::from_value::<BTreeMap<String, Value>>(fields).unwrap(),
            missing: Vec::new(),
            outputs: BTreeMap::new(),
            law_versions: Vec::new(),
        }
    }

    fn spec(sleutels: &[&str]) -> Beheertabel {
        Beheertabel {
            tabel: "LEDEN".into(),
            feit: FEIT.into(),
            sleutels: sleutels.iter().map(|s| s.to_string()).collect(),
            toevoegen: true,
            grondslag: vec!["regeling_x#3".into()],
        }
    }

    fn table(columns: &[&str]) -> Tabel {
        Tabel {
            naam: "LEDEN".into(),
            element: None,
            rol: Some("gegevensbeheerder".into()),
            rol_generiek: None,
            veld: None,
            uitkomst: None,
            feit: Some(FEIT.into()),
            kolommen: columns
                .iter()
                .map(|c| TableColumn {
                    name: c.to_string(),
                    label: None,
                    link: false,
                    columns: Vec::new(),
                })
                .collect(),
            herkomst: Vec::new(),
            bij_indiening: BTreeMap::new(),
            elk: None,
            label: None,
            help: None,
        }
    }

    #[test]
    fn a_row_is_the_last_record_of_its_keys_in_the_place_of_the_first() {
        let chronicle = [
            gram(
                "r1",
                FEIT,
                "2026-01-02",
                json!({"lidnummer": 1, "naam": "Anna"}),
            ),
            gram(
                "r2",
                FEIT,
                "2026-01-03",
                json!({"lidnummer": 2, "naam": "Bram"}),
            ),
            gram(
                "x1",
                "regeling_x#3#ander_feit",
                "2026-01-04",
                json!({"lidnummer": 1}),
            ),
            gram(
                "r3",
                FEIT,
                "2026-01-05",
                json!({"lidnummer": 1, "naam": "Anna B."}),
            ),
        ];
        let m = current(&spec(&["lidnummer"]), &table(&["naam"]), &chronicle);
        assert_eq!(m.rows.len(), 2);
        assert_eq!(m.rows[0].record, "r3", "the change, where the row stood");
        assert_eq!(m.rows[0].on, "2026-01-05");
        assert_eq!(m.rows[0].earlier, 1);
        assert_eq!(
            m.rows[0].values,
            *json!({"naam": "Anna B."}).as_object().unwrap()
        );
        assert_eq!(m.rows[0].fields["lidnummer"], json!(1));
        assert_eq!(m.rows[1].record, "r2");
        assert_eq!(m.rows[1].earlier, 0);
    }

    #[test]
    fn keys_count_together_and_a_missing_key_is_a_key_of_its_own() {
        let chronicle = [
            gram(
                "r1",
                FEIT,
                "2026-01-02",
                json!({"jaar": 2026, "wijk": "Noord", "n": 1}),
            ),
            gram(
                "r2",
                FEIT,
                "2026-01-02",
                json!({"jaar": 2027, "wijk": "Noord", "n": 2}),
            ),
            gram(
                "r3",
                FEIT,
                "2026-01-03",
                json!({"jaar": 2026, "wijk": "Noord", "n": 3}),
            ),
            gram("r4", FEIT, "2026-01-03", json!({"wijk": "Noord", "n": 4})),
        ];
        let m = current(&spec(&["jaar", "wijk"]), &table(&[]), &chronicle);
        let ids: Vec<&str> = m.rows.iter().map(|r| r.record.as_str()).collect();
        assert_eq!(ids, ["r3", "r2", "r4"]);
        // Without columns a row shows every field.
        assert_eq!(m.rows[0].values["n"], json!(3));
    }

    #[test]
    fn without_records_there_are_no_rows() {
        assert!(
            current(&spec(&["lidnummer"]), &table(&[]), &[])
                .rows
                .is_empty()
        );
    }
}
