//! Whether the calling member's own GitHub account may write to the repository
//! of a traject: `GET /api/trajects/{traject_ref}/repo-access`.
//!
//! # Why a member asks this
//!
//! A traject on a repository its creator chose has no server token: every
//! write authenticates as the member who makes it (see
//! [`crate::credentials`]). Membership of the traject and rights on the
//! repository are two separate lists, kept in two places, and nothing ties
//! them together. A member who was invited to the traject but never added to
//! the repository can open everything that comes from the central corpus,
//! edit it, and only finds out at the first save.
//!
//! This endpoint lets the editor find out when the traject opens. It asks
//! GitHub one question with the member's own token, `permissions.push` on the
//! repository, and reports the outcome as a [`RepoAccessStatus`].
//!
//! # What it does not do
//!
//! It checks the caller only. There is no check at invite time and no stored
//! GitHub login per member: whether an account may push is GitHub's to say,
//! and it can only be asked with that account's own token.
//!
//! [`RepoAccessStatus::Unknown`] is not a refusal. A check that could not be
//! completed (GitHub unreachable, a rate limit, a token GitHub rejects) says
//! nothing about the member's rights, and the editor shows nothing for it.

use axum::Json;
use axum::extract::{Extension, Path as UrlPath, State};
use regelrecht_github::RepoAccessError;
use serde::Serialize;
use tower_sessions::Session;

use crate::accounts::AccountRecord;
use crate::corpus_handlers::require_traject_corpus_with_scan_token;
use crate::credentials::{MemberWriteCredential, TrajectCredentials};
use crate::error::HandlerError;
use crate::state::AppState;
use crate::traject_corpus::TrajectCorpus;
use crate::traject_index_diagnosis::OwnSourceTarget;

/// What the check established about the caller's write access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RepoAccessStatus {
    /// Writes in this traject do not depend on the member's GitHub account:
    /// the repository has a server token, the source is not on GitHub, or
    /// this deployment does not write with user tokens.
    NotApplicable,
    /// Writes need the member's own GitHub account, and none is linked (or
    /// the link has expired).
    NotLinked,
    /// The linked account may push to the repository.
    Ok,
    /// The linked account cannot see the repository, or sees it without push
    /// rights.
    NoAccess,
    /// GitHub gave no usable answer. Not a refusal.
    Unknown,
}

/// The response of `GET /api/trajects/{traject_ref}/repo-access`.
#[derive(Debug, Serialize)]
pub struct TrajectRepoAccess {
    pub status: RepoAccessStatus,
    /// `owner/name` of the repository the traject writes to; `null` when
    /// that source is not on GitHub.
    pub repo: Option<String>,
    /// The linked GitHub login the check ran as; `null` unless the status is
    /// `ok`, `no_access` or `unknown`.
    pub github_login: Option<String>,
}

/// `GET /api/trajects/{traject_ref}/repo-access`
///
/// Behind the same membership guard as every other traject route. The
/// credential decision is [`TrajectCredentials::member_write_credential`], so
/// the check runs as exactly the account a save would authenticate as.
///
/// # Errors
///
/// The errors of the membership guard (400, 403, 404), and a 500 when the
/// feature flags that decide the user-token mode cannot be read. A failed
/// GitHub call is not an error but [`RepoAccessStatus::Unknown`].
pub async fn get_traject_repo_access(
    State(state): State<AppState>,
    session: Session,
    Extension(account): Extension<AccountRecord>,
    UrlPath(traject_ref): UrlPath<String>,
    headers: axum::http::HeaderMap,
) -> Result<Json<TrajectRepoAccess>, HandlerError> {
    let traject =
        require_traject_corpus_with_scan_token(&state, &session, &account, &headers, &traject_ref)
            .await?;

    let Some(target) = traject.own_source_target() else {
        return Ok(Json(TrajectRepoAccess {
            status: RepoAccessStatus::NotApplicable,
            repo: None,
            github_login: None,
        }));
    };
    let repo = Some(target.full_repo());

    let credential = member_write_credential(&state, &account, &headers, &traject).await?;
    let (status, github_login) = match credential {
        MemberWriteCredential::NotMemberBound => (RepoAccessStatus::NotApplicable, None),
        MemberWriteCredential::NotLinked => (RepoAccessStatus::NotLinked, None),
        MemberWriteCredential::Linked(linked) => (
            push_access(&traject, &target, linked.access_token()).await,
            Some(linked.github_login().to_string()),
        ),
    };
    Ok(Json(TrajectRepoAccess {
        status,
        repo,
        github_login,
    }))
}

/// The credential decision for the traject's writable-own backend.
async fn member_write_credential(
    state: &AppState,
    account: &AccountRecord,
    headers: &axum::http::HeaderMap,
    traject: &TrajectCorpus,
) -> Result<MemberWriteCredential, HandlerError> {
    let Some(entry) = traject.corpus.backends.get(&traject.writable_own_source_id) else {
        return Ok(MemberWriteCredential::NotMemberBound);
    };
    // A backend with its own credential never asks for the member's, so there
    // is no need to wait for its lock.
    if entry.writable {
        return Ok(MemberWriteCredential::NotMemberBound);
    }
    // Held for the synchronous capability probe only; no I/O under the guard.
    let backend = entry.backend.lock().await;
    TrajectCredentials::new(state, account.id, headers)
        .member_write_credential(&**backend, entry.writable)
        .await
}

/// Ask GitHub whether `token` may push to the traject's repository.
async fn push_access(
    traject: &TrajectCorpus,
    target: &OwnSourceTarget,
    token: &str,
) -> RepoAccessStatus {
    // From the traject's own settings, like its backend's client, so the
    // check reaches the host the save will write to.
    let client = match traject.corpus.github.client() {
        Ok(client) => client,
        Err(e) => {
            tracing::error!(
                traject = %target.traject_id,
                error = %e,
                "failed to build GitHub client for the repo access check"
            );
            return RepoAccessStatus::Unknown;
        }
    };
    let outcome = client
        .check_push_access(&target.owner, &target.repo, token)
        .await;
    let status = status_of(&outcome.map(|_| ()));
    tracing::debug!(
        traject = %target.traject_id,
        source_id = %target.source_id,
        status = ?status,
        "repo access check for the calling member"
    );
    status
}

/// What a repository lookup says about the member's write access.
fn status_of(outcome: &Result<(), RepoAccessError>) -> RepoAccessStatus {
    match outcome {
        Ok(()) => RepoAccessStatus::Ok,
        // GitHub answers a private repository the account has no rights on
        // with a 404, and one it may only read with `push: false`.
        Err(RepoAccessError::RepoNotFound | RepoAccessError::NoPushAccess) => {
            RepoAccessStatus::NoAccess
        }
        // A 401 or 403 on the lookup is a rejected token, a rate limit or an
        // organisation that has not approved the OAuth app. None of those is
        // "ask the owner to add your account".
        Err(
            RepoAccessError::Unauthorized
            | RepoAccessError::BranchNotFound
            | RepoAccessError::Transport(_)
            | RepoAccessError::Other(_),
        ) => RepoAccessStatus::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_invisible_or_read_only_repo_is_no_access() {
        for refusal in [RepoAccessError::RepoNotFound, RepoAccessError::NoPushAccess] {
            assert_eq!(status_of(&Err(refusal)), RepoAccessStatus::NoAccess);
        }
    }

    #[test]
    fn a_check_that_could_not_answer_is_unknown_not_a_refusal() {
        for failure in [
            RepoAccessError::Unauthorized,
            RepoAccessError::Transport("timeout".to_string()),
            RepoAccessError::Other("502".to_string()),
        ] {
            assert_eq!(status_of(&Err(failure)), RepoAccessStatus::Unknown);
        }
    }

    #[test]
    fn push_rights_are_ok() {
        assert_eq!(status_of(&Ok(())), RepoAccessStatus::Ok);
    }

    #[test]
    fn the_status_serializes_in_snake_case() {
        let body = serde_json::to_value(TrajectRepoAccess {
            status: RepoAccessStatus::NoAccess,
            repo: Some("example-org/corpus-example".to_string()),
            github_login: Some("example-member".to_string()),
        })
        .unwrap_or_default();
        assert_eq!(
            body,
            serde_json::json!({
                "status": "no_access",
                "repo": "example-org/corpus-example",
                "github_login": "example-member",
            })
        );
    }
}
