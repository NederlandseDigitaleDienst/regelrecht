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
//!
//! The rows of a table may start as proposals (`confirm_from` of `edit`,
//! [`Bevestigen`]): records of another fact of the executor, which a tool of
//! its own made. The table then shows per key the last proposal, and the
//! role confirms one with a button: the server records the fact kept with
//! the values of the proposal ([`confirm`]), about the proposal, so the
//! chronicle shows where the row comes from. A proposal is confirmed once a
//! record of the fact kept holds its key; the row then shows what that
//! record holds, and names it (`bevestigd`).

use regelrecht_cel::chronicle::{EXECUTOGRAM, Gram};
use regelrecht_poc_chronolexografie::ui_spec::{Beheertabel, Bevestigen, Tabel};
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
    /// Per column whose value links to an address in another field of the
    /// row (`link.url`): that address and what it leads to. For a proposal,
    /// confirmed or not, the address the proposal holds.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub links: BTreeMap<String, crate::table::Link>,
    /// In a table of proposals (`confirm_from`): the record of the fact kept
    /// that confirmed this row, or `null` while nobody did. Absent in any
    /// other table.
    #[serde(rename = "bevestigd", skip_serializing_if = "Option::is_none")]
    pub confirmed: Option<Option<Confirmed>>,
    /// On a proposal nobody confirmed: what confirming it records.
    #[serde(rename = "te_bevestigen", skip_serializing_if = "Option::is_none")]
    pub to_confirm: Option<ToConfirm>,
}

/// The record that confirmed a proposal: the last record of the fact kept
/// with its key.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Confirmed {
    /// The record, by id.
    #[serde(rename = "stuk")]
    pub record: String,
    /// The day it was recorded.
    #[serde(rename = "op")]
    pub on: String,
    /// The account whose request recorded it, where the store kept it.
    #[serde(rename = "door")]
    pub by: Option<String>,
}

/// What confirming a proposal records, as the screen shows it before the
/// role confirms.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToConfirm {
    /// The fields of the fact kept, with the values of the proposal; a
    /// derived field with what the server looks up now, where a record
    /// matches.
    #[serde(rename = "velden")]
    pub fields: Map<String, Value>,
    /// The document the proposal rests on, where the UI spec names its
    /// fields and the proposal holds one of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document: Option<DocumentRef>,
}

/// A document a proposal rests on.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DocumentRef {
    /// Its web address, when the proposal holds an `http(s)` one: nothing
    /// else is a link on a screen.
    pub url: Option<String>,
    /// Its description, or else its address as text.
    pub label: Option<String>,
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

/// The fields of a gram as a JSON object.
fn fields_of(gram: &Gram) -> Map<String, Value> {
    gram.fields.clone().into_iter().collect()
}

/// The fields of the fact kept that a proposal with `proposal` gives
/// (`fields` of `confirm_from`); a field the proposal does not hold stays out.
fn mapped(confirm: &Bevestigen, proposal: &Map<String, Value>) -> Map<String, Value> {
    confirm
        .velden
        .iter()
        .filter_map(|(kept, from)| {
            let v = proposal.get(from).filter(|v| !v.is_null())?;
            Some((kept.clone(), v.clone()))
        })
        .collect()
}

/// The last record of the fact kept by `spec` with `key`, in `chronicle`.
fn held<'a>(spec: &Beheertabel, key: &[Value], chronicle: &'a [Gram]) -> Option<&'a Gram> {
    chronicle
        .iter()
        .filter(|g| records(g, &spec.feit))
        .rfind(|g| key_of(spec, &fields_of(g)) == key)
}

/// A key in words, for a refusal: `lijst = "A", gebied = "Noord"`.
fn key_words(spec: &Beheertabel, key: &[Value]) -> String {
    spec.sleutels
        .iter()
        .zip(key)
        .map(|(k, v)| format!("{k} = {v}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The fields the executor records when the role confirms the proposal
/// `proposal`, a record of `chronicle`, the executor's own (`confirm_from`
/// of `spec`): the values of the proposal, and nothing of the request.
/// [`prepare`] fills the derived fields after it.
///
/// # Errors
///
/// In words: `spec` confirms no proposals; `proposal` is no proposal in the
/// chronicle; a later proposal of the same key replaced it; it gives no value
/// for a key; or a record of the fact kept holds its key already.
pub fn confirm(
    spec: &Beheertabel,
    proposal: &str,
    chronicle: &[Gram],
) -> Result<Map<String, Value>, String> {
    let Some(confirm) = &spec.bevestigen else {
        return Err(format!(
            "'{}' is not recorded by confirming a proposal (`confirm_from`)",
            spec.feit
        ));
    };
    let proposals = || chronicle.iter().filter(|g| records(g, &confirm.voorstel));
    let Some(gram) = proposals().find(|g| g.id == proposal) else {
        return Err(format!(
            "'{proposal}' is no proposal ('{}') in the chronicle of the executor",
            confirm.voorstel
        ));
    };
    let fields = mapped(confirm, &fields_of(gram));
    let key = key_of(spec, &fields);
    if let Some(i) = key.iter().position(Value::is_null) {
        return Err(format!(
            "the proposal '{proposal}' gives no '{}', a key of the row (`latest_per`)",
            spec.sleutels[i]
        ));
    }
    let last = proposals().rfind(|g| key_of(spec, &mapped(confirm, &fields_of(g))) == key);
    if let Some(later) = last.filter(|g| g.id != proposal) {
        return Err(format!(
            "the proposal '{proposal}' was replaced by a later one with the same key ('{}')",
            later.id
        ));
    }
    if let Some(held) = held(spec, &key, chronicle) {
        return Err(format!(
            "the proposal '{proposal}' is confirmed already: '{}' holds {}",
            held.id,
            key_words(spec, &key)
        ));
    }
    Ok(fields)
}

/// Whether the role may record a row of `spec` with `fields` without a
/// proposal, in a table whose rows start as proposals: a new row only with
/// `add`, a change of a row only with `change`. Any other table lets it, as
/// the screen offers it.
///
/// # Errors
///
/// In words, when the UI spec leaves that to confirming.
pub fn unconfirmed(
    spec: &Beheertabel,
    fields: &Map<String, Value>,
    chronicle: &[Gram],
) -> Result<(), String> {
    if spec.bevestigen.is_none() {
        return Ok(());
    }
    let key = key_of(spec, fields);
    match held(spec, &key, chronicle) {
        Some(_) if spec.wijzigen => Ok(()),
        None if spec.toevoegen => Ok(()),
        Some(_) => Err(format!(
            "a row of '{}' is not changed (`change`): it holds what its proposal said",
            spec.tabel
        )),
        None => Err(format!(
            "a row of '{}' is recorded by confirming a proposal (`bevestigt`), not by \
             giving its fields (`add`)",
            spec.tabel
        )),
    }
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
    if let Some(held) = held(spec, &key, chronicle) {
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
/// cell's records, which the columns with `lookup` read. `by` names the
/// account that recorded a record of the executor, where the store kept it.
pub fn current(
    spec: &Beheertabel,
    table: &Tabel,
    chronicle: &[Gram],
    chronicles: &[Vec<Gram>],
    by: &dyn Fn(&str) -> Option<String>,
) -> Managed {
    let mut rows = kept(spec, chronicle);
    if let Some(confirm) = &spec.bevestigen {
        rows = proposed(spec, confirm, rows, chronicle, chronicles, by);
    }
    let lookups = Lookups::of(table, chronicles);
    let rows = rows
        .into_iter()
        .map(|(_, mut row)| {
            // What the row shows: its own fields, or for a proposal those of
            // the proposal under what the fact kept holds now.
            let shown = std::mem::take(&mut row.values);
            row.values = if table.kolommen.is_empty() {
                shown.clone()
            } else {
                table
                    .kolommen
                    .iter()
                    .map(|k| {
                        let v = shown.get(&k.name).cloned().unwrap_or(Value::Null);
                        (k.name.clone(), v)
                    })
                    .collect()
            };
            row.looked_up = lookups.fill(&shown, &mut row.values);
            row.links = crate::table::links(table, &shown);
            row
        })
        .collect();
    Managed {
        spec: spec.clone(),
        table: table.clone(),
        rows,
    }
}

/// Per key of `spec` the last record of the fact kept in `chronicle`, in the
/// order the keys first came in. `values` holds every field until
/// [`current`] keeps to the columns.
fn kept(spec: &Beheertabel, chronicle: &[Gram]) -> Vec<(Vec<Value>, Row)> {
    let mut rows: Vec<(Vec<Value>, Row)> = Vec::new();
    for g in chronicle.iter().filter(|g| records(g, &spec.feit)) {
        let fields = fields_of(g);
        let key = key_of(spec, &fields);
        let mut row = Row {
            values: fields.clone(),
            fields,
            record: g.id.clone(),
            on: g.recorded_on.to_string(),
            earlier: 0,
            looked_up: BTreeMap::new(),
            links: BTreeMap::new(),
            confirmed: None,
            to_confirm: None,
        };
        match rows.iter_mut().find(|(k, _)| *k == key) {
            Some((_, held)) => {
                row.earlier = held.earlier + 1;
                *held = row;
            }
            None => rows.push((key, row)),
        }
    }
    rows
}

/// The rows of a table of proposals (`confirm`): per key the last proposal
/// in `chronicle`, in the order the keys first came in, each with the record
/// of the fact kept that confirmed it (`kept`) or with what confirming would
/// record; then the rows kept that no proposal names, such as one added by
/// hand. A confirmed row shows the proposal's fields with, under the names
/// of the proposal, what the fact kept holds now.
fn proposed(
    spec: &Beheertabel,
    confirm: &Bevestigen,
    mut kept: Vec<(Vec<Value>, Row)>,
    chronicle: &[Gram],
    chronicles: &[Vec<Gram>],
    by: &dyn Fn(&str) -> Option<String>,
) -> Vec<(Vec<Value>, Row)> {
    // The fields of a record kept, under the names the proposal gives them.
    let as_proposed = |fields: &Map<String, Value>| -> Map<String, Value> {
        confirm
            .velden
            .iter()
            .filter_map(|(kept, from)| Some((from.clone(), fields.get(kept)?.clone())))
            .collect()
    };
    let confirmed = |row: &Row| Confirmed {
        record: row.record.clone(),
        on: row.on.clone(),
        by: by(&row.record),
    };
    let mut rows: Vec<(Vec<Value>, Row)> = Vec::new();
    for g in chronicle.iter().filter(|g| records(g, &confirm.voorstel)) {
        let proposal = fields_of(g);
        let mut to_record = mapped(confirm, &proposal);
        let key = key_of(spec, &to_record);
        let held = kept.iter().position(|(k, _)| *k == key);
        let row = match held.map(|i| &kept[i].1) {
            Some(held) => {
                let mut values = proposal;
                values.extend(as_proposed(&held.fields));
                Row {
                    values,
                    fields: held.fields.clone(),
                    record: g.id.clone(),
                    on: g.recorded_on.to_string(),
                    earlier: held.earlier,
                    looked_up: BTreeMap::new(),
                    links: BTreeMap::new(),
                    confirmed: Some(Some(confirmed(held))),
                    to_confirm: None,
                }
            }
            None => {
                for (field, lookup) in &spec.afgeleid {
                    if let Some(found) = crate::table::look_up(lookup, &to_record, chronicles) {
                        to_record.insert(field.clone(), found.value);
                    }
                }
                let text = |field: &str| match proposal.get(field) {
                    Some(Value::String(s)) if !s.trim().is_empty() => Some(s.trim().to_string()),
                    _ => None,
                };
                let document = confirm.document.as_ref().and_then(|d| {
                    let address = text(&d.url);
                    let web = |a: &String| a.starts_with("https://") || a.starts_with("http://");
                    let label = d
                        .label
                        .as_deref()
                        .and_then(text)
                        .or_else(|| address.clone());
                    let url = address.filter(web);
                    (url.is_some() || label.is_some()).then_some(DocumentRef { url, label })
                });
                Row {
                    values: proposal,
                    fields: Map::new(),
                    record: g.id.clone(),
                    on: g.recorded_on.to_string(),
                    earlier: 0,
                    looked_up: BTreeMap::new(),
                    links: BTreeMap::new(),
                    confirmed: Some(None),
                    to_confirm: Some(ToConfirm {
                        fields: to_record,
                        document,
                    }),
                }
            }
        };
        match rows.iter_mut().find(|(k, _)| *k == key) {
            Some((_, earlier)) => *earlier = row,
            None => rows.push((key, row)),
        }
    }
    // What is kept without a proposal, after the proposals.
    kept.retain(|(key, _)| !rows.iter().any(|(k, _)| k == key));
    for (key, mut row) in kept {
        row.values.extend(as_proposed(&row.fields));
        row.confirmed = Some(Some(confirmed(&row)));
        rows.push((key, row));
    }
    rows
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
            wijzigen: true,
            bevestigen: None,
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
                    link: Default::default(),
                    columns: Vec::new(),
                    lookup: None,
                })
                .collect(),
            herkomst: Vec::new(),
            bij_indiening: BTreeMap::new(),
            groep: None,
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
        let m = current(
            &spec(&["lidnummer"]),
            &table(&["naam"]),
            &chronicle,
            &[],
            &|_| None,
        );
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
        let m = current(
            &spec(&["jaar", "wijk"]),
            &table(&[]),
            &chronicle,
            &[],
            &|_| None,
        );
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
        let m = current(&spec(&["lidnummer"]), &t, &own, &chronicles, &|_| None);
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

    const VOORSTEL: &str = "regeling_x#4#koppeling_voorgesteld";
    const KOPPELING: &str = "regeling_x#4#koppeling_vastgelegd";

    /// A table of proposed links between a list and a member, keyed on the list.
    fn links() -> (Beheertabel, Tabel) {
        let mut s = spec(&["lijst"]);
        s.feit = KOPPELING.into();
        s.toevoegen = false;
        s.wijzigen = false;
        s.bevestigen = Some(Bevestigen {
            voorstel: VOORSTEL.into(),
            velden: BTreeMap::from([
                ("lijst".to_string(), "lijst".to_string()),
                ("lid".to_string(), "lid".to_string()),
                ("grond".to_string(), "bron_omschrijving".to_string()),
            ]),
            document: Some(regelrecht_poc_chronolexografie::ui_spec::Document {
                url: "bron_url".into(),
                label: Some("bron_omschrijving".into()),
            }),
            knop: "Match".into(),
        });
        let mut t = table(&["lijst", "lid", "bron_omschrijving"]);
        t.feit = Some(VOORSTEL.into());
        t.kolommen[0].link = regelrecht_poc_chronolexografie::ui_spec::ColumnLink::To(
            regelrecht_poc_chronolexografie::ui_spec::LinkTo {
                url: "bron_url".into(),
                title: Some("bron_omschrijving".into()),
            },
        );
        (s, t)
    }

    fn proposal(id: &str, lijst: &str, lid: i64, url: &str) -> Gram {
        gram(
            id,
            VOORSTEL,
            "2026-03-01",
            json!({"lijst": lijst, "lid": lid, "bron_url": url, "bron_omschrijving": "Besluit van 1 maart", "score": 9}),
        )
    }

    #[test]
    fn a_proposal_shows_what_confirming_records_and_then_the_record_that_confirmed_it() {
        let (s, t) = links();
        let mut own = vec![
            proposal("v1", "A", 1, "https://voorbeeld.example/besluit-1"),
            proposal("v2", "B", 2, "javascript:alert(1)"),
        ];
        let m = current(&s, &t, &own, &[], &|_| None);
        assert_eq!(m.rows.len(), 2);
        let row = json!(m.rows[0]);
        assert_eq!(row["stuk"], "v1");
        assert_eq!(row["bevestigd"], Value::Null);
        assert!(row.as_object().unwrap().contains_key("bevestigd"));
        assert_eq!(
            row["te_bevestigen"],
            json!({
                "velden": {"lijst": "A", "lid": 1, "grond": "Besluit van 1 maart"},
                "document": {"url": "https://voorbeeld.example/besluit-1", "label": "Besluit van 1 maart"},
            })
        );
        assert_eq!(
            row["waarden"],
            json!({"lijst": "A", "lid": 1, "bron_omschrijving": "Besluit van 1 maart"})
        );
        // The column that links to the document: the address of the proposal, with what it leads to.
        assert_eq!(
            row["links"],
            json!({"lijst": {"url": "https://voorbeeld.example/besluit-1", "title": "Besluit van 1 maart"}})
        );
        assert!(
            json!(m.rows[1]).get("links").is_none(),
            "no web address, no link"
        );
        // Only a web address is a link; anything else a proposal holds there is not.
        assert_eq!(
            json!(m.rows[1])["te_bevestigen"]["document"]["url"],
            Value::Null
        );

        // Confirmed: the values of the proposal, recorded about it.
        let fields = confirm(&s, "v1", &own).unwrap();
        assert_eq!(json!(fields), row["te_bevestigen"]["velden"]);
        let mut g = gram("k1", KOPPELING, "2026-03-02", json!(fields));
        g.refers_to = Some("v1".into());
        own.push(g);
        let by = |id: &str| (id == "k1").then(|| "gb-1".to_string());
        let m = current(&s, &t, &own, &[], &by);
        let row = json!(m.rows[0]);
        assert_eq!(row["stuk"], "v1", "the row stays the proposal's");
        // Confirmed, the row still links to the document its proposal names.
        assert_eq!(
            row["links"]["lijst"]["url"],
            "https://voorbeeld.example/besluit-1"
        );
        assert_eq!(
            row["bevestigd"],
            json!({"stuk": "k1", "op": "2026-03-02", "door": "gb-1"})
        );
        assert!(row.get("te_bevestigen").is_none());
        assert_eq!(row["velden"]["grond"], "Besluit van 1 maart");
        assert_eq!(json!(m.rows[1])["bevestigd"], Value::Null);

        // A change of the row kept shows in the table, under the proposal's names.
        own.push(gram(
            "k2",
            KOPPELING,
            "2026-03-03",
            json!({"lijst": "A", "lid": 7, "grond": "Besluit van 3 maart"}),
        ));
        // And a row kept that no proposal names comes after the proposals.
        own.push(gram(
            "k3",
            KOPPELING,
            "2026-03-03",
            json!({"lijst": "C", "lid": 3}),
        ));
        let m = current(&s, &t, &own, &[], &|_| None);
        assert_eq!(m.rows.len(), 3);
        assert_eq!(
            json!(m.rows[0].values),
            json!({"lijst": "A", "lid": 7, "bron_omschrijving": "Besluit van 3 maart"})
        );
        assert_eq!(m.rows[0].earlier, 1);
        assert_eq!(json!(m.rows[0])["bevestigd"]["stuk"], "k2");
        assert_eq!(m.rows[2].record, "k3");
        // A row kept without a proposal has no document to link to.
        assert!(json!(m.rows[2]).get("links").is_none());
        assert_eq!(json!(m.rows[2])["bevestigd"]["stuk"], "k3");
        assert_eq!(m.rows[2].values["lid"], json!(3));
    }

    #[test]
    fn a_proposal_is_confirmed_once_and_only_the_last_of_its_key() {
        let (s, _) = links();
        let mut own = vec![
            proposal("v1", "A", 1, "https://voorbeeld.example/1"),
            gram("x1", FEIT, "2026-03-01", json!({"lijst": "A"})),
            gram("v0", VOORSTEL, "2026-03-01", json!({"lid": 4})),
        ];
        // No proposal: an id that does not exist, a record of another fact.
        for id in ["v9", "x1"] {
            let e = confirm(&s, id, &own).unwrap_err();
            assert!(e.contains("is no proposal"), "{e}");
        }
        // A proposal without a key.
        let e = confirm(&s, "v0", &own).unwrap_err();
        assert!(e.contains("'lijst'"), "{e}");
        // A later proposal of the same key replaces the one before.
        own.push(proposal("v2", "A", 2, "https://voorbeeld.example/2"));
        let e = confirm(&s, "v1", &own).unwrap_err();
        assert!(e.contains("replaced") && e.contains("v2"), "{e}");
        let fields = confirm(&s, "v2", &own).unwrap();
        assert_eq!(fields["lid"], json!(2));
        // Once confirmed, not again.
        own.push(gram("k1", KOPPELING, "2026-03-02", json!(fields)));
        let e = confirm(&s, "v2", &own).unwrap_err();
        assert!(e.contains("confirmed already") && e.contains("k1"), "{e}");
        // A table without `confirm_from` confirms nothing.
        let e = confirm(&spec(&["lijst"]), "v2", &own).unwrap_err();
        assert!(e.contains("confirm_from"), "{e}");
    }

    #[test]
    fn a_row_of_proposals_is_added_or_changed_by_hand_only_where_the_ui_spec_says_so() {
        let (mut s, _) = links();
        let own = [gram(
            "k1",
            KOPPELING,
            "2026-03-02",
            json!({"lijst": "A", "lid": 1}),
        )];
        let change = fields(json!({"lijst": "A", "lid": 2}));
        let new = fields(json!({"lijst": "B", "lid": 2}));
        assert!(
            unconfirmed(&s, &change, &own)
                .unwrap_err()
                .contains("`change`")
        );
        assert!(unconfirmed(&s, &new, &own).unwrap_err().contains("`add`"));
        s.wijzigen = true;
        assert!(unconfirmed(&s, &change, &own).is_ok());
        assert!(unconfirmed(&s, &new, &own).is_err());
        s.toevoegen = true;
        assert!(unconfirmed(&s, &new, &own).is_ok());
        // Any other table records as before.
        let mut plain = spec(&["lijst"]);
        plain.toevoegen = false;
        assert!(unconfirmed(&plain, &new, &own).is_ok());
    }

    #[test]
    fn without_records_there_are_no_rows() {
        assert!(
            current(&spec(&["lidnummer"]), &table(&[]), &[], &[], &|_| None)
                .rows
                .is_empty()
        );
    }
}
