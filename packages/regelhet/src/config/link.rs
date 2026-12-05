//! The settings of a link with the servers of other cells: which peers this
//! server exchanges records with, and how it reaches each.

use std::path::PathBuf;

use crate::surface::Surface;

use super::{ConfigError, KeySource, Mode};

/// The server of another cell of the case, as `REGELHET_LINK_PEERS` names
/// it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeerSetting {
    /// The cell that server works for.
    #[serde(rename = "cel")]
    pub cell: String,
    /// Where it is reached, without a trailing slash: its own address, or
    /// with `grant_hash` the address of this server's FSC outway.
    pub url: String,
    /// The hash of the FSC grant that lets this server call the peer's
    /// service. With it, every request to the peer goes to the outway at
    /// `url` under the header `Fsc-Grant-Hash`, and the outway reaches the
    /// peer's inway over the mutual TLS of the FSC group; none calls the
    /// peer directly.
    #[serde(default, rename = "grantHash")]
    pub grant_hash: Option<String>,
    /// Where a person opens the peer's own screens, for a link in the admin
    /// panel. None takes `url` when that is the peer's own address, and
    /// knows none behind an outway.
    #[serde(default, rename = "voorkant")]
    pub front: Option<String>,
    /// Its public key, a JWK as JSON text; none reads it from the server
    /// itself, in test mode only.
    #[serde(default, rename = "sleutel", deserialize_with = "jwk_text")]
    pub key: Option<String>,
}

impl PeerSetting {
    /// Where a person opens the peer's own screens: what the configuration
    /// names, or else the peer's own address. An outway is no such address.
    pub fn front(&self) -> Option<String> {
        match (&self.front, &self.grant_hash) {
            (Some(front), _) => Some(front.clone()),
            (None, None) => Some(self.url.clone()),
            (None, Some(_)) => None,
        }
    }
}

/// A JWK in the configuration, kept as text until the link opens.
fn jwk_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let value: Option<serde_json::Value> = serde::Deserialize::deserialize(d)?;
    Ok(value.map(|v| v.to_string()))
}

/// The link with the servers of other cells of the case
/// ([`crate::link`]).
#[derive(Clone, Default)]
pub struct LinkSettings {
    /// The external party this server works for, when it is not the
    /// executor's own server.
    pub party: Option<String>,
    pub peers: Vec<PeerSetting>,
    /// This server's private ES256 key; none makes one at every start, in
    /// test mode only.
    pub key: Option<KeySource>,
}

impl std::fmt::Debug for LinkSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never the key.
        f.debug_struct("LinkSettings")
            .field("party", &self.party)
            .field("peers", &self.peers)
            .field("key", &self.key.is_some())
            .finish()
    }
}

/// The link the environment `set` configures for `mode` on `surface`.
pub(super) fn link_settings(
    mode: Mode,
    surface: Surface,
    set: &impl Fn(&str) -> Option<String>,
) -> Result<LinkSettings, ConfigError> {
    let party = set("REGELHET_LINK_PARTY").map(|p| p.trim().to_string());
    if party.is_some() && surface != Surface::Backoffice {
        return Err(ConfigError::LinkPartyNeedsBackoffice);
    }
    let mut peers: Vec<PeerSetting> = match set("REGELHET_LINK_PEERS") {
        Some(text) => {
            serde_json::from_str(&text).map_err(|e| ConfigError::BadLinkPeers(e.to_string()))?
        }
        None => Vec::new(),
    };
    for peer in &mut peers {
        peer.url = peer.url.trim().trim_end_matches('/').to_string();
        peer.front = peer.front.take().map(|f| f.trim().to_string());
        for address in std::iter::once(&peer.url).chain(&peer.front) {
            if !(address.starts_with("https://") || address.starts_with("http://")) {
                return Err(ConfigError::BadLinkPeers(format!(
                    "`{address}` is no http(s) address"
                )));
            }
        }
    }
    for peer in &mut peers {
        peer.grant_hash = peer.grant_hash.take().map(|h| h.trim().to_string());
        // It travels as a header value.
        if let Some(hash) = &peer.grant_hash
            && (hash.is_empty() || !hash.bytes().all(|b| b.is_ascii_graphic()))
        {
            return Err(ConfigError::BadLinkPeers(format!(
                "the `grantHash` of '{}' is empty or holds a space or a character outside ASCII",
                peer.cell
            )));
        }
    }
    let mut cells: Vec<&str> = peers.iter().map(|p| p.cell.as_str()).collect();
    cells.sort_unstable();
    if let Some(twice) = cells.windows(2).find(|w| w[0] == w[1]) {
        return Err(ConfigError::BadLinkPeers(format!(
            "'{}' is named twice",
            twice[0]
        )));
    }
    let key = match (set("REGELHET_LINK_KEY"), set("REGELHET_LINK_KEY_FILE")) {
        (Some(pem), None) => Some(KeySource::Pem(pem)),
        (None, Some(path)) => Some(KeySource::File(PathBuf::from(path.trim()))),
        (Some(_), Some(_)) => return Err(ConfigError::LinkTwoKeys),
        (None, None) => None,
    };
    if mode == Mode::Stable && !peers.is_empty() {
        if key.is_none() {
            return Err(ConfigError::StableLinkNeedsKeys(
                "this server has no key".into(),
            ));
        }
        if let Some(peer) = peers
            .iter()
            // Through an outway the address is one inside the cluster, and
            // the TLS is between the outway and the peer's inway.
            .find(|p| p.key.is_none() || !(p.url.starts_with("https://") || p.grant_hash.is_some()))
        {
            return Err(ConfigError::StableLinkNeedsKeys(format!(
                "the peer '{}'",
                peer.cell
            )));
        }
    }
    Ok(LinkSettings { party, peers, key })
}
