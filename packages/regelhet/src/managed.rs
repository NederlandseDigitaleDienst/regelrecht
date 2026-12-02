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
//!
//! A column of the table may look its value up in another record, of the
//! executor or of another cell (`lookup`, [`crate::table::Lookups`]); the row
//! names per such column the record the value comes from (`opgezocht`).
//!
//! Some fields the role does not type ([`prepare`]): a field under `readonly`
//! of `edit` stays what the row holds when the row is changed, and a field
//! under `derived` the server looks up itself in another record when it
//! records the row.

use regelrecht_cel::chronicle::{EXECUTOGRAM, Gram};
use regelrecht_poc_chronolexografie::ui_spec::{Beheertabel, Tabel};
use serde::Serialize;
use serde_json::{Map, Value};
use std::collections::BTreeMap;

use crate::table::{Lookups, Source};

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
    /// Per column with `lookup` that found a record: the record its value
    /// comes from.
    #[serde(rename = "opgezocht", skip_serializing_if = "BTreeMap::is_empty")]
    pub looked_up: BTreeMap<String, Source>,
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

/// The key of the row a record with `fields` is: its value per key of
/// `spec`, `null` for one it does not hold.
fn key_of(spec: &Beheertabel, fields: &Map<String, Value>) -> Vec<Value> {
    spec.sleutels
        .iter()
        .map(|k| fields.get(k).cloned().unwrap_or(Value::Null))
        .collect()
}

/// The fields the executor records for a row of `spec` when the role gives
/// `fields`, on `chronicles` (every cell's records) with `chronicle` the
/// executor's own: what was given, with each field under `derived` as the
/// server looks it up.
///
/// # Errors
///
/// In words, for the one who gave the fields: a field under `readonly` that
/// differs from the row as it stands (a new row gives it freely); a derived
/// field that no record matches or that the record found does not hold; and
/// a derived field given with another value than the one looked up.
pub fn prepare(
    spec: &Beheertabel,
    fields: &Map<String, Value>,
    chronicle: &[Gram],
    chronicles: &[Vec<Gram>],
) -> Result<Map<String, Value>, String> {
    let key = key_of(spec, fields);
    let held = chronicle
        .iter()
        .filter(|g| records(g, &spec.feit))
        .rfind(|g| key_of(spec, &g.fields.clone().into_iter().collect()) == key);
    if let Some(held) = held {
        let null = Value::Null;
        let changed = spec
            .alleen_lezen
            .iter()
            .find(|f| fields.get(*f).unwrap_or(&null) != held.fields.get(*f).unwrap_or(&null));
        if let Some(field) = changed {
            return Err(format!(
                "'{field}' of this row cannot be changed (`readonly`): the row holds {}",
                held.fields.get(field).unwrap_or(&null)
            ));
        }
    }
    let mut out = fields.clone();
    for (field, lookup) in &spec.afgeleid {
        let on = lookup
            .on
            .values()
            .map(|f| format!("{f} = {}", fields.get(f).unwrap_or(&Value::Null)))
            .collect::<Vec<_>>()
            .join(", ");
        let value = match crate::table::look_up(lookup, fields, chronicles) {
            Some(found) if !found.value.is_null() => found.value,
            Some(_) => {
                return Err(format!(
                    "'{field}' is looked up in '{}', and the record with {on} holds no '{}'",
                    lookup.fact, lookup.value
                ));
            }
            None => {
                return Err(format!(
                    "'{field}' is looked up in '{}', and no record of it has {on}",
                    lookup.fact
                ));
            }
        };
        if let Some(given) = fields.get(field).filter(|g| !g.is_null() && **g != value) {
            return Err(format!(
                "'{field}' is looked up in '{}' and is {value} there; the request gives {given}",
                lookup.fact
            ));
        }
        out.insert(field.clone(), value);
    }
    Ok(out)
}

/// The current state of `spec`, shown as `table`, in `chronicle`, the
/// executor's records in the order it made them. `chronicles` are every
/// cell's records, which the columns with `lookup` read.
pub fn current(
    spec: &Beheertabel,
    table: &Tabel,
    chronicle: &[Gram],
    chronicles: &[Vec<Gram>],
) -> Managed {
    let mut rows: Vec<(Vec<Value>, Row)> = Vec::new();
    for g in chronicle.iter().filter(|g| records(g, &spec.feit)) {
        let fields: Map<String, Value> = g.fields.clone().into_iter().collect();
        let key = key_of(spec, &fields);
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
            looked_up: BTreeMap::new(),
        };
        match rows.iter_mut().find(|(k, _)| *k == key) {
            Some((_, held)) => {
                row.earlier = held.earlier + 1;
                *held = row;
            }
            None => rows.push((key, row)),
        }
    }
    let lookups = Lookups::of(table, chronicles);
    let rows = rows
        .into_iter()
        .map(|(_, mut row)| {
            row.looked_up = lookups.fill(&row.fields, &mut row.values);
            row
        })
        .collect();
    Managed {
        spec: spec.clone(),
        table: table.clone(),
        rows,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use regelrecht_poc_chronolexografie::ui_spec::TableColumn;
    use regelrecht_poc_chronolexografie::ui_spec::TableLookup;
    use serde_json::json;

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
            alleen_lezen: Vec::new(),
            afgeleid: BTreeMap::new(),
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
                    lookup: None,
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
        let m = current(&spec(&["lidnummer"]), &table(&["naam"]), &chronicle, &[]);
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
        let m = current(&spec(&["jaar", "wijk"]), &table(&[]), &chronicle, &[]);
        let ids: Vec<&str> = m.rows.iter().map(|r| r.record.as_str()).collect();
        assert_eq!(ids, ["r3", "r2", "r4"]);
        // Without columns a row shows every field.
        assert_eq!(m.rows[0].values["n"], json!(3));
    }

    const REGISTER: &str = "register_x#2#persoon_geregistreerd";

    fn name_lookup() -> TableLookup {
        TableLookup {
            fact: REGISTER.into(),
            each: None,
            on: BTreeMap::from([("nummer".to_string(), "lidnummer".to_string())]),
            value: "naam".into(),
        }
    }

    fn other(id: &str, on: &str, fields: Value) -> Gram {
        let mut g = gram(id, REGISTER, on, fields);
        g.recording_actor = "registerhouder".into();
        g
    }

    #[test]
    fn a_column_of_a_row_is_looked_up_in_another_cell_with_the_record_it_comes_from() {
        let own = [
            gram(
                "r1",
                FEIT,
                "2026-01-02",
                json!({"lidnummer": 1, "rol": "lid"}),
            ),
            gram(
                "r2",
                FEIT,
                "2026-01-03",
                json!({"lidnummer": 2, "rol": "lid"}),
            ),
            gram(
                "r3",
                FEIT,
                "2026-01-04",
                json!({"lidnummer": 1, "rol": "bestuur"}),
            ),
        ];
        let theirs = vec![
            other(
                "p1",
                "2026-01-01",
                json!({"nummer": 1, "naam": "Anna Voorbeeld"}),
            ),
            other(
                "p2",
                "2026-02-01",
                json!({"nummer": 1, "naam": "Anna Voorbeeld-Jansen"}),
            ),
        ];
        let mut t = table(&["lidnummer", "rol", "naam_register"]);
        t.kolommen[2].lookup = Some(name_lookup());
        let chronicles = vec![own.to_vec(), theirs];
        let m = current(&spec(&["lidnummer"]), &t, &own, &chronicles);
        assert_eq!(
            json!(m.rows[0].values),
            json!({"lidnummer": 1, "rol": "bestuur", "naam_register": "Anna Voorbeeld-Jansen"})
        );
        assert_eq!(
            json!(m.rows[0])["opgezocht"],
            json!({"naam_register": {
                "cel": "registerhouder", "wat": REGISTER, "stuk": "p2", "op": "2026-02-01",
            }})
        );
        // What was looked up is no field of the record: a change does not start from it.
        assert!(!m.rows[0].fields.contains_key("naam_register"));
        // Nobody registered number 2: the cell is empty, and names no record.
        assert_eq!(m.rows[1].values["naam_register"], Value::Null);
        assert!(json!(m.rows[1]).get("opgezocht").is_none());
    }

    fn fields(v: Value) -> Map<String, Value> {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn a_readonly_field_is_given_with_a_new_row_and_kept_by_a_change() {
        let mut s = spec(&["jaar"]);
        s.alleen_lezen = vec!["lidnummer".into()];
        let own = [gram(
            "r1",
            FEIT,
            "2026-01-02",
            json!({"jaar": 2026, "lidnummer": 1, "rol": "lid"}),
        )];
        // A change of the rest.
        let same = fields(json!({"jaar": 2026, "lidnummer": 1, "rol": "bestuur"}));
        assert_eq!(prepare(&s, &same, &own, &[]).unwrap(), same);
        // Another value, or none.
        for changed in [
            json!({"jaar": 2026, "lidnummer": 2, "rol": "lid"}),
            json!({"jaar": 2026, "rol": "lid"}),
        ] {
            let e = prepare(&s, &fields(changed), &own, &[]).unwrap_err();
            assert!(e.contains("'lidnummer'") && e.contains("readonly"), "{e}");
        }
        // A new row gives it.
        let new = fields(json!({"jaar": 2027, "lidnummer": 2, "rol": "lid"}));
        assert_eq!(prepare(&s, &new, &own, &[]).unwrap(), new);
    }

    #[test]
    fn a_derived_field_is_looked_up_by_the_server_and_never_taken_from_the_request() {
        let mut s = spec(&["lidnummer"]);
        s.afgeleid = BTreeMap::from([("naam".to_string(), name_lookup())]);
        let chronicles = vec![
            Vec::new(),
            vec![
                other(
                    "p1",
                    "2026-01-01",
                    json!({"nummer": 1, "naam": "Anna Voorbeeld"}),
                ),
                other("p3", "2026-01-01", json!({"nummer": 3})),
            ],
        ];
        // Filled by the server; the same value given is no objection.
        for given in [
            json!({"lidnummer": 1}),
            json!({"lidnummer": 1, "naam": "Anna Voorbeeld"}),
            json!({"lidnummer": 1, "naam": null}),
        ] {
            let out = prepare(&s, &fields(given), &[], &chronicles).unwrap();
            assert_eq!(out["naam"], json!("Anna Voorbeeld"));
        }
        // Another value is refused.
        let e = prepare(
            &s,
            &fields(json!({"lidnummer": 1, "naam": "Iemand Anders"})),
            &[],
            &chronicles,
        )
        .unwrap_err();
        assert!(e.contains("'naam'") && e.contains("Iemand Anders"), "{e}");
        // No record with that number, or one without a name: refused, in words.
        let e = prepare(&s, &fields(json!({"lidnummer": 2})), &[], &chronicles).unwrap_err();
        assert!(
            e.contains("no record") && e.contains("lidnummer = 2"),
            "{e}"
        );
        let e = prepare(&s, &fields(json!({"lidnummer": 3})), &[], &chronicles).unwrap_err();
        assert!(e.contains("holds no 'naam'"), "{e}");
    }

    #[test]
    fn without_records_there_are_no_rows() {
        assert!(
            current(&spec(&["lidnummer"]), &table(&[]), &[], &[])
                .rows
                .is_empty()
        );
    }
}
