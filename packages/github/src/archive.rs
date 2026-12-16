//! Archive (tarball) API: download a whole repo at a ref in one request.
//!
//! Returns the raw gzipped-tar bytes; gzip/tar extraction stays in the caller
//! (the corpus domain layer parses each law's `implements` and discards bodies
//! one at a time, so a large corpus archive never materialises in full).

use bytes::Bytes;

use crate::client::GithubClient;
use crate::error::{GithubError, Result};

impl GithubClient {
    /// Download the repo at `git_ref` via the tarball endpoint
    /// (`GET /repos/{repo}/tarball/{ref}`) and return the raw response bytes.
    ///
    /// GitHub answers with a 302 to a short-lived codeload URL (carrying its
    /// own token), which reqwest follows automatically — so this works for
    /// private repos with just the Bearer token on the initial request.
    #[tracing::instrument(name = "gh_http", skip_all, fields(method = "GET", kind = "tarball", repo = %repo))]
    pub async fn fetch_tarball(
        &self,
        repo: &str,
        git_ref: &str,
        token: Option<&str>,
    ) -> Result<Bytes> {
        let response = self.request_tarball(repo, git_ref, token).await?;
        response
            .bytes()
            .await
            .map_err(|e| GithubError::Transport(format!("failed to read archive body: {e}")))
    }

    /// [`Self::fetch_tarball`] that stops reading once the archive grows past
    /// `max_bytes`, and then returns `Ok(None)`.
    ///
    /// # Errors
    ///
    /// As [`Self::fetch_tarball`].
    #[tracing::instrument(name = "gh_http", skip_all, fields(method = "GET", kind = "tarball"))]
    pub async fn fetch_tarball_limited(
        &self,
        repo: &str,
        git_ref: &str,
        token: Option<&str>,
        max_bytes: u64,
    ) -> Result<Option<Bytes>> {
        let mut response = self.request_tarball(repo, git_ref, token).await?;
        if response.content_length().is_some_and(|len| len > max_bytes) {
            return Ok(None);
        }
        let mut body = bytes::BytesMut::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|e| GithubError::Transport(format!("failed to read archive body: {e}")))?
        {
            if body.len() as u64 + chunk.len() as u64 > max_bytes {
                return Ok(None);
            }
            body.extend_from_slice(&chunk);
        }
        Ok(Some(body.freeze()))
    }

    async fn request_tarball(
        &self,
        repo: &str,
        git_ref: &str,
        token: Option<&str>,
    ) -> Result<reqwest::Response> {
        let url = format!("{}/repos/{}/tarball/{}", self.api_base, repo, git_ref);
        let headers = self.default_headers(token)?;
        let response = self
            .client
            .get(&url)
            .headers(headers)
            .send()
            .await
            .map_err(|e| GithubError::Transport(format!("GitHub archive request failed: {e}")))?;
        self.track_rate_limit(&response);

        if !response.status().is_success() {
            let status = response.status().as_u16();
            let body = response.text().await.unwrap_or_default();
            return Err(GithubError::Api {
                status,
                message: format!("archive API for {repo}@{git_ref}: {body}"),
            });
        }
        Ok(response)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use crate::client::GithubClient;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    async fn serve(body: Vec<u8>) -> (MockServer, GithubClient) {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/repos/example-org/corpus/tarball/main"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body))
            .expect(1)
            .mount(&server)
            .await;
        let client = GithubClient::from_base(Some(&server.uri())).unwrap();
        (server, client)
    }

    #[tokio::test]
    async fn reads_an_archive_within_the_limit() {
        let (_server, client) = serve(vec![7; 1000]).await;
        let bytes = client
            .fetch_tarball_limited("example-org/corpus", "main", Some("t"), 1000)
            .await
            .unwrap();
        assert_eq!(bytes.map(|b| b.len()), Some(1000));
    }

    #[tokio::test]
    async fn stops_at_an_archive_over_the_limit() {
        let (_server, client) = serve(vec![7; 1001]).await;
        let bytes = client
            .fetch_tarball_limited("example-org/corpus", "main", Some("t"), 1000)
            .await
            .unwrap();
        assert!(bytes.is_none());
    }
}
