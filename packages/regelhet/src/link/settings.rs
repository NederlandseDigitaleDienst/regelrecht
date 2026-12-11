//! The settings of the link with the servers of other cells, from the
//! environment ([`crate::config`]):
//!
//! - `REGELHET_KOPPELING_PEERS`: a JSON list, per peer its cell (`cel`), its
//!   address (`url`), and optionally its public key as a JWK (`sleutel`),
//!   the hash of an FSC grant (`grantHash`) and the address of its screens
//!   (`voorkant`), which the admin panel links to.
//! - `REGELHET_KOPPELING_SLEUTEL`, or `REGELHET_KOPPELING_SLEUTEL_FILE`: this
//!   server's private ES256 key, PKCS#8 PEM. Without one the server makes a
//!   key at every start, which is fine in test mode, the only mode this
//!   build has.

use std::path::PathBuf;

/// The server of another cell of the case, as `REGELHET_KOPPELING_PEERS`
/// names it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeerSetting {
    /// The cell that server works for.
    #[serde(rename = "cel")]
    pub cell: String,
    /// Where it is reached, without a trailing slash: its own address, or
    /// with `grant_hash` the address of this server's FSC outway.
    pub url: String,
    /// The hash of the FSC grant that lets this server call the peer. With
    /// it, every request to the peer goes to the outway at `url` under the
    /// header `Fsc-Grant-Hash`.
    #[serde(default, rename = "grantHash")]
    pub grant_hash: Option<String>,
    /// Its public key, a JWK, kept as JSON text until the link opens; none
    /// reads it from the peer itself (`GET /koppeling/v1/sleutel`).
    #[serde(default, rename = "sleutel", deserialize_with = "jwk_text")]
    pub key: Option<String>,
    /// Where the employees of that cell work, its screens: the admin panel
    /// of this server links there for the cell, which it enters nothing
    /// for.
    #[serde(default, rename = "voorkant")]
    pub screens: Option<String>,
}

/// A JWK in the configuration, kept as text until the link opens.
fn jwk_text<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<String>, D::Error> {
    let value: Option<serde_json::Value> = serde::Deserialize::deserialize(d)?;
    Ok(value.map(|v| v.to_string()))
}

/// Where this server's private key comes from.
#[derive(Clone, PartialEq, Eq)]
pub enum KeySource {
    Pem(String),
    File(PathBuf),
}

impl std::fmt::Debug for KeySource {
    // Never the key itself.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pem(_) => f.write_str("Pem(<redacted>)"),
            Self::File(path) => write!(f, "File({})", path.display()),
        }
    }
}

/// The link with the servers of other cells of the case ([`crate::link`]).
/// Without peers there is no link, and the server runs every cell of the
/// case itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkSettings {
    pub peers: Vec<PeerSetting>,
    /// This server's private ES256 key; none makes one at every start.
    pub key: Option<KeySource>,
}

/// Why the environment gives no link.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkSettingsError {
    #[error("REGELHET_KOPPELING_PEERS: {0}")]
    Peers(String),
    #[error("REGELHET_KOPPELING_SLEUTEL and REGELHET_KOPPELING_SLEUTEL_FILE are both set")]
    TwoKeys,
}

impl LinkSettings {
    /// The link the environment `set` configures; `set` gives a variable
    /// that is set and not empty.
    ///
    /// # Errors
    ///
    /// When the peers do not read as a list of peers, name a cell twice, or
    /// give an address that is no http(s) address or a grant hash that does
    /// not fit in a header; and when both forms of the key are set.
    pub fn from_env(set: &impl Fn(&str) -> Option<String>) -> Result<Self, LinkSettingsError> {
        let mut peers: Vec<PeerSetting> = match set("REGELHET_KOPPELING_PEERS") {
            Some(text) => {
                serde_json::from_str(&text).map_err(|e| LinkSettingsError::Peers(e.to_string()))?
            }
            None => Vec::new(),
        };
        for peer in &mut peers {
            peer.cell = peer.cell.trim().to_string();
            peer.url = peer.url.trim().trim_end_matches('/').to_string();
            if !(peer.url.starts_with("https://") || peer.url.starts_with("http://")) {
                return Err(LinkSettingsError::Peers(format!(
                    "`{}` is no http(s) address",
                    peer.url
                )));
            }
            peer.screens = peer.screens.take().map(|v| v.trim().to_string());
            if let Some(screens) = &peer.screens
                && !(screens.starts_with("https://") || screens.starts_with("http://"))
            {
                return Err(LinkSettingsError::Peers(format!(
                    "the `voorkant` of '{}', `{screens}`, is no http(s) address",
                    peer.cell
                )));
            }
            peer.grant_hash = peer.grant_hash.take().map(|h| h.trim().to_string());
            // It travels as a header value.
            if let Some(hash) = &peer.grant_hash
                && (hash.is_empty() || !hash.bytes().all(|b| b.is_ascii_graphic()))
            {
                return Err(LinkSettingsError::Peers(format!(
                    "the `grantHash` of '{}' is empty or holds a space or a character outside ASCII",
                    peer.cell
                )));
            }
        }
        let mut cells: Vec<&str> = peers.iter().map(|p| p.cell.as_str()).collect();
        cells.sort_unstable();
        if let Some(twice) = cells.windows(2).find(|w| w[0] == w[1]) {
            return Err(LinkSettingsError::Peers(format!(
                "'{}' is named twice",
                twice[0]
            )));
        }
        let key = match (
            set("REGELHET_KOPPELING_SLEUTEL"),
            set("REGELHET_KOPPELING_SLEUTEL_FILE"),
        ) {
            (Some(pem), None) => Some(KeySource::Pem(pem)),
            (None, Some(path)) => Some(KeySource::File(PathBuf::from(path.trim()))),
            (Some(_), Some(_)) => return Err(LinkSettingsError::TwoKeys),
            (None, None) => None,
        };
        Ok(Self { peers, key })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn settings(pairs: &[(&str, &str)]) -> Result<LinkSettings, LinkSettingsError> {
        let pairs: Vec<(String, String)> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect();
        LinkSettings::from_env(&|k: &str| {
            pairs.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone())
        })
    }

    #[test]
    fn without_peers_there_is_no_link() {
        assert_eq!(settings(&[]).unwrap(), LinkSettings::default());
    }

    #[test]
    fn a_peer_is_a_cell_an_address_and_maybe_a_key() {
        let s = settings(&[(
            "REGELHET_KOPPELING_PEERS",
            r#"[{"cel": "keuringsdienst", "url": "http://127.0.0.1:7101/",
                 "sleutel": {"kty": "EC", "crv": "P-256", "x": "a", "y": "b"}}]"#,
        )])
        .unwrap();
        assert_eq!(s.peers[0].cell, "keuringsdienst");
        assert_eq!(s.peers[0].url, "http://127.0.0.1:7101");
        assert!(s.peers[0].key.as_deref().unwrap().contains("P-256"));
    }

    #[test]
    fn a_peer_named_twice_or_without_an_http_address_is_refused() {
        let twice = r#"[{"cel": "a", "url": "http://x"}, {"cel": "a", "url": "http://y"}]"#;
        assert!(settings(&[("REGELHET_KOPPELING_PEERS", twice)]).is_err());
        let ftp = r#"[{"cel": "a", "url": "ftp://x"}]"#;
        assert!(settings(&[("REGELHET_KOPPELING_PEERS", ftp)]).is_err());
        let unknown = r#"[{"cel": "a", "url": "http://x", "partijen": "http://y"}]"#;
        assert!(settings(&[("REGELHET_KOPPELING_PEERS", unknown)]).is_err());
        let screens = r#"[{"cel": "a", "url": "http://x", "voorkant": "javascript:alert(1)"}]"#;
        assert!(settings(&[("REGELHET_KOPPELING_PEERS", screens)]).is_err());
        let screens =
            r#"[{"cel": "a", "url": "http://x", "voorkant": " https://a.example.invalid/ "}]"#;
        let s = settings(&[("REGELHET_KOPPELING_PEERS", screens)]).unwrap();
        assert_eq!(
            s.peers[0].screens.as_deref(),
            Some("https://a.example.invalid/")
        );
    }

    #[test]
    fn the_key_is_given_once_and_never_shown() {
        assert_eq!(
            settings(&[
                ("REGELHET_KOPPELING_SLEUTEL", "pem"),
                ("REGELHET_KOPPELING_SLEUTEL_FILE", "/k.pem"),
            ])
            .unwrap_err(),
            LinkSettingsError::TwoKeys
        );
        let s = settings(&[("REGELHET_KOPPELING_SLEUTEL", "geheim")]).unwrap();
        assert!(!format!("{s:?}").contains("geheim"));
    }
}
