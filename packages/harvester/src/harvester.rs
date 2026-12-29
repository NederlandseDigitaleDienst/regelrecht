//! Main harvester service that ties all components together.

use roxmltree::{Document, Node};

use regelrecht_shared::dates::today_str;
use reqwest::Client;

use crate::annex::AnnexHarvest;
use crate::config::{DEFAULT_MAX_RESPONSE_SIZE, validate_bwb_id, validate_date, wetten_url};
use crate::content::download_content_xml;
use crate::error::Result;
use crate::manifest::{Consolidation, download_manifest, resolve_consolidation, resolve_valid_to};
use crate::splitting::{
    ArticleComponent, LeafSplitStrategy, SplitContext, SplitEngine, create_dutch_law_hierarchy,
};
use crate::types::{Article, Law, Preamble};
use crate::wti::{WtiParseResult, download_wti};
use crate::xml::{article_number, find_bijlage_context, find_children, get_tag_name};
use crate::yaml::normalize_text;

/// Download and parse a Dutch law.
///
/// # Arguments
/// * `client` - HTTP client to use
/// * `bwb_id` - The BWB identifier (e.g., "BWBR0018451")
/// * `date` - The date the law should be in force on, in YYYY-MM-DD format
///
/// # Returns
/// A `Law` object containing metadata, articles, and any warnings encountered during parsing.
/// `metadata.effective_date` is the start date of the version that was in force on `date`.
pub async fn download_law(client: &Client, bwb_id: &str, date: &str) -> Result<Law> {
    download_law_with_max_size(
        client,
        bwb_id,
        date,
        DEFAULT_MAX_RESPONSE_SIZE / (1024 * 1024),
    )
    .await
}

/// Download and parse a Dutch law with configurable max response size.
///
/// # Arguments
/// * `client` - HTTP client to use
/// * `bwb_id` - The BWB identifier (e.g., "BWBR0018451")
/// * `date` - The date the law should be in force on, in YYYY-MM-DD format
/// * `max_size_mb` - Maximum response size in megabytes
///
/// # Returns
/// A `Law` object containing metadata, articles, and any warnings encountered during parsing.
/// `metadata.effective_date` is the start date of the version that was in force on `date`,
/// and `metadata.valid_to` its end date when the law ended with it.
pub async fn download_law_with_max_size(
    client: &Client,
    bwb_id: &str,
    date: &str,
    max_size_mb: u64,
) -> Result<Law> {
    // Validate inputs
    validate_bwb_id(bwb_id)?;
    validate_date(date)?;

    let max_size_bytes = max_size_mb * 1024 * 1024;

    let today = today_str();
    let manifest = download_manifest(client, bwb_id, &today).await?;
    let consolidation = resolve_consolidation(&manifest, date, &today)?;
    validate_date(&consolidation.datum_inwerkingtreding)?;
    tracing::info!(bwb_id, date, label = %consolidation.label, "resolved consolidated text");

    let wti_result = download_wti(client, bwb_id).await?;
    let content_xml =
        download_content_xml(client, bwb_id, &consolidation.label, max_size_bytes).await?;

    let valid_to = resolve_valid_to(&manifest, consolidation, &today);
    parse_version(wti_result, &content_xml, bwb_id, consolidation, valid_to)
}

/// [`parse_law`] for one version, with its start and end date in the metadata.
fn parse_version(
    wti_result: WtiParseResult,
    content_xml: &str,
    bwb_id: &str,
    consolidation: &Consolidation,
    valid_to: Option<String>,
) -> Result<Law> {
    let version_date = &consolidation.datum_inwerkingtreding;
    let mut law = parse_law(wti_result, content_xml, bwb_id, version_date)?;
    law.metadata.effective_date = Some(version_date.clone());
    law.metadata.valid_to = valid_to;
    Ok(law)
}

/// Build a `Law` from parsed WTI metadata and downloaded content XML.
///
/// This is the offline half of [`download_law_with_max_size`]: everything after
/// the downloads. It is public so the pipeline can be tested on fixture files.
///
/// Callers must pass a `bwb_id` and `date` that already passed
/// [`validate_bwb_id`] and [`validate_date`]; both feed the generated article
/// URLs. `bwb_id` should be the id the WTI was fetched for, which normally
/// equals `wti_result.metadata.bwb_id`; this function does not check that.
///
/// # Errors
/// Returns an error if the content XML cannot be parsed.
pub fn parse_law(
    wti_result: WtiParseResult,
    content_xml: &str,
    bwb_id: &str,
    date: &str,
) -> Result<Law> {
    // Parse articles from content
    let parsed = parse_articles(content_xml, bwb_id, date)?;

    // Combine warnings from WTI parsing and content parsing
    let mut warnings = wti_result.warnings;
    warnings.extend(parsed.warnings);

    Ok(Law {
        metadata: wti_result.metadata,
        preamble: parsed.preamble,
        articles: parsed.articles,
        warnings,
    })
}

/// Parsed content from XML.
struct ParsedContent {
    preamble: Option<Preamble>,
    articles: Vec<Article>,
    warnings: Vec<String>,
}

/// Parse articles from content XML.
///
/// Returns parsed content including optional preamble, articles, annexes, and warnings.
fn parse_articles(xml: &str, bwb_id: &str, date: &str) -> Result<ParsedContent> {
    let doc = Document::parse(xml)?;
    let mut articles: Vec<Article> = Vec::new();
    let mut all_warnings: Vec<String> = Vec::new();

    // Extract aanhef (preamble)
    let preamble = extract_aanhef(&doc, bwb_id, date);

    // Create split engine. Article-level granularity is the harvester default:
    // one entry per artikel with leden/onderdelen folded inline (enumerators kept).
    // Finer splitting stays an explicit author choice made later in the editor.
    let hierarchy = create_dutch_law_hierarchy();
    let engine = SplitEngine::new(hierarchy, LeafSplitStrategy).with_article_level(true);

    let mut harvest = |artikel: Node<'_, '_>| -> Vec<Article> {
        let mut found = Vec::new();
        for component in split_article(&engine, artikel, bwb_id, date) {
            for warning in &component.warnings {
                all_warnings.push(format!("Article {}: {}", component.to_number(), warning));
            }
            found.push(component.to_article());
        }
        found
    };

    // The articles first, then the annexes in document order.
    let mut annexes: Vec<(Node<'_, '_>, Vec<Article>)> = elements(&doc, "bijlage")
        .map(|annex| (annex, Vec::new()))
        .collect();
    for artikel in elements(&doc, "artikel") {
        let annex = artikel
            .ancestors()
            .find(|node| get_tag_name(*node) == "bijlage");
        let target = annex.and_then(|annex| annexes.iter_mut().find(|(node, _)| *node == annex));
        match target {
            Some((_, annex_articles)) => annex_articles.extend(harvest(artikel)),
            None => articles.extend(harvest(artikel)),
        }
    }
    let taken = articles.iter().chain(annexes.iter().flat_map(|(_, a)| a));
    let mut annex_harvest = AnnexHarvest::new(bwb_id, date, taken);
    for (annex, annex_articles) in annexes {
        articles.extend(annex_harvest.entries(annex));
        articles.extend(annex_articles);
    }
    all_warnings.append(&mut annex_harvest.warnings);

    Ok(ParsedContent {
        preamble,
        articles,
        warnings: all_warnings,
    })
}

fn elements<'a, 'input>(
    doc: &'a Document<'input>,
    tag: &'static str,
) -> impl Iterator<Item = Node<'a, 'input>> {
    doc.descendants()
        .filter(move |node| node.is_element() && get_tag_name(*node) == tag)
}

/// The text a harvest gives one `<artikel>`, tables included.
///
/// For a check of a harvested file against its source. Empty for an article
/// without a number, which is not harvested.
#[must_use]
pub fn article_text(artikel: Node<'_, '_>) -> String {
    let engine =
        SplitEngine::new(create_dutch_law_hierarchy(), LeafSplitStrategy).with_article_level(true);
    let texts: Vec<String> = split_article(&engine, artikel, "", "")
        .iter()
        .map(|component| normalize_text(&component.to_article().text))
        .collect();
    texts.join("\n\n")
}

/// Split one `<artikel>` into components. An article without a number yields none.
fn split_article(
    engine: &SplitEngine<LeafSplitStrategy>,
    artikel: Node<'_, '_>,
    bwb_id: &str,
    date: &str,
) -> Vec<ArticleComponent> {
    let Some(artikel_nr) = article_number(artikel) else {
        return Vec::new();
    };

    let artikel_nr_url = artikel_nr.replace(' ', "_");
    let base_url = wetten_url(bwb_id, Some(date), Some(&artikel_nr_url), None, None, None);
    let mut context = SplitContext::new(bwb_id, date, base_url);
    if let Some(ctx) = find_bijlage_context(artikel) {
        context = context.with_bijlage_prefix(format!("B{}", ctx.number));
    }
    engine.split(artikel, context)
}

/// Extract the aanhef (preamble) as a separate Preamble object.
fn extract_aanhef(doc: &Document<'_>, bwb_id: &str, date: &str) -> Option<Preamble> {
    let aanhef = doc
        .descendants()
        .find(|n| n.is_element() && get_tag_name(*n) == "aanhef")?;

    let mut parts: Vec<String> = Vec::new();

    // Extract <wij> element
    if let Some(wij) = find_children(aanhef, "wij").next()
        && let Some(text) = wij.text()
    {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            parts.push(trimmed.to_string());
        }
    }

    // Extract <considerans> elements
    if let Some(considerans) = find_children(aanhef, "considerans").next() {
        for al in considerans
            .descendants()
            .filter(|n| n.is_element() && get_tag_name(*n) == "considerans.al")
        {
            let text = extract_simple_text(al);
            if !text.is_empty() {
                parts.push(text);
            }
        }
    }

    // Extract <afkondiging> element
    if let Some(afkondiging) = find_children(aanhef, "afkondiging").next() {
        for al in find_children(afkondiging, "al") {
            let text = extract_simple_text(al);
            if !text.is_empty() {
                parts.push(text);
            }
        }
    }

    if parts.is_empty() {
        return None;
    }

    let text = parts.join("\n\n");
    let url = wetten_url(bwb_id, Some(date), Some("Aanhef"), None, None, None);

    Some(Preamble { text, url })
}

/// Simple text extraction from a node.
fn extract_simple_text(node: roxmltree::Node<'_, '_>) -> String {
    let mut text = String::new();

    if let Some(t) = node.text() {
        text.push_str(t);
    }

    for child in node.children() {
        if child.is_element() {
            text.push_str(&extract_simple_text(child));
        }
        if let Some(tail) = child.tail() {
            text.push_str(tail);
        }
    }

    text.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_simple_text() {
        let xml = "<al>Hello <nadruk>world</nadruk>!</al>";
        let doc = Document::parse(xml).unwrap();
        let text = extract_simple_text(doc.root_element());
        assert_eq!(text, "Hello world!");
    }

    #[test]
    fn parse_version_dates_the_law_by_its_version() {
        let wti = Document::parse(
            r#"<wti-metagegevens bwb-id="BWBR0000001"><citeertitel status="officieel">Testregeling</citeertitel></wti-metagegevens>"#,
        )
        .unwrap();
        let consolidation = Consolidation {
            label: "2026-01-01_1".to_string(),
            datum_inwerkingtreding: "2026-01-01".to_string(),
            einddatum: "2026-06-30".to_string(),
            visible_from: String::new(),
            visible_until: "9999-12-31".to_string(),
            deleted: false,
        };
        let content = "<wet><artikel><kop><nr>1</nr></kop><al>Tekst.</al></artikel></wet>";

        let law = parse_version(
            crate::wti::parse_wti_metadata(&wti),
            content,
            "BWBR0000001",
            &consolidation,
            Some("2026-06-30".to_string()),
        )
        .unwrap();

        assert_eq!(law.metadata.effective_date.as_deref(), Some("2026-01-01"));
        assert_eq!(law.metadata.valid_to.as_deref(), Some("2026-06-30"));
        assert!(law.articles[0].url.contains("/2026-01-01"));
    }
}
