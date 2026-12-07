//! A value looked up in another record (`lookup` on a column of a table, and
//! `derived` under `edit`): the last record of `fact`, in any cell's
//! chronicle, that equals the row on the fields of `match`, gives `value`.
//!
//! ```yaml
//! columns:
//!   - {name: naam_register, label: Naam,
//!      lookup: {fact: 'register_x#2#lid_ingeschreven', match: {lidnummer: lid}, value: naam}}
//!   - {name: stemmen, label: Stemmen,
//!      lookup: {fact: 'register_y#3#uitslag_vastgesteld', each: lijsten,
//!               match: {aanduiding: lijst, gebied: gebied}, value: aantal}}
//! ```
//!
//! `match` reads `{<field of the record looked up>: <field of the row>}`.
//! With `each` the lookup goes through the items of that list of the record:
//! a key of `match` and `value` are a key of the item, or else a field of the
//! record itself. A screen shows the value read-only, with the record it
//! comes from: which cell, which fact, on which day.
//!
//! Refused: a lookup without `fact`, `match` or `value`, an empty one of
//! those or an empty `each`, a fact that is no `<regelwerk>#<article>#<fact>`,
//! an unknown key; and on a column, a lookup in a table whose rows are no
//! records of a fact, or on a column of an item (`columns` of a column).
//! Whether the fact exists and holds those fields the law says; loading the
//! source checks it ([`crate::kern::opzoekingen_zonder_veld`]).

use std::collections::BTreeMap;

use serde::Deserialize;

use super::TableColumn;

/// Where a value is looked up (`lookup`, `derived`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct TableLookup {
    /// The fact whose records are searched, `<regelwerk>#<article>#<fact>`.
    pub fact: String,
    /// The field of that fact that holds a list of records to search in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub each: Option<String>,
    /// Field of the record looked up (or of an item of `each`) to the field
    /// of the row it equals.
    #[serde(rename = "match")]
    pub on: BTreeMap<String, String>,
    /// The field of the record (or of the item) that gives the value.
    pub value: String,
}

impl TableLookup {
    /// Why this lookup cannot be read as one, if so. `waar` names it in
    /// the refusal.
    pub(super) fn controleer(&self, waar: &str) -> Result<(), String> {
        let feit = &self.fact;
        if feit.split('#').count() != 3 || feit.split('#').any(|d| d.trim().is_empty()) {
            return Err(format!(
                "the UI spec: {waar} looks up the fact '{feit}', which is no \
                 <regelwerk>#<article>#<fact>"
            ));
        }
        if self.on.is_empty() {
            return Err(format!(
                "the UI spec: {waar} looks up '{feit}' on no field (`match`); name per field \
                 of the record the field of the row it equals"
            ));
        }
        if let Some((k, v)) = self
            .on
            .iter()
            .find(|(k, v)| k.trim().is_empty() || v.trim().is_empty())
        {
            return Err(format!(
                "the UI spec: {waar} matches '{k}' on '{v}' (`match`); name a field of the \
                 record and a field of the row"
            ));
        }
        if self.value.trim().is_empty() {
            return Err(format!(
                "the UI spec: {waar} looks up no field of '{feit}' (`value`)"
            ));
        }
        if self.each.as_deref().is_some_and(|e| e.trim().is_empty()) {
            return Err(format!(
                "the UI spec: {waar} has an empty `each`; name the field of '{feit}' that \
                 holds the list"
            ));
        }
        Ok(())
    }
}

/// Check the lookups among `kolommen` of the table `naam`, whose rows are
/// the records of a fact or not (`uit_feit`).
pub(super) fn in_tabel(naam: &str, kolommen: &[TableColumn], uit_feit: bool) -> Result<(), String> {
    for k in kolommen {
        if let Some(inner) = k.columns.iter().find(|c| c.lookup.is_some()) {
            return Err(format!(
                "the UI spec: the table '{naam}' looks up '{}', a key of an item of '{}'; \
                 only a column of the table itself is looked up",
                inner.name, k.name
            ));
        }
        let Some(lookup) = &k.lookup else { continue };
        if !uit_feit {
            return Err(format!(
                "the UI spec: the table '{naam}' looks up the column '{}', which only a table \
                 of the records of a `fact` does",
                k.name
            ));
        }
        lookup.controleer(&format!("the column '{}' of the table '{naam}'", k.name))?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::ui_spec::lees;

    const RIJEN: &str = "regeling_x#3#koppeling_vastgelegd";
    const REGISTER: &str = "register_x#2#lid_ingeschreven";

    fn tabel(rows: &str, kolom: &str) -> String {
        format!("elements:\n  - {{id: T, table: {{rows: {rows}, columns: [{kolom}]}}}}\n")
    }

    fn uit_feit(kolom: &str) -> String {
        tabel(&format!("{{fact: '{RIJEN}'}}"), kolom)
    }

    #[test]
    fn a_column_looks_its_value_up_in_another_record() {
        let s = lees(&uit_feit(&format!(
            "{{name: lid}}, {{name: naam_register, label: Naam, \
              lookup: {{fact: '{REGISTER}', match: {{lidnummer: lid}}, value: naam}}}}, \
             {{name: stemmen, lookup: {{fact: 'register_y#3#uitslag_vastgesteld', each: lijsten, \
              match: {{aanduiding: lijst, gebied: gebied}}, value: aantal}}}}"
        )))
        .unwrap();
        let kolommen = &s.tabellen[0].kolommen;
        assert!(kolommen[0].lookup.is_none());
        let l = kolommen[1].lookup.as_ref().unwrap();
        assert_eq!(l.fact, REGISTER);
        assert_eq!(l.on["lidnummer"], "lid");
        assert_eq!(l.value, "naam");
        assert_eq!(l.each, None);
        let l = kolommen[2].lookup.as_ref().unwrap();
        assert_eq!(l.each.as_deref(), Some("lijsten"));
        assert_eq!(l.on.len(), 2);
        // A screen gets it as the UI spec writes it; a column without one says nothing.
        let json = serde_json::to_value(kolommen).unwrap();
        assert!(json[0].get("lookup").is_none());
        assert_eq!(json[1]["lookup"]["match"]["lidnummer"], "lid");
        assert_eq!(json[2]["lookup"]["each"], "lijsten");
    }

    #[test]
    fn a_lookup_that_is_incomplete_or_out_of_place_is_refused() {
        let refused = [
            // No fact, no match, no value.
            uit_feit("{name: a, lookup: {match: {lidnummer: lid}, value: naam}}"),
            uit_feit(&format!(
                "{{name: a, lookup: {{fact: '{REGISTER}', value: naam}}}}"
            )),
            uit_feit(&format!(
                "{{name: a, lookup: {{fact: '{REGISTER}', match: {{lidnummer: lid}}}}}}"
            )),
            // An empty match, an empty field in it, an empty value, an empty each.
            uit_feit(&format!(
                "{{name: a, lookup: {{fact: '{REGISTER}', match: {{}}, value: naam}}}}"
            )),
            uit_feit(&format!(
                "{{name: a, lookup: {{fact: '{REGISTER}', match: {{lidnummer: ''}}, value: naam}}}}"
            )),
            uit_feit(&format!(
                "{{name: a, lookup: {{fact: '{REGISTER}', match: {{lidnummer: lid}}, value: ''}}}}"
            )),
            uit_feit(&format!(
                "{{name: a, lookup: {{fact: '{REGISTER}', each: '', match: {{lidnummer: lid}}, value: naam}}}}"
            )),
            // A fact that is none.
            uit_feit(
                "{name: a, lookup: {fact: 'register_x#lid', match: {lidnummer: lid}, value: naam}}",
            ),
            // An unknown key.
            uit_feit(&format!(
                "{{name: a, lookup: {{fact: '{REGISTER}', match: {{lidnummer: lid}}, value: naam, first: true}}}}"
            )),
            // A table whose rows are no records of a fact.
            tabel(
                "{field: leden}",
                &format!(
                    "{{name: a, lookup: {{fact: '{REGISTER}', match: {{lidnummer: lid}}, value: naam}}}}"
                ),
            ),
            // A key of an item.
            uit_feit(&format!(
                "{{name: lijsten, columns: [{{name: a, lookup: {{fact: '{REGISTER}', match: {{lidnummer: lid}}, value: naam}}}}]}}"
            )),
        ];
        for spec in refused {
            assert!(lees(&spec).is_err(), "{spec}");
        }
    }
}
