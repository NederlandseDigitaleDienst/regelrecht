//! The error a handler answers with when the frontend has to tell its cause
//! from another one behind the same status.
//!
//! The cause travels as an [`ErrorCode`] in the `X-Error-Code` header, and
//! the body stays what it was: mostly a plain text message. Not every message
//! is written for the user, so the frontend shows one only for the codes it
//! lists as such. A 503 without the header is not ours to explain; during a deploy it
//! can come from the ingress.

use std::time::Duration;

use axum::http::header::{HeaderName, HeaderValue, RETRY_AFTER};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

const X_ERROR_CODE: HeaderName = HeaderName::from_static("x-error-code");

/// How long a client waits before it asks again for a corpus that is still
/// loading.
const CORPUS_LOADING_RETRY_AFTER: Duration = Duration::from_secs(2);

/// Why a request failed, for a client to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorCode {
    /// The global corpus has not been loaded yet. Asking again helps.
    CorpusLoading,
    /// The global scope has spent this hour's fetches (see
    /// `GLOBAL_FETCHES_PER_HOUR`). Asking again soon does not help.
    FetchLimitReached,
    /// The request needs a database, and the server has no pool, as when OIDC
    /// is off.
    DatabaseUnavailable,
    /// The route needs an account, and the session has no user to find one for.
    AccountUnavailable,
    /// The source that the traject reads from or writes to has no backend.
    SourceUnavailable,
    /// The deployment lacks a setting that the request needs, such as the URL
    /// of another service or the token for a repository.
    ServiceNotConfigured,
    /// GitHub did not answer, or refused because of its rate limit.
    GithubUnreachable,
    /// The GitHub client could not be built.
    GithubClientFailed,
    /// The credential of this call cannot see the traject's repository, or
    /// may not push to it.
    RepoAccessDenied,
    /// An enrichment of the regelwerk is running, or its proposal waits for a
    /// review.
    EnrichmentPending,
    /// The traject, or a source it reads along with, already has the regelwerk.
    LawExists,
    /// The worker could not fetch the regelwerk. Asking for it again may help.
    LawFetchFailed,
}

impl ErrorCode {
    /// The value of the `X-Error-Code` header.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CorpusLoading => "corpus_loading",
            Self::FetchLimitReached => "fetch_limit_reached",
            Self::DatabaseUnavailable => "database_unavailable",
            Self::AccountUnavailable => "account_unavailable",
            Self::SourceUnavailable => "source_unavailable",
            Self::ServiceNotConfigured => "service_not_configured",
            Self::GithubUnreachable => "github_unreachable",
            Self::GithubClientFailed => "github_client_failed",
            Self::RepoAccessDenied => "repo_access_denied",
            Self::EnrichmentPending => "enrichment_pending",
            Self::LawExists => "law_exists",
            Self::LawFetchFailed => "law_fetch_failed",
        }
    }

    fn retry_after(self) -> Option<Duration> {
        (self == Self::CorpusLoading).then_some(CORPUS_LOADING_RETRY_AFTER)
    }

    /// A 503 with this code and `body`, for a route whose errors are not
    /// plain text. Others return [`HandlerError::unavailable`].
    pub(crate) fn unavailable_with(self, body: impl IntoResponse) -> Response {
        (StatusCode::SERVICE_UNAVAILABLE, self.headers(), body).into_response()
    }

    fn headers(self) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(X_ERROR_CODE, HeaderValue::from_static(self.as_str()));
        if let Some(wait) = self.retry_after() {
            headers.insert(RETRY_AFTER, HeaderValue::from(wait.as_secs()));
        }
        headers
    }
}

/// A status and a message, with an [`ErrorCode`] where the status alone does
/// not say enough. A `(StatusCode, String)` and a bare `StatusCode` (an empty
/// message) convert into one without a code, so `?` works on the helpers that
/// return those. A 503 always has a code: it is made with
/// [`Self::unavailable`].
#[derive(Clone, Debug)]
pub struct HandlerError {
    pub status: StatusCode,
    pub message: String,
    pub code: Option<ErrorCode>,
    /// Answered without a body, so without a content type either, like a bare
    /// `StatusCode`. An empty message from a tuple is an empty text.
    is_bare: bool,
    /// Travels on the response as an extension, for
    /// [`crate::credentials::name_refused_account`].
    member_refusal: Option<MemberRepoRefusal>,
}

/// Marks a response as "the acting member's own GitHub account has no access
/// to `repo`".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MemberRepoRefusal {
    /// `owner/name`.
    pub(crate) repo: String,
    pub(crate) repo_use: crate::credentials::RepoUse,
}

impl HandlerError {
    /// A 503, with its cause. Without a message it has no body.
    pub(crate) fn unavailable(code: ErrorCode, message: impl Into<String>) -> Self {
        let message = message.into();
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            is_bare: message.is_empty(),
            message,
            code: Some(code),
            member_refusal: None,
        }
    }

    /// `member_refusal` is set when the refused credential is the acting
    /// member's own GitHub account.
    pub(crate) fn repo_access_denied(
        message: impl Into<String>,
        member_refusal: Option<MemberRepoRefusal>,
    ) -> Self {
        Self {
            status: StatusCode::FORBIDDEN,
            message: message.into(),
            code: Some(ErrorCode::RepoAccessDenied),
            is_bare: false,
            member_refusal,
        }
    }

    /// A 409 because of an enrichment that is not finished.
    pub(crate) fn enrichment_pending() -> Self {
        Self {
            code: Some(ErrorCode::EnrichmentPending),
            ..Self::from((
                StatusCode::CONFLICT,
                "Er loopt een verrijking van dit regelwerk, of een voorstel wacht op beoordeling."
                    .to_string(),
            ))
        }
    }

    /// A 409 because the regelwerk is already there, and not because of another
    /// commit at the same time.
    pub(crate) fn law_exists(message: impl Into<String>) -> Self {
        Self {
            code: Some(ErrorCode::LawExists),
            ..Self::from((StatusCode::CONFLICT, message.into()))
        }
    }

    /// A 502 of our own; one without a code can come from the ingress.
    pub(crate) fn law_fetch_failed() -> Self {
        Self {
            code: Some(ErrorCode::LawFetchFailed),
            ..Self::from((
                StatusCode::BAD_GATEWAY,
                "Ophalen van wetten.overheid.nl is mislukt. Probeer het opnieuw.".to_string(),
            ))
        }
    }

    /// The same error without a body, for a route that answers with a status
    /// only. The code stays, which a plain `error.status` would lose.
    pub(crate) fn without_message(self) -> Self {
        Self {
            message: String::new(),
            is_bare: true,
            ..self
        }
    }

    /// The global corpus has not been loaded yet.
    pub(crate) fn corpus_loading() -> Self {
        Self::unavailable(
            ErrorCode::CorpusLoading,
            "De regelwerken worden nog geladen. Probeer het zo opnieuw.",
        )
    }

    /// The global scope has spent this hour's fetches.
    pub(crate) fn fetch_limit_reached() -> Self {
        Self::unavailable(
            ErrorCode::FetchLimitReached,
            "Er worden nu te veel regelwerken opgevraagd. Probeer het later opnieuw.",
        )
    }
}

impl From<(StatusCode, String)> for HandlerError {
    fn from((status, message): (StatusCode, String)) -> Self {
        Self {
            status,
            message,
            code: None,
            is_bare: false,
            member_refusal: None,
        }
    }
}

impl From<StatusCode> for HandlerError {
    fn from(status: StatusCode) -> Self {
        Self::from((status, String::new())).without_message()
    }
}

impl IntoResponse for HandlerError {
    fn into_response(self) -> Response {
        let headers = self.code.map(ErrorCode::headers).unwrap_or_default();
        if self.is_bare {
            return (self.status, headers).into_response();
        }
        let mut response = (self.status, headers, self.message).into_response();
        if let Some(refusal) = self.member_refusal {
            response.extensions_mut().insert(refusal);
        }
        response
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn only_a_coded_error_carries_the_header() {
        let response = HandlerError::fetch_limit_reached().into_response();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers()[X_ERROR_CODE], "fetch_limit_reached");
        // Asking again soon does not help, so do not invite it.
        assert_eq!(response.headers().get(RETRY_AFTER), None);

        let plain = HandlerError::from((StatusCode::NOT_FOUND, "weg".to_string()));
        assert_eq!(plain.into_response().headers().get(X_ERROR_CODE), None);
    }

    #[test]
    fn an_error_without_a_message_answers_like_its_bare_status() {
        let error = HandlerError::from(StatusCode::NOT_FOUND).into_response();
        let bare = StatusCode::NOT_FOUND.into_response();
        assert_eq!(error.status(), bare.status());
        assert_eq!(error.headers(), bare.headers());

        let coded = HandlerError::unavailable(ErrorCode::DatabaseUnavailable, "").into_response();
        assert_eq!(coded.headers().get("content-type"), None);
    }

    #[test]
    fn an_empty_message_from_a_tuple_answers_like_the_tuple() {
        let tuple = || (StatusCode::FORBIDDEN, String::new());
        let error = HandlerError::from(tuple()).into_response();
        assert_eq!(error.headers(), tuple().into_response().headers());
    }

    #[test]
    fn leaving_out_the_message_keeps_the_code() {
        let error = HandlerError::unavailable(ErrorCode::DatabaseUnavailable, "geen database");
        let response = error.without_message().into_response();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers()[X_ERROR_CODE], "database_unavailable");
        assert_eq!(response.headers().get("content-type"), None);
    }

    #[test]
    fn a_body_that_is_not_plain_text_keeps_its_type_next_to_the_code() {
        let body = axum::Json(serde_json::json!({ "error": "x" }));
        let response = ErrorCode::DatabaseUnavailable.unavailable_with(body);
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers()[X_ERROR_CODE], "database_unavailable");
        assert_eq!(response.headers()["content-type"], "application/json");
    }

    /// The code of every 503 is set here: [`HandlerError::unavailable`] and
    /// [`ErrorCode::unavailable_with`] do not work without one. So no other
    /// file may name the status, except the readiness probe, which the
    /// platform reads and no client does. A `mod tests` may: it only checks
    /// what was answered. A 503 that a proxied service answers is its own.
    ///
    /// This reads text, so it finds the constant and a literal `503` passed
    /// to a call, not a status that is computed, nor a code that is dropped
    /// later on. `router_gates_test.rs` checks actual answers.
    #[test]
    fn every_503_has_a_code() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut offenders = Vec::new();
        let mut files = 0;
        let mut pending = vec![src.clone()];
        while let Some(found) = pending.pop() {
            if found.is_dir() {
                let entries = std::fs::read_dir(&found).unwrap();
                pending.extend(entries.map(|entry| entry.unwrap().path()));
                continue;
            }
            let path = found.strip_prefix(&src).unwrap();
            let is_exempt = ["error.rs", "health.rs"].iter().any(|f| path == *f);
            if path.extension().is_none_or(|ext| ext != "rs") || is_exempt {
                continue;
            }
            files += 1;
            let text = std::fs::read_to_string(&found).unwrap();
            let code = text.split("\nmod tests {").next().unwrap_or_default();
            for (number, line) in code.lines().enumerate() {
                let line = line.split("//").next().unwrap_or_default();
                if line.contains("SERVICE_UNAVAILABLE") || line.contains("(503") {
                    offenders.push(format!("{}:{}", path.display(), number + 1));
                }
            }
        }
        assert!(files > 10, "the scan should find the crate's files");
        assert!(
            offenders.is_empty(),
            "a 503 needs an ErrorCode, use HandlerError::unavailable: {offenders:?}"
        );
    }
}
