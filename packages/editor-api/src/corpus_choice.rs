//! Choosing the corpus of a new traject: the repositories a user can pick
//! ([`repo_options`]), a read-only check of a picked repository ([`check`]),
//! and setting up a repository that has no commits yet
//! ([`set_up_if_empty`], called only from `trajects::create`).
//!
//! The two handlers run unprompted while the create form is open, so neither
//! ever answers 428: the editor turns every 428 on `/api/*` into the GitHub
//! connect flow, which would navigate away from the form. A missing or
//! expired link is reported as data instead.
//!
//! Repository names can be private. They are not logged here: a log line
//! carries the kind of a GitHub failure, never its message, which names the
//! repository. Every response carries `Cache-Control: no-store`, and each
//! request builds its own GitHub client, so nothing one user's token learned
//! answers another user.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::{Extension, Json};
use regelrecht_github::{FileCreation, GithubClient, GithubError, RepoAccessError};
use serde::{Deserialize, Serialize};

use crate::accounts::AccountRecord;
use crate::credentials::{NewRepoToken, OwnLink, TrajectCredentials, not_configured_message};
use crate::error::{ErrorCode, HandlerError};
use crate::state::AppState;
use crate::trajects::{
    CENTRAL_WRITABLE_OWNER, CENTRAL_WRITABLE_REPO, repo_client, valid_branch_name, valid_repo_path,
    validate_repo_coords,
};

/// Pages of 100 repositories read for the picker.
const MAX_REPO_PAGES: u32 = 5;
/// Pages of 100 branches read for the base-branch picker.
const MAX_BRANCH_PAGES: u32 = 5;
/// Versions the check loads in the engine.
const MAX_CHECKED_VERSIONS: usize = 500;
/// Above this many bytes of files in the tree, the archive is not downloaded
/// and only the counts from the tree are reported. The archive holds the whole
/// repository, not just the subpath.
const MAX_REPO_BYTES: u64 = 64 * 1024 * 1024;
/// The most archive bytes read; past this the download stops.
const MAX_ARCHIVE_BYTES: u64 = 24 * 1024 * 1024;
/// Larger versions are not loaded.
const MAX_VERSION_BYTES: u64 = 2 * 1024 * 1024;
/// Budget for listing the tree.
const TREE_TIMEOUT: Duration = Duration::from_secs(20);
/// Budget for downloading the archive.
const ARCHIVE_TIMEOUT: Duration = Duration::from_secs(20);
/// Budget for unpacking the archive and loading the versions.
const LOAD_BUDGET: Duration = Duration::from_secs(15);
/// Longest refusal reason passed on per version.
const MAX_REASON_CHARS: usize = 300;
/// The folder file of a freshly set-up subpath: Git keeps no empty folders.
const FOLDER_KEEP_FILE: &str = ".gitkeep";

const README: &str = "# Corpus\n\nDeze repository bevat regelwerken voor \
     [RegelRecht](https://regelrecht.rijks.app). Ze is ingericht door de editor \
     bij het aanmaken van een traject.\n";

/// What kind of failure `e` is, for a log line: the error's message names the
/// repository, which can be private.
fn failure_kind(e: &GithubError) -> String {
    match e {
        GithubError::Api { status, .. } => format!("api {status}"),
        GithubError::Transport(_) => "transport".to_string(),
        GithubError::Conflict(_) => "conflict".to_string(),
        GithubError::WriteDenied(_) => "write denied".to_string(),
        GithubError::RepoNotAccessible { .. } => "not accessible".to_string(),
        GithubError::InvalidToken(_) => "invalid token".to_string(),
        GithubError::Decode(_) => "decode".to_string(),
        GithubError::Config(_) => "config".to_string(),
    }
}

fn no_store<T: Serialize>(body: T) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

// ---------------------------------------------------------------------------
// GET /api/trajects/corpus-options
// ---------------------------------------------------------------------------

/// The state of the acting user's own GitHub link.
#[derive(Debug, Serialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum LinkState {
    Linked,
    Missing,
    Expired,
    /// This deployment has no GitHub OAuth integration.
    Unconfigured,
}

#[derive(Debug, Serialize)]
pub struct RepoOption {
    pub owner: String,
    pub name: String,
    pub private: bool,
    pub default_branch: String,
    /// Name, description or topics suggest a corpus of regelwerken.
    pub likely_corpus: bool,
}

#[derive(Debug, Serialize)]
pub struct RepoOptions {
    pub link: LinkState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub github_login: Option<String>,
    /// Likely corpora first, then the rest, each most recently pushed first.
    /// Never the central corpus, which is a choice of its own.
    pub repos: Vec<RepoOption>,
    /// False when the page limit cut the list short.
    pub complete: bool,
    /// Set when GitHub could not be asked; `repos` is then empty because
    /// nothing could be listed, not because nothing was found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

fn looks_like_corpus(repo: &regelrecht_github::UserRepo) -> bool {
    const HINTS: [&str; 3] = ["corpus", "regelrecht", "regelwerk"];
    let hit = |text: &str| {
        let text = text.to_lowercase();
        HINTS.iter().any(|h| text.contains(h))
    };
    hit(&repo.name)
        || repo.description.as_deref().is_some_and(hit)
        || repo.topics.iter().any(|t| hit(t))
}

fn is_central(owner: &str, repo: &str) -> bool {
    owner.eq_ignore_ascii_case(CENTRAL_WRITABLE_OWNER)
        && repo.eq_ignore_ascii_case(CENTRAL_WRITABLE_REPO)
}

/// GET /api/trajects/corpus-options — the repositories the acting user's own
/// linked GitHub account can push to. Only the user's own token is used,
/// whatever the deployment does for writes.
///
/// # Errors
///
/// A 503 when the GitHub client cannot be built. Every other outcome,
/// GitHub failing included, is a 200 that says what happened.
pub async fn repo_options(
    State(state): State<AppState>,
    Extension(account): Extension<AccountRecord>,
    headers: axum::http::HeaderMap,
) -> Result<Response, HandlerError> {
    let creds = TrajectCredentials::new(&state, account.id, &headers);
    let link = match creds.own_link() {
        OwnLink::Linked(link) => link,
        other => {
            let link = match other {
                OwnLink::Expired => LinkState::Expired,
                OwnLink::Unconfigured => LinkState::Unconfigured,
                _ => LinkState::Missing,
            };
            return Ok(no_store(RepoOptions {
                link,
                github_login: None,
                repos: Vec::new(),
                complete: true,
                error: None,
            }));
        }
    };
    let client = repo_client(&state)?;
    let listed = client
        .list_pushable_repos(link.access_token(), MAX_REPO_PAGES)
        .await;
    let github_login = Some(link.github_login().to_string());
    let list = match listed {
        Ok(list) => list,
        Err(GithubError::Api { status: 401, .. }) => {
            return Ok(no_store(RepoOptions {
                link: LinkState::Expired,
                github_login,
                repos: Vec::new(),
                complete: true,
                error: None,
            }));
        }
        Err(e) => {
            tracing::warn!(kind = %failure_kind(&e), "listing the user's repositories failed");
            return Ok(no_store(RepoOptions {
                link: LinkState::Linked,
                github_login,
                repos: Vec::new(),
                complete: false,
                error: Some("GitHub gaf geen lijst van repositories terug.".to_string()),
            }));
        }
    };
    let mut repos: Vec<RepoOption> = list
        .repos
        .into_iter()
        .filter(|r| !is_central(&r.owner, &r.name))
        .map(|r| RepoOption {
            likely_corpus: looks_like_corpus(&r),
            owner: r.owner,
            name: r.name,
            private: r.private,
            default_branch: r.default_branch,
        })
        .collect();
    // Stable, so GitHub's most-recently-pushed order holds within each group.
    repos.sort_by_key(|r| !r.likely_corpus);
    Ok(no_store(RepoOptions {
        link: LinkState::Linked,
        github_login,
        repos,
        complete: list.complete,
        error: None,
    }))
}

// ---------------------------------------------------------------------------
// POST /api/trajects/corpus-check
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct CorpusCheckRequest {
    pub repo_owner: String,
    pub repo_name: String,
    /// Omitted: the repository's default branch.
    #[serde(default)]
    pub base_branch: Option<String>,
    /// Omitted or empty: the repository root.
    #[serde(default)]
    pub repo_path: Option<String>,
}

/// A version the engine refuses, and why: the editor opens it, but it cannot
/// be executed.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct VersionFailure {
    pub path: String,
    pub reason: String,
}

/// What the check found in a repository that has commits.
#[derive(Debug, Serialize)]
pub struct RepoReport {
    pub private: bool,
    pub default_branch: String,
    /// The branch that was checked: the requested one, or the default branch.
    /// Not `base_branch`, which the flattened answer already uses for the
    /// request's echo.
    pub checked_branch: String,
    pub branches: Vec<String>,
    pub branches_complete: bool,
    /// Regelwerken (law directories) under the subpath.
    pub regelwerken: usize,
    /// Versions (law files) under the subpath.
    pub versions: usize,
    /// Versions loaded in the engine. Fewer than `versions` when the archive
    /// was too large or could not be read, or time ran out.
    pub checked: usize,
    /// Checked versions the engine refuses; they cannot be executed.
    /// They do not stop a traject from being created.
    pub failures: Vec<VersionFailure>,
    /// Every version was checked. When false, the counts of failures cover
    /// only the checked ones.
    pub complete: bool,
    /// Set when nothing was found under the subpath but regelwerken sit
    /// elsewhere in the repository: the subpath that holds them. Empty means
    /// the repository root.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested_path: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum CheckOutcome {
    /// The repository can be used; see the report for what it holds.
    Ready(RepoReport),
    /// The repository has no commits. Creating the traject sets it up, with
    /// the acting user's own token; `setup_link` says whether they have one.
    Empty {
        private: bool,
        default_branch: String,
        setup_link: LinkState,
    },
    /// The deployment writes with the user's own token and there is none.
    NeedsLink { expired: bool },
    /// The traject cannot be created on this choice.
    Blocked { message: String },
    /// The check could not be completed; this says nothing about the repo.
    Unavailable { message: String },
}

/// The answer of [`check`], with the choice it is about, so the form can
/// tell an answer to an older choice from the current one.
#[derive(Debug, Serialize)]
pub struct CorpusCheck {
    pub repo_owner: String,
    pub repo_name: String,
    pub base_branch: Option<String>,
    pub repo_path: Option<String>,
    #[serde(flatten)]
    pub outcome: CheckOutcome,
}

fn blocked(message: impl Into<String>) -> CheckOutcome {
    CheckOutcome::Blocked {
        message: message.into(),
    }
}

fn unavailable(message: impl Into<String>) -> CheckOutcome {
    CheckOutcome::Unavailable {
        message: message.into(),
    }
}

/// POST /api/trajects/corpus-check — what a traject on this repository would
/// find. Read-only: nothing is written to GitHub or the database. `create`
/// repeats every check that decides whether it goes ahead.
///
/// # Errors
///
/// A 400 for malformed coordinates, branch or path (the same rules as
/// `create`), a 500 when the credentials cannot be resolved, a 503 when the
/// GitHub client cannot be built. Never a 428.
pub async fn check(
    State(state): State<AppState>,
    Extension(account): Extension<AccountRecord>,
    headers: axum::http::HeaderMap,
    Json(req): Json<CorpusCheckRequest>,
) -> Result<Response, HandlerError> {
    let owner = req.repo_owner.trim();
    let repo = req.repo_name.trim();
    let auth_ref = validate_repo_coords(owner, repo)?;
    let base_branch = req
        .base_branch
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    if let Some(b) = base_branch
        && !valid_branch_name(b)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "base_branch bevat tekens die niet zijn toegestaan in een git branch-naam".to_string(),
        )
            .into());
    }
    let repo_path = req
        .repo_path
        .as_deref()
        .map(|p| p.trim().trim_matches('/'))
        .filter(|s| !s.is_empty());
    if let Some(p) = repo_path
        && !valid_repo_path(p)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            "repo_path moet een relatief pad zijn zonder '..' segmenten".to_string(),
        )
            .into());
    }

    let creds = TrajectCredentials::new(&state, account.id, &headers);
    let outcome = match creds.new_repo_token(&auth_ref).await? {
        NewRepoToken::NotLinked { expired } => CheckOutcome::NeedsLink { expired },
        NewRepoToken::NotConfigured { env_name } => blocked(not_configured_message(&env_name)),
        NewRepoToken::Service(token) => {
            let client = repo_client(&state)?;
            let target = Target::new(owner, repo, base_branch, repo_path);
            inspect(&client, &token, false, &target, &creds).await
        }
        NewRepoToken::User(token) => {
            let client = repo_client(&state)?;
            let target = Target::new(owner, repo, base_branch, repo_path);
            inspect(&client, &token, true, &target, &creds).await
        }
    };
    Ok(no_store(CorpusCheck {
        repo_owner: owner.to_string(),
        repo_name: repo.to_string(),
        base_branch: base_branch.map(str::to_string),
        repo_path: repo_path.map(str::to_string),
        outcome,
    }))
}

/// The repository and branch a check is about.
struct Target<'a> {
    owner: &'a str,
    repo: &'a str,
    full: String,
    base_branch: Option<&'a str>,
    repo_path: &'a str,
}

impl<'a> Target<'a> {
    fn new(
        owner: &'a str,
        repo: &'a str,
        base_branch: Option<&'a str>,
        repo_path: Option<&'a str>,
    ) -> Self {
        Self {
            owner,
            repo,
            full: format!("{owner}/{repo}"),
            base_branch,
            repo_path: repo_path.unwrap_or(""),
        }
    }
}

fn access_outcome(err: &RepoAccessError, user_token: bool) -> CheckOutcome {
    match err {
        RepoAccessError::RepoNotFound => {
            blocked("Deze repository bestaat niet, of je hebt er geen toegang toe.")
        }
        RepoAccessError::NoPushAccess => blocked(if user_token {
            "Je GitHub-account heeft geen schrijftoegang tot deze repository."
        } else {
            "Het token van de beheerder heeft geen schrijftoegang tot deze repository."
        }),
        RepoAccessError::BranchNotFound => blocked("Deze branch bestaat niet in de repository."),
        RepoAccessError::Unauthorized if user_token => CheckOutcome::NeedsLink { expired: true },
        RepoAccessError::Unauthorized => {
            blocked("GitHub weigert het token van de beheerder voor deze repository.")
        }
        RepoAccessError::Transport(_) | RepoAccessError::Other(_) => {
            unavailable("GitHub gaf geen antwoord; de repository is niet gecontroleerd.")
        }
    }
}

fn setup_link(creds: &TrajectCredentials<'_>) -> LinkState {
    match creds.own_link() {
        OwnLink::Linked(_) => LinkState::Linked,
        OwnLink::Expired => LinkState::Expired,
        OwnLink::Missing => LinkState::Missing,
        OwnLink::Unconfigured => LinkState::Unconfigured,
    }
}

async fn inspect(
    client: &GithubClient,
    token: &str,
    user_token: bool,
    target: &Target<'_>,
    creds: &TrajectCredentials<'_>,
) -> CheckOutcome {
    let info = match client
        .check_push_access(target.owner, target.repo, token)
        .await
    {
        Ok(info) => info,
        Err(e) => return access_outcome(&e, user_token),
    };
    let branches = match client
        .list_branches(&target.full, Some(token), MAX_BRANCH_PAGES)
        .await
    {
        Ok(branches) => branches,
        Err(e) => {
            tracing::warn!(kind = %failure_kind(&e), "listing branches for the corpus check failed");
            return unavailable("De branches van de repository konden niet worden opgehaald.");
        }
    };
    if branches.names.is_empty() && branches.complete {
        if let Some(base) = target.base_branch
            && base != info.default_branch
        {
            return blocked(empty_repo_base_message(&info.default_branch));
        }
        return CheckOutcome::Empty {
            private: info.is_private,
            default_branch: info.default_branch,
            setup_link: setup_link(creds),
        };
    }
    let base_branch = target
        .base_branch
        .map_or_else(|| info.default_branch.clone(), str::to_string);
    if !branches.names.contains(&base_branch) {
        let exists = !branches.complete
            && client
                .branch_exists(&target.full, &base_branch, Some(token))
                .await
                .unwrap_or(false);
        if !exists {
            return blocked(format!(
                "De branch '{base_branch}' bestaat niet in deze repository."
            ));
        }
    }

    let (paths, repo_bytes) = match list_files(client, token, &target.full, &base_branch).await {
        Ok(listed) => listed,
        Err(outcome) => return outcome,
    };

    let versions = law_versions(&paths, target.repo_path);
    let regelwerken = versions
        .iter()
        .map(|v| v.law_id.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    let suggested_path = if versions.is_empty() {
        suggest_path(&paths, target.repo_path)
    } else {
        None
    };
    let to_check: HashSet<String> = versions
        .iter()
        .take(MAX_CHECKED_VERSIONS)
        .map(|v| v.path.clone())
        .collect();
    let loaded = if to_check.is_empty() || repo_bytes > MAX_REPO_BYTES {
        Loaded::default()
    } else {
        load_from_archive(client, token, &target.full, &base_branch, to_check).await
    };
    RepoReport {
        private: info.is_private,
        default_branch: info.default_branch,
        checked_branch: base_branch,
        branches: branches.names,
        branches_complete: branches.complete,
        regelwerken,
        versions: versions.len(),
        checked: loaded.checked,
        complete: loaded.checked == versions.len(),
        failures: loaded.failures,
        suggested_path,
    }
    .into()
}

/// The paths in the tree at `git_ref`, and the bytes they add up to.
async fn list_files(
    client: &GithubClient,
    token: &str,
    repo: &str,
    git_ref: &str,
) -> Result<(Vec<String>, u64), CheckOutcome> {
    let tree = tokio::time::timeout(
        TREE_TIMEOUT,
        client.list_tree_files(repo, git_ref, Some(token)),
    )
    .await;
    match tree {
        Ok(Ok(Some(entries))) => {
            let bytes = entries.iter().filter_map(|e| e.size).sum();
            Ok((entries.into_iter().map(|e| e.path).collect(), bytes))
        }
        Ok(Err(e)) => {
            tracing::warn!(kind = %failure_kind(&e), "listing the tree for the corpus check failed");
            Err(unavailable(
                "De bestanden van de repository konden niet worden opgehaald, of het zijn er \
                 te veel om in één keer te controleren.",
            ))
        }
        // A fresh client has no ETag to be answered with 304.
        Ok(Ok(None)) | Err(_) => Err(unavailable("Het ophalen van de bestanden duurde te lang.")),
    }
}

impl From<RepoReport> for CheckOutcome {
    fn from(report: RepoReport) -> Self {
        Self::Ready(report)
    }
}

/// One version of a regelwerk as the traject index will see it.
#[derive(Debug, PartialEq, Eq)]
struct LawVersion {
    path: String,
    law_id: String,
}

/// The law files under `repo_path`, by the rule the traject index uses
/// ([`regelrecht_corpus::github::law_id_of_path`]), sorted by path.
fn law_versions(paths: &[String], repo_path: &str) -> Vec<LawVersion> {
    let mut out: Vec<LawVersion> = paths
        .iter()
        .filter_map(|path| {
            regelrecht_corpus::github::law_id_of_path(path, repo_path).map(|law_id| LawVersion {
                law_id: law_id.to_string(),
                path: path.clone(),
            })
        })
        .collect();
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// The subpath that holds the most dated law files
/// (`{subpath}/{layer}/{law_id}/{YYYY-MM-DD}.yaml`), when it is not
/// `current` and is a valid subpath. Empty means the repository root.
fn suggest_path(paths: &[String], current: &str) -> Option<String> {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for path in paths {
        if regelrecht_corpus::source_map::extract_date_from_path(path).is_none() {
            continue;
        }
        let segments: Vec<&str> = path.split('/').collect();
        let Some(prefix_len) = segments.len().checked_sub(3) else {
            continue;
        };
        let prefix = segments[..prefix_len].join("/");
        if regelrecht_corpus::github::law_id_of_path(path, &prefix).is_none() {
            continue;
        }
        *counts.entry(prefix).or_default() += 1;
    }
    counts
        .into_iter()
        .filter(|(prefix, _)| prefix != current && valid_repo_path(prefix))
        // `max_by_key` keeps the last maximum; reversing keeps the first, so
        // a tie goes to the alphabetically first subpath.
        .rev()
        .max_by_key(|(_, count)| *count)
        .map(|(prefix, _)| prefix)
}

/// Why the engine refuses `content`, or `None` when it loads. The editor
/// loads a version through the same engine call (`loadLaw` in WASM) and
/// shows a refused one as a regelwerk that cannot be executed. Each version
/// is loaded on its own here, so a refusal that needs other regelwerken to
/// show is not seen.
fn engine_refusal(content: &str) -> Option<String> {
    let mut engine = regelrecht_engine::LawExecutionService::new();
    engine.load_law(content).err().map(|e| {
        let reason = e.to_string();
        if reason.chars().count() > MAX_REASON_CHARS {
            let cut: String = reason.chars().take(MAX_REASON_CHARS).collect();
            format!("{cut}…")
        } else {
            reason
        }
    })
}

#[derive(Debug, Default)]
struct Loaded {
    checked: usize,
    failures: Vec<VersionFailure>,
}

/// Download the repository at `git_ref` as one archive and load the versions
/// in `wanted` in the engine. The download is bounded in bytes and time, and
/// the unpacking and loading run on a blocking thread that stops when the
/// budget runs out. A version not reached is not counted as checked.
async fn load_from_archive(
    client: &GithubClient,
    token: &str,
    repo: &str,
    git_ref: &str,
    wanted: HashSet<String>,
) -> Loaded {
    let download = tokio::time::timeout(
        ARCHIVE_TIMEOUT,
        client.fetch_tarball_limited(repo, git_ref, Some(token), MAX_ARCHIVE_BYTES),
    )
    .await;
    let bytes = match download {
        Ok(Ok(Some(bytes))) => bytes,
        Ok(Ok(None)) => {
            tracing::info!("the archive for the corpus check is over its limit");
            return Loaded::default();
        }
        Ok(Err(e)) => {
            tracing::warn!(kind = %failure_kind(&e), "downloading the archive for the corpus check failed");
            return Loaded::default();
        }
        Err(_) => {
            tracing::warn!("downloading the archive for the corpus check timed out");
            return Loaded::default();
        }
    };

    let stop = Arc::new(AtomicBool::new(false));
    let shared = Arc::new(Mutex::new(Loaded::default()));
    let task = {
        let stop = Arc::clone(&stop);
        let shared = Arc::clone(&shared);
        tokio::task::spawn_blocking(move || {
            let limits = regelrecht_corpus::github::WalkLimits {
                max_entry_bytes: MAX_VERSION_BYTES,
                max_unpacked_bytes: MAX_REPO_BYTES,
                stop: Some(&stop),
            };
            regelrecht_corpus::github::walk_yaml_in_tar_gz(
                &bytes,
                &limits,
                |path| wanted.contains(path),
                |path, content| {
                    if stop.load(Ordering::Relaxed) {
                        return;
                    }
                    let refusal = engine_refusal(&content);
                    let mut loaded = shared.lock().unwrap_or_else(|p| p.into_inner());
                    loaded.checked += 1;
                    if let Some(reason) = refusal {
                        loaded.failures.push(VersionFailure {
                            path: path.to_string(),
                            reason,
                        });
                    }
                },
            )
        })
    };
    match tokio::time::timeout(LOAD_BUDGET, task).await {
        Ok(Ok(Ok(_))) => {}
        Ok(Ok(Err(_))) => tracing::warn!("the archive for the corpus check could not be read"),
        Ok(Err(_)) => tracing::warn!("loading the versions for the corpus check panicked"),
        Err(_) => {
            stop.store(true, Ordering::Relaxed);
            tracing::info!("loading the versions for the corpus check ran out of time");
        }
    }
    let mut loaded = std::mem::take(&mut *shared.lock().unwrap_or_else(|p| p.into_inner()));
    loaded.failures.sort_by(|a, b| a.path.cmp(&b.path));
    loaded
}

// ---------------------------------------------------------------------------
// Setting up an empty repository (on create only)
// ---------------------------------------------------------------------------

/// Why an empty repository cannot get `default_branch`'s other branch as its
/// base; the check and `create` give the same reason.
fn empty_repo_base_message(default_branch: &str) -> String {
    format!(
        "Deze repository is nog leeg. Bij het inrichten krijgt ze haar standaardbranch \
         '{default_branch}'; kies die als basis."
    )
}

fn setup_refusal(message: &str) -> HandlerError {
    (StatusCode::FORBIDDEN, message.to_string()).into()
}

fn setup_github_error(e: &GithubError) -> HandlerError {
    match e {
        GithubError::WriteDenied(_) | GithubError::RepoNotAccessible { .. } => setup_refusal(
            "Je GitHub-account mag niet schrijven in deze lege repository, dus die kon niet \
             worden ingericht. Het traject is niet aangemaakt.",
        ),
        GithubError::Transport(_) => HandlerError::unavailable(
            ErrorCode::GithubUnreachable,
            "kon GitHub niet bereiken om de lege repository in te richten",
        ),
        _ => (
            StatusCode::BAD_GATEWAY,
            "onverwacht antwoord van GitHub bij het inrichten van de lege repository".to_string(),
        )
            .into(),
    }
}

/// When `owner/repo` has no commits, make its first ones: a README at the
/// root and, for a subpath, a file that creates that folder, both on the
/// default branch and with the acting user's own linked token. A repository
/// with commits is left alone, so after this returns the caller validates the
/// base branch again and reports what it finds.
///
/// Safe to run twice or at the same time: files are only created where none
/// exist, a first commit someone else made at the same moment ends the setup,
/// and a repository with any commit (also a setup that stopped halfway) is not
/// touched again. Two creates at the same moment can both find the repository
/// empty; the second then finds the README there and leaves the setup to the
/// first. The folder is not needed to work in the traject (the first
/// save creates it), so a failure on it is logged and the setup goes on.
///
/// # Errors
///
/// A 403 without a usable link of the user's own, or when their account may
/// not push to the repository; a 400 when `base_branch` is not the default
/// branch the setup creates; a 503 or 502 when GitHub does not answer as
/// expected.
pub(crate) async fn set_up_if_empty(
    client: &GithubClient,
    creds: &TrajectCredentials<'_>,
    preflight_token: &str,
    owner: &str,
    repo: &str,
    base_branch: &str,
    repo_path: Option<&str>,
) -> Result<(), HandlerError> {
    let full = format!("{owner}/{repo}");
    if !is_empty(client, &full, preflight_token).await? {
        return Ok(());
    }
    let link = match creds.own_link() {
        OwnLink::Linked(link) => link,
        OwnLink::Expired => {
            return Err(setup_refusal(
                "Deze repository is nog leeg. Je GitHub-koppeling is verlopen; koppel je \
                 account opnieuw, dan richt de editor de repository in met jouw account.",
            ));
        }
        OwnLink::Missing | OwnLink::Unconfigured => {
            return Err(setup_refusal(
                "Deze repository is nog leeg. Koppel je GitHub-account, dan richt de editor \
                 de repository in met jouw account.",
            ));
        }
    };
    let token = link.access_token();
    let info = client
        .check_push_access(owner, repo, token)
        .await
        .map_err(|e| match e {
            RepoAccessError::NoPushAccess | RepoAccessError::RepoNotFound => setup_refusal(
                "Deze repository is nog leeg, en je GitHub-account mag er niet in schrijven. \
                 Het traject is niet aangemaakt.",
            ),
            other => crate::trajects::repo_access_error_to_status(&other, owner, repo, ""),
        })?;
    if base_branch != info.default_branch {
        return Err((
            StatusCode::BAD_REQUEST,
            empty_repo_base_message(&info.default_branch),
        )
            .into());
    }
    if !is_empty(client, &full, token).await? {
        return Ok(());
    }

    let created = client
        .create_file_if_absent(
            &full,
            None,
            "README.md",
            README,
            "Repository ingericht voor RegelRecht",
            token,
        )
        .await
        .map_err(|e| setup_github_error(&e))?;
    if created != FileCreation::Created {
        return Ok(());
    }
    if let Some(path) = repo_path.filter(|p| !p.is_empty()) {
        let folder = client
            .create_file_if_absent(
                &full,
                Some(&info.default_branch),
                &format!("{path}/{FOLDER_KEEP_FILE}"),
                "",
                "Map voor de regelwerken",
                token,
            )
            .await;
        if let Err(e) = folder {
            tracing::warn!(
                kind = %failure_kind(&e),
                "creating the regelwerken folder in a new repository failed"
            );
        }
    }
    Ok(())
}

pub(crate) async fn is_empty(
    client: &GithubClient,
    repo: &str,
    token: &str,
) -> Result<bool, HandlerError> {
    let branches = client
        .list_branches(repo, Some(token), 1)
        .await
        .map_err(|e| {
            tracing::warn!(
                kind = %failure_kind(&e),
                "listing branches to detect an empty repository failed"
            );
            HandlerError::unavailable(
                ErrorCode::GithubUnreachable,
                "kon niet vaststellen of de repository leeg is",
            )
        })?;
    Ok(branches.names.is_empty() && branches.complete)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn paths(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn versions_follow_the_index_rule() {
        let tree = paths(&[
            "README.md",
            "regulation/nl/wet/wet_a/2025-01-01.yaml",
            "regulation/nl/wet/wet_a/2026-01-01.yaml",
            "regulation/nl/ministeriele_regeling/regeling_b/2025-01-01.yaml",
            "regulation/nl/wet/too_shallow.yaml",
            "annotations/wet_a/annotations.yaml",
            "other/wet/wet_c/2025-01-01.yaml",
        ]);
        let versions = law_versions(&tree, "regulation/nl");
        assert_eq!(versions.len(), 3);
        let ids: BTreeSet<_> = versions.iter().map(|v| v.law_id.as_str()).collect();
        assert_eq!(ids, BTreeSet::from(["wet_a", "regeling_b"]));
    }

    #[test]
    fn root_excludes_the_notes_subtree() {
        let tree = paths(&[
            "wet/wet_a/2025-01-01.yaml",
            "annotations/wet_a/annotations.yaml",
        ]);
        assert_eq!(law_versions(&tree, "").len(), 1);
    }

    #[test]
    fn suggests_the_subpath_that_holds_regelwerken() {
        let tree = paths(&[
            "corpus/nl/wet/wet_a/2025-01-01.yaml",
            "corpus/nl/wet/wet_b/2025-01-01.yaml",
            "elders/wet/wet_c/2025-01-01.yaml",
            "config/settings/app/values.yaml",
        ]);
        assert_eq!(
            suggest_path(&tree, "regulation/nl"),
            Some("corpus/nl".to_string())
        );
    }

    #[test]
    fn suggests_the_root_and_never_the_current_path() {
        let tree = paths(&["wet/wet_a/2025-01-01.yaml"]);
        assert_eq!(suggest_path(&tree, "regulation/nl"), Some(String::new()));
        assert_eq!(suggest_path(&tree, ""), None);
    }

    #[test]
    fn nothing_to_suggest_without_dated_law_files() {
        let tree = paths(&["docs/readme/notes/x.yaml", "README.md"]);
        assert_eq!(suggest_path(&tree, "regulation/nl"), None);
    }

    #[test]
    fn engine_refuses_what_is_not_a_regelwerk_and_says_why() {
        assert!(engine_refusal("not: [valid").is_some());
        assert!(engine_refusal("foo: bar\n").is_some());
    }

    #[test]
    fn a_long_refusal_is_cut() {
        let long = format!("$id: x\n{}", "a: b\n".repeat(400));
        if let Some(reason) = engine_refusal(&long) {
            assert!(reason.chars().count() <= MAX_REASON_CHARS + 1);
        }
    }

    #[test]
    fn likely_corpora_are_recognised_by_name_description_or_topic() {
        let repo =
            |name: &str, description: Option<&str>, topics: &[&str]| regelrecht_github::UserRepo {
                owner: "example-org".to_string(),
                name: name.to_string(),
                private: false,
                default_branch: "main".to_string(),
                description: description.map(str::to_string),
                topics: topics.iter().map(|t| (*t).to_string()).collect(),
            };
        assert!(looks_like_corpus(&repo("gemeente-corpus", None, &[])));
        assert!(looks_like_corpus(&repo(
            "x",
            Some("Regelwerken van X"),
            &[]
        )));
        assert!(looks_like_corpus(&repo("x", None, &["regelrecht"])));
        assert!(!looks_like_corpus(&repo("website", Some("Onze site"), &[])));
    }
}
