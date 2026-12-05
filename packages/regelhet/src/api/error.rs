//! How a handler fails: an [`ApiError`] answers with its status and
//! `{ "fout": "<why>" }`.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use crate::service::ServiceError;
use crate::store::StoreError;

/// An error as the API answers it.
#[derive(Debug)]
pub struct ApiError {
    pub(super) status: StatusCode,
    pub(super) message: String,
    /// A refusal a form can cause, structured, beside the message
    /// (`regelrecht_cel::Weigering`).
    pub(super) weigering: Option<Box<regelrecht_cel::Weigering>>,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            weigering: None,
        }
    }

    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The answer's body, as [`IntoResponse`] writes it.
    pub fn body(&self) -> Value {
        match &self.weigering {
            Some(w) => json!({ "fout": self.message, "weigering": w }),
            None => json!({ "fout": self.message }),
        }
    }

    /// A 500 that keeps its cause in the log: `context` and `e` go to the
    /// log, and the client learns only that the server failed.
    pub fn internal(context: &str, e: impl std::fmt::Display) -> Self {
        tracing::error!(error = %e, "{context}");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "the server failed on this request; the cause is in its log",
        )
    }

    /// The answer for a record the caller may not see, whether or not it
    /// exists.
    pub(super) fn not_yours(what: &str) -> Self {
        Self::new(
            StatusCode::NOT_FOUND,
            format!("there is no {what} with this id that you may act on"),
        )
    }
}

impl From<ServiceError> for ApiError {
    fn from(e: ServiceError) -> Self {
        let status = match &e {
            ServiceError::Refused(_) => StatusCode::UNPROCESSABLE_ENTITY,
            ServiceError::Geweigerd(w) => {
                return Self {
                    weigering: Some(Box::new(w.clone())),
                    ..Self::new(StatusCode::UNPROCESSABLE_ENTITY, e.to_string())
                };
            }
            ServiceError::UnknownCell(_) => StatusCode::NOT_FOUND,
            ServiceError::KeyReused(_) | ServiceError::Busy => StatusCode::CONFLICT,
            // Not the request's fault and not a failure: the same request
            // goes through once a heavy evaluation before it is done.
            ServiceError::AtCapacity => StatusCode::SERVICE_UNAVAILABLE,
            ServiceError::Store(StoreError::Conflict { .. } | StoreError::Reset { .. }) => {
                StatusCode::CONFLICT
            }
            ServiceError::Store(
                StoreError::Backend(_)
                | StoreError::UnknownFormat { .. }
                | StoreError::DuplicateGram { .. },
            )
            | ServiceError::Internal(_)
            | ServiceError::LoginField(_)
            | ServiceError::Prefill(_)
            | ServiceError::LoginClaim(_)
            | ServiceError::Handout(_)
            | ServiceError::ManagedData(_)
            | ServiceError::Check(_)
            | ServiceError::Table(_)
            | ServiceError::Lookup(_)
            | ServiceError::AskWhen(_)
            | ServiceError::ApplicationRule(_)
            | ServiceError::PaperTyped(_) => {
                // The full error, with what the database said, goes to the
                // log only.
                return Self::internal("request failed", e);
            }
        };
        Self::new(status, e.to_string())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(self.body())).into_response()
    }
}

pub(super) type ApiResult = Result<Json<Value>, ApiError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refusal_a_form_can_cause_answers_with_its_structure_beside_the_reason() {
        use regelrecht_cel::{Weigering, Weigeringsoort};
        let w = Weigering::new(
            Weigeringsoort::OntbreektInAanvraag,
            "laatste_verlofdag",
            "leerplichtwet_1969#13a",
            "the application lacks 'laatste_verlofdag'",
        );
        let e = ApiError::from(ServiceError::Geweigerd(w));
        assert_eq!(e.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let body = e.body();
        assert_eq!(body["weigering"]["soort"], "ontbreekt_in_aanvraag");
        assert_eq!(body["weigering"]["artikel"], "leerplichtwet_1969#13a");
        assert!(
            body["fout"]
                .as_str()
                .is_some_and(|f| f.starts_with("refused: "))
        );
    }

    #[test]
    fn a_full_server_answers_503_with_its_reason() {
        let e = ApiError::from(ServiceError::AtCapacity);
        assert_eq!(e.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(
            e.body()["fout"]
                .as_str()
                .is_some_and(|f| f.contains("try again")),
            "{}",
            e.body()
        );
    }
}
