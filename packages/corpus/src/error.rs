use thiserror::Error;

#[derive(Debug, Error)]
pub enum CorpusError {
    #[error("git command failed: {0}")]
    Git(String),

    #[error("configuration error: {0}")]
    Config(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("YAML parse error: {0}")]
    Yaml(#[from] serde_yaml_ng::Error),

    #[error("write not supported: {0}")]
    ReadOnly(String),

    /// Optimistic-concurrency conflict on a remote write (e.g. GitHub
    /// Contents API returned 409 because the file's `sha` moved between
    /// the read and the PUT). Surfaced separately from `Git` so a backend
    /// can recognise it and retry with a fresh SHA without parsing error
    /// strings.
    #[error("conflict: {0}")]
    Conflict(String),

    /// GitHub refused a write with a 403: the authenticating identity has
    /// no push access to the repository or organisation (e.g. missing
    /// repo permissions, or an org's OAuth App access restrictions
    /// blocking a user token). Surfaced separately from `Git` so callers
    /// can translate it into a clear "not allowed" message instead of a
    /// generic internal error. Carries the GitHub response text for
    /// operator logging — never show it to end users verbatim.
    #[error("write denied by GitHub (403): {0}")]
    WriteDenied(String),

    /// A GitHub 404 that a repository lookup traced to the credential: it
    /// cannot see the repository, or cannot write to it. `repo` is
    /// `owner/name`; `detail` is for operator logging only.
    #[error("repository {repo} is not accessible {credential}: {detail}")]
    RepoNotAccessible {
        repo: String,
        credential: RefusedCredential,
        detail: String,
    },
}

/// Whose credential GitHub refused in a [`CorpusError::RepoNotAccessible`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedCredential {
    /// The token configured for the source.
    Configured,
    NoToken,
    /// The acting user's own token, passed per call as a token override.
    ActingUser,
}

impl std::fmt::Display for RefusedCredential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Configured => "with the configured token",
            Self::NoToken => "without a token",
            Self::ActingUser => "with the acting user's token",
        })
    }
}

impl CorpusError {
    /// Set the credential on a [`CorpusError::RepoNotAccessible`]; the
    /// `From<GithubError>` conversion cannot know which token a call carried.
    #[must_use]
    pub fn refused_for(self, credential: RefusedCredential) -> Self {
        match self {
            Self::RepoNotAccessible { repo, detail, .. } => Self::RepoNotAccessible {
                repo,
                credential,
                detail,
            },
            other => other,
        }
    }
}

pub type Result<T> = std::result::Result<T, CorpusError>;

/// Map the shared GitHub client's error onto the corpus error surface.
///
/// - `Conflict` (409) stays `Conflict` so the backend's optimistic-concurrency
///   retry keeps recognising it.
/// - `WriteDenied` (a genuine 403 push refusal, not a rate limit) stays
///   `WriteDenied` so the editor-api still translates it into a clear "no
///   write access" message.
/// - `RepoNotAccessible` stays `RepoNotAccessible`, attributed to the
///   configured credential until [`CorpusError::refused_for`] says otherwise.
/// - `Config` / `InvalidToken` are configuration problems → `Config`.
/// - Everything else (transport, generic API status, decode) → `Git`, keeping
///   the status code in the message (tests match on `"403"`).
#[cfg(feature = "github")]
impl From<regelrecht_github::GithubError> for CorpusError {
    fn from(e: regelrecht_github::GithubError) -> Self {
        use regelrecht_github::GithubError as G;
        match e {
            G::Conflict(msg) => CorpusError::Conflict(msg),
            G::WriteDenied(msg) => CorpusError::WriteDenied(msg),
            G::RepoNotAccessible { repo, message } => CorpusError::RepoNotAccessible {
                repo,
                credential: RefusedCredential::Configured,
                detail: message,
            },
            G::Config(msg) | G::InvalidToken(msg) => CorpusError::Config(msg),
            other => CorpusError::Git(other.to_string()),
        }
    }
}
