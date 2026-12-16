//! Error type for the GitHub REST client.
//!
//! Deliberately free of `reqwest` types in its public surface: callers see a
//! plain `status: u16` instead of a `reqwest::StatusCode`, so swapping the
//! transport later (or bumping reqwest across a semver break) never ripples
//! into downstream match arms. The corpus crate maps these onto its own
//! `CorpusError`; the editor maps `RepoAccessError` (a separate, preflight-
//! specific enum in `repo_access`) onto HTTP statuses.

use thiserror::Error;

/// Everything the client can fail with. Statuses stay in the `Display`
/// message (`"403"`, `"conflict"`) because downstream error-mapping and a
/// couple of tests match on those substrings.
#[derive(Debug, Error)]
pub enum GithubError {
    /// Transport-level failure (DNS, TLS, timeout, connection reset) — the
    /// request never produced an HTTP response. Worth retrying / surfacing
    /// as a 503 upstream.
    #[error("transport error talking to GitHub: {0}")]
    Transport(String),

    /// A non-success HTTP response we don't special-case. `status` is the
    /// raw HTTP code (kept as `u16` so no `reqwest` type leaks); `message`
    /// carries the call context plus a short slice of the response body for
    /// operator logs — never a token.
    #[error("GitHub API error {status}: {message}")]
    Api { status: u16, message: String },

    /// Optimistic-concurrency conflict on a write (HTTP 409 — the file's
    /// `sha` moved between the read and the PUT/DELETE). Surfaced separately
    /// so a caller can refresh the sha and retry without parsing strings.
    #[error("conflict: {0}")]
    Conflict(String),

    /// GitHub refused a write with a 403 that is a genuine permission
    /// refusal (no push access for the authenticating identity), as opposed
    /// to a transient rate-limit 403. Kept distinct so callers can translate
    /// it into a clear "not allowed" message. Carries the response text for
    /// operator logging — never show it to end users verbatim.
    #[error("write denied by GitHub (403): {0}")]
    WriteDenied(String),

    /// A 404 that a repository lookup traced to the credential: it cannot
    /// see the repository or, on a write, cannot push to it. GitHub answers
    /// both with the same 404 as a missing file. `repo` is `owner/name`.
    #[error("repository {repo} is not accessible with this credential: {message}")]
    RepoNotAccessible { repo: String, message: String },

    /// The supplied token contains bytes that aren't valid in an HTTP header
    /// value (BOM, CR/LF, non-ASCII). We refuse up-front rather than drop the
    /// `Authorization` header silently — an unauthenticated request would
    /// surface as a misleading 401 and send the operator chasing "GitHub
    /// rejected the token" while the real cause is a corrupt env var.
    #[error(
        "token contains characters not valid in an HTTP header value \
             — check the env var for whitespace/BOM/non-ASCII: {0}"
    )]
    InvalidToken(String),

    /// Failed to decode a response body (JSON parse, base64, UTF-8).
    #[error("failed to decode GitHub response: {0}")]
    Decode(String),

    /// Client construction / configuration failure (e.g. the reqwest client
    /// builder failed).
    #[error("configuration error: {0}")]
    Config(String),
}

/// Must match the `#[error]` format of [`GithubError::Api`].
const API_ERROR_PREFIX: &str = "GitHub API error ";

impl GithubError {
    /// The HTTP status of the [`GithubError::Api`] whose `Display` message
    /// `text` contains, for callers that only keep the message.
    pub fn api_status_in(text: &str) -> Option<u16> {
        let (_, after_prefix) = text.split_once(API_ERROR_PREFIX)?;
        let (status, _) = after_prefix.split_once(':')?;
        status.parse().ok()
    }
}

/// Convenience alias for fallible client operations.
pub type Result<T> = std::result::Result<T, GithubError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_status_in_reads_the_status_the_display_of_an_api_error_writes() {
        let message = GithubError::Api {
            status: 404,
            message: "Trees API for example-org/example-repo@main: Not Found".to_string(),
        }
        .to_string();

        assert_eq!(GithubError::api_status_in(&message), Some(404));
        assert_eq!(
            GithubError::api_status_in(&format!("git command failed: {message}")),
            Some(404),
            "also when another error wraps the message"
        );
    }

    #[test]
    fn api_status_in_finds_no_status_in_another_error() {
        let transport = GithubError::Transport("connection reset after 404 ms".to_string());

        assert_eq!(GithubError::api_status_in(&transport.to_string()), None);
        assert_eq!(GithubError::api_status_in("GitHub API error soon: x"), None);
    }
}
