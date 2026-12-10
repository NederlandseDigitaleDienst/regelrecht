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
    /// The linked cell whose server did not answer or refused, by its id
    /// and the name a screen shows (`koppeling`), so a screen can say whose
    /// server it was.
    pub(super) peer: Option<(String, String)>,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            weigering: None,
            peer: None,
        }
    }

    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// The answer's body, as [`IntoResponse`] writes it.
    pub fn body(&self) -> Value {
        let mut body = json!({ "fout": self.message });
        if let Some(w) = &self.weigering {
            body["weigering"] = json!(w);
        }
        if let Some((cell, name)) = &self.peer {
            body["koppeling"] = json!({ "cel": cell, "cel_naam": name });
        }
        body
    }

    /// A 500 that keeps its cause in the log: `context` and `e` go to the
    /// log, and the client learns only that the server failed.
    pub fn internal(context: &str, e: impl std::fmt::Display) -> Self {
        tracing::error!(error = %e, "{context}");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            crate::service::INTERNAL_FAILURE,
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
            // goes through once an earlier heavy evaluation has finished.
            ServiceError::AtCapacity => StatusCode::SERVICE_UNAVAILABLE,
            // Another server did not answer, or refused: the step recorded
            // nothing. Why goes to the log; the answer names the cell.
            ServiceError::PeerUnavailable { cell, name, reason }
            | ServiceError::PeerRefused { cell, name, reason } => {
                tracing::warn!(%cell, %reason, "a step stopped on a cell elsewhere");
                let status = if matches!(e, ServiceError::PeerUnavailable { .. }) {
                    StatusCode::SERVICE_UNAVAILABLE
                } else {
                    StatusCode::BAD_GATEWAY
                };
                return Self {
                    peer: Some((cell.clone(), name.clone())),
                    ..Self::new(status, e.to_string())
                };
            }
            ServiceError::Store(StoreError::Conflict { .. } | StoreError::Reset { .. }) => {
                StatusCode::CONFLICT
            }
            ServiceError::Store(
                StoreError::Backend(_)
                | StoreError::DuplicateGram { .. }
                | StoreError::UnknownFormat { .. },
            )
            | ServiceError::Internal(_)
            | ServiceError::LoginField(_)
            | ServiceError::Prefill(_)
            | ServiceError::LoginClaim(_)
            | ServiceError::Check(_)
            | ServiceError::Table(_)
            | ServiceError::Lookup(_)
            | ServiceError::AskWhen(_)
            | ServiceError::ApplicationRule(_) => {
                // The full error, with what the store said, goes to the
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
    fn a_peer_that_does_not_answer_is_named_beside_the_reason() {
        let e = ApiError::from(ServiceError::PeerUnavailable {
            cell: "keuringsdienst".into(),
            name: "Keuringsdienst".into(),
            reason: "connection refused".into(),
        });
        assert_eq!(e.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = e.body();
        assert_eq!(
            body["koppeling"],
            json!({ "cel": "keuringsdienst", "cel_naam": "Keuringsdienst" })
        );
        assert!(!body.to_string().contains("connection refused"));
        let e = ApiError::from(ServiceError::PeerRefused {
            cell: "keuringsdienst".into(),
            name: "Keuringsdienst".into(),
            reason: "403".into(),
        });
        assert_eq!(e.status(), StatusCode::BAD_GATEWAY);
        assert_eq!(e.body()["koppeling"]["cel"], json!("keuringsdienst"));
    }

    #[test]
    fn a_server_at_capacity_answers_503() {
        let e = ApiError::from(ServiceError::AtCapacity);
        assert_eq!(e.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
}
