//! Create a file only where none exists, through the Contents API.
//!
//! The Contents API is the one write that works on a repository without
//! commits: GitHub answers the Git Database API (trees, refs, commits) on an
//! empty repository with 409, and documents `PUT /repos/{owner}/{repo}/contents/{path}`
//! as the way to make the first commit.

use std::time::Duration;

use base64::Engine;
use reqwest::header::{CONTENT_TYPE, HeaderValue};

use crate::client::GithubClient;
use crate::error::{GithubError, Result};

const WRITE_TIMEOUT: Duration = Duration::from_secs(30);

/// What [`GithubClient::create_file_if_absent`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileCreation {
    Created,
    /// A file is already at that path; it was left as it is.
    AlreadyThere,
    /// GitHub refused the write as conflicting with a concurrent one (409),
    /// for instance a first commit someone else made at the same moment.
    Conflict,
}

impl GithubClient {
    /// Create `path` with `content` as one commit. Without a `sha` GitHub
    /// never replaces an existing file, so this cannot overwrite anything.
    /// `branch: None` writes to the default branch, which is also how the
    /// first commit of an empty repository is made.
    ///
    /// # Errors
    ///
    /// [`GithubError::WriteDenied`] on a 403 that is not a rate limit,
    /// [`GithubError::RepoNotAccessible`] on a 404 that a repository lookup
    /// traces to the token, [`GithubError::Transport`] on a failed request,
    /// [`GithubError::Api`] on any other status.
    pub async fn create_file_if_absent(
        &self,
        repo: &str,
        branch: Option<&str>,
        path: &str,
        content: &str,
        message: &str,
        token: &str,
    ) -> Result<FileCreation> {
        let url = format!("{}/repos/{repo}/contents/{path}", self.api_base);
        let mut body = serde_json::json!({
            "message": message,
            "content": base64::engine::general_purpose::STANDARD.encode(content.as_bytes()),
        });
        if let Some(branch) = branch {
            body["branch"] = serde_json::Value::String(branch.to_string());
        }
        let mut headers = self.default_headers(Some(token))?;
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));

        let response = self
            .client
            .put(&url)
            .headers(headers)
            .body(body.to_string())
            .timeout(WRITE_TIMEOUT)
            .send()
            .await
            .map_err(|e| GithubError::Transport(format!("Contents API PUT failed: {e}")))?;
        self.track_rate_limit(&response);

        let status = response.status();
        if status.is_success() {
            return Ok(FileCreation::Created);
        }
        match status {
            // GitHub's answer to a create without `sha` on an existing path:
            // "Invalid request. \"sha\" wasn't supplied."
            reqwest::StatusCode::UNPROCESSABLE_ENTITY => {
                let text = response.text().await.unwrap_or_default();
                if text.contains("sha") {
                    Ok(FileCreation::AlreadyThere)
                } else {
                    Err(GithubError::Api {
                        status: 422,
                        message: format!("Contents API PUT {path}: {text}"),
                    })
                }
            }
            reqwest::StatusCode::CONFLICT => Ok(FileCreation::Conflict),
            reqwest::StatusCode::FORBIDDEN if !Self::forbidden_is_rate_limit(&response) => Err(
                GithubError::WriteDenied(format!("Contents API PUT {path} returned 403")),
            ),
            reqwest::StatusCode::NOT_FOUND => {
                match self
                    .write_refusal_behind_404(
                        repo,
                        Some(token),
                        &format!("Contents API PUT {path}"),
                    )
                    .await
                {
                    Some(refusal) => Err(refusal),
                    None => Err(GithubError::Api {
                        status: 404,
                        message: format!("Contents API PUT {path}: not found"),
                    }),
                }
            }
            other => Err(GithubError::Api {
                status: other.as_u16(),
                message: format!("Contents API PUT {path}"),
            }),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use wiremock::matchers::{body_partial_json, header, method, path};
    use wiremock::{Mock, MockServer, Request, ResponseTemplate};

    #[tokio::test]
    async fn creates_on_the_default_branch_without_sha_or_branch() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/repos/example-org/empty/contents/README.md"))
            .and(header("Authorization", "Bearer user-token"))
            .and(body_partial_json(serde_json::json!({ "message": "Start" })))
            .respond_with(|req: &Request| {
                let body: serde_json::Value = serde_json::from_slice(&req.body).unwrap();
                if body.get("sha").is_some() || body.get("branch").is_some() {
                    ResponseTemplate::new(400)
                } else {
                    ResponseTemplate::new(201)
                        .set_body_json(serde_json::json!({ "content": { "sha": "s" } }))
                }
            })
            .expect(1)
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let outcome = client
            .create_file_if_absent(
                "example-org/empty",
                None,
                "README.md",
                "# x",
                "Start",
                "user-token",
            )
            .await
            .unwrap();
        assert_eq!(outcome, FileCreation::Created);
    }

    #[tokio::test]
    async fn an_existing_file_is_left_alone() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/repos/example-org/corpus/contents/README.md"))
            .respond_with(ResponseTemplate::new(422).set_body_json(serde_json::json!({
                "message": "Invalid request.\n\n\"sha\" wasn't supplied."
            })))
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let outcome = client
            .create_file_if_absent(
                "example-org/corpus",
                Some("main"),
                "README.md",
                "#",
                "m",
                "t",
            )
            .await
            .unwrap();
        assert_eq!(outcome, FileCreation::AlreadyThere);
    }

    #[tokio::test]
    async fn a_concurrent_first_commit_is_a_conflict() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/repos/example-org/empty/contents/README.md"))
            .respond_with(ResponseTemplate::new(409))
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let outcome = client
            .create_file_if_absent("example-org/empty", None, "README.md", "#", "m", "t")
            .await
            .unwrap();
        assert_eq!(outcome, FileCreation::Conflict);
    }

    #[tokio::test]
    async fn a_refused_write_is_write_denied() {
        let server = MockServer::start().await;
        Mock::given(method("PUT"))
            .and(path("/repos/example-org/empty/contents/README.md"))
            .respond_with(ResponseTemplate::new(403))
            .mount(&server)
            .await;

        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        let err = client
            .create_file_if_absent("example-org/empty", None, "README.md", "#", "m", "t")
            .await
            .unwrap_err();
        assert!(matches!(err, GithubError::WriteDenied(_)));
    }
}
