//! BWB manifest parsing: which consolidated text applies on a date.
//!
//! The manifest lists every text the repository holds, each under a label
//! `{datum_inwerkingtreding}_{n}`. A text has two periods: the dates on which it
//! is in force (`datum_inwerkingtreding`..`einddatum`) and the dates on which BWB
//! shows it as the text for that period (`zichtdatum_start`..`zichtdatum_eind`).
//! A correction or a retroactive amendment adds a text for the same period under
//! a higher `n` and ends the visibility of the earlier one.

use chrono::NaiveDate;
use reqwest::Client;
use roxmltree::{Document, Node};
use serde::Serialize;

use crate::config::{DEFAULT_MAX_RESPONSE_SIZE, manifest_url};
use crate::error::{HarvesterError, NoTextReason, Result};
use crate::http::{bytes_to_string, download_bytes};

/// The end date BWB gives a period that has not ended.
const OPEN_END: &str = "9999-12-31";

/// Parsed BWB manifest containing available consolidations.
#[derive(Debug)]
pub struct BwbManifest {
    /// The BWB identifier the manifest was fetched for (e.g. "BWBR0015703").
    pub bwb_id: String,
    /// Last date on which the law applies, when BWB has a repeal for it. That
    /// can be a repeal still to come.
    pub last_day: Option<String>,
    /// All consolidation expressions with their validity periods.
    pub expressions: Vec<Consolidation>,
}

/// A single consolidation expression from the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consolidation {
    /// Label attribute (e.g. "2026-02-04_0").
    pub label: String,
    /// Start of validity period (e.g. "2026-02-04").
    pub datum_inwerkingtreding: String,
    /// End of validity period (e.g. "9999-12-31" for current version).
    pub einddatum: String,
    /// First date on which BWB shows this text for its period.
    pub visible_from: String,
    /// Last date on which BWB shows this text for its period.
    pub visible_until: String,
    /// Whether the XML item for this expression has been deleted from the repository.
    /// Deleted items return redirect loops instead of 404s, so they must be skipped.
    pub deleted: bool,
}

impl Consolidation {
    fn is_in_force_on(&self, date: &str) -> bool {
        self.datum_inwerkingtreding.as_str() <= date && date <= self.einddatum.as_str()
    }

    fn is_visible_on(&self, date: &str) -> bool {
        self.visible_from.as_str() <= date && date <= self.visible_until.as_str()
    }

    /// The `n` in the label `{datum_inwerkingtreding}_{n}`.
    fn sequence(&self) -> u32 {
        self.label
            .rsplit_once('_')
            .and_then(|(_, n)| n.parse().ok())
            .unwrap_or(0)
    }
}

/// Download and parse the BWB manifest for a law.
///
/// # Arguments
/// * `client` - HTTP client to use
/// * `bwb_id` - The BWB identifier (e.g., "BWBR0015703")
/// * `today` - Decides why a law without a text has none
///
/// # Errors
/// Returns an error when the manifest cannot be downloaded or parsed, and
/// [`HarvesterError::NoConsolidatedText`] when the law has no text.
pub async fn download_manifest(client: &Client, bwb_id: &str, today: &str) -> Result<BwbManifest> {
    let url = manifest_url(bwb_id);
    let bytes = download_bytes(client, &url, DEFAULT_MAX_RESPONSE_SIZE)
        .await
        .map_err(|e| {
            if let HarvesterError::Http(source) = e {
                HarvesterError::ManifestDownload {
                    bwb_id: bwb_id.to_string(),
                    source,
                }
            } else {
                e
            }
        })?;

    let xml = bytes_to_string(bytes, &format!("manifest for {bwb_id}"));
    parse_manifest(&xml, bwb_id, today)
}

/// Parse manifest XML into a `BwbManifest`.
fn parse_manifest(xml: &str, bwb_id: &str, today: &str) -> Result<BwbManifest> {
    let doc = Document::parse(xml)?;
    let root = doc.root_element();

    // Find the <work> element
    let work = root
        .descendants()
        .find(|n| n.has_tag_name("work"))
        .ok_or_else(|| HarvesterError::MissingElement {
            element: "work".to_string(),
            context: format!("manifest for {bwb_id}"),
        })?;

    let mut expressions = Vec::new();
    for expr in work.descendants().filter(|n| n.has_tag_name("expression")) {
        let label = expr.attribute("label").unwrap_or_default().to_string();

        let date = |tag: &str| {
            expr.descendants()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.text())
        };
        let datum_inwerkingtreding = date("datum_inwerkingtreding")
            .unwrap_or_default()
            .to_string();
        let einddatum = date("einddatum").unwrap_or(OPEN_END).to_string();
        let visible_from = date("zichtdatum_start").unwrap_or_default().to_string();
        let visible_until = date("zichtdatum_eind").unwrap_or(OPEN_END).to_string();

        let deleted = expr
            .descendants()
            .find(|n| n.has_tag_name("manifestation") && n.attribute("label") == Some("xml"))
            .and_then(|m| m.descendants().find(|n| n.has_tag_name("item")))
            .and_then(|n| n.attribute("_deleted"))
            .is_some_and(|v| v == "true");

        if !label.is_empty() && !datum_inwerkingtreding.is_empty() {
            expressions.push(Consolidation {
                label,
                datum_inwerkingtreding,
                einddatum,
                visible_from,
                visible_until,
                deleted,
            });
        }
    }

    if expressions.is_empty() {
        return Err(no_expressions_error(work, bwb_id, today));
    }

    Ok(BwbManifest {
        bwb_id: bwb_id.to_string(),
        last_day: metadata_date(work, "datum_intrekking").and_then(|date| day_before(&date)),
        expressions,
    })
}

/// A date in the metadata of the work itself, not of one of its texts.
fn metadata_date(work: Node<'_, '_>, tag: &str) -> Option<String> {
    work.children()
        .find(|n| n.has_tag_name("metadata"))?
        .children()
        .find(|n| n.has_tag_name(tag))
        .and_then(|n| n.text())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// The day before an ISO date; `None` when `date` is not one.
fn day_before(date: &str) -> Option<String> {
    let day = date.parse::<NaiveDate>().ok()?.pred_opt()?;
    Some(day.to_string())
}

/// Why a manifest lists no consolidated text.
///
/// BWB sets `_latestItem` once a work has a text, so a manifest with the
/// attribute but without expressions is malformed (retryable). Without it, the
/// work has no text at all, which the pipeline skips terminally.
fn no_expressions_error(work: Node<'_, '_>, bwb_id: &str, today: &str) -> HarvesterError {
    if work.has_attribute("_latestItem") {
        return HarvesterError::MissingElement {
            element: "expression".to_string(),
            context: format!("manifest for {bwb_id}"),
        };
    }

    let starts = metadata_date(work, "datum_inwerkingtreding");
    // A temporary law has a repeal date before it starts. A law repealed on or
    // before its start never applies.
    let repealed = metadata_date(work, "datum_intrekking").filter(|date| {
        date.as_str() <= today || starts.as_ref().is_some_and(|starts| date <= starts)
    });
    let reason = if let Some(date) = repealed {
        NoTextReason::Withdrawn { date }
    } else if let Some(date) = starts {
        NoTextReason::NotYetInForce { date }
    } else {
        NoTextReason::Announced
    };
    HarvesterError::NoConsolidatedText {
        bwb_id: bwb_id.to_string(),
        reason,
    }
}

impl BwbManifest {
    /// The texts that count on `today`: those BWB shows, or every available
    /// text when it shows none.
    fn current_texts(&self, today: &str) -> Vec<&Consolidation> {
        let available = || self.expressions.iter().filter(|c| !c.deleted);
        let visible: Vec<_> = available().filter(|c| c.is_visible_on(today)).collect();
        if visible.is_empty() {
            available().collect()
        } else {
            visible
        }
    }

    /// The last day of the law when it is repealed as of `today`. BWB does not
    /// always end the last text of a repealed law, so its `einddatum` alone
    /// does not tell.
    fn repealed_last_day(&self, today: &str) -> Option<&str> {
        self.last_day.as_deref().filter(|day| *day < today)
    }

    /// The date of repeal, the first day the law no longer applies.
    fn repealed_on(&self) -> Option<String> {
        let last_day = self.last_day.as_deref()?.parse::<NaiveDate>().ok()?;
        Some(last_day.succ_opt()?.to_string())
    }
}

/// Whether a law applies on a date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum Validity {
    /// The law applies. `last_day` is the last date it will be in force, when
    /// its end is already known.
    InForce {
        #[serde(skip_serializing_if = "Option::is_none")]
        last_day: Option<String>,
    },
    /// The law has ended. `last_day` is the last date it was in force, or
    /// `None` when it was withdrawn before BWB gave it a text. `repealed_on`
    /// is BWB's date of repeal, which wetten.overheid.nl shows; with a repeal
    /// that reaches back it is later than the day after `last_day`.
    Ended {
        last_day: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        repealed_on: Option<String>,
    },
    NotYetInForce,
}

impl BwbManifest {
    /// Whether the law applies on `today`. `None` when every text is deleted.
    #[must_use]
    pub fn validity(&self, today: &str) -> Option<Validity> {
        let texts = self.current_texts(today);
        if let Some(last_day) = self.repealed_last_day(today) {
            let last_end = texts.iter().map(|c| c.einddatum.as_str()).max()?;
            return Some(Validity::Ended {
                last_day: Some(last_end.min(last_day).to_string()),
                repealed_on: self.repealed_on(),
            });
        }
        if texts.iter().any(|c| c.is_in_force_on(today)) {
            let end = texts.iter().map(|c| c.einddatum.as_str()).max()?;
            // A repeal still to come can end the law before its last text does.
            let end = self.last_day.as_deref().map_or(end, |day| end.min(day));
            return Some(Validity::InForce {
                last_day: (end != OPEN_END).then(|| end.to_string()),
            });
        }
        if texts
            .iter()
            .any(|c| c.datum_inwerkingtreding.as_str() > today)
        {
            return Some(Validity::NotYetInForce);
        }
        texts
            .iter()
            .map(|c| &c.einddatum)
            .max()
            .map(|last_day| Validity::Ended {
                last_day: Some(last_day.clone()),
                repealed_on: self.repealed_on(),
            })
    }
}

/// Ask BWB whether a law applies on `today`.
///
/// # Errors
/// Returns an error when the manifest cannot be downloaded or parsed, and
/// [`HarvesterError::NoConsolidation`] when every text is deleted.
pub async fn download_validity(client: &Client, bwb_id: &str, today: &str) -> Result<Validity> {
    validity_of(
        download_manifest(client, bwb_id, today).await,
        bwb_id,
        today,
    )
}

fn validity_of(manifest: Result<BwbManifest>, bwb_id: &str, today: &str) -> Result<Validity> {
    match manifest {
        Ok(manifest) => manifest
            .validity(today)
            .ok_or_else(|| HarvesterError::NoConsolidation {
                bwb_id: bwb_id.to_string(),
                date: today.to_string(),
            }),
        Err(HarvesterError::NoConsolidatedText { reason, .. }) => Ok(match reason {
            NoTextReason::Withdrawn { date } => Validity::Ended {
                last_day: None,
                repealed_on: Some(date),
            },
            NoTextReason::NotYetInForce { .. } | NoTextReason::Announced => Validity::NotYetInForce,
        }),
        Err(e) => Err(e),
    }
}

/// Find the text that is in force on `date`, as BWB shows it on `today`.
///
/// When no text covers `date` (a withdrawn law, a gap, a date before the first
/// text), this falls back to the text with the latest end date.
///
/// # Errors
/// Returns [`HarvesterError::NoConsolidation`] when every text is deleted.
pub fn resolve_consolidation<'a>(
    manifest: &'a BwbManifest,
    date: &str,
    today: &str,
) -> Result<&'a Consolidation> {
    let texts = manifest.current_texts(today);

    if let Some(consolidation) = texts
        .iter()
        .filter(|c| c.is_in_force_on(date))
        .max_by_key(|c| (&c.datum_inwerkingtreding, c.sequence()))
    {
        return Ok(consolidation);
    }

    let fallback = texts
        .iter()
        .max_by_key(|c| (&c.einddatum, &c.datum_inwerkingtreding, c.sequence()))
        .ok_or_else(|| HarvesterError::NoConsolidation {
            bwb_id: manifest.bwb_id.clone(),
            date: date.to_string(),
        })?;
    tracing::warn!(
        bwb_id = %manifest.bwb_id,
        target_date = %date,
        fallback = %fallback.label,
        fallback_einddatum = %fallback.einddatum,
        "No consolidation covers target date, falling back to latest consolidation"
    );
    Ok(fallback)
}

/// Determine the law's instrument end date (`valid_to`) for `consolidation`,
/// per RFC-019, as BWB shows the law on `today`.
///
/// Returns `Some(einddatum)` only when that consolidation is the **final** one
/// (no later `datum_inwerkingtreding`) and its `einddatum` is finite, or the
/// day before the repeal when the law is repealed and that comes first. An
/// intermediate consolidation's `einddatum` is merely the day before the next
/// version begins and does **not** mean the law ended, so it yields `None`.
pub fn resolve_valid_to(
    manifest: &BwbManifest,
    consolidation: &Consolidation,
    today: &str,
) -> Option<String> {
    let is_final = !manifest
        .current_texts(today)
        .iter()
        .any(|c| c.datum_inwerkingtreding > consolidation.datum_inwerkingtreding);

    let end = consolidation.einddatum.as_str();
    let end = manifest
        .repealed_last_day(today)
        .map_or(end, |last_day| end.min(last_day));

    (is_final && end != OPEN_END && !end.is_empty()).then(|| end.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: &str = "2026-12-21";

    fn resolved_label<'a>(manifest: &'a BwbManifest, date: &str) -> &'a str {
        &resolve_consolidation(manifest, date, TODAY).unwrap().label
    }

    fn valid_to_on(manifest: &BwbManifest, date: &str) -> Option<String> {
        resolve_valid_to(
            manifest,
            resolve_consolidation(manifest, date, TODAY).unwrap(),
            TODAY,
        )
    }

    /// A regeling amended on 1 July with retroactive effect to 1 January:
    /// `_latestItem` points at the amended text of the period that has ended.
    const RETROACTIVE_MANIFEST: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<work label="BWBR0000001" _latestItem="2026-01-01_1/xml/BWBR0000001_2026-01-01_1.xml">
  <expression label="2026-01-01_0"><metadata>
    <datum_inwerkingtreding>2026-01-01</datum_inwerkingtreding><einddatum>2026-06-30</einddatum>
    <zichtdatum_start>2026-01-01</zichtdatum_start><zichtdatum_eind>2026-06-30</zichtdatum_eind>
  </metadata></expression>
  <expression label="2026-07-01_0"><metadata>
    <datum_inwerkingtreding>2026-07-01</datum_inwerkingtreding><einddatum>9999-12-31</einddatum>
    <zichtdatum_start>2026-07-01</zichtdatum_start><zichtdatum_eind>9999-12-31</zichtdatum_eind>
  </metadata></expression>
  <expression label="2026-01-01_1"><metadata>
    <datum_inwerkingtreding>2026-01-01</datum_inwerkingtreding><einddatum>2026-06-30</einddatum>
    <zichtdatum_start>2026-07-01</zichtdatum_start><zichtdatum_eind>9999-12-31</zichtdatum_eind>
  </metadata></expression>
</work>"#;

    #[test]
    fn test_resolve_picks_the_text_in_force_over_latest_item() {
        let manifest = parse_manifest(RETROACTIVE_MANIFEST, "BWBR0000001", TODAY).unwrap();
        assert_eq!(resolved_label(&manifest, TODAY), "2026-07-01_0");
    }

    #[test]
    fn test_resolve_past_date_picks_the_text_visible_today() {
        let manifest = parse_manifest(RETROACTIVE_MANIFEST, "BWBR0000001", TODAY).unwrap();
        assert_eq!(resolved_label(&manifest, "2026-03-01"), "2026-01-01_1");
        // Before the amendment was published, BWB still showed the first text.
        let earlier = resolve_consolidation(&manifest, "2026-03-01", "2026-04-01").unwrap();
        assert_eq!(earlier.label, "2026-01-01_0");
    }

    /// A manifest with one visible text per `(start, end)` period.
    fn manifest_with_periods(periods: &[(&str, &str)]) -> Result<BwbManifest> {
        let expressions: String = periods
            .iter()
            .map(|(start, end)| {
                format!(
                    r#"<expression label="{start}_0"><metadata>
                    <datum_inwerkingtreding>{start}</datum_inwerkingtreding>
                    <einddatum>{end}</einddatum></metadata></expression>"#
                )
            })
            .collect();
        parse_manifest(
            &format!(r#"<work _latestItem="x">{expressions}</work>"#),
            "BWBR0000001",
            TODAY,
        )
    }

    fn validity(manifest: Result<BwbManifest>) -> Validity {
        validity_of(manifest, "BWBR0000001", TODAY).unwrap()
    }

    #[test]
    fn test_validity_follows_the_periods_of_the_texts() {
        let ended = |day: &str| Validity::Ended {
            last_day: Some(day.to_string()),
            repealed_on: None,
        };
        let until = |day: Option<&str>| Validity::InForce {
            last_day: day.map(str::to_string),
        };
        for (periods, expected) in [
            (vec![("2020-01-01", OPEN_END)], until(None)),
            // The last day counts.
            (vec![("2020-01-01", TODAY)], until(Some(TODAY))),
            // An end still to come is known.
            (
                vec![("2020-01-01", "2030-12-31")],
                until(Some("2030-12-31")),
            ),
            (
                vec![("2020-01-01", "2026-12-20"), ("2010-01-01", "2019-12-31")],
                ended("2026-12-20"),
            ),
            (vec![("2027-01-01", OPEN_END)], Validity::NotYetInForce),
            // Between two periods it is on its way back, not ended.
            (
                vec![("2010-01-01", "2019-12-31"), ("2027-01-01", OPEN_END)],
                Validity::NotYetInForce,
            ),
        ] {
            assert_eq!(
                validity(manifest_with_periods(&periods)),
                expected,
                "periods {periods:?}"
            );
        }
    }

    /// A law with one text, which BWB gives this end date, and a repeal.
    fn repealed_manifest(einddatum: &str, repealed_from: &str) -> BwbManifest {
        parse_manifest(
            &format!(
                r#"<work _latestItem="x"><metadata>
                <datum_intrekking>{repealed_from}</datum_intrekking></metadata>
                <expression label="2019-05-01_0"><metadata>
                <datum_inwerkingtreding>2019-05-01</datum_inwerkingtreding>
                <einddatum>{einddatum}</einddatum></metadata></expression></work>"#
            ),
            "BWBR0000001",
            TODAY,
        )
        .unwrap()
    }

    #[test]
    fn test_a_repealed_law_has_ended_although_its_text_has_not() {
        for (einddatum, repealed_from, last_day) in [
            (OPEN_END, "2024-01-01", "2023-12-31"),
            // Repealed as of today.
            (OPEN_END, TODAY, "2026-12-20"),
            // The text ended before the repeal.
            ("2020-06-30", "2024-01-01", "2020-06-30"),
        ] {
            let manifest = repealed_manifest(einddatum, repealed_from);
            let ended = Validity::Ended {
                last_day: Some(last_day.to_string()),
                repealed_on: Some(repealed_from.to_string()),
            };
            assert_eq!(manifest.validity(TODAY), Some(ended));
            let text = resolve_consolidation(&manifest, TODAY, TODAY).unwrap();
            assert_eq!(
                resolve_valid_to(&manifest, text, TODAY).as_deref(),
                Some(last_day)
            );
        }
    }

    #[test]
    fn test_a_repeal_that_reaches_back_is_dated_as_bwb_dates_it() {
        // The text shown today ends before the one BWB hid again.
        let manifest = parse_manifest(
            r#"<work _latestItem="x"><metadata>
            <datum_intrekking>2007-04-14</datum_intrekking></metadata>
            <expression label="1999-01-01_0"><metadata>
            <datum_inwerkingtreding>1999-01-01</datum_inwerkingtreding>
            <einddatum>2007-01-01</einddatum></metadata></expression>
            <expression label="2007-01-02_0"><metadata>
            <datum_inwerkingtreding>2007-01-02</datum_inwerkingtreding>
            <einddatum>2007-04-13</einddatum>
            <zichtdatum_eind>2007-04-13</zichtdatum_eind></metadata></expression></work>"#,
            "BWBR0000001",
            TODAY,
        )
        .unwrap();
        let ended = Validity::Ended {
            last_day: Some("2007-01-01".to_string()),
            repealed_on: Some("2007-04-14".to_string()),
        };
        assert_eq!(manifest.validity(TODAY), Some(ended));
    }

    #[test]
    fn test_a_repeal_still_to_come_only_names_the_last_day() {
        let manifest = repealed_manifest(OPEN_END, "2026-12-22");
        let in_force = Validity::InForce {
            last_day: Some(TODAY.to_string()),
        };
        assert_eq!(manifest.validity(TODAY), Some(in_force));
        let text = resolve_consolidation(&manifest, TODAY, TODAY).unwrap();
        assert_eq!(resolve_valid_to(&manifest, text, TODAY), None);
    }

    #[test]
    fn test_validity_of_a_law_without_text_follows_the_reason() {
        let work = |metadata: &str| {
            parse_manifest(
                &format!("<work><metadata>{metadata}</metadata></work>"),
                "x",
                TODAY,
            )
        };
        assert_eq!(
            validity(work("<datum_intrekking>2020-01-01</datum_intrekking>")),
            Validity::Ended {
                last_day: None,
                repealed_on: Some("2020-01-01".to_string())
            }
        );
        assert_eq!(validity(work("")), Validity::NotYetInForce);
    }

    #[test]
    fn test_a_law_without_text_is_repealed_only_once_the_repeal_has_come() {
        let withdrawn = |date: &str| NoTextReason::Withdrawn { date: date.into() };
        let starts_on = |date: &str| NoTextReason::NotYetInForce { date: date.into() };
        for (starts, repealed_from, expected) in [
            // A temporary law that has yet to start.
            ("2027-01-01", "2030-01-01", starts_on("2027-01-01")),
            ("2027-01-01", "2027-01-01", withdrawn("2027-01-01")),
            ("2020-01-01", TODAY, withdrawn(TODAY)),
        ] {
            let xml = format!(
                "<work><metadata><datum_inwerkingtreding>{starts}</datum_inwerkingtreding>\
                 <datum_intrekking>{repealed_from}</datum_intrekking></metadata></work>"
            );
            let Err(HarvesterError::NoConsolidatedText { reason, .. }) =
                parse_manifest(&xml, "BWBR0000001", TODAY)
            else {
                panic!("expected no text");
            };
            assert_eq!(reason, expected);
        }
    }

    #[test]
    fn test_validity_is_unknown_when_the_manifest_is_unusable() {
        assert!(validity_of(parse_manifest("<other/>", "x", TODAY), "x", TODAY).is_err());
    }

    /// Withdrawn with retroactive effect: BWB no longer shows the last text.
    #[test]
    fn test_hidden_last_text_neither_applies_nor_hides_the_end_date() {
        let xml = r#"<work _latestItem="x">
  <expression label="2018-02-20_0"><metadata>
    <datum_inwerkingtreding>2018-02-20</datum_inwerkingtreding><einddatum>2019-03-14</einddatum>
    <zichtdatum_start>2018-02-20</zichtdatum_start><zichtdatum_eind>9999-12-31</zichtdatum_eind>
  </metadata></expression>
  <expression label="2019-03-15_0"><metadata>
    <datum_inwerkingtreding>2019-03-15</datum_inwerkingtreding><einddatum>2019-04-01</einddatum>
    <zichtdatum_start>2019-03-15</zichtdatum_start><zichtdatum_eind>2019-04-01</zichtdatum_eind>
  </metadata></expression>
</work>"#;
        let manifest = parse_manifest(xml, "BWBR0000001", TODAY).unwrap();
        for date in [TODAY, "2019-03-20"] {
            assert_eq!(resolved_label(&manifest, date), "2018-02-20_0");
            assert_eq!(
                valid_to_on(&manifest, date).as_deref(),
                Some("2019-03-14"),
                "date {date}"
            );
        }
    }

    #[test]
    fn test_resolve_overlapping_periods_picks_the_latest_start() {
        let expression = |label: &str, start: &str| {
            format!(
                r#"<expression label="{label}"><metadata>
                <datum_inwerkingtreding>{start}</datum_inwerkingtreding></metadata></expression>"#
            )
        };
        let xml = format!(
            r#"<work _latestItem="x">{}{}</work>"#,
            expression("2005-03-11_0", "2005-03-11"),
            expression("2005-03-01_3", "2005-03-01")
        );
        let manifest = parse_manifest(&xml, "BWBR0000001", TODAY).unwrap();
        assert_eq!(resolved_label(&manifest, TODAY), "2005-03-11_0");
    }

    #[test]
    fn test_resolve_compares_the_sequence_as_a_number() {
        let expression = |n: u32| {
            format!(
                r#"<expression label="2024-01-01_{n}"><metadata>
                <datum_inwerkingtreding>2024-01-01</datum_inwerkingtreding></metadata></expression>"#
            )
        };
        let xml = format!(
            r#"<work _latestItem="x">{}{}</work>"#,
            expression(10),
            expression(9)
        );
        let manifest = parse_manifest(&xml, "BWBR0000001", TODAY).unwrap();
        assert_eq!(resolved_label(&manifest, TODAY), "2024-01-01_10");
    }

    #[test]
    fn test_resolve_all_deleted_is_an_error() {
        let xml = r#"<work _latestItem="x"><expression label="2024-01-01_0">
            <metadata><datum_inwerkingtreding>2024-01-01</datum_inwerkingtreding></metadata>
            <manifestation label="xml"><item label="x.xml" _deleted="true" /></manifestation>
            </expression></work>"#;
        let manifest = parse_manifest(xml, "BWBR0000001", TODAY).unwrap();
        assert!(matches!(
            resolve_consolidation(&manifest, TODAY, TODAY),
            Err(HarvesterError::NoConsolidation { .. })
        ));
    }

    const SAMPLE_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<repository>
  <work _latestItem="2026-02-04_0/xml/BWBR0015703_2026-02-04_0.xml">
    <expression label="2024-01-01_0">
      <metadata>
        <datum_inwerkingtreding>2024-01-01</datum_inwerkingtreding>
        <einddatum>2024-12-31</einddatum>
      </metadata>
      <manifestation label="xml"><item label="BWBR0015703_2024-01-01_0.xml" _deleted="false" /></manifestation>
    </expression>
    <expression label="2025-07-01_0">
      <metadata>
        <datum_inwerkingtreding>2025-07-01</datum_inwerkingtreding>
        <einddatum>2025-12-31</einddatum>
      </metadata>
      <manifestation label="xml"><item label="BWBR0015703_2025-07-01_0.xml" _deleted="false" /></manifestation>
    </expression>
    <expression label="2026-02-04_0">
      <metadata>
        <datum_inwerkingtreding>2026-02-04</datum_inwerkingtreding>
        <einddatum>9999-12-31</einddatum>
      </metadata>
      <manifestation label="xml"><item label="BWBR0015703_2026-02-04_0.xml" _deleted="false" /></manifestation>
    </expression>
  </work>
</repository>"#;

    #[test]
    fn test_parse_manifest() {
        let manifest = parse_manifest(SAMPLE_MANIFEST, "BWBR0015703", TODAY).unwrap();

        assert_eq!(manifest.bwb_id, "BWBR0015703");
        assert_eq!(manifest.expressions.len(), 3);

        assert_eq!(manifest.expressions[0].label, "2024-01-01_0");
        assert_eq!(manifest.expressions[0].datum_inwerkingtreding, "2024-01-01");
        assert_eq!(manifest.expressions[0].einddatum, "2024-12-31");

        assert_eq!(manifest.expressions[2].label, "2026-02-04_0");
        assert_eq!(manifest.expressions[2].einddatum, "9999-12-31");
    }

    #[test]
    fn test_resolve_valid_to_in_force_law_has_none() {
        let manifest = parse_manifest(SAMPLE_MANIFEST, "BWBR0015703", TODAY).unwrap();
        // Final consolidation is still in force (9999-12-31) → no end date.
        assert_eq!(valid_to_on(&manifest, "2026-02-04"), None);
        // An intermediate consolidation's einddatum is mere succession → no end date.
        assert_eq!(valid_to_on(&manifest, "2024-01-01"), None);
    }

    #[test]
    fn test_resolve_valid_to_repealed_law_has_end_date() {
        // A law whose final consolidation carries a finite einddatum: repealed, no successor.
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<repository>
  <work _latestItem="2005-01-01_0/xml/BWBR0001234_2005-01-01_0.xml">
    <expression label="2005-01-01_0">
      <metadata>
        <datum_inwerkingtreding>2005-01-01</datum_inwerkingtreding>
        <einddatum>2007-06-30</einddatum>
      </metadata>
      <manifestation label="xml"><item label="BWBR0001234_2005-01-01_0.xml" _deleted="false" /></manifestation>
    </expression>
  </work>
</repository>"#;
        let manifest = parse_manifest(xml, "BWBR0001234", TODAY).unwrap();
        assert_eq!(
            valid_to_on(&manifest, "2005-01-01"),
            Some("2007-06-30".to_string())
        );
    }

    #[test]
    fn test_parse_manifest_withdrawn_law_classified() {
        // BWBR0025304 (Wet ambulancezorg): withdrawn, no consolidated text.
        let xml = r#"<?xml version="1.0" encoding="utf-8"?><work label="BWBR0025304">
            <metadata><datum_intrekking>2013-01-01</datum_intrekking></metadata></work>"#;
        match parse_manifest(xml, "BWBR0025304", TODAY) {
            Err(HarvesterError::NoConsolidatedText { bwb_id, reason }) => {
                assert_eq!(bwb_id, "BWBR0025304");
                assert_eq!(
                    reason,
                    NoTextReason::Withdrawn {
                        date: "2013-01-01".to_string()
                    }
                );
            }
            other => panic!("expected NoConsolidatedText/Withdrawn, got {other:?}"),
        }
    }

    #[test]
    fn test_parse_manifest_future_law_classified() {
        // BWBR0051692: adopted, in force 2027-01-01, no text yet.
        let xml = r#"<?xml version="1.0" encoding="utf-8"?><work label="BWBR0051692">
            <metadata><datum_inwerkingtreding>2027-01-01</datum_inwerkingtreding></metadata></work>"#;
        match parse_manifest(xml, "BWBR0051692", TODAY) {
            Err(HarvesterError::NoConsolidatedText {
                reason: NoTextReason::NotYetInForce { date },
                ..
            }) => assert_eq!(date, "2027-01-01"),
            other => panic!("expected NotYetInForce, got {other:?}"),
        }
    }

    #[test]
    fn test_parse_manifest_intrekking_takes_precedence_over_inwerkingtreding() {
        // BWBR0045723: withdrawn on its own in-force date → never applied.
        let xml = r#"<?xml version="1.0" encoding="utf-8"?><work label="BWBR0045723"><metadata>
            <datum_intrekking>2022-01-01</datum_intrekking>
            <datum_inwerkingtreding>2022-01-01</datum_inwerkingtreding></metadata></work>"#;
        match parse_manifest(xml, "BWBR0045723", TODAY) {
            Err(HarvesterError::NoConsolidatedText {
                reason: NoTextReason::Withdrawn { date },
                ..
            }) => assert_eq!(date, "2022-01-01"),
            other => panic!("expected Withdrawn (precedence), got {other:?}"),
        }
    }

    #[test]
    fn test_parse_manifest_announced_law_classified() {
        // BWBR0051671: only WTI metadata, no dates.
        let xml = r#"<?xml version="1.0" encoding="utf-8"?><work label="BWBR0051671">
            <metadata><wti_locatie>BWBR0051671.WTI</wti_locatie></metadata></work>"#;
        match parse_manifest(xml, "BWBR0051671", TODAY) {
            Err(HarvesterError::NoConsolidatedText {
                reason: NoTextReason::Announced,
                ..
            }) => {}
            other => panic!("expected Announced, got {other:?}"),
        }
    }

    #[test]
    fn test_parse_manifest_latest_item_without_expressions_is_malformed() {
        let xml = r#"<work label="BWBR0000001" _latestItem="2024-01-01_0/xml/x.xml" />"#;
        match parse_manifest(xml, "BWBR0000001", TODAY) {
            Err(HarvesterError::MissingElement { element, .. }) => {
                assert_eq!(element, "expression");
            }
            other => panic!("expected MissingElement, got {other:?}"),
        }
    }

    #[test]
    fn test_resolve_date_within_period() {
        let manifest = parse_manifest(SAMPLE_MANIFEST, "BWBR0015703", TODAY).unwrap();

        // Date falls in the 2025-07-01 to 2025-12-31 period
        assert_eq!(resolved_label(&manifest, "2025-09-15"), "2025-07-01_0");

        // Date falls in the 2024-01-01 to 2024-12-31 period
        assert_eq!(resolved_label(&manifest, "2024-06-15"), "2024-01-01_0");

        // Date falls in the current (open-ended) period
        assert_eq!(resolved_label(&manifest, "2026-03-01"), "2026-02-04_0");
    }

    #[test]
    fn test_resolve_date_on_boundary() {
        let manifest = parse_manifest(SAMPLE_MANIFEST, "BWBR0015703", TODAY).unwrap();

        // Exactly on datum_inwerkingtreding
        assert_eq!(resolved_label(&manifest, "2025-07-01"), "2025-07-01_0");

        // Exactly on einddatum
        assert_eq!(resolved_label(&manifest, "2024-12-31"), "2024-01-01_0");
    }

    #[test]
    fn test_resolve_date_no_match_falls_back_to_latest() {
        let manifest = parse_manifest(SAMPLE_MANIFEST, "BWBR0015703", TODAY).unwrap();

        // Date before any consolidation — falls back to latest (highest einddatum = 9999-12-31)
        assert_eq!(resolved_label(&manifest, "2023-01-01"), "2026-02-04_0");
    }

    #[test]
    fn test_resolve_date_in_gap_falls_back_to_latest() {
        let manifest = parse_manifest(SAMPLE_MANIFEST, "BWBR0015703", TODAY).unwrap();

        // Date between two periods (2025-01-01 to 2025-06-30 is a gap)
        // Falls back to latest consolidation (highest einddatum = 9999-12-31)
        assert_eq!(resolved_label(&manifest, "2025-03-15"), "2026-02-04_0");
    }

    #[test]
    fn test_resolve_date_after_withdrawal() {
        // Manifest for a withdrawn law: all consolidations have finite einddatum
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<repository>
  <work _latestItem="2006-01-01_0/xml/BWBR0002089_2006-01-01_0.xml">
    <expression label="2003-06-01_0">
      <metadata>
        <datum_inwerkingtreding>2003-06-01</datum_inwerkingtreding>
        <einddatum>2005-12-31</einddatum>
      </metadata>
      <manifestation label="xml"><item label="BWBR0002089_2003-06-01_0.xml" _deleted="false" /></manifestation>
    </expression>
    <expression label="2006-01-01_0">
      <metadata>
        <datum_inwerkingtreding>2006-01-01</datum_inwerkingtreding>
        <einddatum>2007-06-30</einddatum>
      </metadata>
      <manifestation label="xml"><item label="BWBR0002089_2006-01-01_0.xml" _deleted="false" /></manifestation>
    </expression>
  </work>
</repository>"#;

        let manifest = parse_manifest(xml, "BWBR0002089", TODAY).unwrap();

        // Target date 2021 is well after withdrawal (2007-06-30)
        // Should fall back to the consolidation with highest einddatum (2006-01-01)
        assert_eq!(resolved_label(&manifest, "2021-01-01"), "2006-01-01_0");
    }

    #[test]
    fn test_resolve_skips_deleted_expressions() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<repository>
  <work _latestItem="2026-01-01_0/xml/BWBR0029244_2026-01-01_0.xml">
    <expression label="2026-01-01_0">
      <metadata>
        <datum_inwerkingtreding>2026-01-01</datum_inwerkingtreding>
        <einddatum>2026-02-20</einddatum>
      </metadata>
      <manifestation label="xml"><item label="BWBR0029244_2026-01-01_0.xml" _deleted="false" /></manifestation>
    </expression>
    <expression label="2026-01-15_0">
      <metadata>
        <datum_inwerkingtreding>2026-01-15</datum_inwerkingtreding>
        <einddatum>9999-12-31</einddatum>
      </metadata>
      <manifestation label="xml"><item label="BWBR0029244_2026-01-15_0.xml" _deleted="true" /></manifestation>
    </expression>
  </work>
</repository>"#;

        let manifest = parse_manifest(xml, "BWBR0029244", TODAY).unwrap();

        assert_eq!(resolved_label(&manifest, "2026-01-20"), "2026-01-01_0");
    }

    #[test]
    fn test_parse_manifest_detects_deleted() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<repository>
  <work _latestItem="2026-01-01_0/xml/BWBR0029244_2026-01-01_0.xml">
    <expression label="2019-01-01_0">
      <metadata>
        <datum_inwerkingtreding>2019-01-01</datum_inwerkingtreding>
        <einddatum>9999-12-31</einddatum>
      </metadata>
      <manifestation label="xml"><item label="BWBR0029244_2019-01-01_0.xml" _deleted="true" /></manifestation>
    </expression>
    <expression label="2026-01-01_0">
      <metadata>
        <datum_inwerkingtreding>2026-01-01</datum_inwerkingtreding>
        <einddatum>2026-02-20</einddatum>
      </metadata>
      <manifestation label="xml"><item label="BWBR0029244_2026-01-01_0.xml" _deleted="false" /></manifestation>
    </expression>
  </work>
</repository>"#;

        let manifest = parse_manifest(xml, "BWBR0029244", TODAY).unwrap();
        assert_eq!(manifest.expressions.len(), 2);
        assert!(manifest.expressions[0].deleted);
        assert!(!manifest.expressions[1].deleted);
    }

    #[test]
    fn test_parse_manifest_missing_item_not_deleted() {
        // Expressions without <item> elements should default to not deleted
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<repository>
  <work _latestItem="2026-01-01_0/xml/BWBR0029244_2026-01-01_0.xml">
    <expression label="2026-01-01_0">
      <metadata>
        <datum_inwerkingtreding>2026-01-01</datum_inwerkingtreding>
        <einddatum>9999-12-31</einddatum>
      </metadata>
    </expression>
  </work>
</repository>"#;

        let manifest = parse_manifest(xml, "BWBR0029244", TODAY).unwrap();
        assert!(!manifest.expressions[0].deleted);
    }
}
