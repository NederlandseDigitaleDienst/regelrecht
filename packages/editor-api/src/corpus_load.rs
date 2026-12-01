//! Loading the global corpus: in the background after startup, and again on
//! `POST /api/corpus/reload`.
//!
//! Startup does not wait for this. The state starts with the registry and the
//! GitHub settings, which need no network and which trajecten are created
//! from, and is marked as loading; until the first usable load, the global
//! routes answer [`ErrorCode::CorpusLoading`](crate::error::ErrorCode).
//!
//! Every load holds `AppState::reload_lock`, so two never overlap. The
//! sources load independently of each other. Their backends come first: a
//! GitHub source whose backend is not ready is reported as failed and left
//! out, so no law from it is listed that cannot be opened. The laws and the
//! backends are published in one step, and once there is a usable corpus,
//! only when nothing is lost by it (see [`loses_something`]).

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use regelrecht_corpus::error::CorpusError;
use regelrecht_corpus::source_map::{LoadedLaw, extract_date_from_path};
use regelrecht_corpus::{CorpusRegistry, GithubSettings, LoadedBodies, SourceType, Unread};
use regelrecht_shared::dates::today_str;
use tokio::sync::{Mutex, MutexGuard};

use crate::state::{AppState, BackendEntry, CorpusState};

/// The wait before the first retry of a failed load; it doubles after each.
pub const FIRST_RETRY: Duration = Duration::from_secs(5);
const MAX_RETRY: Duration = Duration::from_secs(60);

/// How often an incomplete corpus (a source that failed, a favourite without
/// its body) is tried again once it is available. Until it is, there is no
/// limit: without it the public library has nothing to show.
const INCOMPLETE_RETRIES: u32 = 5;

type Backends = HashMap<String, BackendEntry>;
/// Source id → why that source did not load completely.
type Failures = HashMap<String, String>;

/// Why a reload did not replace the corpus: the result was incomplete, and
/// would have lost something the current corpus has. Holds the sources that
/// failed, which is empty when only the bodies of some laws could not be
/// fetched.
#[derive(Debug)]
pub struct IncompleteLoad(pub HashMap<String, String>);

impl fmt::Display for IncompleteLoad {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the load was incomplete; sources that failed: {:?}",
            self.0
        )
    }
}

impl std::error::Error for IncompleteLoad {}

/// The waits between attempts: doubling, up to [`MAX_RETRY`].
struct Backoff {
    next: Duration,
}

impl Backoff {
    async fn wait(&mut self) {
        tokio::time::sleep(self.next).await;
        self.next = (self.next * 2).min(MAX_RETRY);
    }
}

/// Load the global corpus after startup: first until there is something to
/// serve, then the bodies of `favorites`, then whatever is still incomplete.
/// Waits `first_retry` before the first retry ([`FIRST_RETRY`] in the server).
pub async fn load_after_startup(
    state: AppState,
    favorites: HashSet<String>,
    first_retry: Duration,
) {
    let mut backoff = Backoff { next: first_retry };
    while !load_first(&state).await {
        backoff.wait().await;
    }

    if has_pending_favorite(&state.corpus.snapshot(), &favorites) {
        complete(&state, &favorites).await;
    }
    let mut backoff = Backoff { next: first_retry };
    for _ in 0..INCOMPLETE_RETRIES {
        if is_complete(&state.corpus.snapshot(), &favorites) {
            return;
        }
        backoff.wait().await;
        complete(&state, &favorites).await;
    }
    if !is_complete(&state.corpus.snapshot(), &favorites) {
        tracing::warn!("the global corpus stays incomplete until it is reloaded");
    }
}

/// One attempt at the first load. Returns whether the corpus is available,
/// which a manual reload can also have made it.
async fn load_first(state: &AppState) -> bool {
    let guard = state.reload_lock.lock().await;
    if !state.corpus.snapshot().loading {
        return true;
    }
    match reload(state, &guard, std::iter::empty()).await {
        Ok(laws) => {
            tracing::info!(laws, "the global corpus is available");
            true
        }
        Err(e) => {
            tracing::warn!(error = %e, "the global corpus could not be loaded");
            false
        }
    }
}

/// Load again to complete the corpus, unless it already is: a manual reload
/// may have done it during the wait for the lock.
async fn complete(state: &AppState, favorites: &HashSet<String>) {
    let guard = state.reload_lock.lock().await;
    if is_complete(&state.corpus.snapshot(), favorites) {
        return;
    }
    match reload(state, &guard, favorites.iter().cloned()).await {
        Ok(laws) => tracing::info!(laws, "loaded the global corpus again to complete it"),
        Err(e) => tracing::warn!(error = %e, "failed to complete the global corpus"),
    }
}

/// Whether every source loaded, and every favourite that is in the corpus
/// has its body.
fn is_complete(corpus: &CorpusState, favorites: &HashSet<String>) -> bool {
    corpus.index_failures.is_empty() && !has_pending_favorite(corpus, favorites)
}

/// Whether the corpus holds the current version of some favourite by path
/// only: that version gives a law its name. A favourite it does not have at
/// all is not pending, because there is nothing to fetch.
fn has_pending_favorite(corpus: &CorpusState, favorites: &HashSet<String>) -> bool {
    favorites.iter().any(|id| {
        corpus
            .source_map
            .get_law(id)
            .is_some_and(|law| !law.is_loaded())
    })
}

/// Fetch the global corpus again and swap it in: the bodies of every law
/// that is loaded now plus `extra_law_ids`, and the rest of each source by
/// path. Returns the number of laws.
///
/// `_reload_guard` is the guard of `state.reload_lock`: holding it is what
/// keeps two loads from fanning out to GitHub at once.
///
/// # Errors
///
/// When the result is not worth publishing. A usable corpus then stays as it
/// was; one that is still loading stays that way, and shows which sources
/// failed.
pub async fn reload(
    state: &AppState,
    _reload_guard: &MutexGuard<'_, ()>,
    extra_law_ids: impl IntoIterator<Item = String>,
) -> Result<usize, IncompleteLoad> {
    let current = state.corpus.snapshot();
    // Only the laws whose bodies were loaded: the rest of each source is
    // held by path and indexed again, and fetching every body here would
    // download the whole corpus.
    // Every version, not only the current one: a law whose body is loaded
    // from one source can have an indexed-only version current from another.
    let law_ids: HashSet<String> = current
        .source_map
        .all_versions()
        .filter(|l| l.is_loaded())
        .map(|l| l.law_id.clone())
        .chain(extra_law_ids)
        .collect();

    let (mut next, unread) = load(&current, &law_ids).await;
    if current.loading {
        next.loading = !is_usable(&next);
    } else if loses_something(&current, &next, &unread) {
        return Err(IncompleteLoad(next.index_failures));
    }
    let outcome = if next.loading {
        Err(IncompleteLoad(next.index_failures.clone()))
    } else {
        Ok(next.source_map.len())
    };
    state.corpus.publish(next);
    outcome
}

/// Whether a first load can be served: there is a law in it, or every source
/// was read and there are none. An empty result with a failed source says
/// nothing about what the corpus holds.
fn is_usable(corpus: &CorpusState) -> bool {
    !corpus.source_map.is_empty() || corpus.index_failures.is_empty()
}

/// Whether replacing `current` with `next` would lose something because the
/// load was incomplete: a source failed that had not failed before, or a
/// version is lost (see [`is_lost`]).
fn loses_something(current: &CorpusState, next: &CorpusState, unread: &Unread) -> bool {
    let newly_failed = next
        .index_failures
        .keys()
        .any(|id| !current.index_failures.contains_key(id));
    newly_failed
        || current.source_map.all_versions().any(|law| {
            let versions = next
                .source_map
                .get_law_versions(&law.law_id)
                .unwrap_or_default();
            is_lost(law, versions, unread)
        })
}

/// Whether `law`, a version in the current corpus, is lost when `versions`
/// replace the ones of that law.
///
/// Only what the load could not read counts: a change that it read is an
/// update, such as a law that was removed, got another `$id` or moved to
/// another source. So the source of `law` no longer supplies it (with its
/// body, if `law` has one), and one of these holds:
/// - it is unknown what that source has for this law. Another source does
///   not make up for that, unless it has priority for the same version;
/// - `law` has its body, and another source has the law, but the body could
///   not be fetched from there.
fn is_lost(law: &LoadedLaw, versions: &[LoadedLaw], unread: &Unread) -> bool {
    let is_kept = versions
        .iter()
        .any(|v| v.source_id == law.source_id && (v.is_loaded() || !law.is_loaded()));
    if is_kept {
        return false;
    }
    let date = extract_date_from_path(&law.file_path);
    let is_overruled = versions.iter().any(|v| {
        v.source_priority < law.source_priority && extract_date_from_path(&v.file_path) == date
    });
    if unread.covers(&law.source_id, &law.law_id) && !is_overruled {
        return true;
    }
    let is_unfetched_elsewhere = || {
        let listed = unread.laws.get(&law.law_id);
        listed.is_some_and(|sources| sources.iter().any(|id| *id != law.source_id))
            || versions.iter().any(|v| {
                v.source_id != law.source_id
                    && !v.is_loaded()
                    && unread.covers(&v.source_id, &v.law_id)
            })
    };
    law.is_loaded() && is_unfetched_elsewhere()
}

/// The corpus that follows `current`, not yet visible to requests: its
/// missing backends set up, the local sources, the `load_all` sources and the
/// laws in `law_ids` with their bodies, and the rest of each GitHub source by
/// path, so Corpus juris can find every law in it. A body is fetched when
/// someone opens the law (see `ReadScope::law_yaml`). Comes with what could
/// not be read.
async fn load(current: &CorpusState, law_ids: &HashSet<String>) -> (CorpusState, Unread) {
    let (registry, github) = (&current.registry, &current.github);
    let mut backends = current.backends.clone();
    let mut failures = add_missing_backends(registry, github, &mut backends).await;
    // A source without a backend is not read at all.
    let without_backend: Vec<String> = failures.keys().cloned().collect();
    let readable = CorpusRegistry::from_sources(
        registry
            .sources()
            .iter()
            .filter(|s| !is_github(&s.source_type) || backends.contains_key(&s.id))
            .cloned()
            .collect(),
    );

    let LoadedBodies {
        mut source_map,
        failures: unloaded,
        mut unread,
    } = readable.load_bodies(law_ids, github, &today_str()).await;
    let unlisted = readable
        .index_github_sources_into(&mut source_map, github)
        .await;
    unread.sources.extend(without_backend);
    unread
        .sources
        .extend(unlisted.iter().map(|f| f.source_id.clone()));
    failures.extend(
        unloaded
            .into_iter()
            .chain(unlisted)
            .map(|f| (f.source_id, f.error)),
    );

    let next = CorpusState {
        registry: registry.clone(),
        source_map,
        backends,
        github: github.clone(),
        index_failures: failures,
        loading: false,
        // Bodies fetched before may be out of date. The fetch budget stays.
        lazy_bodies: current.lazy_bodies.emptied(),
    };
    (next, unread)
}

/// Set up a backend for each source that has none in `backends`, and return
/// the GitHub sources for which that failed.
///
/// All successfully-initialised backends are registered, including read-only
/// ones (e.g. a local source on a read-only container filesystem). Reads
/// route through the same backends as writes so the editor never has a
/// read/write path mismatch — see [`BackendEntry::writable`].
async fn add_missing_backends(
    registry: &CorpusRegistry,
    github: &GithubSettings,
    backends: &mut Backends,
) -> Failures {
    let mut failures = Failures::new();
    for source in registry.sources() {
        if backends.contains_key(&source.id) {
            continue;
        }
        match init_backend(source, github).await {
            Ok(entry) => {
                tracing::info!(source_id = %source.id, writable = entry.writable, "backend ready");
                backends.insert(source.id.clone(), entry);
            }
            Err(e) => {
                tracing::warn!(source_id = %source.id, error = %e, "backend init failed, skipping registration");
                // A local source is read from disk when it is loaded, so its
                // laws do not need the backend.
                if is_github(&source.source_type) {
                    failures.insert(source.id.clone(), e.to_string());
                }
            }
        }
    }
    failures
}

async fn init_backend(
    source: &regelrecht_corpus::Source,
    github: &GithubSettings,
) -> Result<BackendEntry, CorpusError> {
    // Explicit decision: resolution follows the source's `strict_auth`
    // flag (via `resolve_source`) instead of hardcoding the legacy-fallback
    // variant. For the global registry that is behaviourally identical —
    // manifest sources carry `strict_auth: false`, so single-PAT deployments
    // that only set `CORPUS_GIT_TOKEN` keep working — but a strict source
    // ever reaching this path resolves strictly, consistent with the traject
    // backend path in `traject_corpus.rs`.
    let token = github
        .credentials()
        .resolve_source(source)
        .map(regelrecht_corpus::auth::TokenDecision::into_token)
        .unwrap_or_else(|e| {
            tracing::warn!(source_id = %source.id, error = %e, "failed to resolve auth token");
            None
        });

    // When a push token is present, the backend will push commits to the
    // remote repo. This requires authentication on the write endpoints —
    // do NOT enable push tokens without adding auth middleware first.
    let mut backend = regelrecht_corpus::backend::create_backend(source, token.as_deref(), github)?;
    backend.ensure_ready().await?;
    Ok(BackendEntry {
        writable: backend.is_writable(),
        backend: Arc::new(Mutex::new(backend)),
    })
}

fn is_github(source_type: &SourceType) -> bool {
    matches!(source_type, SourceType::GitHub { .. })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    const SOURCE: &str = "central";
    const OTHER: &str = "other";

    /// A corpus of `(law, source, year)`: the laws in `indexed` by path and
    /// the ones in `loaded` with their bodies. `failed` are its sources that
    /// failed. The source `other` has priority over the rest.
    fn corpus_of(
        indexed: &[(&str, &str, u16)],
        loaded: &[(&str, &str, u16)],
        failed: &[&str],
    ) -> CorpusState {
        let mut corpus = CorpusState::empty();
        let map = &mut corpus.source_map;
        map.prefer_version_in_force();
        let priority = |source: &str| if source == OTHER { 1 } else { 2 };
        let path = |id: &str, year: u16| format!("wet/{id}/{year}-01-01.yaml");
        for &(id, source, year) in loaded {
            let body = format!("$id: {id}\n");
            map.load_fetched_file(
                &body,
                &path(id, year),
                None,
                source,
                source,
                priority(source),
            )
            .unwrap();
        }
        for &(id, source, year) in indexed {
            map.load_metadata_entry(
                id,
                &path(id, year),
                None,
                source,
                source,
                priority(source),
                None,
            )
            .unwrap();
        }
        corpus.index_failures = failed
            .iter()
            .map(|id| ((*id).to_string(), "unreachable".to_string()))
            .collect();
        corpus
    }

    /// [`corpus_of`] with every law from [`SOURCE`].
    fn corpus(indexed: &[&str], loaded: &[&str], failed: &[&str]) -> CorpusState {
        let indexed: Vec<_> = indexed.iter().map(|id| (*id, SOURCE, 2025)).collect();
        let loaded: Vec<_> = loaded.iter().map(|id| (*id, SOURCE, 2025)).collect();
        corpus_of(&indexed, &loaded, failed)
    }

    /// `sources` were not read; of each `(source, law)` in `laws`, the file
    /// could not be fetched.
    fn unread(sources: &[&str], laws: &[(&str, &str)]) -> Unread {
        let mut unread = Unread {
            sources: sources.iter().map(|id| (*id).to_string()).collect(),
            ..Unread::default()
        };
        for &(source, law) in laws {
            let sources = unread.laws.entry(law.to_string()).or_default();
            sources.insert(source.to_string());
        }
        unread
    }

    #[test]
    fn a_source_that_starts_failing_is_a_loss_even_when_another_is_fixed() {
        let current = corpus(&["wet_a"], &[], &["a", "b"]);
        let loses = |failed: &[&str]| {
            loses_something(
                &current,
                &corpus(&["wet_a"], &[], failed),
                &Unread::default(),
            )
        };
        assert!(!loses(&["a"]));
        assert!(!loses(&["a", "b"]));
        assert!(loses(&["c"]));
    }

    #[test]
    fn a_missing_law_is_a_loss_only_when_its_own_source_was_not_read() {
        let current = corpus(&["wet_a", "wet_b"], &[], &[SOURCE]);
        let next = corpus(&["wet_a"], &[], &[SOURCE]);
        let loses = |unread| loses_something(&current, &next, &unread);
        assert!(loses(unread(&[SOURCE], &[])));
        assert!(loses(unread(&[], &[(SOURCE, "wet_b")])));
        // The source still fails, but on another law: this one was removed.
        assert!(!loses(unread(&[], &[(SOURCE, "wet_c")])));
        // The source that was not read never had it.
        assert!(!loses(unread(&[OTHER], &[])));
    }

    #[test]
    fn a_missing_body_is_a_loss_only_when_it_could_not_be_fetched() {
        let current = corpus(&[], &["wet_a"], &[]);
        let by_path = corpus(&["wet_a"], &[], &[]);
        let not_fetched = || unread(&[], &[(SOURCE, "wet_a")]);
        assert!(loses_something(&current, &by_path, &not_fetched()));
        // The bodies could not be listed, though the paths were afterwards.
        assert!(loses_something(&current, &by_path, &unread(&[SOURCE], &[])));
        // The body was fetched, and turned out to have another `$id`.
        assert!(!loses_something(&current, &by_path, &Unread::default()));
        // Only the body of a law nobody had loaded could not be fetched.
        assert!(!loses_something(&by_path, &by_path, &not_fetched()));
    }

    #[test]
    fn a_source_that_was_not_read_is_replaced_only_by_one_with_priority() {
        let from_source = corpus_of(&[], &[("wet_a", SOURCE, 2025)], &[]);
        let from_other = corpus_of(&[], &[("wet_a", OTHER, 2025)], &[]);
        let not_read = |source| unread(&[source], &[]);
        assert!(loses_something(&from_other, &from_source, &not_read(OTHER)));
        assert!(!loses_something(
            &from_source,
            &from_other,
            &not_read(SOURCE)
        ));
        // Priority decides per version: 2024 does not replace 2025.
        let older = corpus_of(&[], &[("wet_a", OTHER, 2024)], &[]);
        assert!(loses_something(&from_source, &older, &not_read(SOURCE)));
    }

    #[test]
    fn a_law_that_moved_is_a_loss_only_when_its_new_body_could_not_be_fetched() {
        let current = corpus_of(&[], &[("wet_a", SOURCE, 2025)], &[]);
        let moved = corpus_of(&[], &[("wet_a", OTHER, 2025)], &[]);
        assert!(!loses_something(&current, &moved, &Unread::default()));
        // A third source that was not read has nothing to do with it.
        assert!(!loses_something(&current, &moved, &unread(&["third"], &[])));

        let by_path = corpus_of(&[("wet_a", OTHER, 2025)], &[], &[]);
        let not_fetched = || unread(&[], &[(OTHER, "wet_a")]);
        assert!(loses_something(&current, &by_path, &not_fetched()));
        assert!(loses_something(&current, &by_path, &unread(&[OTHER], &[])));
        // A `load_all` source does not hold a law it could not fetch by path.
        let gone = corpus(&[], &[], &[]);
        assert!(loses_something(&current, &gone, &not_fetched()));
    }

    #[test]
    fn a_newer_version_of_a_loaded_law_is_not_a_loss() {
        let current = corpus_of(&[], &[("wet_a", SOURCE, 2024)], &[]);
        let next = corpus_of(&[], &[("wet_a", SOURCE, 2025)], &[]);
        assert!(!loses_something(&current, &next, &Unread::default()));
        // Another source was not read, but this body is still there.
        assert!(!loses_something(&current, &next, &unread(&[OTHER], &[])));
    }

    #[test]
    fn a_favourite_is_pending_when_only_an_older_version_has_its_body() {
        let favorites = HashSet::from(["wet_a".to_string()]);
        let corpus = corpus_of(&[("wet_a", SOURCE, 2025)], &[("wet_a", OTHER, 2024)], &[]);
        assert!(has_pending_favorite(&corpus, &favorites));
    }

    #[test]
    fn an_empty_corpus_is_usable_only_when_every_source_was_read() {
        assert!(is_usable(&corpus(&[], &[], &[])));
        assert!(!is_usable(&corpus(&[], &[], &[SOURCE])));
        assert!(is_usable(&corpus(&["wet_a"], &[], &[SOURCE])));
    }

    #[test]
    fn a_favourite_is_pending_while_the_corpus_holds_it_by_path_only() {
        let favorites = HashSet::from(["wet_a".to_string()]);
        assert!(has_pending_favorite(
            &corpus(&["wet_a"], &[], &[]),
            &favorites
        ));
        assert!(!has_pending_favorite(
            &corpus(&[], &["wet_a"], &[]),
            &favorites
        ));
        // Not in the corpus at all: nothing to fetch.
        assert!(!has_pending_favorite(
            &corpus(&["wet_b"], &[], &[]),
            &favorites
        ));
    }

    #[tokio::test(start_paused = true)]
    async fn the_wait_between_attempts_doubles_up_to_a_maximum() {
        let mut backoff = Backoff { next: FIRST_RETRY };
        let mut waits = Vec::new();
        for _ in 0..6 {
            let start = tokio::time::Instant::now();
            backoff.wait().await;
            waits.push(start.elapsed().as_secs());
        }
        assert_eq!(waits, [5, 10, 20, 40, 60, 60]);
    }
}
