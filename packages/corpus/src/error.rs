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

    /// GitHub answered 404 because the repository is not visible to the
    /// authenticating identity, or visible but not writable by it. GitHub
    /// answers a private repository you have no rights on with the same 404
    /// as a missing file, so this only exists after a repository lookup
    /// settled which one it was. Surfaced separately from `Git` for the
    /// same reason as `WriteDenied`: the user can act on "ask for access",
    /// not on an internal error. `repo` is `owner/name`; `detail` is for
    /// operator logging only.
    #[error("repository {repo} is not accessible {credential}: {detail}")]
    RepoNotAccessible {
        repo: String,
        credential: RefusedCredential,
        detail: String,
    },
}

/// Whose credential GitHub refused in a [`CorpusError::RepoNotAccessible`].
/// The remedy differs: a member asks for access for their own GitHub
/// account, while a refused server token is something only an operator fixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedCredential {
    /// The token configured for the source.
    Configured,
    /// No token at all: the source has none configured and the call carried
    /// no token override.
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
    /// Record which credential a refused call authenticated with. The
    /// conversion from the GitHub client's error cannot know which token a
    /// call carried, so the backend that chose the token says so here. Every
    /// other error passes through.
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
/// - `RepoNotAccessible` (a 404 that a repository lookup traced to missing
///   access) stays `RepoNotAccessible`, attributed to the configured
///   credential until the backend says otherwise
///   ([`CorpusError::refused_for`]).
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
