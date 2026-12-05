//! The settings of the login: OIDC through Keycloak or the test login, and
//! what an account must carry to get in.

use regelrecht_auth::OidcConfig;

use crate::access::{CITIZEN, Level, ROLE_PREFIX};

use super::{ConfigError, Mode, USERNAME_CLAIM};

/// The variables of the OIDC configuration besides `OIDC_CLIENT_ID`: one of
/// them set without it is a configuration half done, not a choice for the
/// test login.
const OIDC_VARIABLES: [&str; 5] = [
    "OIDC_CLIENT_SECRET",
    "OIDC_DISCOVERY_URL",
    "KEYCLOAK_BASE_URL",
    "KEYCLOAK_REALM",
    "OIDC_REQUIRED_ROLE",
];

/// How people log in.
#[derive(Debug, Clone)]
pub enum LoginChoice {
    /// Through Keycloak, with OIDC.
    Oidc {
        oidc: OidcConfig,
        base_url: Option<String>,
    },
    /// Test mode without OIDC: `POST /auth/testlogin` gives a session with
    /// the roles and claims it is sent ([`crate::login`]).
    TestLogin,
}

impl LoginChoice {
    /// Its name, as `REGELHET_LOGIN` takes it.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Oidc { .. } => "oidc",
            Self::TestLogin => "testlogin",
        }
    }
}

/// The login the environment `set` configures for `mode`, with the claim
/// `subject_claim` among the claims it keeps. `REGELHET_LOGIN` names it,
/// or else the OIDC variables decide.
pub(super) fn login_choice(
    mode: Mode,
    subject_claim: &str,
    set: &impl Fn(&str) -> Option<String>,
) -> Result<LoginChoice, ConfigError> {
    let required = match set("REGELHET_LOGIN").as_deref().map(str::trim) {
        // The OIDC variables are not read at all: a platform may set them
        // for a realm that cannot log anyone in to this server yet.
        Some("testlogin") => {
            return match mode {
                Mode::Stable => Err(ConfigError::StableTestLogin),
                Mode::Test => Ok(LoginChoice::TestLogin),
            };
        }
        Some("oidc") => true,
        None => false,
        Some(other) => return Err(ConfigError::UnknownLogin(other.to_string())),
    };
    let Some(mut oidc) = regelrecht_auth::parse_oidc_from(set).map_err(ConfigError::Oidc)? else {
        if let Some(name) = OIDC_VARIABLES.into_iter().find(|n| set(n).is_some()) {
            return Err(ConfigError::PartialOidc(name));
        }
        return match (mode, required) {
            (_, true) => Err(ConfigError::OidcLoginWithoutOidc),
            (Mode::Stable, false) => Err(ConfigError::StableNeedsOidc),
            (Mode::Test, false) => Ok(LoginChoice::TestLogin),
        };
    };
    // `parse_oidc_from` falls back to a role every account of the realm may
    // hold; this server takes only an explicit role of its own.
    let role = set("OIDC_REQUIRED_ROLE").ok_or(ConfigError::NoAccessRole)?;
    let role = role.trim();
    if !is_access_role(role) {
        return Err(ConfigError::ForeignAccessRole(role.to_string()));
    }
    oidc.required_role = role.to_string();
    // The user name too: for a case with a login step of its own the
    // server logs that user in at the step after the login through
    // Keycloak (`crate::login::record_step_login`).
    for claim in [subject_claim, USERNAME_CLAIM] {
        if !oidc.extra_claims.iter().any(|c| c == claim) {
            oidc.extra_claims.push(claim.to_string());
        }
    }
    let base_url = regelrecht_auth::parse_base_url_from(set).map_err(ConfigError::BadBaseUrl)?;
    if mode == Mode::Stable && base_url.is_none() {
        return Err(ConfigError::StableNeedsBaseUrl);
    }
    Ok(LoginChoice::Oidc { oidc, base_url })
}

/// Whether `role` can be the role every account needs to log in: a role
/// of this server, and none that only some accounts hold.
fn is_access_role(role: &str) -> bool {
    role.strip_prefix(ROLE_PREFIX)
        .is_some_and(|rest| !rest.is_empty())
        && role != CITIZEN
        && !Level::ALL.iter().any(|l| l.role() == role)
}
