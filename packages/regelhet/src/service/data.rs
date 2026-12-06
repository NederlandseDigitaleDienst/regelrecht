//! The executor's own data that the role `gegevensbeheerder` keeps (`edit`
//! in the UI spec, [`crate::managed`]): which tables, how they stand now,
//! what a row would look up, and the check at start that the law holds what
//! the UI spec names.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use regelrecht_cel::Gram;
use regelrecht_poc_chronolexografie::kern::Corpus;
use regelrecht_poc_chronolexografie::ui_spec::Beheertabel;
use serde_json::{Map, Value, json};

use crate::store::{Channel, StoredChronicle};

use super::{Service, ServiceError};

impl Service {
    /// The tables of the executor's data the UI spec gives the role
    /// `gegevensbeheerder` to keep (`edit`); none without it.
    pub fn managed_data(&self) -> &[Beheertabel] {
        &self.corpus.ui_spec.gegevensbeheer
    }

    /// Whether `fact` is one of the executor's data the UI spec gives the
    /// role `gegevensbeheerder` to keep.
    pub fn is_managed_fact(&self, fact: &str) -> bool {
        self.managed_data().iter().any(|b| b.feit == fact)
    }

    /// The executor's data as it stands now ([`crate::managed`]): per table
    /// of [`Service::managed_data`] the last record per key in the
    /// executor's chronicle. Nothing is recorded.
    ///
    /// # Errors
    ///
    /// When the store fails.
    pub async fn managed_tables(&self) -> Result<Vec<crate::managed::Managed>, ServiceError> {
        let position = self.executor_position()?;
        let read = self.read().await?;
        // Who recorded what, as the store kept it; not what the server
        // recorded itself by an article of the policy.
        let by: BTreeMap<String, String> = read
            .chronicles
            .iter()
            .flat_map(|c| &c.grams)
            .filter(|g| g.recorded_via != Some(Channel::Policy))
            .filter_map(|g| Some((g.gram.id.clone(), g.recorded_by.clone()?)))
            .collect();
        let chronicles: Vec<Vec<Gram>> = read
            .chronicles
            .into_iter()
            .map(StoredChronicle::into_grams)
            .collect();
        let own = chronicles.get(position).map_or(&[][..], Vec::as_slice);
        let spec = &self.corpus.ui_spec;
        Ok(spec
            .gegevensbeheer
            .iter()
            .filter_map(|b| {
                let table = spec.tabellen.iter().find(|t| t.naam == b.tabel)?;
                Some(crate::managed::current(b, table, own, &chronicles, &|id| {
                    by.get(id).cloned()
                }))
            })
            .collect())
    }

    /// What the fields under `derived` of the table `table` of the
    /// executor's data come to for a row with `fields`, as the form of the
    /// panel Gegevens shows them while the role types: per derived field the
    /// value looked up and the record it comes from, or `null` where no
    /// record matches; and per cell that holds such a record its name.
    /// Nothing is recorded.
    ///
    /// # Errors
    ///
    /// [`ServiceError::Refused`] when the UI spec keeps no table `table`;
    /// when the store fails.
    pub async fn derived_values(
        &self,
        table: &str,
        fields: &Map<String, Value>,
    ) -> Result<Value, ServiceError> {
        let Some(spec) = self.managed_data().iter().find(|b| b.tabel == table) else {
            return Err(ServiceError::Refused(format!(
                "the UI spec keeps no table '{table}'"
            )));
        };
        let chronicles: Vec<Vec<Gram>> = self
            .read()
            .await?
            .chronicles
            .into_iter()
            .map(StoredChronicle::into_grams)
            .collect();
        let mut names = Map::new();
        let derived: Map<String, Value> = spec
            .afgeleid
            .iter()
            .map(|(field, lookup)| {
                let found = crate::table::look_up(lookup, fields, &chronicles);
                if let Some(f) = &found {
                    let cell = &f.source.cell;
                    names.insert(cell.clone(), Value::from(self.corpus.cel_naam(cell)));
                }
                (field.clone(), json!(found))
            })
            .collect();
        Ok(json!({"afgeleid": derived, "cel_namen": names}))
    }
}

/// Refuse a UI spec that keeps a fact of the executor's data (`edit`) the
/// executor does not record on `on`, or by a key (`latest_per`), a field to
/// keep (`readonly`) or a field to look up (`derived`) that is no field of
/// that fact: such a panel would refuse every change.
pub(super) fn managed_fields(corpus: &Corpus, on: NaiveDate) -> Result<(), ServiceError> {
    let service = corpus.service()?;
    let cellen = corpus.cell()?;
    for b in &corpus.ui_spec.gegevensbeheer {
        let fields = regelrecht_cel::shape::fact_fields(
            service,
            &b.feit,
            on,
            Some(cellen.eigen.authority()),
        )
        .map_err(|e| {
            ServiceError::ManagedData(format!(
                "the executor does not record '{}' ('{}'): {e}",
                b.feit, b.tabel
            ))
        })?;
        let unknown = |names: Vec<&String>| {
            names
                .into_iter()
                .find(|n| !fields.iter().any(|f| &f.name == *n))
                .cloned()
        };
        if let Some(key) = unknown(b.sleutels.iter().collect()) {
            return Err(ServiceError::ManagedData(format!(
                "'{}' keys its rows on '{key}' (`latest_per`), which is no field of '{}'",
                b.tabel, b.feit
            )));
        }
        if let Some(field) = unknown(b.alleen_lezen.iter().collect()) {
            return Err(ServiceError::ManagedData(format!(
                "'{}' keeps '{field}' as it is (`readonly`), which is no field of '{}'",
                b.tabel, b.feit
            )));
        }
        if let Some(field) = unknown(b.afgeleid.keys().collect()) {
            return Err(ServiceError::ManagedData(format!(
                "'{}' derives '{field}' (`derived`), which is no field of '{}'",
                b.tabel, b.feit
            )));
        }
        let Some(confirm) = &b.bevestigen else {
            continue;
        };
        if let Some(field) = unknown(confirm.velden.keys().collect()) {
            return Err(ServiceError::ManagedData(format!(
                "'{}' takes '{field}' from the proposal (`confirm_from.fields`), which is no \
                 field of '{}'",
                b.tabel, b.feit
            )));
        }
        // The record that confirms is about its proposal (`refers_to`),
        // which the law of the fact kept must allow.
        if !regelrecht_cel::cell::fact_may_refer(service, &b.feit, on)? {
            return Err(ServiceError::ManagedData(format!(
                "'{}' confirms proposals into '{}', whose record refers to the proposal \
                 (`refers_to`); a fact without effects does so only in a regelwerk on schema \
                 v0.8.17 or later",
                b.tabel, b.feit
            )));
        }
        // The proposals are records of the executor too: a tool of its own
        // made them.
        let proposed = regelrecht_cel::shape::fact_fields(
            service,
            &confirm.voorstel,
            on,
            Some(cellen.eigen.authority()),
        )
        .map_err(|e| {
            ServiceError::ManagedData(format!(
                "the executor does not record the proposals '{}' ('{}'): {e}",
                confirm.voorstel, b.tabel
            ))
        })?;
        let from = confirm.velden.values();
        let document = confirm
            .document
            .iter()
            .flat_map(|d| [Some(&d.url), d.label.as_ref()]);
        if let Some(field) = from
            .chain(document.flatten())
            .find(|n| !proposed.iter().any(|f| &f.name == *n))
        {
            return Err(ServiceError::ManagedData(format!(
                "'{}' reads '{field}' of a proposal (`confirm_from`), which is no field of '{}'",
                b.tabel, confirm.voorstel
            )));
        }
    }
    Ok(())
}
