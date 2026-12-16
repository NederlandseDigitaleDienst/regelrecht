//! List the branches of a repository, bounded in pages.

use std::time::Duration;

use serde::Deserialize;

use crate::client::GithubClient;
use crate::error::{GithubError, Result};

const PER_PAGE: u32 = 100;

/// Per-page cap: someone waits on a branch picker while this runs.
const PAGE_TIMEOUT: Duration = Duration::from_secs(15);

/// The branches [`GithubClient::list_branches`] found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BranchList {
    /// Names in GitHub's order (alphabetical).
    pub names: Vec<String>,
    /// False when the page limit was reached before the last page.
    pub complete: bool,
}

#[derive(Debug, Deserialize)]
struct BranchItem {
    name: String,
}

impl GithubClient {
    /// The branches of `repo` (`owner/name`), at most `max_pages` pages of
    /// 100. A repository without commits has no branches, so an empty,
    /// complete list also says the repository is still empty.
    ///
    /// # Errors
    ///
    /// [`GithubError::Transport`] when a page times out or the request
    /// fails, [`GithubError::Api`] on any status but 200 (a 404 included),
    /// [`GithubError::Decode`] when a page does not parse.
    pub async fn list_branches(
        &self,
        repo: &str,
        token: Option<&str>,
        max_pages: u32,
    ) -> Result<BranchList> {
        let mut names = Vec::new();
        for page in 1..=max_pages {
            let url = format!(
                "{}/repos/{repo}/branches?per_page={PER_PAGE}&page={page}",
                self.api_base
            );
            let response = self
                .client
                .get(&url)
                .headers(self.default_headers(token)?)
                .timeout(PAGE_TIMEOUT)
                .send()
                .await
                .map_err(|e| GithubError::Transport(format!("Branches API request failed: {e}")))?;
            self.track_rate_limit(&response);
            let status = response.status();
            if !status.is_success() {
                return Err(GithubError::Api {
                    status: status.as_u16(),
                    message: "Branches API".to_string(),
                });
            }
            let items: Vec<BranchItem> = response
                .json()
                .await
                .map_err(|e| GithubError::Decode(format!("failed to parse branches: {e}")))?;
            let last = items.len() < PER_PAGE as usize;
            names.extend(items.into_iter().map(|b| b.name));
            if last {
                return Ok(BranchList {
                    names,
                    complete: true,
                });
            }
        }
        Ok(BranchList {
            names,
            complete: false,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use wiremock::matchers::{header, method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn names(prefix: &str, n: usize) -> serde_json::Value {
        serde_json::Value::Array(
            (0..n)
                .map(|i| serde_json::json!({ "name": format!("{prefix}{i}") }))
                .collect(),
        )
    }

    #[tokio::test]
    async fn follows_pages_until_a_short_one() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/repos/example-org/corpus/branches"))
            .and(query_param("page", "1"))
            .and(header("Authorization", "Bearer t"))
            .respond_with(ResponseTemplate::new(200).set_body_json(names("a", 100)))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/repos/example-org/corpus/branches"))
            .and(query_param("page", "2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(names("b", 3)))
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let list = client
            .list_branches("example-org/corpus", Some("t"), 5)
            .await
            .unwrap();
        assert_eq!(list.names.len(), 103);
        assert!(list.complete);
    }

    #[tokio::test]
    async fn stops_at_the_page_limit_and_says_so() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/repos/example-org/corpus/branches"))
            .respond_with(ResponseTemplate::new(200).set_body_json(names("a", 100)))
            .expect(2)
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let list = client
            .list_branches("example-org/corpus", None, 2)
            .await
            .unwrap();
        assert_eq!(list.names.len(), 200);
        assert!(!list.complete);
    }

    #[tokio::test]
    async fn an_empty_repository_has_no_branches() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/repos/example-org/empty/branches"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([])))
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let list = client
            .list_branches("example-org/empty", None, 5)
            .await
            .unwrap();
        assert_eq!(
            list,
            BranchList {
                names: vec![],
                complete: true
            }
        );
    }

    #[tokio::test]
    async fn a_missing_repository_is_an_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/repos/example-org/gone/branches"))
            .respond_with(ResponseTemplate::new(404))
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let err = client
            .list_branches("example-org/gone", None, 5)
            .await
            .unwrap_err();
        assert!(matches!(err, GithubError::Api { status: 404, .. }));
    }
}
