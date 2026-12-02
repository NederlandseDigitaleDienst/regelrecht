//! The settings of the FSC voor Burgers channel: whether it is on, where its
//! keys come from, and which origins of browser apps may call it.

use std::path::PathBuf;

use super::{ConfigError, DEFAULT_SUBJECT_CLAIM, Mode};

/// Whether and how the FSC voor Burgers channel is open.
#[derive(Clone, Default)]
pub enum Fsc4bChoice {
    /// Not configured: no route of the channel exists.
    #[default]
    Off,
    /// On the Stelseldocument and keys of the deployment.
    On(Fsc4bSettings),
    /// On a demo Stelsel made at start, with a test Activatiedienst; test
    /// mode only.
    Demo {
        /// Where apps reach the server, for the discovery configuration.
        public_url: String,
    },
}

impl std::fmt::Debug for Fsc4bChoice {
    // The settings hold the organization's private key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Off => f.write_str("Off"),
            Self::On(s) => f
                .debug_struct("On")
                .field("oin", &s.oin)
                .field("scope", &s.scope)
                .field("public_url", &s.public_url)
                .finish_non_exhaustive(),
            Self::Demo { public_url } => f
                .debug_struct("Demo")
                .field("public_url", public_url)
                .finish(),
        }
    }
}

/// The origins of the web apps that may call the FSC voor Burgers channel
/// from a browser (`REGELHET_FSC4B_ORIGINS`): each a scheme, a host and
/// perhaps a port, with no path. Empty sends no CORS headers.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Fsc4bOrigins(Vec<String>);

impl Fsc4bOrigins {
    /// The origins in `list`, comma-separated.
    ///
    /// # Errors
    ///
    /// [`ConfigError::BadFsc4bOrigin`] for an entry that is no
    /// `http(s)://host[:port]`, such as one with a path or a trailing slash,
    /// or `*`: a browser compares the origin exactly, and the channel names
    /// the apps it answers.
    pub fn parse(list: &str) -> Result<Self, ConfigError> {
        let mut origins = Vec::new();
        for origin in list.split(',').map(str::trim).filter(|o| !o.is_empty()) {
            let authority = origin
                .strip_prefix("https://")
                .or_else(|| origin.strip_prefix("http://"));
            if !authority.is_some_and(valid_authority) {
                return Err(ConfigError::BadFsc4bOrigin(origin.to_string()));
            }
            origins.push(origin.to_string());
        }
        Ok(Self(origins))
    }

    /// Whether every origin is `https`, or one on this machine
    /// (`localhost`, `127.0.0.1`), as stable mode asks.
    pub(super) fn all_https(&self) -> bool {
        self.0.iter().all(|o| {
            o.starts_with("https://")
                || ["http://localhost", "http://127.0.0.1"]
                    .iter()
                    .any(|local| o == local || o.starts_with(&format!("{local}:")))
        })
    }

    /// The origins, as a browser sends them in `Origin`.
    pub fn as_slice(&self) -> &[String] {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Whether `authority` is a host with perhaps a port, as a browser writes
/// it in `Origin`: a lowercase name or IPv4 address, or an IPv6 address in
/// brackets, then `:` and the digits of the port if any.
fn valid_authority(authority: &str) -> bool {
    let (host, port) = match authority.rsplit_once(':') {
        Some((host, port))
            if !host.ends_with(':') && (!host.contains(':') || host.ends_with(']')) =>
        {
            (host, Some(port))
        }
        _ => (authority, None),
    };
    let host_ok = if let Some(ip6) = host.strip_prefix('[').and_then(|h| h.strip_suffix(']')) {
        !ip6.is_empty() && ip6.bytes().all(|b| b.is_ascii_hexdigit() || b == b':')
    } else {
        !host.is_empty()
            && host
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-')
    };
    let port_ok =
        port.is_none_or(|p| (1..=5).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()));
    host_ok && port_ok
}

/// Where the private key of the organization comes from.
#[derive(Clone)]
pub enum KeySource {
    /// The PEM itself, from the environment.
    Pem(String),
    /// A file holding the PEM, such as a mounted secret.
    File(PathBuf),
}

/// The configuration of the FSC voor Burgers channel on a real Stelsel.
#[derive(Clone)]
pub struct Fsc4bSettings {
    pub oin: String,
    pub scope: String,
    pub key: KeySource,
    pub stelseldocument: PathBuf,
    /// The Stelselbeheerder's public key, a JWK as JSON text.
    pub stelselbeheerder_key: String,
    pub public_url: String,
}

/// The variables of the FSC voor Burgers channel on a real Stelsel; the key
/// comes from one of `REGELHET_FSC4B_KEY` and `REGELHET_FSC4B_KEY_FILE`.
const FSC4B_VARIABLES: [&str; 6] = [
    "REGELHET_FSC4B_OIN",
    "REGELHET_FSC4B_SCOPE",
    "REGELHET_FSC4B_KEY",
    "REGELHET_FSC4B_KEY_FILE",
    "REGELHET_FSC4B_STELSELDOCUMENT_FILE",
    "REGELHET_FSC4B_STELSELBEHEERDER_KEY",
];

/// The FSC voor Burgers channel the environment `set` configures for
/// `mode`.
pub(super) fn fsc4b_choice(
    mode: Mode,
    subject_claim: &str,
    port: u16,
    set: &impl Fn(&str) -> Option<String>,
) -> Result<Fsc4bChoice, ConfigError> {
    let demo = match set("REGELHET_FSC4B_DEMO").as_deref().map(str::trim) {
        None | Some("false") => false,
        Some("true") => true,
        Some(other) => return Err(ConfigError::BadFsc4bDemo(other.to_string())),
    };
    let given = FSC4B_VARIABLES.into_iter().find(|n| set(n).is_some());
    if demo {
        if mode == Mode::Stable {
            return Err(ConfigError::StableFsc4bDemo);
        }
        if let Some(name) = given {
            return Err(ConfigError::Fsc4bDemoAndSettings(name));
        }
    }
    let Some(first) = given.filter(|_| !demo) else {
        if !demo {
            return Ok(Fsc4bChoice::Off);
        }
        check_bsn_claim(subject_claim)?;
        let public_url = public_url(set)?.unwrap_or_else(|| format!("http://localhost:{port}"));
        return Ok(Fsc4bChoice::Demo { public_url });
    };
    check_bsn_claim(subject_claim)?;
    let need = |name: &'static str| set(name).ok_or(ConfigError::PartialFsc4b(first, name));
    let key = match (set("REGELHET_FSC4B_KEY"), set("REGELHET_FSC4B_KEY_FILE")) {
        (Some(pem), None) => KeySource::Pem(pem),
        (None, Some(path)) => KeySource::File(PathBuf::from(path.trim())),
        (Some(_), Some(_)) => return Err(ConfigError::Fsc4bTwoKeys),
        (None, None) => return Err(ConfigError::PartialFsc4b(first, "REGELHET_FSC4B_KEY")),
    };
    let settings = Fsc4bSettings {
        oin: need("REGELHET_FSC4B_OIN")?.trim().to_string(),
        scope: need("REGELHET_FSC4B_SCOPE")?.trim().to_string(),
        key,
        stelseldocument: PathBuf::from(need("REGELHET_FSC4B_STELSELDOCUMENT_FILE")?.trim()),
        stelselbeheerder_key: need("REGELHET_FSC4B_STELSELBEHEERDER_KEY")?,
        public_url: public_url(set)?.ok_or(ConfigError::Fsc4bNeedsPublicUrl)?,
    };
    if mode == Mode::Stable && !settings.public_url.starts_with("https://") {
        return Err(ConfigError::StableFsc4bNeedsHttps(settings.public_url));
    }
    Ok(Fsc4bChoice::On(settings))
}

/// The channel reads the citizen's identity from the `bsn` of a credential,
/// which fills the same claim as the login does.
fn check_bsn_claim(subject_claim: &str) -> Result<(), ConfigError> {
    if subject_claim == DEFAULT_SUBJECT_CLAIM {
        Ok(())
    } else {
        Err(ConfigError::Fsc4bNeedsBsn(subject_claim.to_string()))
    }
}

/// `REGELHET_FSC4B_PUBLIC_URL`, or else `BASE_URL`, without a trailing
/// slash; it must be an `http(s)` URL.
fn public_url(set: &impl Fn(&str) -> Option<String>) -> Result<Option<String>, ConfigError> {
    let Some(url) = set("REGELHET_FSC4B_PUBLIC_URL").or_else(|| set("BASE_URL")) else {
        return Ok(None);
    };
    let url = url.trim().trim_end_matches('/').to_string();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err(ConfigError::BadFsc4bPublicUrl(url));
    }
    Ok(Some(url))
}
