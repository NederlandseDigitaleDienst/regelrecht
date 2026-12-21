pub mod bwb_search;
pub mod harvest;
pub mod status;
pub mod validity;

use axum::Router;
use axum::routing::{get, post};
use tower_http::trace::TraceLayer;

use crate::ApiState;

/// Every route of the pipeline API.
pub fn router(state: ApiState) -> Router {
    Router::new()
        .route("/harvest/search", get(bwb_search::search_bwb))
        .route("/harvest/validity", get(validity::law_validity))
        .route("/harvest", post(harvest::request_harvest))
        .route("/harvest/batch", post(harvest::request_harvest_batch))
        .route("/harvest/status", get(status::harvest_status))
        .route("/health", get(health))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn health() -> &'static str {
    "OK"
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use axum::body::{Body, to_bytes};
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    use super::*;

    /// The answer to a GET, by a router whose database cannot be reached.
    async fn get(uri: &str) -> (StatusCode, String) {
        let state = ApiState {
            pool: sqlx::PgPool::connect_lazy("postgres://localhost:1/none").unwrap(),
            http_client: reqwest::Client::new(),
        };
        let response = router(state)
            .oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn the_router_answers_health_and_refuses_a_malformed_bwb_id() {
        assert_eq!(get("/health").await, (StatusCode::OK, "OK".to_string()));
        let (status, _) = get("/harvest/validity?bwb_id=wet").await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }
}
