//! Commits API: what the last commit on a file did to it.

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::client::GithubClient;
use crate::compare::CompareFile;
use crate::error::{GithubError, Result};

#[derive(Debug, Deserialize)]
struct CommitEntry {
    sha: String,
}
#[derive(Debug, Deserialize)]
struct CommitDetail {
    #[serde(default)]
    files: Vec<CompareFile>,
}

impl GithubClient {
    /// How the most recent commit on `branch` that touched `path` changed it.
    /// `None` when no commit did, or when GitHub leaves the file out of the
    /// commit it names (a commit with very many files).
    ///
    /// # Errors
    ///
    /// The transport, status or decoding error of either of the two calls.
    #[tracing::instrument(name = "gh_http", skip_all, fields(method = "GET", kind = "file_history", repo = %repo))]
    pub async fn last_change_of_file(
        &self,
        repo: &str,
        branch: &str,
        path: &str,
        token: Option<&str>,
    ) -> Result<Option<CompareFile>> {
        let mut list = reqwest::Url::parse(&format!("{}/repos/{repo}/commits", self.api_base))
            .map_err(|e| GithubError::Transport(format!("invalid commits URL: {e}")))?;
        list.query_pairs_mut()
            .append_pair("sha", branch)
            .append_pair("path", path)
            .append_pair("per_page", "1");
        let commits: Vec<CommitEntry> = self.get_commits_json(list.as_str(), token).await?;
        let Some(last) = commits.into_iter().next() else {
            return Ok(None);
        };
        let url = format!("{}/repos/{repo}/commits/{}", self.api_base, last.sha);
        let commit: CommitDetail = self.get_commits_json(&url, token).await?;
        Ok(commit.files.into_iter().find(|f| f.filename == path))
    }

    async fn get_commits_json<T: DeserializeOwned>(
        &self,
        url: &str,
        token: Option<&str>,
    ) -> Result<T> {
        let headers = self.default_headers(token)?;
        let response = self
            .client
            .get(url)
            .headers(headers)
            .send()
            .await
            .map_err(|e| GithubError::Transport(format!("GitHub API request failed: {e}")))?;
        self.track_rate_limit(&response);
        let status = response.status();
        if !status.is_success() {
            return Err(GithubError::Api {
                status: status.as_u16(),
                message: format!("Commits API: {}", response.text().await.unwrap_or_default()),
            });
        }
        response
            .json()
            .await
            .map_err(|e| GithubError::Decode(format!("failed to parse commits response: {e}")))
    }
}
