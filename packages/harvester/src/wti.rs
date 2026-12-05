//! WTI (Wetstechnische Informatie) metadata file parsing.
//!
//! WTI files contain metadata about Dutch laws, including:
//! - BWB identifier
//! - Official title (citeertitel)
//! - Type of regulation (soort-regeling)
//! - Publication date

use reqwest::Client;
use roxmltree::{Document, Node};

use crate::config::wti_url;
use crate::error::{HarvesterError, Result};
use crate::http::{bytes_to_string, download_bytes_default};
use crate::types::{LawMetadata, RegulatoryLayer};

/// Download WTI (metadata) XML content for a law.
///
/// # Arguments
/// * `client` - HTTP client to use
/// * `bwb_id` - The BWB identifier (e.g., "BWBR0018451")
///
/// # Returns
/// Raw XML content as a string
pub async fn download_wti_xml(client: &Client, bwb_id: &str) -> Result<String> {
    let url = wti_url(bwb_id);
    let bytes = download_bytes_default(client, &url).await.map_err(|e| {
        if let HarvesterError::Http(source) = e {
            HarvesterError::WtiDownload {
                bwb_id: bwb_id.to_string(),
                source,
            }
        } else {
            e
        }
    })?;

    Ok(bytes_to_string(
        bytes,
        &format!("WTI metadata for {bwb_id}"),
    ))
}

/// Download and parse WTI metadata for a law.
///
/// This is a convenience function that downloads the WTI XML and parses it
/// into `LawMetadata`.
///
/// # Arguments
/// * `client` - HTTP client to use
/// * `bwb_id` - The BWB identifier (e.g., "BWBR0018451")
/// * `date` - The date of the version being harvested (YYYY-MM-DD)
///
/// # Returns
/// `WtiParseResult` with extracted metadata and any warnings
///
/// # Errors
/// Returns an error if the WTI cannot be downloaded or is not valid XML.
pub async fn download_wti(client: &Client, bwb_id: &str, date: &str) -> Result<WtiParseResult> {
    let xml = download_wti_xml(client, bwb_id).await?;
    let doc = Document::parse(&xml)?;
    Ok(parse_wti_metadata(&doc, date))
}

/// Parsed WTI metadata including any warnings encountered.
pub struct WtiParseResult {
    /// The extracted metadata.
    pub metadata: LawMetadata,
    /// Warnings encountered during parsing (e.g., ambiguous regulatory layer mapping).
    pub warnings: Vec<String>,
}

/// Extract metadata from WTI XML document.
///
/// # Arguments
/// * `doc` - Parsed WTI XML document
/// * `date` - The date of the version being harvested (YYYY-MM-DD); selects
///   which amendment's publication date becomes `publication_date`
///
/// # Returns
/// `WtiParseResult` with extracted metadata and any warnings
pub fn parse_wti_metadata(doc: &Document<'_>, date: &str) -> WtiParseResult {
    let root = doc.root_element();

    // BWB ID from attribute
    let bwb_id = root.attribute("bwb-id").unwrap_or_default().to_string();

    // Title - prefer citeertitel with status="officieel"
    let title = find_official_title(doc).unwrap_or_else(|| find_any_title(doc).unwrap_or_default());

    // Regulatory layer from soort-regeling
    let (regulatory_layer, layer_warning) = find_regulatory_layer(doc);

    // Publication date of the amendment that produced the version on `date`.
    // Only a WTI without a change history falls back to the first date.
    let publication_date = match find_change_history(doc) {
        Some(history) => find_version_publication_date(history, date),
        None => find_first_publication_date(doc),
    };

    let mut warnings = Vec::new();
    if let Some(warning) = layer_warning {
        warnings.push(warning);
    }

    WtiParseResult {
        metadata: LawMetadata {
            bwb_id,
            cvdr_id: None,
            title,
            regulatory_layer,
            publication_date,
            effective_date: None,
            valid_to: None,
            creator: None,
            scope_code: None,
        },
        warnings,
    }
}

/// Find official title (citeertitel with status="officieel").
fn find_official_title(doc: &Document<'_>) -> Option<String> {
    doc.descendants()
        .find(|n| n.has_tag_name("citeertitel") && n.attribute("status") == Some("officieel"))
        .and_then(|n| n.text())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Find any title (fallback).
fn find_any_title(doc: &Document<'_>) -> Option<String> {
    doc.descendants()
        .find(|n| n.has_tag_name("citeertitel"))
        .and_then(|n| n.text())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Find regulatory layer from soort-regeling.
///
/// Returns `(layer, warning)` where the warning is present for ambiguous or unknown types.
fn find_regulatory_layer(doc: &Document<'_>) -> (RegulatoryLayer, Option<String>) {
    doc.descendants()
        .find(|n| n.has_tag_name("soort-regeling"))
        .and_then(|n| n.text())
        .map(crate::types::regulatory_layer_from_soort_regeling)
        .unwrap_or((RegulatoryLayer::Wet, None))
}

/// Find the change history of the regulation (`wijzigingen/regeling`).
fn find_change_history<'a, 'input>(doc: &'a Document<'input>) -> Option<Node<'a, 'input>> {
    doc.root_element()
        .children()
        .find(|n| n.has_tag_name("wijzigingen"))?
        .children()
        .find(|n| n.has_tag_name("regeling"))
}

/// Find the publication date of the version in force on `date`.
///
/// The change history lists one `datum` per date on which changes entered into
/// force (`waarde`), with a `details` block per change. The version on `date`
/// was produced by the changes of the latest `datum` on or before `date`. Its
/// publication date is the latest bekendmaking among the original
/// (`type="oorspronkelijk"`) sources of those changes. A `juncto` source is
/// another act read together with the change, often years older or newer, so
/// it does not date the version.
///
/// Dates are compared as `YYYY-MM-DD` strings, which order chronologically.
fn find_version_publication_date(history: Node<'_, '_>, date: &str) -> Option<String> {
    let version = history
        .children()
        .filter(|n| n.has_tag_name("datum"))
        .filter_map(|n| n.attribute("waarde").map(|waarde| (waarde, n)))
        .filter(|(waarde, _)| *waarde <= date)
        .max_by_key(|(waarde, _)| *waarde)?
        .1;

    version
        .children()
        .filter(|n| n.has_tag_name("details"))
        .flat_map(|details| {
            details
                .children()
                .filter(|n| n.has_tag_name("ontstaansbron"))
        })
        .flat_map(|source| source.children().filter(|n| n.has_tag_name("bron")))
        .filter(|bron| bron.attribute("type") == Some("oorspronkelijk"))
        .flat_map(|bron| {
            bron.descendants()
                .filter(|n| n.has_tag_name("publicatiedatum"))
        })
        .filter_map(|n| n.text())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .max()
        .map(str::to_string)
}

/// Find the first publication date anywhere in the document.
fn find_first_publication_date(doc: &Document<'_>) -> Option<String> {
    doc.descendants()
        .find(|n| n.has_tag_name("publicatiedatum"))
        .and_then(|n| n.text())
        .map(|s| s.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_WTI: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<wti-metagegevens bwb-id="BWBR0018451">
  <citeertitel status="officieel">Wet op de zorgtoeslag</citeertitel>
  <citeertitel>Zorgtoeslag</citeertitel>
  <soort-regeling>wet</soort-regeling>
  <publicatiedatum>2005-12-29</publicatiedatum>
</wti-metagegevens>"#;

    #[test]
    fn test_parse_wti_metadata_basic() {
        let doc = Document::parse(SAMPLE_WTI).unwrap();
        let result = parse_wti_metadata(&doc, "2025-01-01");

        assert_eq!(result.metadata.bwb_id, "BWBR0018451");
        assert_eq!(result.metadata.title, "Wet op de zorgtoeslag");
        assert_eq!(result.metadata.regulatory_layer, RegulatoryLayer::Wet);
        assert_eq!(
            result.metadata.publication_date,
            Some("2005-12-29".to_string())
        );
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn test_parse_wti_metadata_fallback_title() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<wti-metagegevens bwb-id="BWBR0000001">
  <citeertitel>Fallback Title</citeertitel>
</wti-metagegevens>"#;

        let doc = Document::parse(xml).unwrap();
        let result = parse_wti_metadata(&doc, "2025-01-01");

        assert_eq!(result.metadata.title, "Fallback Title");
    }

    #[test]
    fn test_parse_wti_metadata_amvb() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<wti-metagegevens bwb-id="BWBR0000001">
  <citeertitel status="officieel">Test AMVB</citeertitel>
  <soort-regeling>amvb</soort-regeling>
</wti-metagegevens>"#;

        let doc = Document::parse(xml).unwrap();
        let result = parse_wti_metadata(&doc, "2025-01-01");

        assert_eq!(result.metadata.regulatory_layer, RegulatoryLayer::Amvb);
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn test_parse_wti_metadata_ministeriele_regeling() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<wti-metagegevens bwb-id="BWBR0000001">
  <citeertitel status="officieel">Test Regeling</citeertitel>
  <soort-regeling>ministeriële regeling</soort-regeling>
</wti-metagegevens>"#;

        let doc = Document::parse(xml).unwrap();
        let result = parse_wti_metadata(&doc, "2025-01-01");

        assert_eq!(
            result.metadata.regulatory_layer,
            RegulatoryLayer::MinisterieleRegeling
        );
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn test_parse_wti_metadata_missing_optional_fields() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<wti-metagegevens bwb-id="BWBR0000001">
</wti-metagegevens>"#;

        let doc = Document::parse(xml).unwrap();
        let result = parse_wti_metadata(&doc, "2025-01-01");

        assert_eq!(result.metadata.bwb_id, "BWBR0000001");
        assert_eq!(result.metadata.title, "");
        assert_eq!(result.metadata.regulatory_layer, RegulatoryLayer::Wet);
        assert_eq!(result.metadata.publication_date, None);
    }

    #[test]
    fn test_parse_wti_metadata_koninklijk_besluit_maps_to_amvb_with_warning() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<wti-metagegevens bwb-id="BWBR0000001">
  <citeertitel status="officieel">Test KB</citeertitel>
  <soort-regeling>koninklijk besluit</soort-regeling>
</wti-metagegevens>"#;

        let doc = Document::parse(xml).unwrap();
        let result = parse_wti_metadata(&doc, "2025-01-01");

        assert_eq!(result.metadata.regulatory_layer, RegulatoryLayer::Amvb);
        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].contains("koninklijk besluit"));
    }

    #[test]
    fn test_parse_wti_metadata_unknown_type_warns() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<wti-metagegevens bwb-id="BWBR0000001">
  <citeertitel status="officieel">Unknown</citeertitel>
  <soort-regeling>something_unknown</soort-regeling>
</wti-metagegevens>"#;

        let doc = Document::parse(xml).unwrap();
        let result = parse_wti_metadata(&doc, "2025-01-01");

        assert_eq!(result.metadata.regulatory_layer, RegulatoryLayer::Wet);
        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].contains("something_unknown"));
    }

    /// A fictional change history: an original enactment, two amendments in
    /// force on the same day (one with an older `juncto` source and one with
    /// a newer one), and an amendment in force later.
    const VERSIONED_WTI: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<wetstechnische-informatie bwb-id="BWBR0000001">
  <algemene-informatie>
    <citeertitel status="officieel">Fictieve wet</citeertitel>
    <soort-regeling>wet</soort-regeling>
  </algemene-informatie>
  <wijzigingen>
    <regeling>
      <datum>
        <details>
          <ontstaansbron>
            <bron type="oorspronkelijk">
              <bekendmaking soort="Stb"><publicatiedatum>2001-01-01</publicatiedatum></bekendmaking>
            </bron>
          </ontstaansbron>
        </details>
      </datum>
      <datum waarde="2030-01-01">
        <details>
          <ontstaansbron>
            <bron type="oorspronkelijk">
              <bekendmaking soort="Stb"><publicatiedatum>2029-11-15</publicatiedatum></bekendmaking>
            </bron>
          </ontstaansbron>
        </details>
      </datum>
      <datum waarde="2020-01-01">
        <details>
          <ontstaansbron>
            <bron type="oorspronkelijk">
              <bekendmaking soort="Stb"><publicatiedatum>2019-12-20</publicatiedatum></bekendmaking>
            </bron>
            <bron type="juncto">
              <bekendmaking soort="Stb"><publicatiedatum>2019-12-30</publicatiedatum></bekendmaking>
            </bron>
          </ontstaansbron>
          <inwerkingtreding>
            <bron type="oorspronkelijk">
              <bekendmaking soort="Stb"><publicatiedatum>2019-12-31</publicatiedatum></bekendmaking>
            </bron>
          </inwerkingtreding>
        </details>
        <details>
          <ontstaansbron>
            <bron type="oorspronkelijk">
              <bekendmaking soort="Stcrt"><publicatiedatum>2019-12-27</publicatiedatum></bekendmaking>
            </bron>
          </ontstaansbron>
        </details>
      </datum>
      <datum waarde="2010-07-01">
        <details>
          <ontstaansbron>
            <bron type="oorspronkelijk">
              <bekendmaking soort="Stb"><publicatiedatum>2010-03-17</publicatiedatum></bekendmaking>
            </bron>
          </ontstaansbron>
        </details>
      </datum>
    </regeling>
  </wijzigingen>
</wetstechnische-informatie>"#;

    fn publication_date_on(date: &str) -> Option<String> {
        let doc = Document::parse(VERSIONED_WTI).unwrap();
        parse_wti_metadata(&doc, date).metadata.publication_date
    }

    #[test]
    fn publication_date_is_latest_original_bekendmaking_in_force_on_version_date() {
        // Of the two amendments in force on 2020-01-01, the later one was
        // published on 2019-12-27; the juncto source (2019-12-30) and the
        // inwerkingtreding decree (2019-12-31) do not count.
        assert_eq!(
            publication_date_on("2020-01-01").as_deref(),
            Some("2019-12-27")
        );
    }

    #[test]
    fn publication_date_between_change_dates_follows_previous_change() {
        assert_eq!(
            publication_date_on("2025-06-15").as_deref(),
            Some("2019-12-27")
        );
        assert_eq!(
            publication_date_on("2019-12-31").as_deref(),
            Some("2010-03-17")
        );
    }

    #[test]
    fn publication_date_ignores_changes_in_force_after_version_date() {
        assert_eq!(
            publication_date_on("2030-01-01").as_deref(),
            Some("2029-11-15")
        );
        assert_eq!(
            publication_date_on("2029-12-31").as_deref(),
            Some("2019-12-27")
        );
    }

    #[test]
    fn publication_date_before_first_change_is_absent() {
        assert_eq!(publication_date_on("2010-06-30"), None);
    }
}
