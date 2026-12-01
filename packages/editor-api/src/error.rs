//! The error a handler answers with when the frontend has to tell its cause
//! from another one behind the same status.
//!
//! The cause travels as an [`ErrorCode`] in the `X-Error-Code` header. The
//! body stays the plain text message: the frontend shows it to the user as it
//! is. A 503 without the header is not ours to explain; during a deploy it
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
}

impl ErrorCode {
    /// The value of the `X-Error-Code` header.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CorpusLoading => "corpus_loading",
            Self::FetchLimitReached => "fetch_limit_reached",
        }
    }

    fn retry_after(self) -> Option<Duration> {
        match self {
            Self::CorpusLoading => Some(CORPUS_LOADING_RETRY_AFTER),
            Self::FetchLimitReached => None,
        }
    }
}

/// A status and a message, with an [`ErrorCode`] where the status alone does
/// not say enough. A `(StatusCode, String)` converts into one without a code,
/// so `?` works on the helpers that return that.
#[derive(Debug)]
pub struct HandlerError {
    pub status: StatusCode,
    pub message: String,
    pub code: Option<ErrorCode>,
}

impl HandlerError {
    /// The global corpus has not been loaded yet.
    pub(crate) fn corpus_loading() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message: "De regelwerken worden nog geladen. Probeer het zo opnieuw.".to_string(),
            code: Some(ErrorCode::CorpusLoading),
        }
    }

    /// The global scope has spent this hour's fetches.
    pub(crate) fn fetch_limit_reached() -> Self {
        Self {
            status: StatusCode::SERVICE_UNAVAILABLE,
            message: "Er worden nu te veel regelwerken opgevraagd. Probeer het later opnieuw."
                .to_string(),
            code: Some(ErrorCode::FetchLimitReached),
        }
    }
}

impl From<(StatusCode, String)> for HandlerError {
    fn from((status, message): (StatusCode, String)) -> Self {
        Self {
            status,
            message,
            code: None,
        }
    }
}

impl IntoResponse for HandlerError {
    fn into_response(self) -> Response {
        let mut headers = HeaderMap::new();
        if let Some(code) = self.code {
            headers.insert(X_ERROR_CODE, HeaderValue::from_static(code.as_str()));
            if let Some(wait) = code.retry_after() {
                headers.insert(RETRY_AFTER, HeaderValue::from(wait.as_secs()));
            }
        }
        (self.status, headers, self.message).into_response()
    }
}

#[cfg(test)]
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
}
