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
//! A row may also start as a proposal: a fact a tool of the executor
//! recorded, which the role confirms with one button (`confirm_from`,
//! [`Bevestigen`]). The table then shows the proposals, and the fact kept is
//! the one the button records:
//!
//! ```yaml
//! - id: KOPPELINGEN
//!   role: gegevensbeheerder
//!   table:
//!     rows: {fact: 'regeling_x#4#koppeling_voorgesteld'}
//!     columns: [{name: lijst}, {name: gebied}, {name: lid}]
//!   edit:
//!     confirm_from:
//!       records: 'regeling_x#4#koppeling_vastgelegd'
//!       fields: {lid: lid, lijst: lijst, gebied: gebied, grond: bron_omschrijving}
//!       document: {url: bron_url, label: bron_omschrijving}
//!       label: Match
//!       latest_per: [lijst, gebied]
//! ```
//!
//! `records` is the fact kept; `fields` reads `{<field of the fact kept>:
//! <field of the proposal>}`; `document` names the fields of the proposal
//! that hold the web address and the description of the document the
//! proposal rests on, which the screen shows as a link before the role
//! confirms; `label` is what the button says. `latest_per` is the key of the
//! fact kept, as without `confirm_from`: a proposal is confirmed once a
//! record of the fact kept holds its values on those keys. The server takes
//! the values from the proposal, never from the request, and records the
//! fact about the proposal (`refers_to`). Beside confirming, `add: true` adds
//! a row without a proposal and `change: true` changes a confirmed row;
//! without `confirm_from` a row is always changed, unless `change: false`.
//!
//! The table of such an element may show its rows per group (`group` under
//! `table`, [`super::TableGroup`]): the entity once on the left, its rows
//! beside it.
//!
//! Refused: `edit` on an element of another role or without `table`; a
//! table whose rows are no fact, another fact than `edit.fact`, or a row per
//! item of a list (`each`); no key in `latest_per` or a key twice; a field
//! under `readonly` empty or twice; a `derived` that is no lookup, that is
//! also `readonly`, or that is matched on itself or on another derived
//! field; an unknown key in `edit`; and a `confirm_from` whose `records` is
//! no fact or the fact of the rows, that differs from `edit.fact` or
//! `edit.latest_per`, without `fields`, with a key or a derived field that
//! is not or is among `fields`, or with an empty name. Whether a key, a field under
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
    /// Whether the role changes a row (`change`). Without `confirm_from` it
    /// does unless the UI spec says not; with it only when the UI spec says so.
    #[serde(skip_serializing_if = "Clone::clone")]
    pub wijzigen: bool,
    /// The rows start as proposals the role confirms (`confirm_from`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bevestigen: Option<Bevestigen>,
}

/// Rows that start as a proposal (`confirm_from` under `edit`): the table
/// shows the records of [`Bevestigen::voorstel`], and a button per row
/// records the fact kept ([`Beheertabel::feit`]) with the values of that
/// proposal.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Bevestigen {
    /// The fact of the proposals, `<regelwerk>#<article>#<fact>`: the rows
    /// of the table.
    pub voorstel: String,
    /// Field of the fact kept to the field of the proposal that gives it
    /// (`fields`).
    pub velden: BTreeMap<String, String>,
    /// The document the proposal rests on (`document`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document: Option<Document>,
    /// What the button says (`label`).
    pub knop: String,
}

/// The fields of a proposal that name the document it rests on.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Document {
    /// The field that holds its web address.
    pub url: String,
    /// The field that holds its description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

/// What the button of [`Bevestigen`] says when the UI spec gives no `label`.
pub const KNOP_BEVESTIGEN: &str = "Bevestigen";

/// `confirm_from` as the UI spec writes it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConfirmFrom {
    records: String,
    #[serde(default)]
    fields: BTreeMap<String, String>,
    document: Option<Document>,
    label: Option<String>,
    #[serde(default)]
    latest_per: Vec<String>,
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
    change: Option<bool>,
    confirm_from: Option<ConfirmFrom>,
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
        let mut edit: Edit = serde_yaml_ng::from_value(edit.clone())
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
        let bevestigen = match edit.confirm_from.take() {
            Some(c) => Some(bevestigen(&naam, c, rijen, &mut edit)?),
            None => None,
        };
        let feit = match (&bevestigen, edit.fact.take()) {
            (Some((feit, _)), None) => feit.clone(),
            (Some((feit, _)), Some(genoemd)) if genoemd == *feit => genoemd,
            (Some((feit, _)), Some(genoemd)) => {
                return Err(format!(
                    "the UI spec: '{naam}' edits '{genoemd}' (`edit.fact`), but confirming \
                     records '{feit}' (`confirm_from.records`)"
                ));
            }
            (None, genoemd) => {
                let feit = genoemd.unwrap_or_else(|| rijen.to_string());
                if feit != rijen {
                    return Err(format!(
                        "the UI spec: '{naam}' edits '{feit}' (`edit.fact`), but its table shows \
                         the records of '{rijen}'"
                    ));
                }
                feit
            }
        };
        let bevestigen = bevestigen.map(|(_, b)| b);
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
            if bevestigen
                .as_ref()
                .is_some_and(|b| b.velden.contains_key(veld))
            {
                return Err(format!(
                    "the UI spec: '{naam}' takes '{veld}' from the proposal \
                     (`confirm_from.fields`) and derives it (`edit.derived`); a derived field \
                     is looked up, never given"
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
            wijzigen: edit.change.unwrap_or(bevestigen.is_none()),
            bevestigen,
        });
    }
    Ok(uit)
}

/// `confirm_from` of the element `naam`, whose table shows the records of
/// `rijen`: the fact kept and how a proposal is confirmed. Its key becomes
/// the key of `edit`.
fn bevestigen(
    naam: &str,
    c: ConfirmFrom,
    rijen: &str,
    edit: &mut Edit,
) -> Result<(String, Bevestigen), String> {
    let feit = c.records;
    if feit.split('#').count() != 3 || feit.split('#').any(|d| d.trim().is_empty()) {
        return Err(format!(
            "the UI spec: '{naam}' confirms into '{feit}' (`confirm_from.records`), which is \
             no <regelwerk>#<article>#<fact>"
        ));
    }
    if feit == rijen {
        return Err(format!(
            "the UI spec: '{naam}' confirms into '{feit}' (`confirm_from.records`), the fact \
             of its own rows; the rows are the proposals, of another fact"
        ));
    }
    if c.fields.is_empty() {
        return Err(format!(
            "the UI spec: '{naam}' confirms without `confirm_from.fields`; name per field of \
             '{feit}' the field of the proposal that gives it"
        ));
    }
    if let Some((k, v)) = c
        .fields
        .iter()
        .find(|(k, v)| k.trim().is_empty() || v.trim().is_empty())
    {
        return Err(format!(
            "the UI spec: '{naam}' takes '{k}' from '{v}' (`confirm_from.fields`); name a \
             field of '{feit}' and a field of the proposal"
        ));
    }
    if !edit.latest_per.is_empty() && !c.latest_per.is_empty() && edit.latest_per != c.latest_per {
        return Err(format!(
            "the UI spec: '{naam}' names one key under `edit.latest_per` and another under \
             `confirm_from.latest_per`; both are the key of '{feit}'"
        ));
    }
    if !c.latest_per.is_empty() {
        edit.latest_per = c.latest_per;
    }
    if let Some(sleutel) = edit.latest_per.iter().find(|s| !c.fields.contains_key(*s)) {
        return Err(format!(
            "the UI spec: '{naam}' keys its rows on '{sleutel}' (`latest_per`), which no \
             field of the proposal gives (`confirm_from.fields`); without it no proposal \
             is ever confirmed"
        ));
    }
    if let Some(d) = &c.document
        && (d.url.trim().is_empty() || d.label.as_deref().is_some_and(|l| l.trim().is_empty()))
    {
        return Err(format!(
            "the UI spec: '{naam}' names an empty field under `confirm_from.document`"
        ));
    }
    let knop = match c.label {
        Some(l) if l.trim().is_empty() => {
            return Err(format!(
                "the UI spec: '{naam}' has an empty `confirm_from.label`"
            ));
        }
        Some(l) => l,
        None => KNOP_BEVESTIGEN.to_string(),
    };
    Ok((
        feit,
        Bevestigen {
            voorstel: rijen.to_string(),
            velden: c.fields,
            document: c.document,
            knop,
        },
    ))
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

    const VOORSTEL: &str = "regeling_x#4#koppeling_voorgesteld";
    const KOPPELING: &str = "regeling_x#4#koppeling_vastgelegd";

    /// An element whose rows are proposals, with `confirm` under
    /// `confirm_from` and `edit` beside it.
    fn voorstellen(confirm: &str, edit: &str) -> String {
        spec(&format!(
            "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{VOORSTEL}'}}}}, \
              edit: {{confirm_from: {{{confirm}}}{edit}}}}}"
        ))
    }

    #[test]
    fn rows_that_start_as_a_proposal_are_confirmed_into_the_fact_kept() {
        let s = lees(&voorstellen(
            &format!(
                "records: '{KOPPELING}', fields: {{lid: lid, lijst: lijst, grond: bron_omschrijving}}, \
                 document: {{url: bron_url, label: bron_omschrijving}}, label: Match, \
                 latest_per: [lijst]"
            ),
            "",
        ))
        .unwrap();
        let b = &s.gegevensbeheer[0];
        // The fact kept is the one the button records; the rows stay the proposals.
        assert_eq!(b.feit, KOPPELING);
        assert_eq!(s.tabellen[0].feit.as_deref(), Some(VOORSTEL));
        assert_eq!(b.sleutels, ["lijst"]);
        // Confirming alone: no row is added or changed unless the UI spec says so.
        assert!(!b.toevoegen && !b.wijzigen);
        let c = b.bevestigen.as_ref().unwrap();
        assert_eq!(c.voorstel, VOORSTEL);
        assert_eq!(c.velden["grond"], "bron_omschrijving");
        assert_eq!(c.knop, "Match");
        let json = serde_json::to_value(b).unwrap();
        assert_eq!(json["wijzigen"], false);
        assert_eq!(
            json["bevestigen"]["document"],
            serde_json::json!({"url": "bron_url", "label": "bron_omschrijving"})
        );

        // The key and the fact may stand under `edit` as well, when they say the same;
        // without a label the button has the screen's own word, and `change` and `add`
        // come beside confirming.
        let s = lees(&voorstellen(
            &format!("records: '{KOPPELING}', fields: {{lijst: lijst}}"),
            &format!(", fact: '{KOPPELING}', latest_per: [lijst], change: true, add: true"),
        ))
        .unwrap();
        let b = &s.gegevensbeheer[0];
        assert!(b.toevoegen && b.wijzigen);
        let c = b.bevestigen.as_ref().unwrap();
        assert_eq!(c.knop, super::KNOP_BEVESTIGEN);
        assert!(c.document.is_none());

        // Without `confirm_from` a row is changed as before, and the screen gets neither key.
        let s = lees(&spec(&format!(
            "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}, \
              edit: {{latest_per: [a]}}}}"
        )))
        .unwrap();
        assert!(s.gegevensbeheer[0].wijzigen);
        let json = serde_json::to_value(&s.gegevensbeheer[0]).unwrap();
        assert!(json.get("wijzigen").is_none() && json.get("bevestigen").is_none());
        let s = lees(&spec(&format!(
            "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}}}, \
              edit: {{latest_per: [a], add: true, change: false}}}}"
        )))
        .unwrap();
        assert!(!s.gegevensbeheer[0].wijzigen);
    }

    #[test]
    fn a_confirm_from_that_cannot_be_is_refused() {
        let goed = format!("records: '{KOPPELING}', fields: {{lijst: lijst}}, latest_per: [lijst]");
        assert!(lees(&voorstellen(&goed, "")).is_ok());
        let refused = [
            // No fact kept, one that is none, the fact of the rows itself.
            voorstellen("fields: {lijst: lijst}, latest_per: [lijst]", ""),
            voorstellen(
                "records: 'regeling_x#koppeling', fields: {lijst: lijst}, latest_per: [lijst]",
                "",
            ),
            voorstellen(
                &format!("records: '{VOORSTEL}', fields: {{lijst: lijst}}, latest_per: [lijst]"),
                "",
            ),
            // Another fact or another key under `edit`.
            voorstellen(&goed, &format!(", fact: '{VOORSTEL}'")),
            voorstellen(&goed, ", latest_per: [gebied]"),
            // No fields, an empty field, no key at all, a key no field gives.
            voorstellen(&format!("records: '{KOPPELING}', latest_per: [lijst]"), ""),
            voorstellen(
                &format!("records: '{KOPPELING}', fields: {{lijst: ''}}, latest_per: [lijst]"),
                "",
            ),
            voorstellen(
                &format!("records: '{KOPPELING}', fields: {{lijst: lijst}}"),
                "",
            ),
            voorstellen(
                &format!("records: '{KOPPELING}', fields: {{lijst: lijst}}, latest_per: [gebied]"),
                "",
            ),
            // An empty document field or label, an unknown key.
            voorstellen(&format!("{goed}, document: {{url: ''}}"), ""),
            voorstellen(&format!("{goed}, document: {{label: bron}}"), ""),
            voorstellen(&format!("{goed}, label: ''"), ""),
            voorstellen(&format!("{goed}, once: true"), ""),
            // A field taken from the proposal and derived at once.
            voorstellen(
                &goed,
                ", derived: {lijst: {fact: 'register_x#2#lid_geregistreerd', match: {lidnummer: lid}, value: naam}}",
            ),
        ];
        for s in refused {
            let fout = lees(&s).unwrap_err();
            assert!(fout.contains("'L'"), "{s}: {fout}");
        }
    }

    /// An element that keeps `FEIT` with the columns lid, naam, lijst and gebied,
    /// and `rest` beside them under `table`.
    fn gegroepeerd(rest: &str, edit: &str) -> String {
        spec(&format!(
            "{{id: L, role: gegevensbeheerder, table: {{rows: {{fact: '{FEIT}'}}, \
              columns: [{{name: lid}}, {{name: naam}}, {{name: lijst}}, {{name: gebied}}]{rest}}}{edit}}}"
        ))
    }
    const EDIT: &str = ", edit: {latest_per: [lijst]}";

    #[test]
    fn a_kept_table_groups_its_rows_with_the_group_columns_once() {
        let s = lees(&gegroepeerd(
            ", group: {by: [lid], columns: [lid, naam], first: {lid: 7}, page: 25}",
            EDIT,
        ))
        .unwrap();
        let g = s.tabellen[0].groep.as_ref().unwrap();
        assert_eq!(g.by, ["lid"]);
        assert_eq!(g.columns, ["lid", "naam"]);
        assert_eq!(g.page, Some(25));
        // The screen gets it as the UI spec writes it, a number as a number.
        let json = serde_json::to_value(&s.tabellen[0]).unwrap();
        assert_eq!(
            json["groep"],
            serde_json::json!({"by": ["lid"], "columns": ["lid", "naam"], "first": {"lid": 7}, "page": 25})
        );
        // Without more the group shows the columns it groups on; without `group` nothing changes.
        let s = lees(&gegroepeerd(", group: {by: [lid]}", EDIT)).unwrap();
        let json = serde_json::to_value(&s.tabellen[0]).unwrap();
        assert_eq!(json["groep"], serde_json::json!({"by": ["lid"]}));
        let s = lees(&gegroepeerd("", EDIT)).unwrap();
        assert!(
            serde_json::to_value(&s.tabellen[0])
                .unwrap()
                .get("groep")
                .is_none()
        );
    }

    #[test]
    fn a_group_that_cannot_be_is_refused() {
        let refused = [
            // No field, an empty one, one twice.
            gegroepeerd(", group: {by: []}", EDIT),
            gegroepeerd(", group: {columns: [lid]}", EDIT),
            gegroepeerd(", group: {by: ['']}", EDIT),
            gegroepeerd(", group: {by: [lid, lid]}", EDIT),
            // A group column that is no column, or twice; every column in the group.
            gegroepeerd(", group: {by: [lid], columns: [lid, plaats]}", EDIT),
            gegroepeerd(", group: {by: [plaats]}", EDIT),
            gegroepeerd(", group: {by: [lid], columns: [lid, lid]}", EDIT),
            gegroepeerd(
                ", group: {by: [lid], columns: [lid, naam, lijst, gebied]}",
                EDIT,
            ),
            // A first group on another field, no group at a time, an unknown key.
            gegroepeerd(", group: {by: [lid], first: {naam: A}}", EDIT),
            gegroepeerd(", group: {by: [lid], page: 0}", EDIT),
            gegroepeerd(", group: {by: [lid], order: naam}", EDIT),
            // A table nobody keeps.
            gegroepeerd(", group: {by: [lid]}", ""),
        ];
        for s in refused {
            assert!(lees(&s).is_err(), "{s}");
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
