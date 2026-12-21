//! Content (consolidated legal text) file downloading.
//!
//! Content files contain the actual legal text of Dutch laws in XML format.

use reqwest::Client;

use crate::config::content_url;
use crate::error::{HarvesterError, Result};
use crate::http::{bytes_to_string, download_bytes};

/// Download the content XML of one consolidated text of a law.
///
/// # Arguments
/// * `client` - HTTP client to use
/// * `bwb_id` - The BWB identifier (e.g., "BWBR0018451")
/// * `label` - The label of the text in the manifest (e.g., "2025-01-01_0")
/// * `max_size` - Maximum response size in bytes
///
/// # Returns
/// Raw XML content as a string
///
/// # Errors
/// Returns an error if the download fails or the response exceeds `max_size`.
pub async fn download_content_xml(
    client: &Client,
    bwb_id: &str,
    label: &str,
    max_size: u64,
) -> Result<String> {
    let url = content_url(bwb_id, label);
    let bytes = download_bytes(client, &url, max_size).await.map_err(|e| {
        if let HarvesterError::Http(source) = e {
            HarvesterError::ContentDownload {
                bwb_id: bwb_id.to_string(),
                label: label.to_string(),
                source,
            }
        } else {
            e
        }
    })?;

    Ok(bytes_to_string(bytes, &format!("content XML for {bwb_id}")))
}

#[cfg(test)]
mod tests {
    // Integration tests would require mock server or real network access
    // See tests/integration/ for those
}
