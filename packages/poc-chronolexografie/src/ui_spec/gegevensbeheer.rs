//! Data the executor keeps itself (`edit` on an element), such as a register
//! or a figure its policy works with: an element of the role
//! [`ROL_GEGEVENSBEHEERDER`] with a `table` of the records of a fact, and
//! `edit`, by which that role records the fact anew to change a row or add
//! one ([`Beheertabel`]):
//!
//! ```yaml
//! - id: LEDEN
//!   role: gegevensbeheerder
//!   basis: {policy: [{article: '3'}]}
//!   table:
//!     rows: {fact: 'regeling_x#3#lid_ingeschreven'}
//!     columns: [{name: lidnummer}, {name: naam}]
//!   edit: {latest_per: [lidnummer], add: true}
//! ```
//!
//! The rows of such a table are the current state: per value of the keys of
//! `latest_per` the last record of the fact. Recording it again changes a row
//! without touching the record before it, so the chronicle keeps the history.
//! `fact` in `edit` may be left out; given, it is the fact of the rows. `add:
//! true` lets the role add a row, with keys of its own. `basis` (the
//! register's key) says what the element rests on: per list, `law` and
//! `policy`, an article of a regelwerk (`regulation`); an article of
//! `policy` without one is of the regelwerk of the fact.
//!
//! Some of its fields the role does not type:
//!
//! ```yaml
//!   edit:
//!     latest_per: [lijst, gebied]
//!     add: true
//!     readonly: [lid]
//!     derived:
//!       naam: {fact: 'register_x#2#lid_ingeschreven', match: {lidnummer: lid}, value: naam}
//! ```
//!
//! A field under `readonly` is given when a row is added and stays as it is
//! when the row is changed. A field under `derived` is never typed: the
//! server looks it up in another record when it records the row
//! ([`TableLookup`]), and refuses the row when no record matches.
//!
//! Refused: `edit` on an element of another role or without `table`; a
//! table whose rows are no fact, another fact than `edit.fact`, or a row per
//! item of a list (`each`); no key in `latest_per` or a key twice; a field
//! under `readonly` empty or twice; a `derived` that is no lookup, that is
//! also `readonly`, or that is matched on itself or on another derived
//! field; and an unknown key in `edit`. Whether a key, a field under
//! `readonly` or `derived` is a field of the fact the law says; the server
//! that runs the case checks it when it starts.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use serde_yaml_ng::Value;

use super::{TableLookup, element_name};

/// The role of the UI spec that keeps the executor's data (`role` of an
/// element with `edit`).
pub const ROL_GEGEVENSBEHEERDER: &str = "gegevensbeheerder";

/// A table of the executor's data that [`ROL_GEGEVENSBEHEERDER`] keeps
/// (`edit` on an element).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Beheertabel {
    /// The table element it edits, by name ([`super::Tabel::naam`]).
    pub tabel: String,
    /// The fact its rows are records of, `<regelwerk>#<article>#<fact>`.
    pub feit: String,
    /// The keys of a row (`latest_per`): per value of them the last record
    /// is the row, and a change keeps them.
    pub sleutels: Vec<String>,
    /// Whether the role adds a row (`add`), besides changing one.
    pub toevoegen: bool,
    /// The articles the element rests on (`basis`), each
    /// `<regelwerk>#<article>`, in the order of the UI spec.
    pub grondslag: Vec<String>,
    /// The fields a change of a row keeps as they are (`readonly`); a new
    /// row gives them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub alleen_lezen: Vec<String>,
    /// The fields nobody types (`derived`): per field where the server looks
    /// its value up when it records the row.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub afgeleid: BTreeMap<String, TableLookup>,
}

/// `edit` as the UI spec writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Edit {
    fact: Option<String>,
    #[serde(default)]
    latest_per: Vec<String>,
    #[serde(default)]
    add: bool,
    #[serde(default)]
    readonly: Vec<String>,
    #[serde(default)]
    derived: BTreeMap<String, TableLookup>,
}

/// The tables of the executor's data in the elements of `gelaagd`, the UI
/// spec after its layers are merged.
pub(super) fn lees(gelaagd: &Value) -> Result<Vec<Beheertabel>, String> {
    let Some(elements) = gelaagd.get("elements").and_then(Value::as_sequence) else {
        return Ok(Vec::new());
    };
    let mut uit = Vec::new();
    for (i, element) in elements.iter().enumerate() {
        let Some(edit) = element.get("edit") else {
            continue;
        };
        let naam = element_name(element.get("id"), i);
        let edit: Edit = serde_yaml_ng::from_value(edit.clone())
            .map_err(|e| format!("the UI spec: `edit` of '{naam}': {e}"))?;
        if element.get("role").and_then(Value::as_str) != Some(ROL_GEGEVENSBEHEERDER) {
            return Err(format!(
                "the UI spec: '{naam}' has `edit`, which only an element of the role \
                 '{ROL_GEGEVENSBEHEERDER}' has"
            ));
        }
        let Some(table) = element.get("table") else {
            return Err(format!(
                "the UI spec: '{naam}' has `edit` without `table`; it edits the rows of a table"
            ));
        };
        let Some(rijen) = table
            .get("rows")
            .and_then(|r| r.get("fact"))
            .and_then(Value::as_str)
        else {
            return Err(format!(
                "the UI spec: '{naam}' edits the records of a fact, but its table takes its rows \
                 from no fact (`table.rows.fact`)"
            ));
        };
        if table.get("rows").and_then(|r| r.get("each")).is_some() {
            return Err(format!(
                "the UI spec: '{naam}' edits a table with a row per item of a list (`each`); \
                 a row to change is a record of the fact"
            ));
        }
        let feit = edit.fact.unwrap_or_else(|| rijen.to_string());
        if feit != rijen {
            return Err(format!(
                "the UI spec: '{naam}' edits '{feit}' (`edit.fact`), but its table shows the \
                 records of '{rijen}'"
            ));
        }
        if edit.latest_per.is_empty() {
            return Err(format!(
                "the UI spec: '{naam}' names no key of a row (`edit.latest_per`); a row to \
                 change is the last record per key"
            ));
        }
        let mut gezien = BTreeSet::new();
        if let Some(sleutel) = edit
            .latest_per
            .iter()
            .find(|s| s.trim().is_empty() || !gezien.insert(s.as_str()))
        {
            return Err(format!(
                "the UI spec: '{naam}' names the key '{sleutel}' (`edit.latest_per`) empty or \
                 twice"
            ));
        }
        let mut gezien = BTreeSet::new();
        if let Some(veld) = edit
            .readonly
            .iter()
            .find(|s| s.trim().is_empty() || !gezien.insert(s.as_str()))
        {
            return Err(format!(
                "the UI spec: '{naam}' names the field '{veld}' (`edit.readonly`) empty or twice"
            ));
        }
        for (veld, lookup) in &edit.derived {
            if veld.trim().is_empty() {
                return Err(format!(
                    "the UI spec: '{naam}' derives a field without a name (`edit.derived`)"
                ));
            }
            lookup.controleer(&format!("the derived field '{veld}' of '{naam}'"))?;
            if edit.readonly.contains(veld) {
                return Err(format!(
                    "the UI spec: '{naam}' names '{veld}' under `edit.readonly` and under \
                     `edit.derived`; a derived field is never typed"
                ));
            }
            if let Some(op) = lookup.on.values().find(|v| edit.derived.contains_key(*v)) {
                return Err(format!(
                    "the UI spec: '{naam}' derives '{veld}' by matching on '{op}', which is \
                     derived itself (`edit.derived`); match on a field the role gives"
                ));
            }
        }
        uit.push(Beheertabel {
            tabel: naam,
            grondslag: grondslag(element.get("basis"), &feit),
            feit,
            sleutels: edit.latest_per,
            toevoegen: edit.add,
            alleen_lezen: edit.readonly,
            afgeleid: edit.derived,
        });
    }
    Ok(uit)
}

/// The articles of `basis`, `<regelwerk>#<article>`: per entry of `law` and
/// `policy` its `regulation` and `article`; an entry of `policy` without a
/// regulation is of the regelwerk of `feit`. An entry without an article
/// says no article, and stays out.
fn grondslag(basis: Option<&Value>, feit: &str) -> Vec<String> {
    let eigen = feit.split('#').next().unwrap_or_default();
    let tekst = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    };
    let mut uit = Vec::new();
    for (soort, standaard) in [("law", None), ("policy", Some(eigen))] {
        let entries = basis
            .and_then(|b| b.get(soort))
            .and_then(Value::as_sequence)
            .into_iter()
            .flatten();
        for e in entries {
            let regelwerk = e
                .get("regulation")
                .and_then(tekst)
                .or_else(|| standaard.map(str::to_string));
            if let (Some(regelwerk), Some(artikel)) = (regelwerk, e.get("article").and_then(tekst))
            {
                let artikel = format!("{regelwerk}#{artikel}");
                if !uit.contains(&artikel) {
                    uit.push(artikel);
                }
            }
        }
    }
    uit
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::ui_spec::lees;

    const FEIT: &str = "regeling_x#3#lid_ingeschreven";

    fn spec(element: &str) -> String {
        format!("elements:\n  - {element}\n")
    }

    #[test]
    fn an_element_of_the_role_edits_the_rows_of_its_table() {
        let s = lees(&spec(&format!(
            "{{id: LEDEN, role: gegevensbeheerder, \
              basis: {{policy: [{{article: '3'}}], law: [{{regulation: wet_y, article: 2}}]}}, \
              table: {{rows: {{fact: '{FEIT}'}}, columns: [{{name: lidnummer}}]}}, \
              edit: {{latest_per: [lidnummer], add: true}}}}"
        )))
        .unwrap();
        assert_eq!(s.gegevensbeheer.len(), 1);
        let b = &s.gegevensbeheer[0];
        assert_eq!(b.tabel, "LEDEN");
        assert_eq!(b.feit, FEIT);
        assert_eq!(b.sleutels, ["lidnummer"]);
        assert!(b.toevoegen);
        // The law first, then the policy, of the regelwerk of the fact.
        assert_eq!(b.grondslag, ["wet_y#2", "regeling_x#3"]);
        // The element stays a table, as before.
        assert_eq!(s.tabellen.len(), 1);
        assert_eq!(s.tabellen[0].naam, b.tabel);
    }

    #[test]
    fn edit_names_the_fact_of_the_rows_or_nothing() {
        let s = lees(&spec(&format!(
            "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}, \
              edit: {{fact: '{FEIT}', latest_per: [lidnummer]}}}}"
        )))
        .unwrap();
        assert!(!s.gegevensbeheer[0].toevoegen);
        assert!(s.gegevensbeheer[0].grondslag.is_empty());
        // Without `edit` the element is a table and no more.
        let s = lees(&spec(&format!(
            "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}}}"
        )))
        .unwrap();
        assert!(s.gegevensbeheer.is_empty());
    }

    #[test]
    fn edit_names_the_fields_nobody_changes_and_the_fields_the_server_looks_up() {
        let s = lees(&spec(&format!(
            "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}, \
              edit: {{latest_per: [lijst, gebied], readonly: [lid], derived: {{naam: \
              {{fact: 'register_x#2#lid_geregistreerd', match: {{lidnummer: lid}}, value: naam}}}}}}}}"
        )))
        .unwrap();
        let b = &s.gegevensbeheer[0];
        assert_eq!(b.alleen_lezen, ["lid"]);
        let naam = &b.afgeleid["naam"];
        assert_eq!(naam.fact, "register_x#2#lid_geregistreerd");
        assert_eq!(naam.on["lidnummer"], "lid");
        assert_eq!(naam.value, "naam");
        let json = serde_json::to_value(b).unwrap();
        assert_eq!(json["alleen_lezen"], serde_json::json!(["lid"]));
        assert_eq!(json["afgeleid"]["naam"]["match"]["lidnummer"], "lid");
        // Without them the screen gets neither key.
        let s = lees(&spec(&format!(
            "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}, \
              edit: {{latest_per: [a]}}}}"
        )))
        .unwrap();
        let json = serde_json::to_value(&s.gegevensbeheer[0]).unwrap();
        assert!(json.get("alleen_lezen").is_none() && json.get("afgeleid").is_none());
    }

    #[test]
    fn a_readonly_or_derived_that_cannot_be_is_refused() {
        const OP: &str = "fact: 'register_x#2#lid_geregistreerd'";
        let edit = |rest: &str| {
            spec(&format!(
                "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}, \
                  edit: {{latest_per: [a], {rest}}}}}"
            ))
        };
        let refused = [
            // A field twice, an empty field.
            edit("readonly: [lid, lid]"),
            edit("readonly: ['']"),
            // No lookup, an incomplete one, an unknown key, a fact that is none.
            edit("derived: {naam: lid}"),
            edit(&format!("derived: {{naam: {{{OP}, value: naam}}}}")),
            edit(&format!(
                "derived: {{naam: {{{OP}, match: {{lidnummer: lid}}}}}}"
            )),
            edit(&format!(
                "derived: {{naam: {{{OP}, match: {{lidnummer: lid}}, value: naam, or: x}}}}"
            )),
            edit("derived: {naam: {fact: lid, match: {lidnummer: lid}, value: naam}}"),
            // Readonly and derived at once.
            edit(&format!(
                "readonly: [naam], derived: {{naam: {{{OP}, match: {{lidnummer: lid}}, value: naam}}}}"
            )),
            // Matched on itself, or on another derived field.
            edit(&format!(
                "derived: {{naam: {{{OP}, match: {{lidnummer: naam}}, value: naam}}}}"
            )),
            edit(&format!(
                "derived: {{naam: {{{OP}, match: {{lidnummer: lid}}, value: naam}}, \
                 plaats: {{{OP}, match: {{naam: naam}}, value: plaats}}}}"
            )),
        ];
        for s in refused {
            let fout = lees(&s).unwrap_err();
            assert!(fout.contains("'L'"), "{s}: {fout}");
        }
    }

    #[test]
    fn an_edit_that_does_not_fit_its_table_is_refused() {
        let refused = [
            // No table.
            format!(
                "{{id: L, role: gegevensbeheerder, edit: {{fact: '{FEIT}', latest_per: [a]}}}}"
            ),
            // Another fact than the rows.
            format!(
                "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}, \
                  edit: {{fact: 'regeling_x#3#ander_feit', latest_per: [a]}}}}"
            ),
            // A row per item of a list.
            format!(
                "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}', each: leden}}}}, \
                  edit: {{latest_per: [a]}}}}"
            ),
            // Rows that are no fact.
            "{id: L, role: gegevensbeheerder, table: {rows: {field: leden}}, \
              edit: {latest_per: [a]}}"
                .to_string(),
            // No key, a key twice, an unknown key.
            format!(
                "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}, edit: {{add: true}}}}"
            ),
            format!(
                "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}, \
                  edit: {{latest_per: [a, a]}}}}"
            ),
            format!(
                "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}, \
                  edit: {{latest_per: [a], delete: true}}}}"
            ),
            // Another role.
            format!(
                "{{id: L, role: behandelaar, table: {{rows: {{fact: '{FEIT}'}}}}, \
                  edit: {{latest_per: [a]}}}}"
            ),
        ];
        for element in refused {
            let fout = lees(&spec(&element)).unwrap_err();
            assert!(fout.contains("'L'"), "{element}: {fout}");
        }
    }
}
