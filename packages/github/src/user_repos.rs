//! The repositories the authenticated user can push to.

use std::time::Duration;

use serde::Deserialize;

use crate::client::GithubClient;
use crate::error::{GithubError, Result};

const PER_PAGE: u32 = 100;

/// Per-page cap: the list is fetched while someone fills in a form.
const PAGE_TIMEOUT: Duration = Duration::from_secs(15);

/// One repository from [`GithubClient::list_pushable_repos`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserRepo {
    pub owner: String,
    pub name: String,
    pub private: bool,
    pub default_branch: String,
    pub description: Option<String>,
    pub topics: Vec<String>,
}

/// What [`GithubClient::list_pushable_repos`] found.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UserRepoList {
    /// In GitHub's order: most recently pushed first.
    pub repos: Vec<UserRepo>,
    /// False when the page limit was reached before the last page.
    pub complete: bool,
}

#[derive(Debug, Deserialize)]
struct RepoItem {
    name: String,
    owner: OwnerItem,
    #[serde(default)]
    private: bool,
    #[serde(default)]
    archived: bool,
    #[serde(default)]
    default_branch: String,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    topics: Vec<String>,
    #[serde(default)]
    permissions: Option<Permissions>,
}

#[derive(Debug, Deserialize)]
struct OwnerItem {
    login: String,
}

#[derive(Debug, Deserialize)]
struct Permissions {
    #[serde(default)]
    push: bool,
}

impl GithubClient {
    /// The repositories `token`'s user owns, collaborates on or reaches
    /// through an organization, that are not archived and that the user may
    /// push to. At most `max_pages` pages of 100 are read.
    ///
    /// # Errors
    ///
    /// [`GithubError::Transport`] when a page times out or the request
    /// fails, [`GithubError::Api`] on any status but 200 (401 for a revoked
    /// token), [`GithubError::Decode`] when a page does not parse.
    pub async fn list_pushable_repos(&self, token: &str, max_pages: u32) -> Result<UserRepoList> {
        let mut repos = Vec::new();
        for page in 1..=max_pages {
            let url = format!(
                "{}/user/repos?per_page={PER_PAGE}&page={page}&sort=pushed\
                 &affiliation=owner,collaborator,organization_member",
                self.api_base
            );
            let response = self
                .client
                .get(&url)
                .headers(self.default_headers(Some(token))?)
                .timeout(PAGE_TIMEOUT)
                .send()
                .await
                .map_err(|e| GithubError::Transport(format!("user repos request failed: {e}")))?;
            self.track_rate_limit(&response);
            let status = response.status();
            if !status.is_success() {
                return Err(GithubError::Api {
                    status: status.as_u16(),
                    message: "user repos".to_string(),
                });
            }
            let items: Vec<RepoItem> = response
                .json()
                .await
                .map_err(|e| GithubError::Decode(format!("failed to parse user repos: {e}")))?;
            let last = items.len() < PER_PAGE as usize;
            repos.extend(
                items
                    .into_iter()
                    .filter(|r| !r.archived && r.permissions.as_ref().is_some_and(|p| p.push))
                    .map(|r| UserRepo {
                        owner: r.owner.login,
                        name: r.name,
                        private: r.private,
                        default_branch: r.default_branch,
                        description: r.description,
                        topics: r.topics,
                    }),
            );
            if last {
                return Ok(UserRepoList {
                    repos,
                    complete: true,
                });
            }
        }
        Ok(UserRepoList {
            repos,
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

    fn repo(name: &str, push: bool, archived: bool) -> serde_json::Value {
        serde_json::json!({
            "name": name,
            "owner": { "login": "example-org" },
            "private": true,
            "archived": archived,
            "default_branch": "main",
            "description": null,
            "topics": ["regelrecht"],
            "permissions": { "push": push, "pull": true }
        })
    }

    #[tokio::test]
    async fn keeps_only_repos_the_user_can_push_to() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user/repos"))
            .and(query_param("page", "1"))
            .and(header("Authorization", "Bearer user-token"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                repo("writable", true, false),
                repo("read-only", false, false),
                repo("archived", true, true),
            ])))
            .expect(1)
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let list = client.list_pushable_repos("user-token", 5).await.unwrap();
        assert!(list.complete);
        assert_eq!(list.repos.len(), 1);
        assert_eq!(list.repos[0].name, "writable");
        assert_eq!(list.repos[0].owner, "example-org");
        assert_eq!(list.repos[0].topics, vec!["regelrecht".to_string()]);
    }

    #[tokio::test]
    async fn stops_at_the_page_limit_and_says_so() {
        let server = MockServer::start().await;
        let full: Vec<_> = (0..100)
            .map(|i| repo(&format!("r{i}"), true, false))
            .collect();
        Mock::given(method("GET"))
            .and(path("/user/repos"))
            .respond_with(ResponseTemplate::new(200).set_body_json(full))
            .expect(2)
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let list = client.list_pushable_repos("user-token", 2).await.unwrap();
        assert_eq!(list.repos.len(), 200);
        assert!(!list.complete);
    }

    #[tokio::test]
    async fn a_revoked_token_is_a_401() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/user/repos"))
            .respond_with(ResponseTemplate::new(401))
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let err = client.list_pushable_repos("old", 5).await.unwrap_err();
        assert!(matches!(err, GithubError::Api { status: 401, .. }));
    }
}
