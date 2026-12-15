//! Per-traject corpus state.
//!
//! Each traject owns a federated corpus config in the database
//! (`traject_corpus_sources`) that mirrors the shape of
//! `corpus-registry.yaml`. When the active traject changes, the editor
//! routes reads and writes through that traject's [`TrajectCorpus`] instead
//! of the globally configured [`crate::state::CorpusState`].
//!
//! Construction is lazy: the cache holds a slot per traject, and the
//! first request that needs the traject pays the clone cost. The slot's
//! build lock means concurrent first-touches on the same traject share
//! one clone; first-touches on *different* trajects never block each
//! other.
//!
//! The cached index snapshot expires after [`TRAJECT_INDEX_TTL`]: the
//! first request past the TTL kicks off a background re-enumeration of
//! the sources that swaps in a fresh [`SourceMap`] (new laws merged
//! upstream, re-harvests, saves on another replica become visible
//! without a process restart) while every request — including that first
//! one — keeps being served the stale snapshot (stale-while-revalidate;
//! nobody waits out the GitHub round-trips). The backends, the post-save
//! overlay (reconciled against the branch — see [`reconcile_overlay`]),
//! the implements index/memo and the changed-laws cache carry over so
//! in-flight saves, read-your-writes semantics and implementor lookups
//! are unaffected.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use regelrecht_corpus::GithubSettings;
use regelrecht_corpus::backend::create_backend;
use regelrecht_corpus::models::{GitHubSource, LocalSource, Source, SourceType};
use regelrecht_corpus::source_map::{
    LawBinding, LawBindingKind, LawLinks, collect_law_links, try_collect_law_bindings,
};
use regelrecht_corpus::timing;
use regelrecht_corpus::{CorpusRegistry, SourceMap};
use sqlx::PgPool;
use tokio::sync::{Mutex, RwLock};
use uuid::Uuid;

use crate::state::{BackendEntry, CorpusState, global_body_key};
use crate::traject_index_diagnosis::OwnSourceTarget;

/// Resolved corpus state for a single traject, plus per-source write
/// routing.
pub struct TrajectCorpus {
    pub corpus: CorpusState,
    /// The traject this snapshot belongs to. Carried on the snapshot so
    /// every log line written from a read path can be tied back to one
    /// traject — a warning without it cannot be correlated with anything.
    pub traject_id: Uuid,
    /// The branch the writable-own source branches from (the
    /// `gh_base_branch` column), when that source is GitHub-backed.
    /// Kept outside the registry's [`Source`] because it is
    /// traject-flow-specific; the diagnosis of a failed index scan needs
    /// it to tell "the base branch is gone" apart from the other causes.
    pub own_base_branch: Option<String>,
    /// Maps the `source_id` a law was loaded from to the `source_id`
    /// whose backend should receive the write. When the read source is
    /// itself writable (local source, or a GitHub source that doesn't
    /// need a traject-specific branch override), there's no entry and
    /// the caller falls back to the read `source_id` directly.
    ///
    /// Today this map carries one entry: the writable-own's `auth_ref`
    /// (which points at the seed source it shadows, e.g. `minbzk-central`)
    /// mapped to the writable-own's own `source_id`. That gives "save
    /// the law back where it came from" for laws read from the seed,
    /// routed through the traject's own branch on the same upstream
    /// repo.
    pub write_target_for_source: HashMap<String, String>,
    /// Source id of the writable-own backend in this traject. Used by
    /// handlers that have no per-law context (e.g. the documents CRUD
    /// endpoints) to address the traject's own branch directly without
    /// having to reverse-engineer it out of `write_target_for_source`.
    pub writable_own_source_id: String,
    /// Read-your-writes overlay for law YAML content: only bodies that
    /// went through a successful `save_law` (see [`record_save`]). After a
    /// save we mirror the persisted body here so subsequent reads in the
    /// same traject (any session, any user) see the new content without
    /// forcing a full source_map rebuild against GitHub. The overlay is
    /// content-only — `LoadedLaw` metadata (source_id/relative_path)
    /// doesn't change with a content edit, so backend resolution keeps
    /// using `corpus.source_map`.
    ///
    /// Shared (via the `Arc`) across TTL index refreshes: a refreshed
    /// snapshot must never resurrect pre-save content, and an in-flight
    /// save that calls `record_save` on the pre-refresh instance must be
    /// visible on the post-refresh one. Each refresh *reconciles* the
    /// entries against the write-target branch (see [`reconcile_overlay`]):
    /// an entry whose branch file no longer matches the saved body was
    /// overwritten by someone else (another replica, a direct push) and is
    /// dropped, so reads converge to the branch instead of pinning this
    /// process's save forever — read-your-writes-or-newer, not
    /// read-your-writes-forever. The whole map is dropped when the traject
    /// cache entry is invalidated (source config change).
    ///
    /// Unbounded growth is intentional: in practice the size is bounded
    /// by the number of distinct laws edited in this traject, with a
    /// memory budget of roughly N laws × YAML size (KBs). If a bulk-edit
    /// flow is ever added that touches many laws per traject, revisit
    /// with an LRU cap. (Lazily-fetched read bodies live in the bounded
    /// `body_cache` below, not here.)
    overlay: Arc<RwLock<HashMap<String, String>>>,
    /// Cache of law bodies fetched lazily on first read (see `law_yaml`),
    /// so a re-read of an unloaded law (read-only article view, reload,
    /// another tab) doesn't spend another Contents API call.
    ///
    /// Keyed per version file ([`global_body_key`]: source id plus
    /// source-relative path), so every version the dependency loader asks
    /// for is cached, not only the one in force today.
    ///
    /// A TTL index refresh keeps the bodies whose file still has the same
    /// blob sha in the new listing and drops the rest (see
    /// [`next_snapshot`]), so upstream content changes become visible
    /// within [`TRAJECT_INDEX_TTL`] while an unchanged law is fetched once
    /// per process instead of once a minute. Bounded at
    /// [`BODY_CACHE_MAX_ENTRIES`] with FIFO eviction so a crawl across a
    /// large federated corpus can't grow it without limit.
    body_cache: RwLock<BoundedCache<CachedBody>>,
    /// Law-scoped sidecar files (annotations, individual scenario
    /// `.feature` files) fetched lazily on first read, keyed by a
    /// caller-prefixed string (see `corpus_handlers`). `None` entries are
    /// cached too — "this law has no annotations" costs a full GitHub
    /// round-trip to rediscover, and the editor asks on every law open.
    ///
    /// Per-snapshot: a refresh starts it empty (upstream edits become visible
    /// within [`TRAJECT_INDEX_TTL`]); writes keep it correct within the
    /// window via [`Self::store_sidecar`] / [`Self::invalidate_sidecar`]
    /// (read-your-writes, like the law-body `overlay`).
    sidecar_cache: RwLock<BoundedCache<Option<String>>>,
    /// Law ids whose notes sidecar a save in this process wrote. Shared
    /// across refreshes (like `overlay`): a refresh may have listed the tree
    /// just before such a save landed, and its listing must then not be read
    /// as "this law has no notes" (see [`Self::sidecar_known_absent`]).
    saved_sidecars: Arc<RwLock<HashSet<String>>>,
    /// Per-law scenario listing (filenames + extracted target law ids),
    /// the result of the union-listing in `list_scenarios_in_scope`. One
    /// entry costs 2 `list_files` calls plus a read per scenario file to
    /// rebuild, so the editor's per-law-open listing is the single most
    /// GitHub-round-trip-heavy read. Per-snapshot; invalidated by
    /// scenario save/delete.
    scenario_list_cache: RwLock<BoundedCache<Vec<ScenarioListEntry>>>,
    /// Write-generation counter guarding `sidecar_cache` against a
    /// read/write race: a GET-path backend read can take seconds, and a
    /// save/delete that lands in the cache meanwhile must not be
    /// overwritten when that older read finally completes — the pre-save
    /// bytes would then serve (with a pre-save ETag, 412-looping the
    /// saver's next If-Match) until the snapshot swap. Write-initiated
    /// mutations bump this under the cache write lock; read-path stores
    /// capture it *before* their cache probe (a capture after the probe
    /// would let a write landing in between go unnoticed — the read
    /// would see the post-write generation and re-cache possibly stale
    /// backend bytes over the write's entry) and insert only while it is
    /// unchanged. One counter per cache family (see
    /// `scenario_list_write_gen`) so a write in one family never drops a
    /// concurrent read-path store in the other.
    sidecar_write_gen: AtomicU64,
    /// Write-generation counter guarding `scenario_list_cache` — the
    /// listing analogue of `sidecar_write_gen`, with the same capture-
    /// before-probe contract. Bumped by [`Self::record_scenario_saved`] /
    /// [`Self::record_scenario_deleted`] so an in-flight listing rebuild
    /// discards its (possibly pre-write) result instead of masking the
    /// mutation.
    scenario_list_write_gen: AtomicU64,
    /// "Law → laws it `implements`" index, together with each law's
    /// per-article cross-law bindings, built on demand by
    /// [`TrajectCorpus::implementors_of`] or [`TrajectCorpus::consumers_of`]
    /// (one build serves both).
    /// A TTL refresh carries the previous snapshot's
    /// index over as a *stale* value (see `implements_index_stale`) and
    /// rebuilds it lazily against the new snapshot — stale-while-
    /// revalidate, like the snapshot itself: a lookup is never blocked on
    /// a corpus rescan when a previous index exists. The rebuild itself
    /// is cheap thanks to `implements_memo`.
    implements_index: RwLock<Option<Arc<ImplementsIndex>>>,
    /// Whether the value in `implements_index` was built against a
    /// *previous* snapshot (carried over by a TTL refresh). While true,
    /// the first lookup to win `implements_build_lock` rebuilds against
    /// this snapshot; concurrent lookups keep serving the carried index.
    implements_index_stale: AtomicBool,
    /// Single-flight gate for building `implements_index`. Held across
    /// the (potentially fetching) scan WITHOUT holding `implements_index`
    /// itself, so `record_save` — which runs while the writable-own
    /// backend mutex is held — can update the index without any lock
    /// cycle against the scan's backend fetches.
    implements_build_lock: Mutex<()>,
    /// Cross-snapshot content-addressed memo for the implements scan:
    /// `(source_id, blob sha) → parsed implements list and bindings`. The blob sha
    /// comes from the Trees enumeration that built the index snapshot
    /// ([`regelrecht_corpus::source_map::LoadedLaw::content_sha`]), so a
    /// rebuild after a TTL refresh only fetches/parses bodies whose
    /// content actually changed — without it the first implementors
    /// lookup after EVERY refresh would re-fetch the entire federated
    /// corpus over the Contents API (the scan cost PR #762 removed from
    /// the request path). Shared (via the `Arc`) across refreshes like
    /// the overlay; each rebuild swaps in a map containing only the
    /// entries of the current snapshot, so it cannot grow beyond
    /// O(corpus) across content churn.
    implements_memo: Arc<RwLock<ImplementsMemo>>,
    /// Short-lived cache of the "edited in this traject" diff
    /// ([`changed_law_ids`]). Each `changed-laws` request would otherwise
    /// fire a GitHub Compare API call, and the library sidebar re-requests
    /// it on every load / traject switch — on a shared, rate-limited token
    /// that adds up fast. The cache collapses a burst of library loads into
    /// one Compare call per [`CHANGED_LAWS_TTL`] window. `save_law`
    /// invalidates it so the saving user sees their own edit appear
    /// immediately (read-your-writes, like `overlay`); other members /
    /// replicas converge within the TTL. A stale entry is also served as a
    /// fallback when a fresh Compare call fails (e.g. token throttled), so
    /// the section degrades to slightly-stale rather than vanishing.
    /// Shared (via the `Arc`) across TTL index refreshes, like `overlay`:
    /// a refresh must not undo `save_law`'s update of this cache.
    changed_cache: Arc<RwLock<Option<ChangedLawsCache>>>,
    /// Single-flight gate for the *background* changed-laws recompute
    /// spawned by [`Self::changed_law_ids`] when the cache entry has
    /// expired: only one task per traject recomputes, everyone else keeps
    /// serving the stale ids. Shared across snapshots like the cache it
    /// guards, so a refresh mid-recompute cannot admit a second Compare
    /// call.
    changed_refresh_in_flight: Arc<AtomicBool>,
    /// Single-flight gate for the cold first computation of the changed-laws
    /// diff, when nothing is cached that could be served instead. Without it
    /// every member loading the library at that moment fires their own
    /// Compare call against a rate-limited token.
    ///
    /// A `Mutex` rather than the `AtomicBool` above because here the losers
    /// must *wait* for the winner instead of returning stale: after taking
    /// the gate each caller re-reads the cache, and a fresh entry left by the
    /// winner short-circuits the Compare call. That double-check is what
    /// makes the gate safe across callers with different credentials — an
    /// empty result produced without a usable token is never cached (see
    /// [`Self::changed_law_ids`]), so a token-carrying caller can never
    /// inherit one, while a token-less caller waiting here is upgraded from
    /// "empty" to the winner's real diff.
    ///
    /// Shared across snapshots like the cache it guards.
    changed_refresh_gate: Arc<Mutex<()>>,
    /// Whether this snapshot's index scan had a per-request user token
    /// available as fallback for the writable-own source. Only a bool —
    /// the token itself is **never** stored on this shared, cross-user
    /// structure (nor in any cache key). [`TrajectCorpusCache::get_or_build`]
    /// uses it to decide whether a snapshot whose writable-own scan failed
    /// is worth rebuilding now that a request *does* carry a token: a
    /// failure scanned *without* one may succeed with it; a failure
    /// scanned *with* one waits for the TTL instead of re-scanning on
    /// every request. A scan that *succeeded* without one shows the source
    /// to be readable anonymously, which
    /// [`TrajectCorpus::index_refresh_needs_user_token`] relies on.
    own_index_scanned_with_user_token: bool,
    /// Whether the writable-own source can only be reached with a member's
    /// GitHub token, as [`backend_needs_user_token`] answered when the
    /// backends were built. Fixed for the life of those backends, which a
    /// refresh carries over, so it is asked once and not per request.
    own_source_needs_user_token: bool,
}

/// One scenario file in a law's cached listing: the filename plus the law
/// ids its `I evaluate … of "…"` steps target (the data
/// `corpus_handlers::ScenarioEntry` is serialised from).
#[derive(Clone)]
pub struct ScenarioListEntry {
    pub filename: String,
    pub target_law_ids: Vec<String>,
}

/// Cached result of [`TrajectCorpus::changed_law_ids`] with the instant it
/// was computed, for TTL expiry.
struct ChangedLawsCache {
    computed_at: Instant,
    law_ids: Vec<String>,
}

/// RAII reset for a single-flight `AtomicBool` held by a spawned task:
/// clears the flag when the task ends, *including* on panic — a latched
/// flag would permanently disable the background path it guards.
struct ResetOnDrop(Arc<AtomicBool>);

impl Drop for ResetOnDrop {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// How long a cached changed-laws diff is served before a fresh GitHub
/// Compare call is made. Short enough that another member's save shows up
/// promptly in the sidebar, long enough to collapse a burst of library
/// loads (mount + tab switches + retries) into a single Compare call.
const CHANGED_LAWS_TTL: Duration = Duration::from_secs(60);

/// How long a caller waits for the cold-computation gate before giving up
/// and computing for itself. See the use site: this caps the added latency of
/// the gate at roughly one Compare round-trip instead of letting concurrent
/// callers queue behind a persistently failing upstream.
const CHANGED_REFRESH_GATE_WAIT: Duration = Duration::from_secs(10);

/// How long a traject's cached index snapshot (its [`SourceMap`] plus the
/// derived sidecar / implements caches) is served before the first
/// request past the deadline triggers a *background* re-enumeration of
/// the sources (stale-while-revalidate — the triggering request itself
/// keeps serving the stale snapshot). Same convergence target as
/// [`CHANGED_LAWS_TTL`]: upstream changes (new laws merged, re-harvests,
/// saves on another replica) show up within roughly a minute instead of
/// requiring a process restart, while a burst of library loads still hits
/// the snapshot. The refresh keeps backends, the post-save overlay, the
/// changed-laws cache and the bodies of unchanged laws (see
/// [`refresh_traject_corpus`]).
const TRAJECT_INDEX_TTL: Duration = Duration::from_secs(60);

/// Upper bound on lazily-fetched law bodies cached per traject
/// (see [`TrajectCorpus::body_cache`]). At a typical body size of a few
/// tens of KB this caps the cache at low tens of MB per traject — enough
/// to cover an implements-index scan over a mid-sized federated corpus
/// without refetching, while a full-corpus crawl merely evicts FIFO
/// instead of growing without bound.
const BODY_CACHE_MAX_ENTRIES: usize = 1024;

/// When an implements-index build would otherwise fetch at least this many
/// law bodies one-by-one from a *single* source, ask that source for its
/// whole implements map in one go instead (see
/// [`RepoBackend::read_all_implements`] — the precomputed index committed in
/// the corpus repo, or a repo-archive download when no index describes the
/// branch). Below the threshold the per-law lazy fetch is cheaper. This is
/// what turns the cold build over a large GitHub-backed traject from
/// O(corpus) Contents calls (a 504) into a couple of requests.
///
/// [`RepoBackend::read_all_implements`]: regelrecht_corpus::backend::RepoBackend::read_all_implements
const BULK_FETCH_THRESHOLD: usize = 16;

/// Lazily-fetched per-snapshot values with a FIFO size cap, keyed by a
/// caller-chosen string (law id for bodies, a prefixed key for sidecar
/// files). FIFO (not LRU) keeps reads lock-cheap: a cache hit only needs
/// the outer `RwLock`'s read guard, no per-hit reordering under a write
/// lock. Eviction order only matters once a traject's read set exceeds
/// [`BODY_CACHE_MAX_ENTRIES`], which is already crawl territory.
pub(crate) struct BoundedCache<V> {
    map: HashMap<String, V>,
    /// Insertion order of the keys in `map`, oldest first.
    order: VecDeque<String>,
}

// Written out: the derive would ask `V: Default`, which an empty cache
// does not need.
impl<V> Default for BoundedCache<V> {
    fn default() -> Self {
        Self {
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }
}

impl<V> BoundedCache<V> {
    pub(crate) fn get(&self, key: &str) -> Option<&V> {
        self.map.get(key)
    }

    pub(crate) fn insert(&mut self, key: String, value: V) {
        if !self.map.contains_key(&key) {
            while self.map.len() >= BODY_CACHE_MAX_ENTRIES {
                let Some(oldest) = self.order.pop_front() else {
                    break;
                };
                self.map.remove(&oldest);
            }
            self.order.push_back(key.clone());
        }
        self.map.insert(key, value);
    }

    /// A copy holding only the entries `keep` accepts, in their original
    /// insertion order, so eviction keeps dropping the oldest first.
    fn retained(&self, keep: impl Fn(&str, &V) -> bool) -> Self
    where
        V: Clone,
    {
        let mut kept = Self::default();
        for key in &self.order {
            if let Some(value) = self.map.get(key)
                && keep(key, value)
            {
                kept.map.insert(key.clone(), value.clone());
                kept.order.push_back(key.clone());
            }
        }
        kept
    }

    /// Drop one key, including its `order` entry. The O(n) deque scan is
    /// fine — invalidations are save/delete-driven, so rare. Leaving the
    /// order entry behind would be subtly wrong at capacity: a re-insert
    /// of the same key appends a duplicate, and eviction popping the
    /// stale front duplicate would `map.remove` the *live* re-inserted
    /// value while its newer order entry survives.
    fn remove(&mut self, key: &str) {
        if self.map.remove(key).is_some() {
            self.order.retain(|k| k != key);
        }
    }
}

/// A lazily fetched law body together with the git blob sha of that text.
///
/// The sha is computed from the fetched text, not copied from the index
/// entry the fetch started from: the branch can move between the listing
/// and the fetch, and a body filed under the listing's sha would then be
/// kept for as long as the file returns to that sha. Computed, the pair is
/// always consistent, and comparing it with a later listing is exact.
#[derive(Clone)]
struct CachedBody {
    /// Shared, so carrying a body into the next snapshot copies no text.
    text: Arc<str>,
    blob_sha: String,
}

impl CachedBody {
    fn of(text: &str) -> Self {
        Self {
            text: Arc::from(text),
            blob_sha: git_blob_sha(text),
        }
    }
}

/// The sha git gives a file with this content: SHA-1 over the header
/// `blob {byte length}\0` followed by the bytes. This is the sha the GitHub
/// Trees listing reports per file ([`LoadedLaw::content_sha`]).
///
/// [`LoadedLaw::content_sha`]: regelrecht_corpus::source_map::LoadedLaw::content_sha
fn git_blob_sha(content: &str) -> String {
    use sha1::{Digest, Sha1};
    let mut hasher = Sha1::new();
    hasher.update(format!("blob {}\0", content.len()));
    hasher.update(content.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Content-addressed memo behind [`TrajectCorpus::implements_memo`]:
/// `(source_id, blob sha) → parsed implements list and bindings`.
///
/// The sha is the one the Trees enumeration reported at source-map build
/// time, while the body is fetched separately (clone read or, for the
/// writable-own API backend, the tarball). A branch push between those two
/// steps can key an entry under sha A while the body parsed was sha B — a
/// bounded staleness, the same TOCTOU the per-law fetch path has always
/// had. It is harmless: the implements index only drives the editor's
/// implementor panel (never legal calculations), and it self-heals once
/// the law's sha changes again and a rebuild overwrites the memo wholesale.
type ImplementsMemo = HashMap<(String, String), ScannedLinks>;

/// What the implements scan keeps of one law body: its law-level
/// `implements` list and its per-article bindings. Both come from one
/// parse, so a body is never fetched or parsed twice for the two lookups.
#[derive(Clone, Default)]
struct ScannedLinks {
    implements: Vec<String>,
    /// `None` when the bindings are not known: the implements list came from
    /// a committed index that predates the bindings field (the build does
    /// not fetch the body just to learn them), or the body's
    /// binding-carrying parts could not be read.
    bindings: Option<Vec<LawBinding>>,
}

impl From<LawLinks> for ScannedLinks {
    fn from(links: LawLinks) -> Self {
        Self {
            implements: links.implements,
            bindings: links.bindings,
        }
    }
}

/// Per-snapshot forward index: each law's parsed `implements` list and
/// per-article bindings, plus the laws whose body couldn't be fetched
/// during the scan (throttling, token expiry, …) and therefore couldn't be
/// checked.
///
/// The type predates the bindings and keeps its name; it is the one index
/// behind both [`TrajectCorpus::implementors_of`] and
/// [`TrajectCorpus::consumers_of`].
///
/// `Clone` exists for `Arc::make_mut` in [`TrajectCorpus::record_save`]:
/// a post-save entry update copy-on-writes when a lookup still holds the
/// previous `Arc`.
#[derive(Clone)]
struct ImplementsIndex {
    /// `law_id` → `$id`s of the higher laws it declares it implements.
    /// Laws with an empty list are omitted.
    implements_by_law: HashMap<String, Vec<String>>,
    /// `law_id` → its cross-law bindings (`source`, `implements`,
    /// `overrides`), per article. Laws without bindings are omitted.
    bindings_by_law: HashMap<String, Vec<LawBinding>>,
    /// Laws whose bindings are not known: their implements list came from a
    /// committed index without the bindings field. A consumers lookup is
    /// incomplete while this is non-empty.
    unknown_bindings: HashSet<String>,
    /// Laws skipped because their body fetch failed. Kept so lookups can
    /// report partiality instead of silently passing off an incomplete
    /// scan as "no implementors". Self-heals at the next snapshot
    /// (TTL refresh / invalidation), which rebuilds the index.
    failed_law_ids: Vec<String>,
}

impl ImplementsIndex {
    /// Set `law_id`'s entries to `links`, dropping an entry that becomes
    /// empty so both maps keep holding only laws that link somewhere.
    fn insert_links(&mut self, law_id: String, links: ScannedLinks) {
        if links.implements.is_empty() {
            self.implements_by_law.remove(&law_id);
        } else {
            self.implements_by_law
                .insert(law_id.clone(), links.implements);
        }
        match links.bindings {
            None => {
                self.bindings_by_law.remove(&law_id);
                self.unknown_bindings.insert(law_id);
            }
            Some(bindings) => {
                self.unknown_bindings.remove(&law_id);
                if bindings.is_empty() {
                    self.bindings_by_law.remove(&law_id);
                } else {
                    self.bindings_by_law.insert(law_id, bindings);
                }
            }
        }
    }
}

/// Result of [`TrajectCorpus::implementors_of`]: the implementing law ids
/// plus the ids that could not be checked because their body fetch failed
/// when the index was built.
pub struct ImplementorsResult {
    pub implementors: Vec<String>,
    /// Number of laws whose body could not be read **anywhere in the index
    /// build** — this is an index-wide count, NOT scoped to the queried
    /// law. It signals that the index (and therefore *any* implementor
    /// lookup against it) may be incomplete, not that these specific
    /// failures implement the queried law. Reported so callers can surface
    /// partiality instead of passing an incomplete scan off as "no
    /// implementors". Self-heals at the next snapshot rebuild.
    pub skipped_count: usize,
}

/// One article of another law that binds to the queried law: the unit of
/// [`TrajectCorpus::consumers_of`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct LawConsumer {
    /// `$id` of the law that carries the binding.
    pub law_id: String,
    /// The article in that law that carries it.
    pub article: String,
    /// What it reaches in the queried law: an output name or an open term,
    /// depending on `kind`; empty when it names an article as a whole.
    pub target: String,
    /// The article of the queried law the binding names, when it names
    /// one (see [`LawBinding::target_article`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target_article: Option<String>,
    pub kind: LawBindingKind,
}

/// Result of [`TrajectCorpus::consumers_of`], with the same index-wide
/// partiality signal as [`ImplementorsResult`].
pub struct ConsumersResult {
    pub consumers: Vec<LawConsumer>,
    /// Whether `consumers` is the whole answer: false when any law in the
    /// snapshot has bindings that are not known (its implements list came
    /// from an index without them) or could not be read at all.
    pub complete: bool,
    /// See [`ImplementorsResult::skipped_count`]: the number of laws the
    /// index build could not read, not scoped to the queried law.
    pub skipped_count: usize,
}

impl TrajectCorpus {
    /// The index-scan failure of the **writable-own** source in this
    /// snapshot, if any. `Some` means the traject's own laws are missing
    /// from the index — every law would silently resolve from the seed
    /// sources — so callers serving the traject-scoped library gate on
    /// this and fail loudly instead of presenting a normal-looking
    /// central-corpus-only list.
    pub fn own_index_error(&self) -> Option<&str> {
        self.corpus
            .index_failures
            .get(&self.writable_own_source_id)
            .map(String::as_str)
    }

    /// The registry entry of this traject's **writable-own** source — the
    /// repo the editor commits to. `None` only when the traject's source
    /// config no longer lists it (a shape the build path doesn't produce).
    ///
    /// Shared by every caller that needs the source's own coordinates
    /// rather than a law's: the index-failure diagnosis
    /// ([`Self::own_source_target`]) and the integrity scan, which reads
    /// the repo's whole file tree instead of one law.
    pub fn own_source(&self) -> Option<&Source> {
        self.corpus
            .registry
            .get_source(&self.writable_own_source_id)
    }

    /// The GitHub coordinates of the writable-own source, for the in-band
    /// diagnosis of a failed index scan (see
    /// [`crate::traject_index_diagnosis`]). `None` when that source isn't
    /// GitHub-backed (a local dev/preview stack), which leaves nothing to
    /// ask GitHub about.
    ///
    /// The branch comes straight from the stored source config rather than
    /// being re-derived from the traject name, so the probe asks about the
    /// branch the scan actually read.
    pub fn own_source_target(&self) -> Option<OwnSourceTarget> {
        let source = self.own_source()?;
        let SourceType::GitHub { github } = &source.source_type else {
            return None;
        };
        Some(OwnSourceTarget {
            traject_id: self.traject_id,
            source_id: self.writable_own_source_id.clone(),
            owner: github.owner.clone(),
            repo: github.repo.clone(),
            branch: github.branch.clone(),
            // Mirrors `build_traject_github_backend`'s default: a NULL
            // `gh_base_branch` means "main".
            base_branch: self
                .own_base_branch
                .clone()
                .unwrap_or_else(|| "main".to_string()),
        })
    }

    /// Re-resolve the server-side token configured for the writable-own
    /// source, if any.
    ///
    /// For the callers that talk to GitHub directly instead of through the
    /// backend: when a request carries no personal token, this is the
    /// credential the backend itself would have used, so they have to
    /// re-resolve it or they walk a different access path than the ordinary
    /// reads. The index diagnosis needs that to probe the path that actually
    /// broke ([`crate::traject_index_diagnosis`]); the integrity scan needs
    /// it to enumerate the branch at all ([`crate::traject_integrity`]).
    /// Resolved on demand and dropped by the caller — no token is ever
    /// stored on this shared, cross-user snapshot.
    pub fn own_server_token(&self) -> Option<String> {
        let source = self.own_source()?;
        self.corpus
            .github
            .credentials()
            .resolve_source(source)
            .ok()
            .and_then(regelrecht_corpus::auth::TokenDecision::into_token)
    }

    /// Resolve the YAML content for a law in this traject, preferring the
    /// post-save overlay over the source_map snapshot built at traject
    /// activation time.
    ///
    /// The source_map is a lightweight **index** — for GitHub-backed sources
    /// its entries carry only metadata (no body). When a metadata-only law is
    /// read for the first time, its body is fetched lazily from the law's own
    /// source backend (one Contents API call), rather than every law's content
    /// being fetched up front at traject-activation time.
    ///
    /// `Ok(None)` is a genuine miss (the law isn't in this traject's corpus, or
    /// its source's backend never initialised). A lazy-fetch failure (GitHub
    /// throttling, token expiry, a network blip) is returned as `Err` so the
    /// caller can answer "failed to load" instead of masking a transient error
    /// as a 404 "not found".
    pub async fn law_yaml(
        &self,
        law_id: &str,
    ) -> Result<Option<String>, regelrecht_corpus::error::CorpusError> {
        self.law_yaml_with_read_token(law_id, None).await
    }

    /// [`Self::law_yaml`] with a per-request read token for the
    /// **writable-own** source (the acting user's own GitHub token,
    /// resolved by the request handler). The token is applied *only* when
    /// the law's body resolves from the writable-own source — seed sources
    /// never see it — and it is passed through per call, never stored on
    /// this (shared, cross-user) structure. Cached *content* is fine: every
    /// traject route runs a membership check before reaching this.
    pub async fn law_yaml_with_read_token(
        &self,
        law_id: &str,
        own_read_token: Option<&str>,
    ) -> Result<Option<String>, regelrecht_corpus::error::CorpusError> {
        if let Some(text) = self.overlay.read().await.get(law_id) {
            return Ok(Some(text.clone()));
        }

        // Pull the bits we need out of the index entry, then drop the borrow
        // before the await below.
        let (source_id, relative_path) = {
            let Some(law) = self.corpus.source_map.get_law(law_id) else {
                return Ok(None);
            };
            if law.is_loaded() {
                return Ok(Some(law.yaml_content.clone()));
            }
            (law.source_id.clone(), law.relative_path.clone())
        };

        // The source is indexed but its backend was skipped at build time
        // — `ensure_ready` failed, which is as likely a GitHub hiccup as a
        // misconfiguration. This law exists (the index enumerated it), so
        // "no backend" is a failure to read it, not a law that isn't
        // there; returning a miss would render the whole source as
        // "leeg maar in orde" for a TTL window.
        let Some(entry) = self.corpus.backends.get(&source_id) else {
            return Err(regelrecht_corpus::error::CorpusError::Config(format!(
                "source '{source_id}' has no usable backend in this snapshot, \
                 so law '{law_id}' cannot be read (backend init failed at build time)"
            )));
        };

        // `?` propagates a read error rather than collapsing it to None.
        self.read_body(entry, &source_id, &relative_path, own_read_token)
            .await
    }

    /// The body of one version file of a metadata-only law: from the body
    /// cache, or fetched from `entry` (one Contents API call) and cached.
    ///
    /// Caching means re-reads don't each spend another call (read-only
    /// views, reloads, a second tab, the dependency loader asking for every
    /// version), and a genuinely empty body is fetched once instead of on
    /// every call: the empty-`yaml_content` "unloaded" sentinel cannot tell
    /// the two apart, this cache can.
    ///
    /// `own_read_token` is applied only when `source_id` is the
    /// writable-own source: the personal token authenticates exclusively
    /// against the traject's own repo, and a seed read must never carry it.
    async fn read_body(
        &self,
        entry: &BackendEntry,
        source_id: &str,
        relative_path: &str,
        own_read_token: Option<&str>,
    ) -> Result<Option<String>, regelrecht_corpus::error::CorpusError> {
        let key = global_body_key(source_id, relative_path);
        if let Some(body) = self.body_cache.read().await.get(&key) {
            return Ok(Some(body.text.to_string()));
        }

        let token = (source_id == self.writable_own_source_id)
            .then_some(own_read_token)
            .flatten();
        let content = {
            let backend = entry.backend.lock().await;
            backend
                .read_file_with_token(std::path::Path::new(relative_path), token)
                .await?
        };
        let Some(content) = content else {
            return Ok(None);
        };

        self.body_cache
            .write()
            .await
            .insert(key, CachedBody::of(&content));
        Ok(Some(content))
    }

    /// Like [`Self::law_yaml`], but returns **every** version of the law
    /// rather than the single "best for today" one.
    ///
    /// The scenario dependency loader feeds all of these to the engine so its
    /// `select_in` can pick the version in force on the scenario's calculation
    /// date — fixing the case where a referenced law has a future-dated version
    /// that would otherwise be the only one loaded (and so "not yet in force").
    ///
    /// Read-your-writes: the overlay holds the single saved (branch) body,
    /// keyed by `law_id`; it is applied to the version whose source +
    /// source-relative path matches the saved entry (`get_law`'s winner). Other
    /// versions are served from the index body (local sources) or lazily fetched
    /// via their own backend + `relative_path` and cached per version file
    /// (GitHub sources). Returns an empty vec when no version of the id is
    /// indexed.
    ///
    /// Accepts the per-request writable-own read token — same contract as
    /// [`Self::law_yaml_with_read_token`]: the token is only ever applied
    /// to versions whose source is the writable-own, per call, never
    /// stored. Pass `None` outside a user-request context.
    pub async fn law_yaml_versions_with_read_token(
        &self,
        law_id: &str,
        own_read_token: Option<&str>,
    ) -> Result<Vec<String>, regelrecht_corpus::error::CorpusError> {
        // Snapshot the per-version index metadata, then drop the borrow before
        // any await below.
        let entries: Vec<(String, String, Option<String>)> = {
            let Some(versions) = self.corpus.source_map.get_law_versions(law_id) else {
                return Ok(Vec::new());
            };
            versions
                .iter()
                .map(|v| {
                    let body = v.is_loaded().then(|| v.yaml_content.clone());
                    (v.source_id.clone(), v.relative_path.clone(), body)
                })
                .collect()
        };

        // The overlay holds the saved body for the single best version
        // (`get_law`'s winner); identify it so it's applied to the right
        // version entry rather than all of them.
        let saved_key = self
            .corpus
            .source_map
            .get_law(law_id)
            .map(|l| (l.source_id.clone(), l.relative_path.clone()));
        let saved_body: Option<String> = self.overlay.read().await.get(law_id).cloned();

        let mut out = Vec::with_capacity(entries.len());
        for (source_id, relative_path, body) in entries {
            // Read-your-writes for the saved/branch version. Compare by
            // reference (no per-iteration clone of the two owned Strings).
            if saved_key
                .as_ref()
                .is_some_and(|(s, r)| s == &source_id && r == &relative_path)
                && let Some(body) = &saved_body
            {
                out.push(body.clone());
                continue;
            }
            // Eagerly-loaded (local) version body is already in the index.
            if let Some(body) = body {
                out.push(body);
                continue;
            }
            // Metadata-only (GitHub) version — lazily fetch its body. A source
            // whose backend was skipped at build time is treated as a missing
            // version rather than failing the whole set: this path feeds the
            // scenario dependency loader, where one unfetchable future-dated
            // version must not take down a law whose in-force version is
            // right here. Unlike `law_yaml`, which answers a single law and
            // therefore errors, this stays per-version isolation — but it is
            // no longer silent, because a dropped version changes which
            // redaction the engine considers in force.
            let Some(entry) = self.corpus.backends.get(&source_id) else {
                tracing::warn!(
                    law_id = %law_id,
                    source_id = %source_id,
                    "skipping a law version whose source has no usable backend \
                     in this snapshot (backend init failed at build time)"
                );
                continue;
            };
            // Isolate per-version fetch failures: a transient backend error for
            // one version (e.g. a central GitHub blip on a future-dated version)
            // must not fail the whole set and take down a law whose in-force
            // version is locally available. Skip + log, mirroring the frontend's
            // per-version `loadLawVersions` isolation. A law that ends up with no
            // fetchable version surfaces to the loader as a missing dependency
            // (retried on the next run), not a hard 502.
            let content = match self
                .read_body(entry, &source_id, &relative_path, own_read_token)
                .await
            {
                Ok(content) => content,
                Err(e) => {
                    tracing::warn!(
                        law_id = %law_id,
                        source_id = %source_id,
                        error = %e,
                        "skipping a law version that failed to fetch"
                    );
                    continue;
                }
            };
            match content {
                Some(content) => out.push(content),
                // Enumerated in the index but the blob is gone — an index/backend
                // inconsistency. Skip like the Err path, but log it: same
                // diagnosability concern, and this path is new.
                None => tracing::warn!(
                    law_id = %law_id,
                    source_id = %source_id,
                    relative_path = %relative_path,
                    "skipping a law version whose blob was not found on the backend"
                ),
            }
        }
        Ok(out)
    }

    /// Mirror a freshly-saved law's content into the read-your-writes
    /// overlay. Called by `save_law` after a successful `backend.persist`,
    /// so the next GET on the same law (or a refresh) sees the new body.
    ///
    /// Also keeps the per-snapshot implements index coherent: a save can
    /// add or drop `implements` declarations and bindings, so when the
    /// index has been built its entries for this law are replaced with the
    /// new body's.
    /// (When a save races an in-flight index build the scan may have read
    /// the pre-save body after this update ran; the entry is then stale
    /// until the next snapshot — bounded by [`TRAJECT_INDEX_TTL`].)
    pub async fn record_save(&self, law_id: String, body: String) {
        let links = ScannedLinks::from(collect_law_links(&body));
        self.overlay.write().await.insert(law_id.clone(), body);
        // Drop the pre-save body of this file from this snapshot. A refresh
        // can list the tree from just before the save and would then carry
        // that body along; if another replica's save later makes the
        // reconcile drop the overlay entry, the read behind it would serve
        // content older than both saves. A snapshot built while this save
        // was in flight may still hold the body; the next listing drops it.
        if let Some(law) = self.corpus.source_map.get_law(&law_id) {
            self.body_cache
                .write()
                .await
                .remove(&global_body_key(&law.source_id, &law.relative_path));
        }
        if let Some(index) = self.implements_index.write().await.as_mut() {
            let index = Arc::make_mut(index);
            // The law's body is now known, so it can no longer count as
            // "skipped due to fetch failure" from an earlier scan.
            index.failed_law_ids.retain(|id| id != &law_id);
            index.insert_links(law_id, links);
        }
    }

    /// Cached sidecar file content for `key` (annotations / scenario
    /// files; the caller prefixes the key by kind — see
    /// `corpus_handlers`). The outer `Option` is the cache verdict
    /// (miss vs hit), the inner one the cached read result — `Some(None)`
    /// means "we asked GitHub and the file does not exist", which is as
    /// expensive to rediscover as a hit and far more common (most laws
    /// have no annotations yet).
    pub async fn cached_sidecar(&self, key: &str) -> Option<Option<String>> {
        self.sidecar_cache.read().await.get(key).cloned()
    }

    /// Current write-generation of `sidecar_cache`. GET-path callers
    /// capture this *before* their cache probe + backend read and pass it
    /// to [`Self::store_sidecar_read`], which then drops the store when a
    /// save/delete bumped the counter in between — see
    /// `sidecar_write_gen`.
    pub fn sidecar_write_generation(&self) -> u64 {
        self.sidecar_write_gen.load(Ordering::SeqCst)
    }

    /// Current write-generation of `scenario_list_cache` — the listing
    /// counterpart of [`Self::sidecar_write_generation`], consumed by
    /// [`Self::store_scenario_list_read`].
    pub fn scenario_list_write_generation(&self) -> u64 {
        self.scenario_list_write_gen.load(Ordering::SeqCst)
    }

    /// Store a GET-path sidecar read result for `key`, unless a
    /// write-initiated mutation happened since the caller captured
    /// `gen_before` — a slow read completing after a save must not
    /// re-cache the pre-save bytes over the save's fresher entry.
    pub async fn store_sidecar_read(&self, key: String, content: Option<String>, gen_before: u64) {
        let mut cache = self.sidecar_cache.write().await;
        if self.sidecar_write_gen.load(Ordering::SeqCst) == gen_before {
            cache.insert(key, content);
        }
    }

    /// Whether `law_id` certainly has no notes sidecar in `source_id`: this
    /// snapshot's tree listing of that source has none, and no save in this
    /// process wrote one since. `false` when the source was not listed, so
    /// the caller then reads the backend as before.
    ///
    /// As fresh as the snapshot, like the law index: a sidecar added outside
    /// this process shows up at the next refresh, within
    /// [`TRAJECT_INDEX_TTL`].
    pub async fn sidecar_known_absent(&self, source_id: &str, law_id: &str) -> bool {
        let Some(listed) = self.corpus.source_map.sidecars(source_id) else {
            return false;
        };
        !listed.contains(law_id) && !self.saved_sidecars.read().await.contains(law_id)
    }

    /// Note that a save wrote `law_id`'s notes sidecar, so no tree listing
    /// taken before it can rule the sidecar out (see
    /// [`Self::sidecar_known_absent`]).
    pub async fn record_saved_sidecar(&self, law_id: &str) {
        self.saved_sidecars.write().await.insert(law_id.to_string());
    }

    /// Store a just-written sidecar body for `key` — the sidecar analogue
    /// of [`Self::record_save`]'s read-your-writes. Bumps the write
    /// generation (under the cache write lock) so an in-flight GET-path
    /// read discards its possibly pre-save result instead of overwriting
    /// this entry.
    pub async fn store_sidecar(&self, key: String, content: Option<String>) {
        let mut cache = self.sidecar_cache.write().await;
        self.sidecar_write_gen.fetch_add(1, Ordering::SeqCst);
        cache.insert(key, content);
    }

    /// Drop one sidecar cache entry so the next read resolves through the
    /// real backend routing again. Used by scenario delete, where the
    /// next read may legitimately fall back to a seed copy — a negative
    /// cache entry would hide it. Bumps the write generation for the same
    /// reason [`Self::store_sidecar`] does.
    pub async fn invalidate_sidecar(&self, key: &str) {
        let mut cache = self.sidecar_cache.write().await;
        self.sidecar_write_gen.fetch_add(1, Ordering::SeqCst);
        cache.remove(key);
    }

    /// Cached scenario listing for `law_id` (see `scenario_list_cache`).
    pub async fn cached_scenario_list(&self, law_id: &str) -> Option<Vec<ScenarioListEntry>> {
        self.scenario_list_cache.read().await.get(law_id).cloned()
    }

    /// Store the scenario listing computed for `law_id` on the GET path,
    /// unless a write-initiated mutation happened since `gen_before` was
    /// captured (same guard as [`Self::store_sidecar_read`] — a listing
    /// computed before a save/delete must not mask it).
    pub async fn store_scenario_list_read(
        &self,
        law_id: String,
        entries: Vec<ScenarioListEntry>,
        gen_before: u64,
    ) {
        let mut cache = self.scenario_list_cache.write().await;
        if self.scenario_list_write_gen.load(Ordering::SeqCst) == gen_before {
            cache.insert(law_id, entries);
        }
    }

    /// Fold a just-saved scenario into the cached listing for `law_id`
    /// (upsert, keeping the filename sort) instead of invalidating it.
    /// Surgical on purpose: a full rebuild right after the commit would
    /// re-list GitHub's Contents API, whose directory view is eventually
    /// consistent — the rebuild can capture the pre-save view and cache
    /// it for the rest of the snapshot window. No cached listing → no-op
    /// (the next listing rebuilds and the file is on the branch). Bumps
    /// the write generation so an in-flight rebuild discards its
    /// (possibly pre-save) result.
    pub async fn record_scenario_saved(
        &self,
        law_id: &str,
        filename: &str,
        target_law_ids: Vec<String>,
    ) {
        let mut cache = self.scenario_list_cache.write().await;
        self.scenario_list_write_gen.fetch_add(1, Ordering::SeqCst);
        if let Some(mut entries) = cache.get(law_id).cloned() {
            match entries.iter_mut().find(|e| e.filename == filename) {
                Some(entry) => entry.target_law_ids = target_law_ids,
                None => {
                    entries.push(ScenarioListEntry {
                        filename: filename.to_string(),
                        target_law_ids,
                    });
                    entries.sort_by(|a, b| a.filename.cmp(&b.filename));
                }
            }
            cache.insert(law_id.to_string(), entries);
        }
    }

    /// Remove a just-deleted scenario from the cached listing for
    /// `law_id`. Surgical for the same eventual-consistency reason as
    /// [`Self::record_scenario_saved`]: a rebuild racing GitHub's lagging
    /// directory view would resurrect the deleted file in the cache for
    /// up to a snapshot window. Bumps the write generation so an
    /// in-flight rebuild discards its result.
    pub async fn record_scenario_deleted(&self, law_id: &str, filename: &str) {
        let mut cache = self.scenario_list_cache.write().await;
        self.scenario_list_write_gen.fetch_add(1, Ordering::SeqCst);
        if let Some(mut entries) = cache.get(law_id).cloned() {
            entries.retain(|e| e.filename != filename);
            cache.insert(law_id.to_string(), entries);
        }
    }

    /// Law ids whose articles declare `implements` for `law_id` (the IoC
    /// reverse link), resolved against this snapshot's federated corpus.
    ///
    /// The first call of the process builds the [`ImplementsIndex`] — the
    /// one O(corpus) scan that lazily fetches the body of every
    /// metadata-only law — and every later call (any target law) is an
    /// in-memory reverse lookup. A TTL refresh does NOT repeat that scan:
    /// the previous index is served stale while the first post-refresh
    /// lookup rebuilds it, and the rebuild resolves unchanged bodies
    /// through the content-addressed `implements_memo` (blob shas from
    /// the Trees enumeration), fetching only what actually changed.
    /// Bodies fetched by a scan land in `body_cache`, so opening one of
    /// the scanned laws afterwards is also free. Laws whose body fetch
    /// failed are counted in [`ImplementorsResult::skipped_count`]
    /// instead of being silently indistinguishable from "doesn't
    /// implement anything"; the failed set is retried at the next
    /// rebuild.
    pub async fn implementors_of(&self, law_id: &str) -> ImplementorsResult {
        let index = self.implements_index_get_or_build().await;
        let mut implementors: Vec<String> = index
            .implements_by_law
            .iter()
            .filter(|(id, implemented)| {
                id.as_str() != law_id && implemented.iter().any(|i| i == law_id)
            })
            .map(|(id, _)| id.clone())
            .collect();
        implementors.sort();
        ImplementorsResult {
            implementors,
            skipped_count: index.failed_law_ids.len(),
        }
    }

    /// The articles of other laws that bind to `law_id`: read one of its
    /// outputs or article decisions (`source`), fill one of its open terms
    /// (`implements`) or replace one of its outputs (`overrides`).
    /// Ordered by reading law, article, then target, so the answer is
    /// deterministic.
    ///
    /// Served by the same index as [`Self::implementors_of`]: one build,
    /// one single-flight lock, one stale flag, one memo, and the same
    /// partiality count.
    pub async fn consumers_of(&self, law_id: &str) -> ConsumersResult {
        let index = self.implements_index_get_or_build().await;
        let mut consumers: Vec<LawConsumer> = index
            .bindings_by_law
            .iter()
            .filter(|(reader, _)| reader.as_str() != law_id)
            .flat_map(|(reader, bindings)| {
                bindings
                    .iter()
                    .filter(|binding| binding.regulation == law_id)
                    .map(move |binding| LawConsumer {
                        law_id: reader.clone(),
                        article: binding.article.clone(),
                        target: binding.target.clone(),
                        target_article: binding.target_article.clone(),
                        kind: binding.kind,
                    })
            })
            .collect();
        consumers.sort();
        ConsumersResult {
            consumers,
            complete: index.unknown_bindings.is_empty() && index.failed_law_ids.is_empty(),
            skipped_count: index.failed_law_ids.len(),
        }
    }

    /// Get the snapshot's implements index, building it on first use.
    ///
    /// Single-flighted on `implements_build_lock`; the (potentially
    /// fetching) build never holds the `implements_index` RwLock itself,
    /// so a concurrent `record_save` — which runs under the writable-own
    /// backend mutex that the scan may also need — can always complete.
    ///
    /// Stale-while-revalidate across snapshots: a TTL refresh carries the
    /// previous index over flagged stale. The first lookup to win the
    /// build lock rebuilds against this snapshot (cheap — the
    /// content-addressed `implements_memo` means only *changed* bodies
    /// are fetched/parsed); every other lookup keeps serving the carried
    /// index instead of queueing behind the rebuild. Only a traject that
    /// has never built an index at all (first lookup of the process)
    /// blocks all callers on the one initial scan.
    async fn implements_index_get_or_build(&self) -> Arc<ImplementsIndex> {
        let carried = {
            let guard = self.implements_index.read().await;
            match guard.as_ref() {
                Some(index) if !self.implements_index_stale.load(Ordering::SeqCst) => {
                    return Arc::clone(index);
                }
                other => other.cloned(),
            }
        };

        let _build = match &carried {
            // Nothing to serve: every caller waits for the one build.
            None => self.implements_build_lock.lock().await,
            // Stale index available: only one task rebuilds; the rest
            // serve the carried index rather than queueing up.
            Some(stale) => match self.implements_build_lock.try_lock() {
                Ok(guard) => guard,
                Err(_) => return stale.clone(),
            },
        };

        // Re-check under the build lock: the previous holder may have
        // (re)built while we waited.
        {
            let guard = self.implements_index.read().await;
            if let Some(index) = guard.as_ref()
                && !self.implements_index_stale.load(Ordering::SeqCst)
            {
                return Arc::clone(index);
            }
        }

        let index = self.build_implements_index().await;
        *self.implements_index.write().await = Some(index.clone());
        self.implements_index_stale.store(false, Ordering::SeqCst);
        index
    }

    /// One pass over the snapshot's laws producing the implements index.
    /// Per law, in cost order:
    /// - **overlay** entries (saved in this traject) are parsed from the
    ///   overlay body — no fetch, O(locally saved laws);
    /// - **loaded** entries (local sources) reuse the `implements` list
    ///   the corpus parsed at load time — no fetch, no parse;
    /// - **metadata-only** entries hit the cross-snapshot
    ///   `implements_memo` by `(source_id, blob sha)` — only bodies whose
    ///   sha changed since the last build (or were never seen) are
    ///   fetched via [`law_yaml`] (which also feeds the body cache) and
    ///   parsed.
    ///
    /// The memo is swapped wholesale at the end so it only ever holds the
    /// current snapshot's entries (bounded by corpus size, and a build
    /// cancelled mid-flight — client disconnect — leaves the old memo
    /// intact).
    async fn build_implements_index(&self) -> Arc<ImplementsIndex> {
        let overlay = self.overlay.read().await.clone();
        let memo = self.implements_memo.read().await.clone();
        let mut new_memo: ImplementsMemo = HashMap::new();

        // Collect what we need first so the source_map borrow doesn't
        // live across the awaits below.
        struct ScanEntry {
            law_id: String,
            source_id: String,
            relative_path: String,
            content_sha: Option<String>,
            loaded_links: Option<ScannedLinks>,
        }
        let entries: Vec<ScanEntry> = self
            .corpus
            .source_map
            .laws()
            .map(|law| ScanEntry {
                law_id: law.law_id.clone(),
                source_id: law.source_id.clone(),
                relative_path: law.relative_path.clone(),
                content_sha: law.content_sha.clone(),
                loaded_links: law.is_loaded().then(|| ScannedLinks {
                    implements: law.implements.clone(),
                    bindings: law.bindings.clone(),
                }),
            })
            .collect();

        // Cold builds would fetch every metadata-only body. One Contents
        // call per law is O(corpus) and times out on large GitHub-backed
        // trajects, so when a single source has many bodies to fetch, pull
        // the whole source in one archive request and serve the scan from
        // memory. Holds parsed `implements` lists and bindings (NOT bodies — the backend
        // parses and discards bodies during the streamed archive extraction,
        // so neither side ever materialises the whole corpus), keyed by
        // (source_id, source-relative path) to match the loop's per-entry
        // lookup.
        let mut bulk: HashMap<(String, String), ScannedLinks> = HashMap::new();
        {
            let mut misses: HashMap<&str, usize> = HashMap::new();
            // Sources with memo hits whose bindings are not known. Their
            // implements need nothing, but the backend's committed index
            // may describe the bindings by now (regenerated with them, blob
            // shas unchanged), and asking it costs no body fetch.
            let mut unknown_bindings: HashSet<&str> = HashSet::new();
            for entry in &entries {
                if overlay.contains_key(&entry.law_id) || entry.loaded_links.is_some() {
                    continue;
                }
                let memo_hit = entry
                    .content_sha
                    .as_ref()
                    .and_then(|sha| memo.get(&(entry.source_id.clone(), sha.clone())));
                match memo_hit {
                    None => *misses.entry(entry.source_id.as_str()).or_default() += 1,
                    Some(hit) if hit.bindings.is_none() => {
                        unknown_bindings.insert(entry.source_id.as_str());
                    }
                    Some(_) => {}
                }
            }
            for (source_id, count) in misses {
                if count < BULK_FETCH_THRESHOLD {
                    continue;
                }
                let Some(backend_entry) = self.corpus.backends.get(source_id) else {
                    continue;
                };
                let result = {
                    let backend = backend_entry.backend.lock().await;
                    backend.read_all_law_links().await
                };
                match result {
                    Ok(files) => {
                        tracing::info!(
                            source_id,
                            files = files.len(),
                            "implements scan: bulk-loaded source in one request"
                        );
                        for law in files {
                            bulk.insert(
                                (source_id.to_string(), law.path),
                                ScannedLinks {
                                    implements: law.implements,
                                    bindings: law.bindings,
                                },
                            );
                        }
                    }
                    Err(e) => {
                        tracing::warn!(
                            source_id,
                            error = %e,
                            "implements scan: bulk source load failed; falling back to per-law fetch"
                        );
                    }
                }
            }
            for source_id in unknown_bindings {
                if bulk.keys().any(|(id, _)| id == source_id) {
                    continue;
                }
                let Some(backend_entry) = self.corpus.backends.get(source_id) else {
                    continue;
                };
                let result = {
                    let backend = backend_entry.backend.lock().await;
                    backend.read_index_law_links().await
                };
                match result {
                    Ok(Some(files)) => {
                        for law in files {
                            bulk.insert(
                                (source_id.to_string(), law.path),
                                ScannedLinks {
                                    implements: law.implements,
                                    bindings: law.bindings,
                                },
                            );
                        }
                    }
                    Ok(None) => {}
                    Err(e) => tracing::debug!(
                        source_id,
                        error = %e,
                        "implements scan: index read for unknown bindings failed"
                    ),
                }
            }
        }

        let mut index = ImplementsIndex {
            implements_by_law: HashMap::new(),
            bindings_by_law: HashMap::new(),
            unknown_bindings: HashSet::new(),
            failed_law_ids: Vec::new(),
        };
        for entry in entries {
            let links = if let Some(body) = overlay.get(&entry.law_id) {
                // A body saved in this traject supersedes both the loaded
                // content and the enumerated blob; never memo it under the
                // (pre-save) snapshot sha.
                ScannedLinks::from(collect_law_links(body))
            } else if let Some(links) = entry.loaded_links {
                links
            } else {
                let memo_key = entry.content_sha.map(|sha| (entry.source_id.clone(), sha));
                let bulk_hit = bulk.get(&(entry.source_id.clone(), entry.relative_path.clone()));
                // A memo entry without bindings yields to a bulk read that
                // has them; the bulk read happens only when enough other
                // laws missed, so this never costs a fetch of its own.
                let memo_hit = memo_key
                    .as_ref()
                    .and_then(|key| memo.get(key))
                    .filter(|hit| {
                        hit.bindings.is_some()
                            || bulk_hit.is_none_or(|bulk| bulk.bindings.is_none())
                    });
                if let Some(hit) = memo_hit {
                    let mut links = hit.clone();
                    // A body this process already holds for the same blob
                    // makes unknown bindings known, at the cost of a parse.
                    if links.bindings.is_none()
                        && let Some((_, sha)) = &memo_key
                        && let Some(text) = self
                            .cached_body_text(&entry.source_id, &entry.relative_path, sha)
                            .await
                    {
                        links.bindings = try_collect_law_bindings(&text).ok();
                    }
                    if let Some(key) = memo_key {
                        new_memo.insert(key, links.clone());
                    }
                    links
                } else if let Some(links) = bulk_hit {
                    // Links came (already parsed) from the one-shot
                    // archive scan above.
                    let links = links.clone();
                    if let Some(key) = memo_key {
                        new_memo.insert(key, links.clone());
                    }
                    links
                } else {
                    // Resolve through `law_yaml`, NOT `LoadedLaw::yaml_content`:
                    // metadata-only bodies are fetched lazily (and cached in
                    // `body_cache` for subsequent opens).
                    match self.law_yaml(&entry.law_id).await {
                        Ok(Some(yaml)) => {
                            let links = ScannedLinks::from(collect_law_links(&yaml));
                            if let Some(key) = memo_key {
                                new_memo.insert(key, links.clone());
                            }
                            links
                        }
                        // A genuine miss (the file vanished from the branch
                        // between enumeration and now) has nothing to index
                        // and nothing to retry. A source without a usable
                        // backend is not this case — `law_yaml` errors for
                        // that, so it lands in `failed_law_ids` below.
                        Ok(None) => continue,
                        Err(e) => {
                            tracing::debug!(law_id = %entry.law_id, error = %e, "implements scan: body fetch failed");
                            index.failed_law_ids.push(entry.law_id);
                            continue;
                        }
                    }
                }
            };
            index.insert_links(entry.law_id, links);
        }
        if !index.failed_law_ids.is_empty() {
            tracing::warn!(
                failed = index.failed_law_ids.len(),
                indexed = index.implements_by_law.len(),
                "implements index built with fetch failures; implementor lists may be incomplete until the next snapshot"
            );
        }
        index.failed_law_ids.sort();

        *self.implements_memo.write().await = new_memo;
        Arc::new(index)
    }

    /// The cached body of one version file, when the cache holds it for
    /// blob `sha`. The lock is released before the caller goes on, so it
    /// may fetch (and cache) other bodies.
    async fn cached_body_text(
        &self,
        source_id: &str,
        relative_path: &str,
        sha: &str,
    ) -> Option<Arc<str>> {
        self.body_cache
            .read()
            .await
            .get(&global_body_key(source_id, relative_path))
            .filter(|body| body.blob_sha == sha)
            .map(|body| Arc::clone(&body.text))
    }

    /// Law ids that have been edited in this traject: the diff between the
    /// writable-own source's traject branch and its base branch, mapped
    /// back to law ids via the source map.
    ///
    /// This is the durable source of truth for "what changed in this
    /// traject" — every save commits to the branch, so the branch-vs-base
    /// diff survives process restarts and is shared across all members
    /// (unlike the in-memory `overlay`, which is only a read-your-writes
    /// cache). Returns an empty list when nothing has been saved yet (the
    /// traject branch doesn't exist → the Compare API 404s → empty) or the
    /// writable-own backend isn't initialised.
    ///
    /// Cached for [`CHANGED_LAWS_TTL`] (see `changed_cache`) so the library
    /// sidebar's repeated loads don't each spend a GitHub Compare call. An
    /// expired entry is served as it is while a background task refreshes it
    /// (stale-while-revalidate, see [`Self::start_changed_refresh`]); a
    /// failed refresh keeps the stale entry for another TTL window, so the
    /// sidebar keeps showing the last-known edit set instead of dropping the
    /// section. Only a call with nothing cached waits for GitHub: the first
    /// for this traject in the process, or the first after the traject's
    /// sources changed.
    ///
    /// `token` is the acting user's GitHub token, used when the writable-own
    /// source has no server-side credential of its own (the private-repo
    /// traject route — see [`backend_needs_user_token`]). The
    /// *diff* is not user-specific: every member sees the same branch-vs-base
    /// set, so the cache stays per traject. An **empty result caused by the
    /// absence of a usable token** is user-specific though, so that one is
    /// never written to the shared cache — it would otherwise be served for a
    /// full TTL window to members who do have a link, blanking their
    /// "Bewerkt" section.
    ///
    /// The refresh therefore needs a credential that can see the repo. When
    /// the backend has its own, any request starts it; when only a personal
    /// token gets in, the first caller past the TTL who carries one lends it
    /// to the background task. A caller without a token keeps being served
    /// the stale entry rather than blanking it.
    pub async fn changed_law_ids(
        self: &Arc<Self>,
        token: Option<&str>,
    ) -> Result<Vec<String>, regelrecht_corpus::error::CorpusError> {
        // Cached and fresh: serve it. Expired: serve it too (below).
        let stale = match self.changed_cache.read().await.as_ref() {
            None => None,
            Some(cached) if cached.computed_at.elapsed() < CHANGED_LAWS_TTL => {
                return Ok(cached.law_ids.clone());
            }
            Some(cached) => Some(cached.law_ids.clone()),
        };

        let needs_user_token = self.own_source_needs_user_token;

        if let Some(stale_ids) = stale {
            self.start_changed_refresh(needs_user_token, token);
            return Ok(stale_ids);
        }

        // Nothing cached: the first call of the process, so there is nothing
        // to serve instead and this request has to wait for the diff. Single-
        // flight it: concurrent callers queue on the gate and the double-check
        // below lets everyone but the first return the winner's freshly-cached
        // diff instead of firing their own Compare.
        // Bounded: the gate is held across a GitHub Compare call, and that
        // call has its own multi-second timeout. Waiting unboundedly would
        // turn a persistently failing upstream (rate limit, outage) into a
        // queue — the Nth concurrent member would wait N timeouts where
        // before this gate existed they each waited one, and the sidebar
        // blocks on this request. On timeout we simply do what the code did
        // before the gate: compute for ourselves. The herd-collapsing still
        // works in the normal case, where the winner returns in well under
        // this budget.
        let _gate = tokio::time::timeout(
            CHANGED_REFRESH_GATE_WAIT,
            self.changed_refresh_gate.clone().lock_owned(),
        )
        .await
        .ok();
        if let Some(cached) = self.changed_cache.read().await.as_ref()
            && cached.computed_at.elapsed() < CHANGED_LAWS_TTL
        {
            return Ok(cached.law_ids.clone());
        }

        let ids = self.compute_changed_law_ids(token).await?;
        // Only a result that could actually see the repo is worth
        // sharing with the other members of this traject.
        //
        // Known and accepted limitation: on the private-repo leg an
        // empty diff is ambiguous. It is what a branch without edits
        // returns, but ALSO what a member gets whose token cannot see
        // the repo - GitHub answers 404 (not 403) for an invisible
        // private repo and `compare_files` maps that to "no files
        // changed". Such a member can therefore blank "Bewerkt" for
        // the others for up to one TTL window, after which any member
        // who *can* see the repo overwrites it with the truth. That
        // self-healing bound is why this is tolerated rather than
        // patched here: refusing to cache empty results instead would
        // leave a merged-away diff standing forever for token-less
        // members, which is worse. The real fix is upstream - teach
        // `compare_files` to distinguish 404 from "nothing changed" -
        // and is tracked separately.
        if token.is_some() || !needs_user_token {
            *self.changed_cache.write().await = Some(ChangedLawsCache {
                computed_at: Instant::now(),
                law_ids: ids.clone(),
            });
        }
        Ok(ids)
    }

    /// Refresh an expired changed-laws entry in the background, so the
    /// request that noticed the expiry is served the stale entry at once.
    ///
    /// The refresh needs a credential that can see the repo: the backend's
    /// own, or — when only a personal token gets in — this caller's `token`,
    /// copied into the task and dropped with it. Without either it would
    /// compute an empty list that says nothing about the branch, so nothing
    /// starts and the stale entry keeps serving until a linked member comes
    /// by. One refresh at a time (`changed_refresh_in_flight`).
    fn start_changed_refresh(self: &Arc<Self>, needs_user_token: bool, token: Option<&str>) {
        let refresh_token = if needs_user_token {
            match token {
                Some(token) => Some(token.to_string()),
                None => return,
            }
        } else {
            None
        };
        if self
            .changed_refresh_in_flight
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }
        let corpus = Arc::clone(self);
        tokio::spawn(async move {
            // RAII reset (not a trailing `store`): a panic inside the
            // recompute must not leave the flag latched true, or no request
            // would ever recompute again and the stale ids would serve until
            // process restart — the AtomicBool analogue of the snapshot
            // refresh's OwnedMutexGuard.
            let _reset = ResetOnDrop(Arc::clone(&corpus.changed_refresh_in_flight));
            corpus
                .recompute_changed_cache(refresh_token.as_deref())
                .await;
        });
    }

    /// Whether a refresh of the index snapshot needs a member's GitHub
    /// token, so that a request without one must not start it: that scan
    /// would be anonymous, fail on a private repository and spend the
    /// anonymous rate limit the whole editor shares.
    ///
    /// `false` when the writable-own source does not depend on a member's
    /// token at all ([`backend_needs_user_token`]). When it does,
    /// what this snapshot's own scan showed decides:
    ///
    /// - scanned with a member's token: `true`. That scan says nothing
    ///   about anonymous access;
    /// - scanned without one and listed: `false`, the repository is
    ///   readable anonymously (a public one);
    /// - scanned without one and refused for lack of access
    ///   ([`is_access_refusal`]): `true`, the same scan would be refused
    ///   again;
    /// - scanned without one and failed some other way (a 5xx, a timeout,
    ///   a rate limit): `false`, so requests without a token retry it once
    ///   per TTL.
    ///
    /// The second and last case matter with the user-token mode off, where
    /// no request ever carries a token and the index of such a traject
    /// would otherwise never refresh, or never recover from one failed
    /// scan. A refresh records how *it* scanned ([`next_snapshot`]), so an
    /// anonymous refresh keeps the permission and a refresh with a member's
    /// token withdraws it.
    fn index_refresh_needs_user_token(&self) -> bool {
        if !self.own_source_needs_user_token {
            return false;
        }
        self.own_index_scanned_with_user_token
            || self.own_index_error().is_some_and(is_access_refusal)
    }

    /// The background leg of [`changed_law_ids`]'s stale-while-revalidate:
    /// recompute the diff and swap it in. On failure the *stale* entry is
    /// re-armed for another TTL window (matching the snapshot refresh's
    /// degrade-to-stale stance) so a throttled upstream isn't re-hit by
    /// every subsequent request.
    ///
    /// Known bounded race: the wholesale swap can undo a concurrent
    /// [`Self::record_changed_law`] fold — a save that commits while the
    /// Compare call is in flight may briefly drop out of the diff (the
    /// Compare predates the save's commit, and the path→id mapping runs
    /// through this possibly-older snapshot's `source_map`). Self-heals
    /// at the next recompute, ≤ one [`CHANGED_LAWS_TTL`] window; the
    /// pre-existing invalidate-based code had the same window around a
    /// save.
    ///
    /// `token` is the personal token of the member whose request started
    /// the refresh, when the backend has no credential of its own (see
    /// [`Self::start_changed_refresh`]).
    async fn recompute_changed_cache(&self, token: Option<&str>) {
        match self.compute_changed_law_ids(token).await {
            Ok(ids) => {
                *self.changed_cache.write().await = Some(ChangedLawsCache {
                    computed_at: Instant::now(),
                    law_ids: ids,
                });
            }
            Err(e) => {
                tracing::warn!(
                    error = %e,
                    "changed-laws recompute failed; serving stale cached value for another TTL"
                );
                if let Some(cached) = self.changed_cache.write().await.as_mut() {
                    cached.computed_at = Instant::now();
                }
            }
        }
    }

    /// Fold a just-saved law into the cached changed-laws diff so the
    /// saving user sees their edit in the sidebar immediately
    /// (read-your-writes, the changed-laws analogue of [`record_save`]) —
    /// without the synchronous GitHub Compare call that invalidating the
    /// cache used to cost the next sidebar load. The entry's TTL clock is
    /// deliberately NOT reset: the next recompute reconciles against the
    /// real branch diff on schedule (covering e.g. a save that reverts a
    /// law back to its base content, which should eventually disappear
    /// from the list).
    pub async fn record_changed_law(&self, law_id: &str) {
        if let Some(cached) = self.changed_cache.write().await.as_mut()
            && !cached.law_ids.iter().any(|id| id == law_id)
        {
            cached.law_ids.push(law_id.to_string());
            cached.law_ids.sort();
        }
        // No cache entry yet: leave it absent — the next changed-laws
        // request computes the real diff (which includes this save).
    }

    /// Uncached computation behind [`changed_law_ids`]: ask the writable-own
    /// backend for its branch-vs-base diff — authenticating with `token` when
    /// the backend has no credential of its own — and map the changed paths
    /// to law ids via the source map.
    async fn compute_changed_law_ids(
        &self,
        token: Option<&str>,
    ) -> Result<Vec<String>, regelrecht_corpus::error::CorpusError> {
        let Some(entry) = self.corpus.backends.get(&self.writable_own_source_id) else {
            return Ok(Vec::new());
        };
        let changed = {
            let backend = entry.backend.lock().await;
            backend.changed_files_with_token(token).await?
        };
        if changed.is_empty() {
            return Ok(Vec::new());
        }
        // Match changed source-relative paths against loaded laws. Normalise
        // separators so a relative_path computed on a non-Unix host still
        // matches the forward-slash paths GitHub returns.
        let changed: std::collections::HashSet<String> =
            changed.into_iter().map(|p| p.replace('\\', "/")).collect();
        let mut ids: Vec<String> = self
            .corpus
            .source_map
            .laws()
            .filter(|law| changed.contains(&law.relative_path.replace('\\', "/")))
            .map(|law| law.law_id.clone())
            .collect();
        ids.sort();
        ids.dedup();
        Ok(ids)
    }
}

/// A built traject corpus plus the instant its index snapshot was
/// (re)built, for TTL expiry.
struct CachedCorpus {
    corpus: Arc<TrajectCorpus>,
    built_at: Instant,
}

impl CachedCorpus {
    fn is_fresh(&self, ttl: Duration) -> bool {
        self.built_at.elapsed() < ttl
    }
}

/// Per-traject cache slot. `state` holds the current snapshot (None until
/// first build); `build_lock` single-flights both the initial build and
/// TTL refreshes so concurrent first-touches share one clone and a
/// refresh herd collapses to one source enumeration. Behind an `Arc` so
/// the background refresh task can carry its `OwnedMutexGuard` across
/// `tokio::spawn`.
#[derive(Default)]
struct TrajectSlot {
    state: RwLock<Option<CachedCorpus>>,
    build_lock: Arc<Mutex<()>>,
    /// Consecutive failed TTL refreshes. Serving stale stays correct
    /// indefinitely, but a permanently broken source would otherwise
    /// re-warn every TTL window — the count rate-limits the warn to the
    /// first failure and every [`FAILED_REFRESH_WARN_EVERY`]th after
    /// that (the rest log at debug). Reset on any successful
    /// build/refresh.
    refresh_failures: AtomicU32,
}

/// Every how many consecutive refresh failures the full warn is repeated
/// (between repeats the failure logs at debug). At the 60s TTL this is
/// one warn per ~10 minutes for a permanently broken source.
const FAILED_REFRESH_WARN_EVERY: u32 = 10;

/// Lazy registry of per-traject corpora, mirroring the
/// `CorpusState`-per-traject design. Concurrent first-touches on the same
/// traject share one build; first-touches on *different* trajects never
/// block each other. A built snapshot is served for `index_ttl` and then
/// refreshed in place (see [`Self::get_or_build`]).
pub struct TrajectCorpusCache {
    cells: RwLock<HashMap<Uuid, Arc<TrajectSlot>>>,
    /// How long an index snapshot is served before it is refreshed.
    /// [`TRAJECT_INDEX_TTL`] in production; tests inject shorter values
    /// via [`Self::with_index_ttl`].
    index_ttl: Duration,
}

impl Default for TrajectCorpusCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TrajectCorpusCache {
    pub fn new() -> Self {
        Self::with_index_ttl(TRAJECT_INDEX_TTL)
    }

    /// Cache with a caller-chosen snapshot TTL — the injection point for
    /// tests that need to force (or rule out) a refresh without waiting
    /// out the production TTL.
    pub fn with_index_ttl(index_ttl: Duration) -> Self {
        Self {
            cells: RwLock::new(HashMap::new()),
            index_ttl,
        }
    }

    /// Get-or-build the corpus state for a traject.
    ///
    /// On a cache miss the slow path queries `traject_corpus_sources`,
    /// instantiates a backend per source (cloning when needed via
    /// `ensure_ready`), and stitches them into a [`CorpusState`].
    ///
    /// When the cached snapshot is older than the index TTL, the first
    /// request past the deadline kicks off a *background* refresh (see
    /// [`refresh_traject_corpus`] for what carries over) and — like every
    /// concurrent request while that refresh is in flight — keeps being
    /// served the stale snapshot. No request ever waits out the source
    /// re-enumeration (stale-while-revalidate); only the very first build
    /// of a traject blocks, because there is nothing to serve yet. A
    /// failed refresh extends the stale snapshot for another TTL window
    /// instead of erroring reads (same degrade-to-stale stance as
    /// [`TrajectCorpus::changed_law_ids`]).
    ///
    /// A request without a token starts no refresh when the writable-own
    /// source can only be scanned with a member's token (see
    /// [`TrajectCorpus::index_refresh_needs_user_token`], which exempts a
    /// repository the last scan read anonymously). Such a request is served
    /// the stale snapshot, which is left as it is and *not* re-armed, so a
    /// request that carries a token refreshes at once. No such request is
    /// promised: while only token-less requests arrive (every active member
    /// unlinked, or only handlers that pass no token) the snapshot stays
    /// stale without bound.
    ///
    /// `own_scan_token` is the acting user's linked GitHub token, used
    /// **transiently** as a fallback for the index scan of the traject's
    /// writable-own source when the server has no token for it (the scan
    /// mirror of the request-bound read fallback). It is never stored on
    /// the cached snapshot or in any key — only the *result* of a scan is
    /// shared, which is acceptable because the law metadata it produces is
    /// visible to every traject member anyway. One extra rule: a cached
    /// snapshot whose writable-own scan **failed without** a user token is
    /// rebuilt synchronously when a request finally carries one — serving
    /// the broken snapshot to that request would fail it loudly for no
    /// reason when the user's own access can heal the index right now.
    ///
    /// # Errors
    ///
    /// When the traject does not exist or has no writable-own source, the
    /// database query fails, or the first build of its corpus fails.
    pub async fn get_or_build(
        &self,
        pool: &PgPool,
        traject_id: Uuid,
        github: &GithubSettings,
        own_scan_token: Option<&str>,
    ) -> Result<Arc<TrajectCorpus>, TrajectCorpusError> {
        // A snapshot whose writable-own scan failed while no user token was
        // available is worth one immediate retry now that this request
        // carries a token. (A failure scanned WITH a token is served as-is
        // — retrying it per request would hammer GitHub with scans that
        // keep failing; the TTL refresh retries on schedule.)
        let heals_own_index = |corpus: &TrajectCorpus| {
            own_scan_token.is_some()
                && corpus.own_index_error().is_some()
                && !corpus.own_index_scanned_with_user_token
        };

        let slot = {
            let mut map = self.cells.write().await;
            map.entry(traject_id)
                .or_insert_with(|| Arc::new(TrajectSlot::default()))
                .clone()
        };

        // Fast path: a fresh snapshot serves without touching the build
        // lock. A stale snapshot is served just as fast — expiry only
        // decides whether a background refresh is kicked off first.
        {
            let state = slot.state.read().await;
            match state.as_ref() {
                Some(cached) if heals_own_index(&cached.corpus) => {
                    // Fall through to the synchronous build below: this
                    // request's token can repair the broken index.
                }
                Some(cached) if cached.is_fresh(self.index_ttl) => {
                    tracing::debug!(traject = %traject_id, cache = "hit", "traject corpus served from cache");
                    return Ok(Arc::clone(&cached.corpus));
                }
                Some(cached) => {
                    let stale = cached.corpus.clone();
                    drop(state);
                    // Stale: only one task refreshes (`try_lock`); everyone
                    // else — including the winner — serves stale rather than
                    // queueing up behind a network round-trip. The refresh
                    // borrows this request's scan token (owned copy for the
                    // spawned task; dropped with it). Without a token there
                    // is no refresh at all when the scan would need one.
                    let may_refresh =
                        own_scan_token.is_some() || !stale.index_refresh_needs_user_token();
                    if may_refresh && let Ok(guard) = Arc::clone(&slot.build_lock).try_lock_owned()
                    {
                        spawn_background_refresh(
                            guard,
                            slot.clone(),
                            stale.clone(),
                            traject_id,
                            self.index_ttl,
                            own_scan_token.map(str::to_string),
                        );
                    }
                    return Ok(stale);
                }
                None => {}
            }
        }

        // Nothing cached (or a broken-own-index snapshot this request's
        // token can heal): every caller must wait for the one build.
        let _build = slot.build_lock.clone().lock_owned().await;

        // Re-check under the build lock: the previous holder may have
        // built while we waited. A snapshot this request's token could
        // still heal is NOT served — it is exactly what we came to rebuild.
        if let Some(cached) = slot.state.read().await.as_ref()
            && !heals_own_index(&cached.corpus)
        {
            tracing::debug!(traject = %traject_id, cache = "hit", "traject corpus served from cache");
            return Ok(Arc::clone(&cached.corpus));
        }

        tracing::debug!(traject = %traject_id, cache = "cold", "building traject corpus (cold)");
        let corpus = timing::measure(
            "build",
            build_traject_corpus(pool, traject_id, github, own_scan_token),
        )
        .await?;

        slot.refresh_failures.store(0, Ordering::SeqCst);
        *slot.state.write().await = Some(CachedCorpus {
            corpus: corpus.clone(),
            built_at: Instant::now(),
        });
        Ok(corpus)
    }

    /// Drop the cached entry for a traject so the next request rebuilds.
    /// Used after the traject's sources change so stale clones aren't
    /// served further.
    pub async fn invalidate(&self, traject_id: Uuid) {
        self.cells.write().await.remove(&traject_id);
    }
}

/// The background leg of [`TrajectCorpusCache::get_or_build`]'s
/// stale-while-revalidate: refresh the index snapshot off the request
/// path and swap it into the slot. `guard` is the slot's build lock,
/// won by `try_lock` on the request path and held until the swap so a
/// concurrent expiry cannot start a second enumeration.
///
/// On failure the stale snapshot is re-armed for another TTL window —
/// the re-armed `built_at` stops every subsequent request from
/// re-attempting against a throttled upstream. The warn is rate-limited
/// via `refresh_failures`: a permanently broken source fails every TTL
/// window, and repeating the same warn each minute drowns the log
/// without new signal.
///
/// Races it tolerates: a [`TrajectCorpusCache::invalidate`] between
/// spawn and swap orphans the slot (it's no longer in `cells`), so the
/// swap writes into state nobody reads again — the next request builds
/// cold, which is exactly what invalidation asks for.
fn spawn_background_refresh(
    guard: tokio::sync::OwnedMutexGuard<()>,
    slot: Arc<TrajectSlot>,
    old: Arc<TrajectCorpus>,
    traject_id: Uuid,
    index_ttl: Duration,
    own_scan_token: Option<String>,
) {
    tokio::spawn(async move {
        let _guard = guard;
        // Between losing the state read lock and winning the build lock a
        // previous holder may already have refreshed — don't enumerate the
        // sources twice within one TTL window.
        if let Some(cached) = slot.state.read().await.as_ref()
            && cached.is_fresh(index_ttl)
        {
            return;
        }

        let span = tracing::info_span!("traject_index_refresh", traject = %traject_id);
        let outcome = tracing::Instrument::instrument(
            refresh_traject_corpus(&old, traject_id, own_scan_token.as_deref()),
            span,
        )
        .await;
        // `own_scan_token` dies with this task — the refreshed snapshot
        // only ever carries the scan *result*.
        apply_refresh_outcome(&slot, old, traject_id, outcome).await;
    });
}

/// Swap a refresh outcome into the slot: a fresh snapshot on success, the
/// re-armed stale one on failure. Factored out of
/// [`spawn_background_refresh`] so the failure stance is unit-testable
/// without needing a source that fails to enumerate.
async fn apply_refresh_outcome(
    slot: &TrajectSlot,
    old: Arc<TrajectCorpus>,
    traject_id: Uuid,
    outcome: Result<Arc<TrajectCorpus>, TrajectCorpusError>,
) {
    match outcome {
        Ok(refreshed) => {
            slot.refresh_failures.store(0, Ordering::SeqCst);
            *slot.state.write().await = Some(CachedCorpus {
                corpus: refreshed,
                built_at: Instant::now(),
            });
        }
        Err(e) => {
            let failures = slot.refresh_failures.fetch_add(1, Ordering::SeqCst) + 1;
            if failures == 1 || failures.is_multiple_of(FAILED_REFRESH_WARN_EVERY) {
                tracing::warn!(
                    traject = %traject_id,
                    error = %e,
                    consecutive_failures = failures,
                    "traject index refresh failed; serving stale snapshot for another TTL"
                );
            } else {
                tracing::debug!(
                    traject = %traject_id,
                    error = %e,
                    consecutive_failures = failures,
                    "traject index refresh failed again; serving stale snapshot for another TTL"
                );
            }
            *slot.state.write().await = Some(CachedCorpus {
                corpus: old,
                built_at: Instant::now(),
            });
        }
    }
}

#[derive(Debug)]
pub enum TrajectCorpusError {
    NotFound,
    NoWritableOwn,
    Db(sqlx::Error),
    Corpus(regelrecht_corpus::error::CorpusError),
}

impl std::fmt::Display for TrajectCorpusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => write!(f, "traject not found or has no sources"),
            Self::NoWritableOwn => write!(f, "traject has no writable-own source configured"),
            Self::Db(e) => write!(f, "database error: {e}"),
            Self::Corpus(e) => write!(f, "corpus error: {e}"),
        }
    }
}

impl std::error::Error for TrajectCorpusError {}

impl From<sqlx::Error> for TrajectCorpusError {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e)
    }
}

impl From<regelrecht_corpus::error::CorpusError> for TrajectCorpusError {
    fn from(e: regelrecht_corpus::error::CorpusError) -> Self {
        Self::Corpus(e)
    }
}

/// Build a fresh [`TrajectCorpus`]: load sources from DB, clone backends,
/// produce a [`SourceMap`].
///
/// `own_scan_token`: per-call user-token fallback for the index scan of
/// the writable-own source (see [`TrajectCorpusCache::get_or_build`]).
/// Consumed by the enumeration only — it is not handed to the backends
/// (request-bound reads/writes resolve their own per-request token) and
/// never stored on the returned structure.
#[tracing::instrument(name = "build_traject_corpus", skip_all, fields(traject = %traject_id))]
async fn build_traject_corpus(
    pool: &PgPool,
    traject_id: Uuid,
    settings: &GithubSettings,
    own_scan_token: Option<&str>,
) -> Result<Arc<TrajectCorpus>, TrajectCorpusError> {
    let rows = sqlx::query_as::<_, TrajectSourceRow>(
        "SELECT source_id, name, source_type::text AS source_type,
                gh_owner, gh_repo, gh_branch, gh_base_branch, gh_path, gh_ref,
                local_path, priority, auth_ref, scopes, is_writable_own
         FROM traject_corpus_sources
         WHERE traject_id = $1
         ORDER BY priority",
    )
    .bind(traject_id)
    .fetch_all(pool)
    .await?;

    if rows.is_empty() {
        return Err(TrajectCorpusError::NotFound);
    }

    // Confirm the traject has a writable_own source — without one we
    // can't route saves on laws read from the seed sources. The actual
    // routing happens via `write_target_for_source` below; the local
    // here is just the guard against a misconfigured traject.
    let writable_own_source_id = rows
        .iter()
        .find(|r| r.is_writable_own)
        .map(|r| r.source_id.clone())
        .ok_or(TrajectCorpusError::NoWritableOwn)?;

    // Traject-flow-specific, so it never made it into `Source`: the branch
    // the traject branch is cut from. Kept on the snapshot so a failed
    // index scan can be diagnosed without a second DB round trip.
    let own_base_branch = rows
        .iter()
        .find(|r| r.is_writable_own)
        .and_then(|r| r.gh_base_branch.clone());

    // Build the read-source → write-target-source map. Every non-
    // writable_own source (local seed, GitHub seed, …) is routed to the
    // writable_own's backend so a save on any read-only seed-loaded law
    // lands on the traject's branch. The earlier `auth_ref`-only
    // mapping only fired when the writable_own's auth_ref matched a
    // seed's source_id verbatim, which broke for preview/local-stack
    // deploys where the seed is `local` but auth_ref still resolves a
    // GitHub token — saves on those laws then silently fell back to
    // the local backend and never reached the traject branch.
    let mut write_target_for_source: HashMap<String, String> = HashMap::new();
    for row in &rows {
        if !row.is_writable_own {
            write_target_for_source.insert(row.source_id.clone(), writable_own_source_id.clone());
        }
    }

    let sources: Vec<Source> = rows.iter().map(|r| r.to_source()).collect();
    let registry = CorpusRegistry::from_sources(sources.clone());

    // The backends and the index do not depend on each other: check the
    // backends' branches while the sources are listed, instead of after.
    let (backends, (source_map, index_failures)) = tokio::join!(
        init_traject_backends(
            traject_id,
            &rows,
            &sources,
            &writable_own_source_id,
            settings,
            own_scan_token,
        ),
        index_traject_sources(
            &registry,
            traject_id,
            &writable_own_source_id,
            settings,
            own_scan_token,
        ),
    );
    let backends = backends?;
    let own_source_needs_user_token =
        backend_needs_user_token(&backends, &writable_own_source_id).await;
    // The backend check creates a traject branch that is still missing (a
    // traject from before branches were cut when it was created). Listed at
    // the same time, the own repo may have been asked for before the branch
    // existed, so list once more now that it does. That costs a second
    // listing only when the own repo failed to list.
    let (source_map, index_failures) = if index_failures.contains_key(&writable_own_source_id) {
        index_traject_sources(
            &registry,
            traject_id,
            &writable_own_source_id,
            settings,
            own_scan_token,
        )
        .await
    } else {
        (source_map, index_failures)
    };

    Ok(Arc::new(TrajectCorpus {
        corpus: CorpusState {
            registry,
            source_map,
            backends,
            github: settings.clone(),
            index_failures,
            loading: false,
            lazy_bodies: Default::default(),
        },
        traject_id,
        own_base_branch,
        write_target_for_source,
        writable_own_source_id,
        overlay: Arc::new(RwLock::new(HashMap::new())),
        body_cache: RwLock::new(BoundedCache::default()),
        implements_index: RwLock::new(None),
        implements_index_stale: AtomicBool::new(false),
        implements_build_lock: Mutex::new(()),
        implements_memo: Arc::new(RwLock::new(HashMap::new())),
        changed_cache: Arc::new(RwLock::new(None)),
        changed_refresh_in_flight: Arc::new(AtomicBool::new(false)),
        changed_refresh_gate: Arc::new(Mutex::new(())),
        sidecar_cache: RwLock::new(BoundedCache::default()),
        saved_sidecars: Arc::new(RwLock::new(HashSet::new())),
        scenario_list_cache: RwLock::new(BoundedCache::default()),
        sidecar_write_gen: AtomicU64::new(0),
        scenario_list_write_gen: AtomicU64::new(0),
        // Only the *fact* that a user token was available; the token
        // itself dies with this call.
        own_index_scanned_with_user_token: own_scan_token.is_some(),
        own_source_needs_user_token,
    }))
}

/// Whether `scan_error`, the text of a failed index scan, says that GitHub
/// refused access to the repository: a 404 (what it answers an anonymous
/// request for a private repository) or a 401. Anything else (a 5xx, a
/// transport failure, a truncated listing) may pass by itself.
///
/// A 403 counts as passing too. GitHub tells a rate limit from a refusal
/// in response headers, which the text does not carry, and an anonymous
/// request for a private repository gets a 404, so a 403 on that scan is
/// in practice a rate limit. Taking a real refusal for one costs a failed
/// scan per TTL; taking a rate limit for a refusal would stop the index
/// from ever refreshing.
///
/// A failed scan reaches this crate as text only
/// ([`regelrecht_corpus::SourceIndexFailure`]), so the status is read back
/// out of it by the crate that wrote it
/// ([`regelrecht_github::GithubError::api_status_in`]).
fn is_access_refusal(scan_error: &str) -> bool {
    matches!(
        regelrecht_github::GithubError::api_status_in(scan_error),
        Some(401 | 404)
    )
}

/// Whether reaching the source `own_source_id` depends on the *caller's*
/// GitHub token — i.e. its backend authenticates per call and has no
/// credential at rest. Asked once per build and kept on the snapshot
/// (`TrajectCorpus::own_source_needs_user_token`). Both background
/// refreshes consult it before they start without a token: the
/// branch-vs-base diff ([`TrajectCorpus::changed_law_ids`]) and the index
/// snapshot ([`TrajectCorpusCache::get_or_build`]). The backend's token and
/// the index scan's token come from the same resolver (see
/// [`init_traject_backends`]), so a backend without a credential at rest is
/// also a source the scan can only list anonymously.
///
/// This deliberately stops at the *capability* probe and does NOT mirror
/// `TrajectCredentials::for_read` all the way down: that path additionally
/// consults `write_requires_user_token` (config + the `github.user_oauth`
/// flag) and hands back `None` when the user-token mode is off. Answering
/// that question would mean a DB round-trip, and it would buy nothing: this
/// predicate only ever guards *caching and background-refresh* decisions,
/// and a token-less backend (`is_writable() == self.token.is_some()`)
/// short-circuits the diff to an empty list without touching GitHub anyway.
/// With the user-token mode off the effect is therefore a cheap empty
/// recompute per request rather than a shared cache entry — never a wrong
/// answer. For the index snapshot, see
/// [`TrajectCorpus::index_refresh_needs_user_token`].
///
/// `false` for everything else: a backend with a service token, a local
/// backend, or a missing backend all produce a token-independent result
/// that is safe to share across members and to recompute in the
/// background.
async fn backend_needs_user_token(
    backends: &HashMap<String, BackendEntry>,
    own_source_id: &str,
) -> bool {
    let Some(entry) = backends.get(own_source_id) else {
        return false;
    };
    if entry.writable {
        return false;
    }
    entry.backend.lock().await.supports_token_override()
}

/// Build a backend per traject source, scoped to a traject-specific clone
/// path, and check each one is ready. Fails only when the writable-own
/// backend cannot be built or initialised; any other source that fails is
/// left out.
async fn init_traject_backends(
    traject_id: Uuid,
    rows: &[TrajectSourceRow],
    sources: &[Source],
    writable_own_source_id: &str,
    settings: &GithubSettings,
    own_scan_token: Option<&str>,
) -> Result<HashMap<String, BackendEntry>, TrajectCorpusError> {
    let mut backends: HashMap<String, BackendEntry> = HashMap::new();
    for (row, source) in rows.iter().zip(sources.iter()) {
        // Token resolution honours `Source::strict_auth` (set by
        // `to_source` for the writable-own row): the writable-own resolves
        // strictly (no legacy `CORPUS_GIT_TOKEN` fallback), because its
        // `auth_ref` was derived from the create-request's repo coords and a
        // missing per-repo token MUST fail closed — not transparently ship
        // the central token to a user-chosen GitHub repo on the next push.
        // Seeded (non-writable) sources keep the legacy fallback so
        // pre-existing deployments that rely on a single global PAT for
        // read-only mirrors keep working. The index scan below
        // (`index_all_sources_async`) goes through the same resolver, so
        // scan and push can no longer disagree about the token.
        let token_result = settings
            .credentials()
            .resolve_source(source)
            .map(regelrecht_corpus::auth::TokenDecision::into_token);
        let token = token_result.unwrap_or_else(|e| {
            tracing::warn!(
                traject = %traject_id,
                source_id = %source.id,
                error = %e,
                "failed to resolve auth token for traject source"
            );
            None
        });
        // Diagnostic: token=None on the writable-own source means git
        // push will hit "could not read Username" later, and — for a
        // private repo — the index scan and every lazy body read will 404
        // just as hard, silently resolving the traject's own laws from the
        // seed corpus instead. Surface it now with both the source_id and
        // the resolved auth_ref so an operator can see whether the row
        // carries the expected ref and whether the env var matches.
        if token.is_none() && source.id == writable_own_source_id {
            let expected_env = regelrecht_corpus::auth::token_env_name(
                source.auth_ref.as_deref().unwrap_or(&source.id),
            );
            tracing::error!(
                traject = %traject_id,
                source_id = %source.id,
                auth_ref = ?source.auth_ref,
                auth_file = ?settings.auth_file(),
                expected_env = %expected_env,
                user_scan_token = own_scan_token.is_some(),
                "traject writable-own source resolved NO server token — server-side pushes \
                 fail, and on a private repo reads/index scans only work through the acting \
                 user's linked GitHub token (user_scan_token says whether this build has one)"
            );
        }

        let is_writable_own = source.id == writable_own_source_id;

        // The writable-own GitHub source goes through
        // `build_traject_github_backend` because it needs a base branch to
        // create its traject branch from; read-only base/seed GitHub
        // sources (minbzk-central, …) go through `create_backend`, which
        // builds the same Contents-API backend without one. Neither clones:
        // the implements scan that used to justify a local checkout now
        // reads the precomputed index out of the corpus repo, and body
        // reads ride the Contents API with conditional GETs (a 304 costs no
        // rate-limit quota). Local sources keep their configured path.
        let backend_result = match &source.source_type {
            SourceType::GitHub { github } if is_writable_own => build_traject_github_backend(
                traject_id,
                source,
                github,
                row.gh_base_branch.as_deref(),
                token.as_deref(),
                settings,
            ),
            SourceType::GitHub { .. } | SourceType::Local { .. } => {
                create_backend(source, token.as_deref(), settings)
            }
        };
        match backend_result {
            Ok(mut backend) => {
                if let Err(e) = backend.ensure_ready().await {
                    if is_writable_own {
                        // The traject's whole purpose is to push edits to
                        // this branch; falling through with a missing
                        // writable backend would make every save 503 with
                        // no signal that the underlying clone failed.
                        tracing::error!(
                            traject = %traject_id,
                            source_id = %source.id,
                            error = %e,
                            "traject writable-own backend init failed"
                        );
                        return Err(TrajectCorpusError::Corpus(e));
                    }
                    tracing::warn!(
                        traject = %traject_id,
                        source_id = %source.id,
                        error = %e,
                        "traject backend init failed, skipping"
                    );
                    continue;
                }
                let writable = backend.is_writable();
                backends.insert(
                    source.id.clone(),
                    BackendEntry {
                        backend: Arc::new(Mutex::new(backend)),
                        writable,
                    },
                );
            }
            Err(e) => {
                if is_writable_own {
                    tracing::error!(
                        traject = %traject_id,
                        source_id = %source.id,
                        error = %e,
                        "failed to create traject writable-own backend"
                    );
                    return Err(TrajectCorpusError::Corpus(e));
                }
                tracing::warn!(
                    traject = %traject_id,
                    source_id = %source.id,
                    error = %e,
                    "failed to create traject backend"
                );
            }
        }
    }
    Ok(backends)
}

/// Build a lightweight INDEX of every law across the traject's sources —
/// the private writable-own repo and the seeded central corpus — so the
/// bibliotheek search can surface any law without fetching every law's body
/// up front (which meant N per-file GitHub Contents API calls per traject
/// build — slow and rate-limited). Bodies are fetched lazily on first read
/// (see `TrajectCorpus::law_yaml`). Per-source index failures are tolerated
/// inside `index_all_sources_async` (a bad seed source is skipped, not
/// fatal). A failure to enumerate the writable-own source is the one we care
/// about most — its laws are the point of the traject — so it's logged at
/// error level for operators. The traject still opens, though: it degrades
/// (those laws missing from search until the next rebuild) rather than
/// failing entirely on what is usually a transient GitHub hiccup. The hard
/// failure path is the writable-own *backend* init
/// ([`init_traject_backends`]), which returns `Err` so a broken write target
/// never opens silently.
///
/// The scan may fall back to the acting user's token for the
/// writable-own source — and only for that source, only when the
/// server-side resolution yields no token (both enforced corpus-side
/// by `ScanTokenOverride`).
async fn index_traject_sources(
    registry: &CorpusRegistry,
    traject_id: Uuid,
    writable_own_source_id: &str,
    settings: &GithubSettings,
    own_scan_token: Option<&str>,
) -> (SourceMap, HashMap<String, String>) {
    let scan_override = own_scan_token.map(|token| regelrecht_corpus::ScanTokenOverride {
        source_id: writable_own_source_id,
        token,
    });
    let today = regelrecht_shared::dates::today_str();
    match timing::measure(
        "index",
        registry.index_all_sources_with_override(settings, scan_override, &today),
    )
    .await
    {
        Ok((map, failed)) => {
            if let Some(f) = failed
                .iter()
                .find(|f| f.source_id == writable_own_source_id)
            {
                tracing::error!(
                    traject = %traject_id,
                    source_id = %writable_own_source_id,
                    error = %f.error,
                    "traject writable-own source failed to index — the traject-scoped \
                     library refuses to serve (no silent fallback to seed-only laws) \
                     until a scan succeeds"
                );
            }
            let failures: HashMap<String, String> =
                failed.into_iter().map(|f| (f.source_id, f.error)).collect();
            (map, failures)
        }
        Err(e) => {
            tracing::warn!(
                traject = %traject_id,
                error = %e,
                "traject corpus load failed, falling back to local-only"
            );
            // Local-only fallback: every non-local source is absent from
            // the map, so record the enumeration error against each of
            // them — `/sources` then shows why their law_count is 0.
            let failures: HashMap<String, String> = registry
                .sources()
                .iter()
                .filter(|s| matches!(s.source_type, SourceType::GitHub { .. }))
                .map(|s| (s.id.clone(), e.to_string()))
                .collect();
            (
                registry
                    .load_local_sources(&today)
                    .unwrap_or_else(|_| SourceMap::new(regelrecht_shared::dates::today_str())),
                failures,
            )
        }
    }
}

/// Build a TTL-refreshed [`TrajectCorpus`] from an existing one: a fresh
/// index snapshot over the *same* sources and backends.
///
/// Carried over from `old` (so a refresh can never break in-flight save
/// semantics):
/// - the **backends map** — the same `Arc<Mutex<…>>` instances, so a save
///   holding a backend mutex across the refresh keeps excluding writers
///   and the writable-own → seed lock-ordering invariant is unaffected;
/// - the **post-save `overlay`** (shared `Arc`) — refreshed reads keep
///   seeing saved bodies (never resurrect pre-save content), and a save
///   that lands on the pre-refresh instance is visible post-refresh. The
///   entries are *reconciled* against the write-target branch first (see
///   [`reconcile_overlay`]) so a save overwritten externally stops being
///   pinned by this process;
/// - the **changed-laws cache** (shared `Arc`) — same reasoning for
///   `save_law`'s invalidation;
/// - the **implements index** (flagged stale) and the content-addressed
///   **implements memo** (shared `Arc`) — lookups keep serving the
///   previous index while the first post-refresh lookup rebuilds it, and
///   the rebuild only fetches bodies whose blob sha changed;
/// - the **write routing** (`write_target_for_source`,
///   `writable_own_source_id`) and the registry/auth config, which only
///   change through traject create/delete → [`TrajectCorpusCache::invalidate`].
///
/// Fresh in the new instance:
/// - the **`source_map` index snapshot** — the point of the refresh;
/// - the **`sidecar_cache`** and **`scenario_list_cache`** — so upstream
///   changes to notes and scenarios become visible.
///
/// Carried over per entry:
/// - the **`body_cache`** — a body stays while the new listing reports the
///   same blob sha for its file, so an upstream change still becomes
///   visible with this refresh and an unchanged law is not fetched again.
///
/// Any source failing to enumerate fails the whole refresh: the caller
/// then serves the previous (complete) snapshot for another TTL, which
/// strictly beats swapping in a snapshot with thousands of laws missing.
async fn refresh_traject_corpus(
    old: &Arc<TrajectCorpus>,
    traject_id: Uuid,
    own_scan_token: Option<&str>,
) -> Result<Arc<TrajectCorpus>, TrajectCorpusError> {
    let registry = old.corpus.registry.clone();
    let github = &old.corpus.github;
    // Same user-token fallback as the cold build: without it, a traject
    // whose writable-own repo is only readable through the acting user's
    // token could never refresh its index (every TTL refresh would fail
    // and re-arm the stale snapshot forever). Transient, like everywhere
    // else — the refreshed snapshot never carries the token.
    let scan_override = own_scan_token.map(|token| regelrecht_corpus::ScanTokenOverride {
        source_id: &old.writable_own_source_id,
        token,
    });
    let (source_map, failed) = registry
        .index_all_sources_with_override(
            github,
            scan_override,
            &regelrecht_shared::dates::today_str(),
        )
        .await?;
    if !failed.is_empty() {
        let details: Vec<String> = failed
            .iter()
            .map(|f| format!("{}: {}", f.source_id, f.error))
            .collect();
        return Err(TrajectCorpusError::Corpus(
            regelrecht_corpus::error::CorpusError::Config(format!(
                "index refresh for traject {traject_id} failed to enumerate sources: {details:?}"
            )),
        ));
    }

    // Only after a *successful* enumeration: a failed refresh must not
    // touch the overlay either.
    reconcile_overlay(old, &source_map).await;

    Ok(next_snapshot(old, source_map, own_scan_token.is_some()).await)
}

/// Assemble the next-snapshot [`TrajectCorpus`] over `source_map`,
/// carrying over everything [`refresh_traject_corpus`] documents.
/// Factored out of the refresh so tests can drive the carry-over
/// semantics with a hand-built source map (no registry enumeration).
async fn next_snapshot(
    old: &Arc<TrajectCorpus>,
    source_map: SourceMap,
    scanned_with_user_token: bool,
) -> Arc<TrajectCorpus> {
    // Carry the previous implements index (even one this snapshot itself
    // inherited and never rebuilt) so implementor lookups keep being
    // served during the post-refresh rebuild.
    let carried_index = old.implements_index.read().await.clone();
    let carried_bodies = carry_unchanged_bodies(&*old.body_cache.read().await, &source_map);
    Arc::new(TrajectCorpus {
        corpus: CorpusState {
            registry: old.corpus.registry.clone(),
            source_map,
            backends: old.corpus.backends.clone(),
            github: old.corpus.github.clone(),
            // A refresh only lands when every source enumerated (see
            // `refresh_traject_corpus`), so the refreshed snapshot has no
            // scan failures to report.
            index_failures: HashMap::new(),
            loading: false,
            lazy_bodies: Default::default(),
        },
        traject_id: old.traject_id,
        own_base_branch: old.own_base_branch.clone(),
        write_target_for_source: old.write_target_for_source.clone(),
        writable_own_source_id: old.writable_own_source_id.clone(),
        overlay: old.overlay.clone(),
        body_cache: RwLock::new(carried_bodies),
        implements_index: RwLock::new(carried_index),
        implements_index_stale: AtomicBool::new(true),
        implements_build_lock: Mutex::new(()),
        implements_memo: old.implements_memo.clone(),
        changed_cache: old.changed_cache.clone(),
        changed_refresh_in_flight: old.changed_refresh_in_flight.clone(),
        changed_refresh_gate: old.changed_refresh_gate.clone(),
        sidecar_cache: RwLock::new(BoundedCache::default()),
        saved_sidecars: Arc::clone(&old.saved_sidecars),
        scenario_list_cache: RwLock::new(BoundedCache::default()),
        sidecar_write_gen: AtomicU64::new(0),
        scenario_list_write_gen: AtomicU64::new(0),
        // How the scan behind *this* snapshot was attempted. A refresh
        // only lands when every source enumerated, so there is no own-index
        // failure for the heal path to read the flag against; what it
        // decides here is whether the next refresh may run without a token
        // (`index_refresh_needs_user_token`).
        own_index_scanned_with_user_token: scanned_with_user_token,
        // The backends are carried over, and so is what they answered.
        own_source_needs_user_token: old.own_source_needs_user_token,
    })
}

/// The bodies from `bodies` whose file `source_map` still lists with the
/// blob sha of the cached text. A file that changed, disappeared, or is
/// listed without a sha loses its body, and the next read fetches it.
fn carry_unchanged_bodies(
    bodies: &BoundedCache<CachedBody>,
    source_map: &SourceMap,
) -> BoundedCache<CachedBody> {
    let listed: HashMap<String, &str> = source_map
        .all_versions()
        .filter_map(|version| {
            let sha = version.content_sha.as_deref()?;
            Some((
                global_body_key(&version.source_id, &version.relative_path),
                sha,
            ))
        })
        .collect();
    bodies.retained(|key, body| listed.get(key).is_some_and(|sha| *sha == body.blob_sha))
}

/// Reconcile the read-your-writes overlay against the write-target
/// branch at refresh time: for every overlaid law, read the file the
/// save wrote (the writable-own branch for federated laws, the law's own
/// backend otherwise) and DROP the entry when the branch content no
/// longer equals the saved body — someone else (another replica, a
/// direct push) wrote after us, and serving their newer content restores
/// convergence. Without this, a law once saved on this process would
/// serve this process's body forever and every cross-replica save would
/// 412 against content the loser can never see.
///
/// Cost: O(locally saved laws), one backend read per entry, every TTL
/// window. Each backend lock is taken per entry — never across the loop
/// — and only the write-target backend is locked (no seed lock), so the
/// writable-own → seed lock-order invariant cannot be violated and an
/// in-flight save is never starved.
///
/// Failure stance: a read error keeps the entry (can't tell whether the
/// branch moved — keeping read-your-writes beats dropping a save on a
/// network blip). The removal itself is compare-and-remove: an entry
/// replaced by a concurrent `record_save` after this pass snapshotted it
/// is left alone.
///
/// Note the drop also fires on a *version rollover*, not just a direct
/// push: the path comes from the new `source_map`, which already picked
/// `best_per_law`. If a corpus update publishes a newer valid-from date
/// file for the same `law_id` (e.g. `2026-01-01.yaml` superseding the
/// user's `2025-01-01.yaml` save), the branch read returns the new
/// version, it differs from the saved body, and the overlay entry is
/// dropped — the newer version correctly supersedes the pinned save.
async fn reconcile_overlay(old: &Arc<TrajectCorpus>, source_map: &SourceMap) {
    let entries: Vec<(String, String)> = old
        .overlay
        .read()
        .await
        .iter()
        .map(|(law_id, body)| (law_id.clone(), body.clone()))
        .collect();

    for (law_id, overlay_body) in entries {
        // Resolve the write-target file in the NEW snapshot. If the law is
        // absent from this snapshot we KEEP the overlay entry rather than
        // dropping it: absence is ambiguous. A just-saved law can be missing
        // from a snapshot whose source enumeration ran between our branch
        // push and `record_save` returning (the GitHub Trees listing
        // predates the push) — dropping here would break read-your-writes for
        // a TTL window even though the save is safely on the branch. This
        // matches the read-error failure stance below: when we cannot read
        // the branch to compare, keep serving our save. A law genuinely
        // removed from the branch keeps its overlay entry until a later save
        // overwrites it — the read-your-writes trade-off this function makes.
        let branch_body = match source_map.get_law(&law_id) {
            None => continue,
            Some(law) => {
                let write_source_id = old
                    .write_target_for_source
                    .get(&law.source_id)
                    .cloned()
                    .unwrap_or_else(|| law.source_id.clone());
                let Some(entry) = old.corpus.backends.get(&write_source_id) else {
                    // Write backend gone (shouldn't happen outside config
                    // churn): nothing to compare against, keep the entry.
                    continue;
                };
                let read = {
                    let backend = entry.backend.lock().await;
                    backend
                        .read_file(std::path::Path::new(&law.relative_path))
                        .await
                };
                match read {
                    Ok(Some(body)) => body,
                    Ok(None) => {
                        // Trees enumeration found the law but the Contents
                        // read says it's gone — a TOCTOU gap symmetric with
                        // the Err arm below. We cannot tell a genuine delete
                        // from transient propagation lag, so keep the save
                        // (same "can't tell → keep" stance).
                        tracing::debug!(
                            law_id = %law_id,
                            "overlay reconcile: file not found on branch; keeping overlay entry"
                        );
                        continue;
                    }
                    Err(e) => {
                        tracing::debug!(
                            law_id = %law_id,
                            error = %e,
                            "overlay reconcile: branch read failed; keeping overlay entry"
                        );
                        continue;
                    }
                }
            }
        };

        if branch_body == overlay_body {
            // Our save is still what the branch holds — keep serving it.
            continue;
        }
        let mut overlay = old.overlay.write().await;
        if overlay.get(&law_id).map(String::as_str) == Some(overlay_body.as_str()) {
            overlay.remove(&law_id);
            tracing::info!(
                law_id = %law_id,
                "overlay entry superseded by branch content; dropping so reads converge"
            );
        }
    }
}

/// Build a [`GitHubApiBackend`] for a traject source — no clone, no
/// `/tmp` working tree. Reads, writes, branch-creation all go through
/// the GitHub REST API. The branch on the writable_own source is
/// created lazily (in `ensure_ready`) from `base_branch` if it doesn't
/// yet exist on the remote — preserving the "first save creates the
/// branch" behaviour the old `GitBackend` clone path had.
fn build_traject_github_backend(
    _traject_id: Uuid,
    _source: &Source,
    github: &GitHubSource,
    base_branch: Option<&str>,
    token: Option<&str>,
    settings: &GithubSettings,
) -> Result<Box<dyn regelrecht_corpus::backend::RepoBackend>, regelrecht_corpus::error::CorpusError>
{
    use regelrecht_corpus::github_api_backend::GitHubApiBackend;

    // `traject_id` and `source.id` used to namespace the on-disk clone
    // path; with the API backend the branch + URL already disambiguate,
    // so the parameters are kept on the signature for call-site
    // symmetry only.
    let backend = GitHubApiBackend::new(
        github,
        Some(base_branch.unwrap_or("main").to_string()),
        token.map(|t| t.to_string()),
        settings.client()?,
    );
    Ok(Box::new(backend))
}

/// DB row mirror for `traject_corpus_sources`. `gh_base_branch` is kept
/// outside [`Source`] because it's traject-flow-specific (clone-then-
/// branch-from) and the global [`Source`] type doesn't carry it.
#[derive(sqlx::FromRow, Debug, Clone)]
struct TrajectSourceRow {
    source_id: String,
    name: String,
    source_type: String,
    gh_owner: Option<String>,
    gh_repo: Option<String>,
    gh_branch: Option<String>,
    gh_base_branch: Option<String>,
    gh_path: Option<String>,
    gh_ref: Option<String>,
    local_path: Option<String>,
    priority: i32,
    auth_ref: Option<String>,
    scopes: serde_json::Value,
    is_writable_own: bool,
}

impl TrajectSourceRow {
    fn to_source(&self) -> Source {
        let source_type = match self.source_type.as_str() {
            "github" => SourceType::GitHub {
                github: GitHubSource {
                    owner: self.gh_owner.clone().unwrap_or_default(),
                    repo: self.gh_repo.clone().unwrap_or_default(),
                    branch: self.gh_branch.clone().unwrap_or_default(),
                    path: self.gh_path.clone(),
                    git_ref: self.gh_ref.clone(),
                },
            },
            _ => SourceType::Local {
                local: LocalSource {
                    path: PathBuf::from(self.local_path.clone().unwrap_or_default()),
                },
            },
        };

        let scopes = serde_json::from_value(self.scopes.clone()).unwrap_or_else(|e| {
            tracing::warn!(
                source_id = %self.source_id,
                error = %e,
                "traject_corpus_sources.scopes failed to deserialise, falling back to empty list"
            );
            Default::default()
        });

        Source {
            id: self.source_id.clone(),
            name: self.name.clone(),
            source_type,
            scopes,
            priority: self.priority.max(0) as u32,
            auth_ref: self.auth_ref.clone(),
            // The writable-own's `auth_ref` derives from user-supplied repo
            // coords (create-traject request), so EVERY token lookup for it
            // — backend construction here, but also the index scan inside
            // `CorpusRegistry::index_all_sources_async` — must resolve
            // strictly, without the legacy `CORPUS_GIT_TOKEN` fallback.
            strict_auth: self.is_writable_own,
            enriched: None,
            load_all: false,
            library_only: false,
        }
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests for the snapshot caches: the bounded lazy-body cache,
    //! the TTL freshness rule, the per-snapshot implements index (incl.
    //! the fetch-failure path) and the carry-over semantics of a TTL
    //! index refresh. The DB-backed `get_or_build` flow is covered by
    //! the `traject_reads_test` integration tests.
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    use std::path::Path;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use async_trait::async_trait;
    use regelrecht_corpus::backend::{
        FileEntry, PersistOutcome, RepoBackend, WriteContext as CorpusWriteContext,
    };
    use regelrecht_corpus::error::{CorpusError, Result as CorpusResult};
    use regelrecht_corpus::implements_index::IndexedLaw;
    use tokio::sync::Semaphore;

    /// In-memory backend stub: serves a fixed file set, optionally
    /// failing every read (the throttled-fetch path), and counts reads
    /// so tests can assert a cache hit skipped the backend.
    struct StubBackend {
        files: HashMap<String, String>,
        fail_reads: bool,
        reads: Arc<AtomicUsize>,
        /// Counts `read_all_files` (bulk) calls so a test can assert the
        /// scan pulled a source in one request instead of per-law.
        bulk_reads: Arc<AtomicUsize>,
        /// Serve the bulk read as a committed index from before the
        /// bindings field: implements lists with bindings not known.
        /// Shared, so a test can regenerate the "index" (switch it to one
        /// with bindings) after the corpus was built.
        index_without_bindings: Arc<AtomicBool>,
    }

    impl StubBackend {
        fn with_files(files: &[(&str, &str)]) -> Self {
            Self {
                files: files
                    .iter()
                    .map(|(p, c)| (p.to_string(), c.to_string()))
                    .collect(),
                fail_reads: false,
                index_without_bindings: Arc::new(AtomicBool::new(false)),
                reads: Arc::new(AtomicUsize::new(0)),
                bulk_reads: Arc::new(AtomicUsize::new(0)),
            }
        }

        fn failing() -> Self {
            Self {
                files: HashMap::new(),
                fail_reads: true,
                index_without_bindings: Arc::new(AtomicBool::new(false)),
                reads: Arc::new(AtomicUsize::new(0)),
                bulk_reads: Arc::new(AtomicUsize::new(0)),
            }
        }
    }

    #[async_trait]
    impl RepoBackend for StubBackend {
        async fn read_file(&self, path: &Path) -> CorpusResult<Option<String>> {
            self.reads.fetch_add(1, Ordering::SeqCst);
            if self.fail_reads {
                return Err(CorpusError::Git("simulated throttle".to_string()));
            }
            Ok(self.files.get(path.to_str().unwrap()).cloned())
        }
        async fn read_all_law_links(&self) -> CorpusResult<Vec<IndexedLaw>> {
            self.bulk_reads.fetch_add(1, Ordering::SeqCst);
            if self.fail_reads {
                return Err(CorpusError::Git("simulated throttle".to_string()));
            }
            Ok(self
                .files
                .iter()
                .map(|(p, c)| {
                    let links = collect_law_links(c);
                    IndexedLaw {
                        path: p.clone(),
                        implements: links.implements,
                        bindings: if self.index_without_bindings.load(Ordering::SeqCst) {
                            None
                        } else {
                            links.bindings
                        },
                    }
                })
                .collect())
        }
        async fn read_index_law_links(&self) -> CorpusResult<Option<Vec<IndexedLaw>>> {
            self.read_all_law_links().await.map(Some)
        }
        async fn write_file(&self, _: &Path, _: &str) -> CorpusResult<()> {
            Ok(())
        }
        async fn delete_file(&self, _: &Path) -> CorpusResult<()> {
            Ok(())
        }
        async fn list_files(&self, _: &Path, _: Option<&str>) -> CorpusResult<Vec<FileEntry>> {
            Ok(Vec::new())
        }
        async fn changed_files(&self) -> CorpusResult<Vec<String>> {
            if self.fail_reads {
                return Err(CorpusError::Git("simulated throttle".to_string()));
            }
            Ok(Vec::new())
        }
        async fn persist(&self, _: &CorpusWriteContext) -> CorpusResult<PersistOutcome> {
            Ok(PersistOutcome::default())
        }
        async fn ensure_ready(&mut self) -> CorpusResult<()> {
            Ok(())
        }
        fn is_writable(&self) -> bool {
            true
        }
    }

    fn backend_entry(backend: StubBackend) -> BackendEntry {
        BackendEntry {
            backend: Arc::new(Mutex::new(Box::new(backend) as Box<dyn RepoBackend>)),
            writable: true,
        }
    }

    /// Bare `TrajectCorpus` over the given index + backends; no DB, no
    /// network.
    fn test_corpus(
        source_map: SourceMap,
        backends: HashMap<String, BackendEntry>,
    ) -> TrajectCorpus {
        test_corpus_with_token_need(source_map, backends, false)
    }

    /// [`test_corpus`] with the answer to whether the own source can only
    /// be reached with a member's token, which a build asks
    /// [`backend_needs_user_token`].
    fn test_corpus_with_token_need(
        source_map: SourceMap,
        backends: HashMap<String, BackendEntry>,
        own_source_needs_user_token: bool,
    ) -> TrajectCorpus {
        TrajectCorpus {
            corpus: CorpusState {
                registry: CorpusRegistry::empty(),
                source_map,
                backends,
                github: GithubSettings::none(),
                index_failures: HashMap::new(),
                loading: false,
                lazy_bodies: Default::default(),
            },
            traject_id: Uuid::nil(),
            own_base_branch: None,
            write_target_for_source: HashMap::new(),
            writable_own_source_id: "own".to_string(),
            overlay: Arc::new(RwLock::new(HashMap::new())),
            body_cache: RwLock::new(BoundedCache::default()),
            implements_index: RwLock::new(None),
            implements_index_stale: AtomicBool::new(false),
            implements_build_lock: Mutex::new(()),
            implements_memo: Arc::new(RwLock::new(HashMap::new())),
            changed_cache: Arc::new(RwLock::new(None)),
            changed_refresh_in_flight: Arc::new(AtomicBool::new(false)),
            changed_refresh_gate: Arc::new(Mutex::new(())),
            sidecar_cache: RwLock::new(BoundedCache::default()),
            saved_sidecars: Arc::new(RwLock::new(HashSet::new())),
            scenario_list_cache: RwLock::new(BoundedCache::default()),
            sidecar_write_gen: AtomicU64::new(0),
            scenario_list_write_gen: AtomicU64::new(0),
            own_index_scanned_with_user_token: false,
            own_source_needs_user_token,
        }
    }

    fn metadata_entry(map: &mut SourceMap, law_id: &str, source_id: &str) {
        metadata_entry_with_sha(map, law_id, source_id, Some(&format!("sha-{law_id}-v1")));
    }

    fn metadata_entry_with_sha(
        map: &mut SourceMap,
        law_id: &str,
        source_id: &str,
        sha: Option<&str>,
    ) {
        map.load_metadata_entry(
            law_id,
            &format!("wet/{law_id}/2025-01-01.yaml"),
            None,
            source_id,
            source_id,
            // Distinct priorities per source: equal-priority conflicts
            // across sources are a hard SourceMap error.
            if source_id == "own" { 0 } else { 1 },
            sha,
        )
        .unwrap();
    }

    fn law_body(law_id: &str, implements: Option<&str>) -> String {
        match implements {
            Some(higher) => format!(
                "$id: {law_id}\narticles:\n  - number: '1'\n    machine_readable:\n      implements:\n        - law: {higher}\n"
            ),
            None => format!("$id: {law_id}\narticles: []\n"),
        }
    }

    // ---- BoundedCache ----

    #[test]
    fn body_cache_evicts_oldest_at_cap() {
        let mut cache = BoundedCache::default();
        for i in 0..BODY_CACHE_MAX_ENTRIES + 10 {
            cache.insert(format!("law_{i}"), "body".to_string());
        }
        assert_eq!(cache.map.len(), BODY_CACHE_MAX_ENTRIES);
        // The 10 oldest entries were evicted FIFO; the newest survive.
        assert!(cache.get("law_0").is_none());
        assert!(cache.get("law_9").is_none());
        assert!(cache.get("law_10").is_some());
        assert!(
            cache
                .get(&format!("law_{}", BODY_CACHE_MAX_ENTRIES + 9))
                .is_some()
        );
    }

    #[test]
    fn body_cache_overwrite_does_not_grow_or_evict() {
        let mut cache = BoundedCache::default();
        cache.insert("a".to_string(), "v1".to_string());
        cache.insert("b".to_string(), "v1".to_string());
        cache.insert("a".to_string(), "v2".to_string());
        assert_eq!(cache.map.len(), 2);
        assert_eq!(cache.order.len(), 2);
        assert_eq!(cache.get("a").map(String::as_str), Some("v2"));
    }

    #[test]
    fn body_cache_overwrite_at_cap_does_not_evict() {
        let mut cache = BoundedCache::default();
        // Fill exactly to capacity.
        for i in 0..BODY_CACHE_MAX_ENTRIES {
            cache.insert(format!("law_{i}"), "v1".to_string());
        }
        assert_eq!(cache.map.len(), BODY_CACHE_MAX_ENTRIES);
        // Re-inserting an existing key at cap must NOT evict: the
        // `contains_key` guard skips the eviction loop and leaves `order`
        // untouched, so the size invariant holds and no live entry is lost.
        cache.insert("law_0".to_string(), "v2".to_string());
        assert_eq!(cache.map.len(), BODY_CACHE_MAX_ENTRIES);
        assert_eq!(cache.order.len(), BODY_CACHE_MAX_ENTRIES);
        // The next-oldest, untouched entry survives (no spurious eviction)…
        assert!(cache.get("law_1").is_some());
        // …and the overwritten value is updated in place.
        assert_eq!(cache.get("law_0").map(String::as_str), Some("v2"));

        // FIFO, not LRU: the overwrite did NOT refresh law_0's age, so it's
        // still the oldest. The next genuinely-new insert at cap evicts it.
        cache.insert("law_new".to_string(), "v1".to_string());
        assert_eq!(cache.map.len(), BODY_CACHE_MAX_ENTRIES);
        assert!(
            cache.get("law_0").is_none(),
            "an overwrite must not refresh age — law_0 stays first out"
        );
        assert!(cache.get("law_new").is_some());
    }

    // ---- TTL freshness ----

    #[test]
    fn cached_corpus_freshness_respects_ttl() {
        let cached = CachedCorpus {
            corpus: Arc::new(test_corpus(SourceMap::new("2026-06-01"), HashMap::new())),
            built_at: Instant::now(),
        };
        // A just-built snapshot is fresh under the production TTL…
        assert!(cached.is_fresh(TRAJECT_INDEX_TTL));
        // …and stale under a zero TTL (the injection tests use).
        assert!(!cached.is_fresh(Duration::ZERO));
    }

    // ---- law_yaml / body cache interplay ----

    #[tokio::test]
    async fn law_yaml_caches_lazy_fetch_and_prefers_overlay() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_a", "seed");
        let stub = StubBackend::with_files(&[("wet/wet_a/2025-01-01.yaml", "$id: wet_a\n")]);
        let reads = stub.reads.clone();
        let corpus = test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );

        // First read fetches and caches…
        assert_eq!(
            corpus.law_yaml("wet_a").await.unwrap().as_deref(),
            Some("$id: wet_a\n")
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        // …second read is a body-cache hit, no backend round-trip.
        assert_eq!(
            corpus.law_yaml("wet_a").await.unwrap().as_deref(),
            Some("$id: wet_a\n")
        );
        assert_eq!(reads.load(Ordering::SeqCst), 1);

        // A save wins over the cached body (read-your-writes).
        corpus
            .record_save("wet_a".to_string(), "$id: wet_a\nname: saved\n".to_string())
            .await;
        assert_eq!(
            corpus.law_yaml("wet_a").await.unwrap().as_deref(),
            Some("$id: wet_a\nname: saved\n")
        );
    }

    /// Backend gedraagt zich als een privé repo achter de Contents-API:
    /// zonder het verwachte per-call token leest elke file als 404
    /// (`Ok(None)`). Met `required_token: None` modelleert hij een
    /// seed-backend die het persoonlijke token nooit mag ontvangen.
    struct TokenGatedBackend {
        files: HashMap<String, String>,
        required_token: Option<String>,
        /// Laat de Compare-call falen (haperende upstream: rate limit, 5xx)
        /// terwijl het token gewoon klopt; de leespaden blijven werken.
        compare_fails: bool,
        /// Aantal Compare-aanroepen dat deze backend heeft gezien, zodat een
        /// test kan vaststellen dat gelijktijdige bellers er samen één doen.
        compare_calls: Arc<AtomicUsize>,
        /// Parkeert de Compare-call tot de test een permit uitdeelt. Daarmee
        /// is de single-flight-test niet afhankelijk van scheduler-timing:
        /// de eerste beller kan de poort niet loslaten voordat de test dat
        /// wil, dus elke interleaving levert dezelfde telling op.
        compare_hold: Option<Arc<Semaphore>>,
    }

    #[async_trait]
    impl RepoBackend for TokenGatedBackend {
        async fn read_file(&self, path: &Path) -> CorpusResult<Option<String>> {
            self.read_file_with_token(path, None).await
        }
        async fn read_file_with_token(
            &self,
            path: &Path,
            token: Option<&str>,
        ) -> CorpusResult<Option<String>> {
            match &self.required_token {
                // Privé repo: alleen het juiste token leest; anders 404.
                Some(required) if token != Some(required.as_str()) => return Ok(None),
                Some(_) => {}
                // Seed-bron: het persoonlijke token mag hier nooit landen.
                None => assert!(
                    token.is_none(),
                    "seed backend must never receive the personal read token"
                ),
            }
            Ok(self.files.get(path.to_str().unwrap()).cloned())
        }
        async fn write_file(&self, _: &Path, _: &str) -> CorpusResult<()> {
            Ok(())
        }
        async fn delete_file(&self, _: &Path) -> CorpusResult<()> {
            Ok(())
        }
        async fn list_files(&self, _: &Path, _: Option<&str>) -> CorpusResult<Vec<FileEntry>> {
            Ok(Vec::new())
        }
        /// Zelfde poort als `read_file_with_token`, nu voor de Compare-call:
        /// zonder bruikbaar token doet `GitHubApiBackend` geen enkele
        /// round-trip en komt er een lege lijst terug. Elk bestand van deze
        /// stub telt als gewijzigd, zodat een test aan de uitkomst kan zien
        /// of het token is doorgegeven.
        async fn changed_files_with_token(&self, token: Option<&str>) -> CorpusResult<Vec<String>> {
            self.compare_calls.fetch_add(1, Ordering::SeqCst);
            if let Some(hold) = &self.compare_hold {
                let _permit = hold.acquire().await.expect("semafoor open");
            }
            match &self.required_token {
                Some(required) if token != Some(required.as_str()) => Ok(Vec::new()),
                _ if self.compare_fails => Err(CorpusError::Git("simulated throttle".to_string())),
                _ => Ok(self.files.keys().cloned().collect()),
            }
        }
        async fn persist(&self, _: &CorpusWriteContext) -> CorpusResult<PersistOutcome> {
            Ok(PersistOutcome::default())
        }
        async fn ensure_ready(&mut self) -> CorpusResult<()> {
            Ok(())
        }
        fn supports_token_override(&self) -> bool {
            true
        }
        fn is_writable(&self) -> bool {
            false
        }
    }

    #[tokio::test]
    async fn law_yaml_forwards_the_read_token_only_to_the_writable_own_source() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_eigen", "own");
        metadata_entry(&mut map, "wet_seed", "seed");
        let backends = HashMap::from([
            (
                "own".to_string(),
                BackendEntry {
                    backend: Arc::new(Mutex::new(Box::new(TokenGatedBackend {
                        files: HashMap::from([(
                            "wet/wet_eigen/2025-01-01.yaml".to_string(),
                            "$id: wet_eigen\n".to_string(),
                        )]),
                        required_token: Some("user-token".to_string()),
                        compare_fails: false,
                        compare_calls: Arc::new(AtomicUsize::new(0)),
                        compare_hold: None,
                    }) as Box<dyn RepoBackend>)),
                    writable: false,
                },
            ),
            (
                "seed".to_string(),
                BackendEntry {
                    backend: Arc::new(Mutex::new(Box::new(TokenGatedBackend {
                        files: HashMap::from([(
                            "wet/wet_seed/2025-01-01.yaml".to_string(),
                            "$id: wet_seed\n".to_string(),
                        )]),
                        required_token: None,
                        compare_fails: false,
                        compare_calls: Arc::new(AtomicUsize::new(0)),
                        compare_hold: None,
                    }) as Box<dyn RepoBackend>)),
                    writable: false,
                },
            ),
        ]);
        let corpus = test_corpus(map, backends);

        // Zonder token blijft de privé writable-own onleesbaar (GitHub's 404
        // → `Ok(None)`), en er wordt níets negatiefs gecachet…
        assert_eq!(
            corpus
                .law_yaml_with_read_token("wet_eigen", None)
                .await
                .unwrap(),
            None
        );
        // …met het per-request token leest dezelfde wet wél.
        assert_eq!(
            corpus
                .law_yaml_with_read_token("wet_eigen", Some("user-token"))
                .await
                .unwrap()
                .as_deref(),
            Some("$id: wet_eigen\n")
        );

        // Een seed-read binnen dezelfde request geeft het token NIET door
        // (de assert in de stub bewaakt dat) en slaagt gewoon.
        assert_eq!(
            corpus
                .law_yaml_with_read_token("wet_seed", Some("user-token"))
                .await
                .unwrap()
                .as_deref(),
            Some("$id: wet_seed\n")
        );
    }

    // ---- implements index ----

    #[tokio::test]
    async fn implementors_of_builds_index_once_and_reverse_looks_up() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "regeling_a", "seed");
        metadata_entry(&mut map, "wet_hoger", "seed");
        let stub = StubBackend::with_files(&[
            (
                "wet/regeling_a/2025-01-01.yaml",
                &law_body("regeling_a", Some("wet_hoger")),
            ),
            (
                "wet/wet_hoger/2025-01-01.yaml",
                &law_body("wet_hoger", None),
            ),
        ]);
        let reads = stub.reads.clone();
        let corpus = test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );

        let result = corpus.implementors_of("wet_hoger").await;
        assert_eq!(result.implementors, vec!["regeling_a".to_string()]);
        assert_eq!(result.skipped_count, 0);
        let reads_after_build = reads.load(Ordering::SeqCst);
        assert_eq!(reads_after_build, 2, "index build fetches each body once");

        // A second lookup — different target — reuses the index without
        // re-fetching anything.
        let result = corpus.implementors_of("regeling_a").await;
        assert!(result.implementors.is_empty());
        assert_eq!(reads.load(Ordering::SeqCst), reads_after_build);
    }

    #[tokio::test]
    async fn implementors_of_reports_fetch_failures_as_skipped() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "regeling_a", "seed");
        metadata_entry(&mut map, "wet_kapot", "broken");
        let stub = StubBackend::with_files(&[(
            "wet/regeling_a/2025-01-01.yaml",
            &law_body("regeling_a", Some("wet_hoger")),
        )]);
        let corpus = test_corpus(
            map,
            HashMap::from([
                ("seed".to_string(), backend_entry(stub)),
                ("broken".to_string(), backend_entry(StubBackend::failing())),
            ]),
        );

        let result = corpus.implementors_of("wet_hoger").await;
        // The throttled law is reported as skipped — distinguishable from
        // "checked and implements nothing" — while the healthy law is
        // still found.
        assert_eq!(result.implementors, vec!["regeling_a".to_string()]);
        assert_eq!(result.skipped_count, 1);
    }

    #[tokio::test]
    async fn implements_index_bulk_loads_large_source_in_one_request() {
        // A source with many metadata-only laws (≥ BULK_FETCH_THRESHOLD)
        // must be pulled in ONE bulk request, not one fetch per law — this
        // is what stops the cold build 504-ing on large GitHub trajects.
        let n = BULK_FETCH_THRESHOLD;
        let mut map = SourceMap::new("2026-06-01");
        let mut files: Vec<(String, String)> = Vec::new();
        for i in 0..n {
            let law_id = format!("reg_{i}");
            metadata_entry(&mut map, &law_id, "seed");
            files.push((
                format!("wet/{law_id}/2025-01-01.yaml"),
                law_body(&law_id, Some("wet_target")),
            ));
        }
        let file_refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, c)| (p.as_str(), c.as_str()))
            .collect();
        let stub = StubBackend::with_files(&file_refs);
        let reads = stub.reads.clone();
        let bulk_reads = stub.bulk_reads.clone();
        let corpus = test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );

        let result = corpus.implementors_of("wet_target").await;

        // Every law is found as an implementor…
        let mut expected: Vec<String> = (0..n).map(|i| format!("reg_{i}")).collect();
        expected.sort();
        assert_eq!(result.implementors, expected);
        assert_eq!(result.skipped_count, 0);
        // …via exactly one bulk request and zero per-law fetches.
        assert_eq!(bulk_reads.load(Ordering::SeqCst), 1);
        assert_eq!(reads.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn record_save_updates_built_implements_index_in_place() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "regeling_a", "seed");
        let stub = StubBackend::with_files(&[(
            "wet/regeling_a/2025-01-01.yaml",
            &law_body("regeling_a", None),
        )]);
        let corpus = test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );

        // Build the index against the pre-save body: no implementors.
        assert!(
            corpus
                .implementors_of("wet_hoger")
                .await
                .implementors
                .is_empty()
        );

        // The save adds an `implements` declaration; the lookup must see
        // it immediately — no snapshot rollover needed.
        corpus
            .record_save(
                "regeling_a".to_string(),
                law_body("regeling_a", Some("wet_hoger")),
            )
            .await;
        assert_eq!(
            corpus.implementors_of("wet_hoger").await.implementors,
            vec!["regeling_a".to_string()]
        );

        // And the reverse: a save dropping the declaration removes it.
        corpus
            .record_save("regeling_a".to_string(), law_body("regeling_a", None))
            .await;
        assert!(
            corpus
                .implementors_of("wet_hoger")
                .await
                .implementors
                .is_empty()
        );
    }

    // ---- consumers (per-article bindings in the implements index) ----

    /// A fictional law reading `wet_bron` in three ways: an output in
    /// article 2, an open term in article 3, and an overridden output in
    /// article 3.
    const BINDING_REGELING: &str = "\
$id: regeling_a
articles:
  - number: '2'
    machine_readable:
      execution:
        input:
          - name: inkomen
            source:
              regulation: wet_bron
              output: jaarinkomen
  - number: '3'
    machine_readable:
      implements:
        - law: wet_bron
          open_term: drempel
      overrides:
        - law: wet_bron
          article: '5'
          output: termijn
";

    /// A second fictional reader: the decision of `wet_bron` article 4,
    /// and an output of `regeling_a`.
    const BINDING_WET: &str = "\
$id: wet_c
articles:
  - number: '1'
    machine_readable:
      execution:
        input:
          - name: besluit
            source:
              article: 'wet_bron#4'
          - name: bedrag
            source:
              regulation: regeling_a
              output: bedrag
";

    /// `wet_bron` reads itself, which is not a cross-law binding.
    const BINDING_BRON: &str = "\
$id: wet_bron
articles:
  - number: '1'
    machine_readable:
      execution:
        input:
          - name: eigen
            source:
              regulation: wet_bron
              output: jaarinkomen
";

    fn consumer(
        law_id: &str,
        article: &str,
        target: &str,
        target_article: Option<&str>,
        kind: LawBindingKind,
    ) -> LawConsumer {
        LawConsumer {
            law_id: law_id.to_string(),
            article: article.to_string(),
            target: target.to_string(),
            target_article: target_article.map(str::to_string),
            kind,
        }
    }

    fn binding_corpus(regeling_body: &str) -> (TrajectCorpus, Arc<AtomicUsize>) {
        let mut map = SourceMap::new("2026-06-01");
        for law_id in ["regeling_a", "wet_c", "wet_bron"] {
            metadata_entry(&mut map, law_id, "seed");
        }
        let stub = StubBackend::with_files(&[
            ("wet/regeling_a/2025-01-01.yaml", regeling_body),
            ("wet/wet_c/2025-01-01.yaml", BINDING_WET),
            ("wet/wet_bron/2025-01-01.yaml", BINDING_BRON),
        ]);
        let reads = Arc::clone(&stub.reads);
        let corpus = test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );
        (corpus, reads)
    }

    #[tokio::test]
    async fn consumers_of_lists_articles_elsewhere_that_bind_to_a_law() {
        let (corpus, reads) = binding_corpus(BINDING_REGELING);

        let result = corpus.consumers_of("wet_bron").await;
        assert_eq!(
            result.consumers,
            vec![
                consumer(
                    "regeling_a",
                    "2",
                    "jaarinkomen",
                    None,
                    LawBindingKind::SourceOutput
                ),
                consumer(
                    "regeling_a",
                    "3",
                    "drempel",
                    None,
                    LawBindingKind::Implements
                ),
                consumer(
                    "regeling_a",
                    "3",
                    "termijn",
                    Some("5"),
                    LawBindingKind::Overrides
                ),
                consumer("wet_c", "1", "", Some("4"), LawBindingKind::SourceArticle),
            ],
            "ordered by reading law, article, target; wet_bron's read of \
             itself is not listed"
        );
        assert_eq!(result.skipped_count, 0);
        assert!(result.complete);
        assert_eq!(
            corpus.consumers_of("regeling_a").await.consumers,
            vec![consumer(
                "wet_c",
                "1",
                "bedrag",
                None,
                LawBindingKind::SourceOutput
            )]
        );

        // One build answers both lookups: the implementors lookup fetches
        // nothing more.
        let reads_after_build = reads.load(Ordering::SeqCst);
        assert_eq!(reads_after_build, 3, "index build fetches each body once");
        assert_eq!(
            corpus.implementors_of("wet_bron").await.implementors,
            vec!["regeling_a".to_string()]
        );
        assert_eq!(reads.load(Ordering::SeqCst), reads_after_build);
    }

    #[tokio::test]
    async fn consumers_of_follows_a_save_that_adds_and_one_that_removes_a_binding() {
        let (corpus, _) = binding_corpus("$id: regeling_a\narticles: []\n");
        let before = corpus.consumers_of("wet_bron").await.consumers;
        assert_eq!(
            before,
            vec![consumer(
                "wet_c",
                "1",
                "",
                Some("4"),
                LawBindingKind::SourceArticle
            )]
        );

        // The save adds bindings; the lookup sees them without a rebuild.
        corpus
            .record_save("regeling_a".to_string(), BINDING_REGELING.to_string())
            .await;
        let added = corpus.consumers_of("wet_bron").await.consumers;
        assert_eq!(added.len(), 4);
        assert!(added.iter().any(|c| c.law_id == "regeling_a"
            && c.kind == LawBindingKind::Overrides
            && c.target_article.as_deref() == Some("5")));

        // A save that drops them takes them out again.
        corpus
            .record_save(
                "regeling_a".to_string(),
                "$id: regeling_a\narticles: []\n".to_string(),
            )
            .await;
        assert_eq!(corpus.consumers_of("wet_bron").await.consumers, before);
    }

    #[tokio::test]
    async fn consumers_of_a_large_source_come_from_the_one_bulk_request() {
        let n = BULK_FETCH_THRESHOLD;
        let mut map = SourceMap::new("2026-06-01");
        let mut files: Vec<(String, String)> = Vec::new();
        for i in 0..n {
            let law_id = format!("reg_{i}");
            metadata_entry(&mut map, &law_id, "seed");
            files.push((
                format!("wet/{law_id}/2025-01-01.yaml"),
                BINDING_WET.replace("wet_c", &law_id),
            ));
        }
        let file_refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, c)| (p.as_str(), c.as_str()))
            .collect();
        let stub = StubBackend::with_files(&file_refs);
        let reads = Arc::clone(&stub.reads);
        let bulk_reads = Arc::clone(&stub.bulk_reads);
        let corpus = test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );

        let consumers = corpus.consumers_of("wet_bron").await.consumers;
        assert_eq!(consumers.len(), n);
        assert!(
            consumers
                .iter()
                .all(|c| c.kind == LawBindingKind::SourceArticle)
        );
        assert_eq!(bulk_reads.load(Ordering::SeqCst), 1);
        assert_eq!(reads.load(Ordering::SeqCst), 0);
    }

    /// The counters and the index switch of a [`StubBackend`], kept after
    /// the stub moved into a corpus.
    struct StubHandles {
        reads: Arc<AtomicUsize>,
        bulk_reads: Arc<AtomicUsize>,
        index_without_bindings: Arc<AtomicBool>,
    }

    /// The source map of [`bulk_binding_corpus`]: `n` metadata-only laws
    /// with stable blob shas.
    fn bulk_binding_map(n: usize) -> SourceMap {
        let mut map = SourceMap::new("2026-06-01");
        for i in 0..n {
            metadata_entry(&mut map, &format!("reg_{i}"), "seed");
        }
        map
    }

    /// `n` metadata-only laws that each read `wet_bron` article 4 and
    /// implement it, served in bulk; with `without_bindings` the bulk read
    /// is a committed index from before the bindings field.
    fn bulk_binding_corpus(n: usize, without_bindings: bool) -> (TrajectCorpus, StubHandles) {
        let files: Vec<(String, String)> = (0..n)
            .map(|i| {
                let law_id = format!("reg_{i}");
                let body = format!(
                    "{}      implements:\n        - law: wet_bron\n",
                    BINDING_WET.replace("wet_c", &law_id)
                );
                (format!("wet/{law_id}/2025-01-01.yaml"), body)
            })
            .collect();
        let file_refs: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, c)| (p.as_str(), c.as_str()))
            .collect();
        let stub = StubBackend::with_files(&file_refs);
        stub.index_without_bindings
            .store(without_bindings, Ordering::SeqCst);
        let handles = StubHandles {
            reads: Arc::clone(&stub.reads),
            bulk_reads: Arc::clone(&stub.bulk_reads),
            index_without_bindings: Arc::clone(&stub.index_without_bindings),
        };
        let corpus = test_corpus(
            bulk_binding_map(n),
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );
        (corpus, handles)
    }

    #[tokio::test]
    async fn an_index_without_bindings_serves_implements_and_leaves_consumers_incomplete() {
        let n = BULK_FETCH_THRESHOLD;
        let (corpus, stub) = bulk_binding_corpus(n, true);
        let (reads, bulk_reads) = (stub.reads, stub.bulk_reads);

        // Implements come from the bulk read, with no body fetched.
        let implementors = corpus.implementors_of("wet_bron").await;
        assert_eq!(implementors.implementors.len(), n);
        assert_eq!(bulk_reads.load(Ordering::SeqCst), 1);
        assert_eq!(reads.load(Ordering::SeqCst), 0);

        // The bindings are not known, and the answer says so instead of
        // reading as "nobody binds to wet_bron". Still no body fetched.
        let consumers = corpus.consumers_of("wet_bron").await;
        assert!(consumers.consumers.is_empty());
        assert!(!consumers.complete);
        assert_eq!(consumers.skipped_count, 0);
        assert_eq!(reads.load(Ordering::SeqCst), 0);
        assert_eq!(bulk_reads.load(Ordering::SeqCst), 1);

        // A save makes that one law known; the rest stay unknown.
        corpus
            .record_save("reg_0".to_string(), BINDING_WET.replace("wet_c", "reg_0"))
            .await;
        let consumers = corpus.consumers_of("wet_bron").await;
        assert_eq!(consumers.consumers.len(), 1);
        assert!(!consumers.complete);
    }

    #[tokio::test]
    async fn an_index_with_bindings_makes_consumers_complete() {
        let n = BULK_FETCH_THRESHOLD;
        let (corpus, stub) = bulk_binding_corpus(n, false);
        let consumers = corpus.consumers_of("wet_bron").await;
        // Each law reads article 4 and implements wet_bron.
        assert_eq!(consumers.consumers.len(), 2 * n);
        assert!(consumers.complete);
        assert_eq!(stub.reads.load(Ordering::SeqCst), 0);
    }

    /// The corpus regenerates its index with bindings while no law blob
    /// changes: the memo keys stay the same, and the rebuild must still
    /// learn the bindings from the index instead of keeping "not known".
    #[tokio::test]
    async fn a_regenerated_index_makes_unknown_bindings_known_without_body_fetches() {
        let n = BULK_FETCH_THRESHOLD;
        let (corpus, stub) = bulk_binding_corpus(n, true);
        let old = Arc::new(corpus);
        assert!(!old.consumers_of("wet_bron").await.complete);

        stub.index_without_bindings.store(false, Ordering::SeqCst);
        let refreshed = next_snapshot(&old, bulk_binding_map(n), false).await;
        let consumers = refreshed.consumers_of("wet_bron").await;
        assert!(consumers.complete);
        assert_eq!(consumers.consumers.len(), 2 * n);
        assert_eq!(stub.reads.load(Ordering::SeqCst), 0, "no body fetched");
        // One read for the first build, one index read for the rebuild.
        assert_eq!(stub.bulk_reads.load(Ordering::SeqCst), 2);
    }

    /// A law whose bindings are not known, but whose body for the same blob
    /// the process already holds, gets its real bindings at the rebuild.
    #[tokio::test]
    async fn a_body_already_cached_makes_unknown_bindings_known() {
        let body = BINDING_WET.to_string();
        let sha = git_blob_sha(&body);
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry_with_sha(&mut map, "wet_c", "seed", Some(&sha));
        let stub = StubBackend::with_files(&[("wet/wet_c/2025-01-01.yaml", body.as_str())]);
        stub.index_without_bindings.store(true, Ordering::SeqCst);
        let reads = Arc::clone(&stub.reads);
        let corpus = test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );
        // As a first build against an index without bindings leaves it.
        corpus.implements_memo.write().await.insert(
            ("seed".to_string(), sha),
            ScannedLinks {
                implements: Vec::new(),
                bindings: None,
            },
        );
        corpus.body_cache.write().await.insert(
            global_body_key("seed", "wet/wet_c/2025-01-01.yaml"),
            CachedBody::of(&body),
        );

        let consumers = corpus.consumers_of("wet_bron").await;
        assert!(consumers.complete);
        assert_eq!(consumers.consumers.len(), 1);
        assert_eq!(reads.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn an_unparseable_law_leaves_consumers_incomplete() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_c", "seed");
        metadata_entry(&mut map, "wet_kapot", "seed");
        let stub = StubBackend::with_files(&[
            ("wet/wet_c/2025-01-01.yaml", BINDING_WET),
            ("wet/wet_kapot/2025-01-01.yaml", "not: [valid"),
        ]);
        let corpus = test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );
        let consumers = corpus.consumers_of("wet_bron").await;
        assert_eq!(consumers.consumers.len(), 1);
        assert!(!consumers.complete, "an unreadable body may bind to it");
        assert_eq!(consumers.skipped_count, 0);
    }

    /// The collector skips a binding to the body's own `$id`, but a body
    /// without one cannot be checked there: `consumers_of` keeps a law out
    /// of its own consumers by the id the corpus knows it under.
    #[tokio::test]
    async fn a_law_is_never_its_own_consumer() {
        let (corpus, _) = binding_corpus(BINDING_REGELING);
        corpus
            .record_save(
                "wet_bron".to_string(),
                "articles:\n  - number: '1'\n    machine_readable:\n      execution:\n        \
                 input:\n          - name: x\n            source:\n              \
                 regulation: wet_bron\n              output: jaarinkomen\n"
                    .to_string(),
            )
            .await;
        let consumers = corpus.consumers_of("wet_bron").await.consumers;
        assert!(consumers.iter().all(|c| c.law_id != "wet_bron"));
        assert_eq!(consumers.len(), 4);
    }

    // ---- TTL index refresh ----

    /// Build a real local-source `TrajectCorpus` over `dir`, the manual
    /// equivalent of `build_traject_corpus` without the DB round-trip.
    async fn local_corpus(dir: &Path) -> Arc<TrajectCorpus> {
        let source = Source {
            id: "own".to_string(),
            name: "Own".to_string(),
            source_type: SourceType::Local {
                local: LocalSource {
                    path: dir.to_path_buf(),
                },
            },
            scopes: vec![],
            priority: 0,
            auth_ref: None,
            strict_auth: false,
            enriched: None,
            load_all: false,
            library_only: false,
        };
        let registry = CorpusRegistry::from_sources(vec![source.clone()]);
        let source_map = registry.load_local_sources("2026-06-01").unwrap();
        let mut backend = create_backend(&source, None, &GithubSettings::none()).unwrap();
        backend.ensure_ready().await.unwrap();
        let writable = backend.is_writable();
        let backends = HashMap::from([(
            "own".to_string(),
            BackendEntry {
                backend: Arc::new(Mutex::new(backend)),
                writable,
            },
        )]);
        let own_source_needs_user_token = backend_needs_user_token(&backends, "own").await;
        Arc::new(TrajectCorpus {
            corpus: CorpusState {
                registry,
                source_map,
                backends,
                github: GithubSettings::none(),
                index_failures: HashMap::new(),
                loading: false,
                lazy_bodies: Default::default(),
            },
            traject_id: Uuid::nil(),
            own_base_branch: None,
            write_target_for_source: HashMap::new(),
            writable_own_source_id: "own".to_string(),
            overlay: Arc::new(RwLock::new(HashMap::new())),
            body_cache: RwLock::new(BoundedCache::default()),
            implements_index: RwLock::new(None),
            implements_index_stale: AtomicBool::new(false),
            implements_build_lock: Mutex::new(()),
            implements_memo: Arc::new(RwLock::new(HashMap::new())),
            changed_cache: Arc::new(RwLock::new(None)),
            changed_refresh_in_flight: Arc::new(AtomicBool::new(false)),
            changed_refresh_gate: Arc::new(Mutex::new(())),
            sidecar_cache: RwLock::new(BoundedCache::default()),
            saved_sidecars: Arc::new(RwLock::new(HashSet::new())),
            scenario_list_cache: RwLock::new(BoundedCache::default()),
            sidecar_write_gen: AtomicU64::new(0),
            scenario_list_write_gen: AtomicU64::new(0),
            own_index_scanned_with_user_token: false,
            own_source_needs_user_token,
        })
    }

    fn write_law_file(dir: &Path, law_id: &str, body: &str) {
        let law_dir = dir.join("wet").join(law_id);
        std::fs::create_dir_all(&law_dir).unwrap();
        std::fs::write(law_dir.join("2025-01-01.yaml"), body).unwrap();
    }

    #[tokio::test]
    async fn listed_source_rules_out_a_sidecar_only_until_a_save_writes_one() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_a", "own");
        metadata_entry(&mut map, "wet_b", "own");
        map.record_sidecars("own", HashSet::from(["wet_b".to_string()]));
        let corpus = test_corpus(map, HashMap::new());

        assert!(corpus.sidecar_known_absent("own", "wet_a").await);
        assert!(
            !corpus.sidecar_known_absent("own", "wet_b").await,
            "the listing shows wet_b's sidecar"
        );
        assert!(
            !corpus.sidecar_known_absent("seed", "wet_a").await,
            "an unlisted source rules nothing out"
        );

        // A save after the listing: the listing no longer speaks for wet_a.
        corpus.record_saved_sidecar("wet_a").await;
        assert!(!corpus.sidecar_known_absent("own", "wet_a").await);
    }

    #[tokio::test]
    async fn saved_sidecars_survive_a_refresh() {
        // A refresh may list the tree just before a save lands; the saved
        // set is shared, so the refreshed snapshot still knows about it.
        let dir = tempfile::tempdir().unwrap();
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: v1\n");
        let old = local_corpus(dir.path()).await;
        let refreshed = refresh_traject_corpus(&old, Uuid::new_v4(), None)
            .await
            .expect("local refresh must succeed");

        old.record_saved_sidecar("wet_a").await;
        assert!(refreshed.saved_sidecars.read().await.contains("wet_a"));
    }

    #[tokio::test]
    async fn refresh_swaps_index_but_carries_backends_overlay_and_changed_cache() {
        let dir = tempfile::tempdir().unwrap();
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: v1\n");
        let old = local_corpus(dir.path()).await;

        // A save lands before the refresh: like the real `save_law`, the
        // body is persisted to the backend AND mirrored into the overlay
        // (the refresh's reconcile pass keeps an entry only while the
        // branch still holds the saved body).
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: saved\n");
        old.record_save("wet_a".to_string(), "$id: wet_a\nname: saved\n".to_string())
            .await;
        // …and upstream gains a brand-new law the old snapshot misses.
        write_law_file(dir.path(), "wet_b", "$id: wet_b\nname: nieuw\n");
        assert!(old.corpus.source_map.get_law("wet_b").is_none());

        let refreshed = refresh_traject_corpus(&old, Uuid::new_v4(), None)
            .await
            .expect("local refresh must succeed");

        // Fresh snapshot: the new upstream law is now indexed.
        assert!(refreshed.corpus.source_map.get_law("wet_b").is_some());
        // The backends are the *same* mutexes — an in-flight save keeps
        // excluding writers across the swap.
        assert!(Arc::ptr_eq(
            &old.corpus.backends["own"].backend,
            &refreshed.corpus.backends["own"].backend
        ));
        // The overlay carried over: the refresh must never resurrect
        // pre-save content.
        assert_eq!(
            refreshed.law_yaml("wet_a").await.unwrap().as_deref(),
            Some("$id: wet_a\nname: saved\n")
        );
        // A save recorded on the OLD instance after the swap is visible
        // through the refreshed one (shared overlay, not a copy).
        old.record_save(
            "wet_a".to_string(),
            "$id: wet_a\nname: saved2\n".to_string(),
        )
        .await;
        assert_eq!(
            refreshed.law_yaml("wet_a").await.unwrap().as_deref(),
            Some("$id: wet_a\nname: saved2\n")
        );
        // The changed-laws cache is shared for the same reason.
        assert!(Arc::ptr_eq(&old.changed_cache, &refreshed.changed_cache));
    }

    #[test]
    fn git_blob_sha_matches_git_hash_object() {
        // `printf 'hello\n' | git hash-object --stdin`, and the empty blob.
        assert_eq!(
            git_blob_sha("hello\n"),
            "ce013625030ba8dba906f756967f9e9ca394464a"
        );
        assert_eq!(git_blob_sha(""), "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391");
    }

    /// A snapshot of two metadata-only laws on a stub backend, with the
    /// blob shas the stub's bodies really have, plus the stub's read count.
    fn two_listed_laws() -> (Arc<TrajectCorpus>, Arc<AtomicUsize>) {
        let (body_a, body_b) = ("$id: wet_a\n", "$id: wet_b\n");
        let stub = StubBackend::with_files(&[
            ("wet/wet_a/2025-01-01.yaml", body_a),
            ("wet/wet_b/2025-01-01.yaml", body_b),
        ]);
        let reads = Arc::clone(&stub.reads);
        let mut map = SourceMap::new("2026-06-01".to_string());
        metadata_entry_with_sha(&mut map, "wet_a", "seed", Some(&git_blob_sha(body_a)));
        metadata_entry_with_sha(&mut map, "wet_b", "seed", Some(&git_blob_sha(body_b)));
        let corpus = test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );
        (Arc::new(corpus), reads)
    }

    #[tokio::test]
    async fn refresh_keeps_the_body_of_a_law_whose_blob_sha_is_unchanged() {
        let (old, reads) = two_listed_laws();
        old.law_yaml("wet_a").await.unwrap();
        old.law_yaml("wet_b").await.unwrap();
        assert_eq!(reads.load(Ordering::SeqCst), 2);

        // The next listing: wet_a is the same file, wet_b changed upstream.
        let mut map = SourceMap::new("2026-06-01".to_string());
        metadata_entry_with_sha(
            &mut map,
            "wet_a",
            "seed",
            Some(&git_blob_sha("$id: wet_a\n")),
        );
        metadata_entry_with_sha(&mut map, "wet_b", "seed", Some("sha-of-a-newer-wet-b"));
        let refreshed = next_snapshot(&old, map, false).await;

        refreshed.law_yaml("wet_a").await.unwrap();
        assert_eq!(
            reads.load(Ordering::SeqCst),
            2,
            "an unchanged law must not be fetched again after a refresh"
        );
        refreshed.law_yaml("wet_b").await.unwrap();
        assert_eq!(
            reads.load(Ordering::SeqCst),
            3,
            "a law whose blob sha moved must be fetched again"
        );
    }

    #[tokio::test]
    async fn refresh_drops_a_body_whose_file_is_listed_without_a_sha() {
        let (old, reads) = two_listed_laws();
        old.law_yaml("wet_a").await.unwrap();

        let mut map = SourceMap::new("2026-06-01".to_string());
        metadata_entry_with_sha(&mut map, "wet_a", "seed", None);
        let refreshed = next_snapshot(&old, map, false).await;

        refreshed.law_yaml("wet_a").await.unwrap();
        assert_eq!(reads.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_body_is_filed_under_the_sha_of_what_was_fetched() {
        // The index still lists the old sha, but the branch moved before
        // the fetch: the cached body is the newer text.
        let stub =
            StubBackend::with_files(&[("wet/wet_a/2025-01-01.yaml", "$id: wet_a\nname: new\n")]);
        let reads = Arc::clone(&stub.reads);
        let stale_sha = git_blob_sha("$id: wet_a\nname: old\n");
        let mut map = SourceMap::new("2026-06-01".to_string());
        metadata_entry_with_sha(&mut map, "wet_a", "seed", Some(&stale_sha));
        let old = Arc::new(test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        ));
        old.law_yaml("wet_a").await.unwrap();

        // The next listing still reports the old sha. A body kept under the
        // listing's sha would be carried as if it were that content.
        let mut map = SourceMap::new("2026-06-01".to_string());
        metadata_entry_with_sha(&mut map, "wet_a", "seed", Some(&stale_sha));
        let refreshed = next_snapshot(&old, map, false).await;

        refreshed.law_yaml("wet_a").await.unwrap();
        assert_eq!(reads.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn every_version_of_a_law_is_fetched_once() {
        let stub = StubBackend::with_files(&[
            ("wet/wet_a/2024-01-01.yaml", "$id: wet_a\nname: v2024\n"),
            ("wet/wet_a/2025-01-01.yaml", "$id: wet_a\nname: v2025\n"),
        ]);
        let reads = Arc::clone(&stub.reads);
        let mut map = SourceMap::new("2026-06-01".to_string());
        for date in ["2024-01-01", "2025-01-01"] {
            map.load_metadata_entry(
                "wet_a",
                &format!("wet/wet_a/{date}.yaml"),
                None,
                "seed",
                "seed",
                1,
                None,
            )
            .unwrap();
        }
        let corpus = test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        );

        let first = corpus
            .law_yaml_versions_with_read_token("wet_a", None)
            .await
            .unwrap();
        assert_eq!(first.len(), 2);
        assert_eq!(reads.load(Ordering::SeqCst), 2);

        let again = corpus
            .law_yaml_versions_with_read_token("wet_a", None)
            .await
            .unwrap();
        assert_eq!(again, first);
        assert_eq!(
            reads.load(Ordering::SeqCst),
            2,
            "a second ask for the versions must come from the cache"
        );
    }

    #[tokio::test]
    async fn a_save_drops_the_cached_pre_save_body() {
        let (old, reads) = two_listed_laws();
        old.law_yaml("wet_a").await.unwrap();
        old.record_save("wet_a".to_string(), "$id: wet_a\nname: saved\n".to_string())
            .await;

        // A listing from just before the save still reports the old sha.
        let mut map = SourceMap::new("2026-06-01".to_string());
        metadata_entry_with_sha(
            &mut map,
            "wet_a",
            "seed",
            Some(&git_blob_sha("$id: wet_a\n")),
        );
        let refreshed = next_snapshot(&old, map, false).await;
        // The overlay entry goes (as when another replica's save
        // supersedes it); the read behind it must go to the branch.
        refreshed.overlay.write().await.remove("wet_a");

        refreshed.law_yaml("wet_a").await.unwrap();
        assert_eq!(reads.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn refresh_marks_implements_index_stale_and_rebuild_sees_new_laws() {
        let dir = tempfile::tempdir().unwrap();
        write_law_file(dir.path(), "wet_hoger", &law_body("wet_hoger", None));
        let old = local_corpus(dir.path()).await;
        assert!(
            old.implementors_of("wet_hoger")
                .await
                .implementors
                .is_empty()
        );

        // A new implementing regulation lands upstream (e.g. merged on
        // the central corpus / saved on another replica).
        write_law_file(
            dir.path(),
            "regeling_a",
            &law_body("regeling_a", Some("wet_hoger")),
        );
        let refreshed = refresh_traject_corpus(&old, Uuid::new_v4(), None)
            .await
            .expect("local refresh must succeed");

        // The refreshed snapshot carries the old index as stale; the
        // first lookup rebuilds against the new snapshot and finds the
        // new regulation. The old instance's own (fresh) index is
        // untouched.
        assert!(refreshed.implements_index_stale.load(Ordering::SeqCst));
        assert_eq!(
            refreshed.implementors_of("wet_hoger").await.implementors,
            vec!["regeling_a".to_string()]
        );
        assert!(!refreshed.implements_index_stale.load(Ordering::SeqCst));
        assert!(
            old.implementors_of("wet_hoger")
                .await
                .implementors
                .is_empty()
        );
    }

    // ---- stale-while-revalidate on the implements index ----

    #[tokio::test]
    async fn carried_stale_index_is_served_while_a_rebuild_is_in_flight() {
        // A snapshot whose (carried) index is stale must keep answering
        // implementor lookups from it while another task holds the build
        // lock — the post-refresh lookup herd must never queue behind the
        // rescan (the federated-panel hang of PR #762).
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "regeling_a", "seed");
        let corpus = Arc::new(test_corpus(
            map,
            HashMap::from([(
                "seed".to_string(),
                backend_entry(StubBackend::with_files(&[(
                    "wet/regeling_a/2025-01-01.yaml",
                    &law_body("regeling_a", Some("wet_hoger")),
                )])),
            )]),
        ));
        // Simulate the carried-over state a TTL refresh produces.
        *corpus.implements_index.write().await = Some(Arc::new(ImplementsIndex {
            implements_by_law: HashMap::from([(
                "carried_regeling".to_string(),
                vec!["wet_hoger".to_string()],
            )]),
            bindings_by_law: HashMap::new(),
            unknown_bindings: HashSet::new(),
            failed_law_ids: Vec::new(),
        }));
        corpus.implements_index_stale.store(true, Ordering::SeqCst);

        // Another task is rebuilding (holds the build lock)…
        let build_guard = corpus.implements_build_lock.lock().await;
        // …so the lookup must serve the carried index immediately, not
        // block on the lock.
        let result = corpus.implementors_of("wet_hoger").await;
        assert_eq!(result.implementors, vec!["carried_regeling".to_string()]);
        drop(build_guard);

        // With the lock free, the next lookup rebuilds from the snapshot.
        let result = corpus.implementors_of("wet_hoger").await;
        assert_eq!(result.implementors, vec!["regeling_a".to_string()]);
    }

    // ---- cross-snapshot implements memo ----

    #[tokio::test]
    async fn rebuild_after_refresh_skips_unchanged_bodies_via_memo() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "regeling_a", "seed");
        metadata_entry(&mut map, "wet_hoger", "seed");
        let stub = StubBackend::with_files(&[
            (
                "wet/regeling_a/2025-01-01.yaml",
                &law_body("regeling_a", Some("wet_hoger")),
            ),
            (
                "wet/wet_hoger/2025-01-01.yaml",
                &law_body("wet_hoger", None),
            ),
        ]);
        let reads = stub.reads.clone();
        let old = Arc::new(test_corpus(
            map,
            HashMap::from([("seed".to_string(), backend_entry(stub))]),
        ));

        // First build of the process: every body is fetched once.
        assert_eq!(
            old.implementors_of("wet_hoger").await.implementors,
            vec!["regeling_a".to_string()]
        );
        assert_eq!(reads.load(Ordering::SeqCst), 2);

        // TTL refresh with an UNCHANGED enumeration (same blob shas):
        // the post-refresh rebuild must answer entirely from the memo —
        // zero body fetches.
        let mut same_map = SourceMap::new("2026-06-01");
        metadata_entry(&mut same_map, "regeling_a", "seed");
        metadata_entry(&mut same_map, "wet_hoger", "seed");
        let refreshed = next_snapshot(&old, same_map, false).await;
        assert_eq!(
            refreshed.implementors_of("wet_hoger").await.implementors,
            vec!["regeling_a".to_string()]
        );
        assert_eq!(
            reads.load(Ordering::SeqCst),
            2,
            "an unchanged corpus must rebuild without refetching any body"
        );

        // Next refresh where ONE law's sha moved: only that body is
        // refetched.
        let mut changed_map = SourceMap::new("2026-06-01");
        metadata_entry_with_sha(
            &mut changed_map,
            "regeling_a",
            "seed",
            Some("sha-regeling_a-v2"),
        );
        metadata_entry(&mut changed_map, "wet_hoger", "seed");
        let refreshed2 = next_snapshot(&refreshed, changed_map, false).await;
        assert_eq!(
            refreshed2.implementors_of("wet_hoger").await.implementors,
            vec!["regeling_a".to_string()]
        );
        assert_eq!(
            reads.load(Ordering::SeqCst),
            3,
            "only the changed body may be refetched"
        );
    }

    // ---- overlay reconciliation at refresh ----

    #[tokio::test]
    async fn refresh_drops_overlay_entry_when_branch_moved_past_the_save() {
        let dir = tempfile::tempdir().unwrap();
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: v1\n");
        let old = local_corpus(dir.path()).await;

        // Save through this process: persisted + overlaid.
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: saved\n");
        old.record_save("wet_a".to_string(), "$id: wet_a\nname: saved\n".to_string())
            .await;

        // Another replica / a direct push moves the branch past our save.
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: extern\n");

        let refreshed = refresh_traject_corpus(&old, Uuid::new_v4(), None)
            .await
            .expect("local refresh must succeed");

        // The overlay entry was dropped (branch content differs from the
        // saved body), so reads converge to the external content instead
        // of pinning our stale save forever — and the next If-Match save
        // can 412 against bytes the user can actually see.
        assert!(!refreshed.overlay.read().await.contains_key("wet_a"));
        assert_eq!(
            refreshed.law_yaml("wet_a").await.unwrap().as_deref(),
            Some("$id: wet_a\nname: extern\n")
        );
    }

    #[tokio::test]
    async fn refresh_keeps_overlay_entry_while_branch_matches_the_save() {
        let dir = tempfile::tempdir().unwrap();
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: v1\n");
        let old = local_corpus(dir.path()).await;

        // A fresh local save: branch == overlay.
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: saved\n");
        old.record_save("wet_a".to_string(), "$id: wet_a\nname: saved\n".to_string())
            .await;

        let refreshed = refresh_traject_corpus(&old, Uuid::new_v4(), None)
            .await
            .expect("local refresh must succeed");

        // No external write happened: read-your-writes keeps holding.
        assert!(refreshed.overlay.read().await.contains_key("wet_a"));
        assert_eq!(
            refreshed.law_yaml("wet_a").await.unwrap().as_deref(),
            Some("$id: wet_a\nname: saved\n")
        );
    }

    /// Poll `probe` until it returns `Some` or ~2s elapse — the background
    /// tasks under test swap state asynchronously, so assertions await
    /// convergence instead of racing the spawn.
    async fn wait_for<T, F, Fut>(mut probe: F) -> T
    where
        F: FnMut() -> Fut,
        Fut: std::future::Future<Output = Option<T>>,
    {
        for _ in 0..200 {
            if let Some(v) = probe().await {
                return v;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("background task did not converge within 2s");
    }

    #[tokio::test]
    async fn background_refresh_swaps_in_a_fresh_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: v1\n");
        let old = local_corpus(dir.path()).await;

        let slot = Arc::new(TrajectSlot::default());
        *slot.state.write().await = Some(CachedCorpus {
            corpus: old.clone(),
            // Expired: eligible for refresh.
            built_at: Instant::now() - Duration::from_secs(3600),
        });

        // Upstream gains a law the stale snapshot misses.
        write_law_file(dir.path(), "wet_b", "$id: wet_b\nname: nieuw\n");

        let guard = slot.build_lock.clone().try_lock_owned().unwrap();
        spawn_background_refresh(
            guard,
            slot.clone(),
            old.clone(),
            Uuid::new_v4(),
            Duration::from_secs(60),
            None,
        );

        let refreshed = wait_for(|| {
            let slot = slot.clone();
            let old = old.clone();
            async move {
                let state = slot.state.read().await;
                let cached = state.as_ref().unwrap();
                (!Arc::ptr_eq(&cached.corpus, &old)).then(|| cached.corpus.clone())
            }
        })
        .await;

        assert!(refreshed.corpus.source_map.get_law("wet_b").is_some());
        // The build lock is free again: the next expiry can refresh.
        assert!(slot.build_lock.clone().try_lock_owned().is_ok());
    }

    #[tokio::test]
    async fn failed_refresh_outcome_rearms_the_stale_snapshot() {
        let dir = tempfile::tempdir().unwrap();
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: v1\n");
        let old = local_corpus(dir.path()).await;

        let slot = TrajectSlot::default();
        let expired = Instant::now() - Duration::from_secs(3600);
        *slot.state.write().await = Some(CachedCorpus {
            corpus: old.clone(),
            built_at: expired,
        });

        apply_refresh_outcome(
            &slot,
            old.clone(),
            Uuid::new_v4(),
            Err(TrajectCorpusError::Corpus(
                regelrecht_corpus::error::CorpusError::Config("enumeration failed".to_string()),
            )),
        )
        .await;

        // The stale snapshot is re-armed (fresh `built_at`), not replaced
        // and not dropped: reads keep working against the last good state,
        // and the fresh TTL window stops every subsequent request from
        // re-attempting against a broken upstream.
        let state = slot.state.read().await;
        let cached = state.as_ref().unwrap();
        assert!(Arc::ptr_eq(&cached.corpus, &old));
        assert!(cached.built_at > expired);
        assert_eq!(slot.refresh_failures.load(Ordering::SeqCst), 1);
    }

    const OWN_REPO_OWNER: &str = "example-org";
    const OWN_REPO_NAME: &str = "example-traject-repo";
    const OWN_REPO_BRANCH: &str = "traject-voorbeeld";

    /// A snapshot whose writable-own source is a GitHub repository played
    /// by `server`, scanned with a member's token. With `server_token` the
    /// server resolves that token for the source and the backend holds a
    /// credential at rest; without it the source can only be reached with
    /// a member's token. Either way the backend is one that accepts a
    /// token per call, as the GitHub backend does.
    async fn github_own_corpus(
        server: &wiremock::MockServer,
        server_token: Option<&str>,
    ) -> TrajectCorpus {
        let source = Source {
            id: "own".to_string(),
            name: "Own".to_string(),
            source_type: SourceType::GitHub {
                github: GitHubSource {
                    owner: OWN_REPO_OWNER.to_string(),
                    repo: OWN_REPO_NAME.to_string(),
                    branch: OWN_REPO_BRANCH.to_string(),
                    path: None,
                    git_ref: None,
                },
            },
            scopes: vec![],
            priority: 0,
            auth_ref: None,
            strict_auth: true,
            enriched: None,
            load_all: false,
            library_only: false,
        };
        let token_variable = regelrecht_corpus::auth::token_env_name(&source.id);
        let server_token_value = server_token.map(str::to_string);
        let github = GithubSettings::new(Some(&server.uri()), None, move |key| {
            (key == token_variable)
                .then(|| server_token_value.clone())
                .flatten()
        });
        let own_backend = BackendEntry {
            backend: Arc::new(Mutex::new(Box::new(TokenGatedBackend {
                files: HashMap::new(),
                required_token: server_token.is_none().then(|| "user-token".to_string()),
                compare_fails: false,
                compare_calls: Arc::new(AtomicUsize::new(0)),
                compare_hold: None,
            }) as Box<dyn RepoBackend>)),
            // What `GitHubApiBackend::is_writable` reports: a token at rest.
            writable: server_token.is_some(),
        };

        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_oud", "own");
        let backends = HashMap::from([("own".to_string(), own_backend)]);
        let needs_user_token = backend_needs_user_token(&backends, "own").await;
        let mut corpus = test_corpus_with_token_need(map, backends, needs_user_token);
        corpus.corpus.registry = CorpusRegistry::from_sources(vec![source]);
        corpus.corpus.github = github;
        corpus.own_index_scanned_with_user_token = true;
        corpus
    }

    /// The tree of the own repository, served only to a request that
    /// carries `token`. Any other request gets wiremock's 404, which is
    /// what GitHub answers for a private repository.
    async fn mount_own_tree_for(server: &wiremock::MockServer, token: &str) {
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(wiremock::matchers::path(format!(
                "/repos/{OWN_REPO_OWNER}/{OWN_REPO_NAME}/git/trees/{OWN_REPO_BRANCH}"
            )))
            .and(wiremock::matchers::header(
                "authorization",
                format!("Bearer {token}"),
            ))
            .respond_with(
                wiremock::ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "sha": "tree-sha",
                    "truncated": false,
                    "tree": [
                        {
                            "path": "wet/wet_nieuw/2025-01-01.yaml",
                            "type": "blob",
                            "sha": "blob-nieuw",
                        },
                    ],
                })),
            )
            .mount(server)
            .await;
    }

    /// The tree of the own repository as a public repository serves it:
    /// to anyone, token or not.
    async fn mount_public_own_tree(server: &wiremock::MockServer) {
        wiremock::Mock::given(wiremock::matchers::method("GET"))
            .and(wiremock::matchers::path(format!(
                "/repos/{OWN_REPO_OWNER}/{OWN_REPO_NAME}/git/trees/{OWN_REPO_BRANCH}"
            )))
            .respond_with(
                wiremock::ResponseTemplate::new(200).set_body_json(serde_json::json!({
                    "sha": "tree-sha",
                    "truncated": false,
                    "tree": [
                        {
                            "path": "wet/wet_nieuw/2025-01-01.yaml",
                            "type": "blob",
                            "sha": "blob-nieuw",
                        },
                    ],
                })),
            )
            .mount(server)
            .await;
    }

    /// A cache holding `corpus` as an expired snapshot for a traject.
    async fn cache_with_expired_snapshot(
        corpus: Arc<TrajectCorpus>,
    ) -> (TrajectCorpusCache, Arc<TrajectSlot>, Uuid, Instant) {
        let traject_id = Uuid::new_v4();
        let expired = Instant::now() - Duration::from_secs(3600);
        let slot = Arc::new(TrajectSlot::default());
        *slot.state.write().await = Some(CachedCorpus {
            corpus,
            built_at: expired,
        });
        let cache = TrajectCorpusCache::new();
        cache
            .cells
            .write()
            .await
            .insert(traject_id, Arc::clone(&slot));
        (cache, slot, traject_id, expired)
    }

    /// The snapshot the slot holds and when it was built.
    async fn cached_snapshot(slot: &TrajectSlot) -> (Arc<TrajectCorpus>, Instant) {
        slot.state
            .read()
            .await
            .as_ref()
            .map(|cached| (Arc::clone(&cached.corpus), cached.built_at))
            .unwrap()
    }

    /// A pool that never connects: `get_or_build` touches the database
    /// only on a cold build.
    fn unused_pool() -> PgPool {
        PgPool::connect_lazy("postgres://localhost/unused").unwrap()
    }

    /// Wait until the background task that `get_or_build` spawned has
    /// released the slot's build lock, which it holds from the request
    /// path until it is done.
    async fn background_refresh_done(slot: &Arc<TrajectSlot>) {
        wait_for(|| {
            let build_lock = Arc::clone(&slot.build_lock);
            async move { build_lock.try_lock_owned().ok().map(drop) }
        })
        .await;
    }

    #[tokio::test]
    async fn stale_snapshot_is_not_refreshed_without_a_token_when_the_own_source_needs_one() {
        let server = wiremock::MockServer::start().await;
        mount_own_tree_for(&server, "user-token").await;
        let old = Arc::new(github_own_corpus(&server, None).await);
        let (cache, slot, traject_id, expired) =
            cache_with_expired_snapshot(Arc::clone(&old)).await;

        let served = cache
            .get_or_build(&unused_pool(), traject_id, &GithubSettings::none(), None)
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&served, &old), "the stale snapshot is served");
        background_refresh_done(&slot).await;

        assert!(
            server.received_requests().await.unwrap().is_empty(),
            "no anonymous scan of the own repository"
        );
        let (cached, built_at) = cached_snapshot(&slot).await;
        assert!(Arc::ptr_eq(&cached, &old));
        // Not re-armed: the next request with a token refreshes at once.
        assert_eq!(built_at, expired);
        assert_eq!(slot.refresh_failures.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn stale_snapshot_is_refreshed_with_the_token_of_the_request() {
        let server = wiremock::MockServer::start().await;
        mount_own_tree_for(&server, "user-token").await;
        let old = Arc::new(github_own_corpus(&server, None).await);
        let (cache, slot, traject_id, _) = cache_with_expired_snapshot(Arc::clone(&old)).await;

        // A request without a token came first and left the snapshot alone.
        cache
            .get_or_build(&unused_pool(), traject_id, &GithubSettings::none(), None)
            .await
            .unwrap();
        background_refresh_done(&slot).await;

        let served = cache
            .get_or_build(
                &unused_pool(),
                traject_id,
                &GithubSettings::none(),
                Some("user-token"),
            )
            .await
            .unwrap();
        assert!(Arc::ptr_eq(&served, &old), "stale while the refresh runs");
        background_refresh_done(&slot).await;

        let (refreshed, _) = cached_snapshot(&slot).await;
        assert!(refreshed.corpus.source_map.get_law("wet_nieuw").is_some());
        assert!(refreshed.corpus.source_map.get_law("wet_oud").is_none());
    }

    #[tokio::test]
    async fn stale_snapshot_is_refreshed_without_a_token_when_the_server_has_one() {
        let server = wiremock::MockServer::start().await;
        mount_own_tree_for(&server, "server-token").await;
        let old = Arc::new(github_own_corpus(&server, Some("server-token")).await);
        let (cache, slot, traject_id, _) = cache_with_expired_snapshot(Arc::clone(&old)).await;

        cache
            .get_or_build(&unused_pool(), traject_id, &GithubSettings::none(), None)
            .await
            .unwrap();
        background_refresh_done(&slot).await;

        let (refreshed, _) = cached_snapshot(&slot).await;
        assert!(refreshed.corpus.source_map.get_law("wet_nieuw").is_some());
        assert!(
            !refreshed.own_source_needs_user_token,
            "the refreshed snapshot keeps the answer of its backends"
        );
    }

    #[tokio::test]
    async fn stale_snapshot_of_an_anonymously_readable_own_source_is_refreshed_without_a_token() {
        // User-token mode off on a public repository: no request ever
        // carries a token, and the anonymous scan works.
        let server = wiremock::MockServer::start().await;
        mount_public_own_tree(&server).await;
        let mut old = github_own_corpus(&server, None).await;
        old.own_index_scanned_with_user_token = false;
        let old = Arc::new(old);
        let (cache, slot, traject_id, _) = cache_with_expired_snapshot(Arc::clone(&old)).await;

        cache
            .get_or_build(&unused_pool(), traject_id, &GithubSettings::none(), None)
            .await
            .unwrap();
        background_refresh_done(&slot).await;

        let (refreshed, _) = cached_snapshot(&slot).await;
        assert!(refreshed.corpus.source_map.get_law("wet_nieuw").is_some());
        assert!(
            !refreshed.index_refresh_needs_user_token(),
            "an anonymous refresh keeps the next one anonymous"
        );
    }

    #[tokio::test]
    async fn refresh_with_a_user_token_withdraws_the_anonymous_refresh() {
        let server = wiremock::MockServer::start().await;
        mount_public_own_tree(&server).await;
        let mut old = github_own_corpus(&server, None).await;
        old.own_index_scanned_with_user_token = false;
        let old = Arc::new(old);

        let refreshed = refresh_traject_corpus(&old, Uuid::new_v4(), Some("user-token"))
            .await
            .unwrap();

        assert!(!old.index_refresh_needs_user_token());
        assert!(
            refreshed.index_refresh_needs_user_token(),
            "a scan with a member's token says nothing about anonymous access"
        );
    }

    /// The text a failed scan of the own source leaves on the snapshot when
    /// GitHub answered `status`, written the way the scan writes it.
    fn own_scan_error(status: u16, body: &str) -> String {
        CorpusError::from(regelrecht_github::GithubError::Api {
            status,
            message: format!(
                "Trees API for {OWN_REPO_OWNER}/{OWN_REPO_NAME}@{OWN_REPO_BRANCH}: {body}"
            ),
        })
        .to_string()
    }

    /// A snapshot of a token-less own source whose anonymous scan failed
    /// with `scan_error`.
    async fn failed_anonymous_corpus(
        server: &wiremock::MockServer,
        scan_error: String,
    ) -> Arc<TrajectCorpus> {
        let mut corpus = github_own_corpus(server, None).await;
        corpus.own_index_scanned_with_user_token = false;
        corpus
            .corpus
            .index_failures
            .insert("own".to_string(), scan_error);
        Arc::new(corpus)
    }

    #[tokio::test]
    async fn stale_snapshot_with_a_failed_anonymous_own_scan_is_not_refreshed_without_a_token() {
        // 404 is what GitHub answers for a private repository it will not
        // show: the same anonymous scan would be refused again.
        let server = wiremock::MockServer::start().await;
        let old = failed_anonymous_corpus(&server, own_scan_error(404, "Not Found")).await;
        let (cache, slot, traject_id, expired) =
            cache_with_expired_snapshot(Arc::clone(&old)).await;

        cache
            .get_or_build(&unused_pool(), traject_id, &GithubSettings::none(), None)
            .await
            .unwrap();
        background_refresh_done(&slot).await;

        assert!(server.received_requests().await.unwrap().is_empty());
        let (cached, built_at) = cached_snapshot(&slot).await;
        assert!(Arc::ptr_eq(&cached, &old));
        assert_eq!(built_at, expired);
    }

    #[tokio::test]
    async fn stale_snapshot_with_a_transient_anonymous_scan_failure_is_refreshed_without_a_token() {
        // A public repository whose first scan hit a 502: nothing says a
        // token is needed, so the next request retries the scan.
        let server = wiremock::MockServer::start().await;
        mount_public_own_tree(&server).await;
        let old = failed_anonymous_corpus(&server, own_scan_error(502, "Bad Gateway")).await;
        let (cache, slot, traject_id, _) = cache_with_expired_snapshot(Arc::clone(&old)).await;

        cache
            .get_or_build(&unused_pool(), traject_id, &GithubSettings::none(), None)
            .await
            .unwrap();
        background_refresh_done(&slot).await;

        let (refreshed, _) = cached_snapshot(&slot).await;
        assert!(refreshed.corpus.source_map.get_law("wet_nieuw").is_some());
        assert_eq!(refreshed.own_index_error(), None);
    }

    #[test]
    fn is_access_refusal_tells_a_refused_scan_from_one_that_may_pass_later() {
        assert!(is_access_refusal(&own_scan_error(404, "Not Found")));
        assert!(is_access_refusal(&own_scan_error(401, "Bad credentials")));

        assert!(!is_access_refusal(&own_scan_error(
            403,
            "Repository access blocked"
        )));
        assert!(!is_access_refusal(&own_scan_error(
            403,
            "API rate limit exceeded for 192.0.2.1."
        )));
        assert!(!is_access_refusal(&own_scan_error(
            403,
            "You have exceeded a secondary rate limit."
        )));
        assert!(!is_access_refusal(&own_scan_error(502, "Bad Gateway")));
        assert!(!is_access_refusal(
            &CorpusError::from(regelrecht_github::GithubError::Transport(
                "GitHub Trees API request failed: timed out".to_string()
            ))
            .to_string()
        ));
    }

    #[tokio::test]
    async fn backend_needs_user_token_only_for_a_backend_that_takes_a_token_per_call() {
        // Not writable at rest, as a local source on a read-only file
        // system, but with no use for a member's token either.
        let read_only_local = HashMap::from([(
            "own".to_string(),
            BackendEntry {
                backend: Arc::new(Mutex::new(
                    Box::new(StubBackend::with_files(&[])) as Box<dyn RepoBackend>
                )),
                writable: false,
            },
        )]);

        assert!(!backend_needs_user_token(&read_only_local, "own").await);
        assert!(!backend_needs_user_token(&read_only_local, "absent").await);
    }

    #[tokio::test]
    async fn stale_snapshot_of_a_local_own_source_is_refreshed_without_a_token() {
        let dir = tempfile::tempdir().unwrap();
        write_law_file(dir.path(), "wet_a", "$id: wet_a\nname: v1\n");
        let old = local_corpus(dir.path()).await;
        let (cache, slot, traject_id, _) = cache_with_expired_snapshot(Arc::clone(&old)).await;
        write_law_file(dir.path(), "wet_b", "$id: wet_b\nname: nieuw\n");

        cache
            .get_or_build(&unused_pool(), traject_id, &GithubSettings::none(), None)
            .await
            .unwrap();
        background_refresh_done(&slot).await;

        let (refreshed, _) = cached_snapshot(&slot).await;
        assert!(refreshed.corpus.source_map.get_law("wet_b").is_some());
        assert!(!refreshed.own_source_needs_user_token);
    }

    #[tokio::test]
    async fn expired_changed_cache_serves_stale_and_recomputes_in_background() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_a", "own");
        let corpus = Arc::new(test_corpus(
            map,
            HashMap::from([(
                "own".to_string(),
                backend_entry(StubBackend::with_files(&[])),
            )]),
        ));

        // An expired cache entry with a value the real diff (empty — the
        // stub's `changed_files` default) no longer contains.
        *corpus.changed_cache.write().await = Some(ChangedLawsCache {
            computed_at: Instant::now() - Duration::from_secs(3600),
            law_ids: vec!["wet_a".to_string()],
        });

        // Served immediately, stale value and all — no Compare round-trip
        // on the request path.
        let ids = corpus.changed_law_ids(None).await.unwrap();
        assert_eq!(ids, vec!["wet_a".to_string()]);

        // …while the background recompute converges to the real diff and
        // releases the single-flight flag (checked inside the same poll:
        // the flag reset runs after the cache write, so asserting it
        // outside the wait would race a multi-threaded runtime).
        wait_for(|| {
            let corpus = corpus.clone();
            async move {
                let cache = corpus.changed_cache.read().await;
                let cached = cache.as_ref().unwrap();
                (cached.law_ids.is_empty()
                    && !corpus.changed_refresh_in_flight.load(Ordering::SeqCst))
                .then_some(())
            }
        })
        .await;
    }

    #[tokio::test]
    async fn failed_changed_recompute_rearms_stale_and_releases_the_flag() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_a", "own");
        let corpus = Arc::new(test_corpus(
            map,
            HashMap::from([("own".to_string(), backend_entry(StubBackend::failing()))]),
        ));

        let expired = Instant::now() - Duration::from_secs(3600);
        *corpus.changed_cache.write().await = Some(ChangedLawsCache {
            computed_at: expired,
            law_ids: vec!["wet_a".to_string()],
        });

        // Stale value serves; the background recompute fails against the
        // throttled backend.
        let ids = corpus.changed_law_ids(None).await.unwrap();
        assert_eq!(ids, vec!["wet_a".to_string()]);

        // Failure stance: the stale ids survive, the TTL clock is
        // re-armed (no per-request re-attempts against a broken
        // upstream), and the single-flight flag is released so a later
        // expiry can retry.
        wait_for(|| {
            let corpus = corpus.clone();
            async move {
                let cache = corpus.changed_cache.read().await;
                let cached = cache.as_ref().unwrap();
                (cached.computed_at > expired
                    && cached.law_ids == vec!["wet_a".to_string()]
                    && !corpus.changed_refresh_in_flight.load(Ordering::SeqCst))
                .then_some(())
            }
        })
        .await;
    }

    /// Traject op een privé, door de gebruiker aangedragen repo: de server
    /// heeft er geen eigen token voor, dus alleen het persoonlijke token van
    /// de handelende gebruiker komt binnen.
    fn private_own_corpus() -> Arc<TrajectCorpus> {
        private_own_corpus_with(false)
    }

    /// Als [`private_own_corpus`], maar `compare_fails` bepaalt of de
    /// Compare-call van een correct getokende beller alsnog stukloopt.
    fn private_own_corpus_with(compare_fails: bool) -> Arc<TrajectCorpus> {
        private_own_corpus_full(compare_fails, Arc::new(AtomicUsize::new(0)), None)
    }

    /// Als [`private_own_corpus_with`], met een teller voor het aantal
    /// Compare-aanroepen en een optionele semafoor die de Compare-call
    /// parkeert — samen genoeg om de single-flight-poort vast te pinnen.
    fn private_own_corpus_full(
        compare_fails: bool,
        compare_calls: Arc<AtomicUsize>,
        compare_hold: Option<Arc<Semaphore>>,
    ) -> Arc<TrajectCorpus> {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_eigen", "own");
        Arc::new(test_corpus_with_token_need(
            map,
            HashMap::from([(
                "own".to_string(),
                BackendEntry {
                    backend: Arc::new(Mutex::new(Box::new(TokenGatedBackend {
                        files: HashMap::from([(
                            "wet/wet_eigen/2025-01-01.yaml".to_string(),
                            "$id: wet_eigen\n".to_string(),
                        )]),
                        required_token: Some("user-token".to_string()),
                        compare_fails,
                        compare_calls: compare_calls.clone(),
                        compare_hold: compare_hold.clone(),
                    }) as Box<dyn RepoBackend>)),
                    writable: false,
                },
            )]),
            true,
        ))
    }

    #[tokio::test]
    async fn changed_law_ids_uses_the_callers_token_on_a_private_own_source() {
        // De kern van de "Bewerkt is stuk bij privé-trajecten"-fix: zonder
        // per-call token blijft de diff leeg (het oude, permanente gedrag);
        // mét token levert dezelfde backend de gewijzigde wet.
        let corpus = private_own_corpus();

        assert!(corpus.changed_law_ids(None).await.unwrap().is_empty());
        assert_eq!(
            corpus.changed_law_ids(Some("user-token")).await.unwrap(),
            vec!["wet_eigen".to_string()]
        );
    }

    #[tokio::test]
    async fn tokenless_empty_diff_is_never_written_to_the_shared_cache() {
        // `changed_cache` is per traject (TTL 60 s), niet per gebruiker. Een
        // lege uitkomst die alleen ontstond doordat *deze* gebruiker geen
        // GitHub-koppeling heeft, mag daarom niet 60 s lang aan alle leden
        // worden geserveerd — anders blijft "Bewerkt" leeg voor iemand die
        // wél gekoppeld is.
        let corpus = private_own_corpus();

        assert!(corpus.changed_law_ids(None).await.unwrap().is_empty());
        assert!(
            corpus.changed_cache.read().await.is_none(),
            "een token-loze lege diff hoort niet in de gedeelde cache"
        );

        // Het gekoppelde lid berekent wél een deelbare uitkomst…
        assert_eq!(
            corpus.changed_law_ids(Some("user-token")).await.unwrap(),
            vec!["wet_eigen".to_string()]
        );
        assert_eq!(
            corpus.changed_cache.read().await.as_ref().unwrap().law_ids,
            vec!["wet_eigen".to_string()]
        );

        // …en die uitkomst blijft staan als een ongekoppeld lid langskomt.
        assert_eq!(
            corpus.changed_law_ids(None).await.unwrap(),
            vec!["wet_eigen".to_string()]
        );
    }

    #[tokio::test]
    async fn expired_private_cache_is_left_alone_without_a_token() {
        // Without a token the refresh would compute an empty diff on a
        // private source and blank the cache, so a caller without one gets
        // the stale value and starts nothing.
        let corpus = private_own_corpus();
        let expired = Instant::now() - Duration::from_secs(3600);
        *corpus.changed_cache.write().await = Some(ChangedLawsCache {
            computed_at: expired,
            law_ids: vec!["wet_oud".to_string()],
        });

        assert_eq!(
            corpus.changed_law_ids(None).await.unwrap(),
            vec!["wet_oud".to_string()]
        );
        let cache = corpus.changed_cache.read().await;
        let cached = cache.as_ref().unwrap();
        assert_eq!(cached.law_ids, vec!["wet_oud".to_string()]);
        assert_eq!(cached.computed_at, expired, "no background recompute");
        assert!(!corpus.changed_refresh_in_flight.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn linked_caller_gets_the_stale_diff_and_refreshes_it_in_the_background() {
        // A linked member past the TTL is not made to wait for the Compare
        // call: they get the stale value at once, and lend their token to
        // the background refresh, which converges to the real diff.
        let corpus = private_own_corpus();
        let expired = Instant::now() - Duration::from_secs(3600);
        *corpus.changed_cache.write().await = Some(ChangedLawsCache {
            computed_at: expired,
            law_ids: vec!["wet_oud".to_string()],
        });

        assert_eq!(
            corpus.changed_law_ids(Some("user-token")).await.unwrap(),
            vec!["wet_oud".to_string()]
        );
        wait_for(|| {
            let corpus = Arc::clone(&corpus);
            async move {
                let refreshed = corpus
                    .changed_cache
                    .read()
                    .await
                    .as_ref()
                    .is_some_and(|c| c.law_ids == vec!["wet_eigen".to_string()]);
                (refreshed && !corpus.changed_refresh_in_flight.load(Ordering::SeqCst))
                    .then_some(())
            }
        })
        .await;
    }

    #[tokio::test]
    async fn failed_private_background_refresh_keeps_the_stale_diff() {
        // Same degrade-to-stale stance as the server-token leg: no 502 that
        // drops "Bewerkt", and the TTL clock is re-armed so not every
        // following request runs into a failing upstream.
        let corpus = private_own_corpus_with(true);
        let expired = Instant::now() - Duration::from_secs(3600);
        *corpus.changed_cache.write().await = Some(ChangedLawsCache {
            computed_at: expired,
            law_ids: vec!["wet_oud".to_string()],
        });

        assert_eq!(
            corpus.changed_law_ids(Some("user-token")).await.unwrap(),
            vec!["wet_oud".to_string()]
        );
        wait_for(|| {
            let corpus = Arc::clone(&corpus);
            async move {
                let rearmed = corpus.changed_cache.read().await.as_ref().is_some_and(|c| {
                    c.computed_at > expired && c.law_ids == vec!["wet_oud".to_string()]
                });
                (rearmed && !corpus.changed_refresh_in_flight.load(Ordering::SeqCst)).then_some(())
            }
        })
        .await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn concurrent_private_refreshes_share_one_compare_call() {
        // De achtergrond-leg heeft `changed_refresh_in_flight`; de synchrone
        // leg (privé-bron, alleen het token van de beller komt binnen) heeft
        // de poort. Zonder die poort doet elk gekoppeld lid dat de
        // bibliotheek binnen hetzelfde verlopen-TTL-venster laadt zijn eigen
        // Compare-call tegen een gedeeld, gelimiteerd token.
        //
        // De semafoor maakt de uitkomst interleaving-onafhankelijk: wie de
        // poort ook als eerste pakt, hij kan hem niet loslaten voordat de
        // test een permit uitdeelt, dus de ander staat gegarandeerd te
        // wachten en vindt daarna een verse cache-entry.
        let hold = Arc::new(Semaphore::new(0));
        let calls = Arc::new(AtomicUsize::new(0));
        let corpus = private_own_corpus_full(false, calls.clone(), Some(hold.clone()));

        let a = corpus.clone();
        let b = corpus.clone();
        let first = tokio::spawn(async move { a.changed_law_ids(Some("user-token")).await });
        let second = tokio::spawn(async move { b.changed_law_ids(Some("user-token")).await });

        // Eén permit: precies genoeg voor de winnaar van de poort. Zou de
        // verliezer alsnog bij de backend uitkomen, dan liep deze test vast
        // in plaats van stilletjes een tweede Compare-call te slikken.
        hold.add_permits(1);

        // De permit komt bij het droppen van de guard weer vrij, dus valt de
        // poort weg dan komt de verliezer alsnog bij de backend uit en telt
        // de assertie hieronder er twee — de test faalt dan op de telling,
        // niet op deze timeout. De timeout is puur een vangnet tegen een
        // echte deadlock, zodat een fout in de poort nooit als een hangende
        // suite eindigt.
        let (ra, rb) = tokio::time::timeout(Duration::from_secs(10), async {
            tokio::join!(first, second)
        })
        .await
        .expect(
            "beide bellers horen af te ronden; een tweede Compare-call parkeert op de semafoor",
        );
        assert_eq!(ra.unwrap().unwrap(), vec!["wet_eigen".to_string()]);
        assert_eq!(rb.unwrap().unwrap(), vec!["wet_eigen".to_string()]);
        assert_eq!(
            calls.load(Ordering::SeqCst),
            1,
            "gelijktijdige bellers horen één Compare-call te delen"
        );
    }

    #[tokio::test]
    async fn failed_private_first_compute_still_errors() {
        // Zonder iets in de cache is er niets om op terug te vallen: de fout
        // hoort dan wél door te komen (de handler maakt er een 502 van), in
        // plaats van stil als "niets bewerkt" te worden gepresenteerd.
        let corpus = private_own_corpus_with(true);
        assert!(corpus.changed_law_ids(Some("user-token")).await.is_err());
        assert!(corpus.changed_cache.read().await.is_none());
    }

    #[tokio::test]
    async fn record_changed_law_folds_a_save_into_the_cached_diff() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_a", "own");
        let corpus = Arc::new(test_corpus(
            map,
            HashMap::from([(
                "own".to_string(),
                backend_entry(StubBackend::with_files(&[])),
            )]),
        ));

        // No cache entry yet: recording is a no-op (the next request
        // computes the real diff, which already includes the save).
        corpus.record_changed_law("wet_a").await;
        assert!(corpus.changed_cache.read().await.is_none());

        // With a cached diff the saved law is appended once, sorted, and
        // the TTL clock is untouched.
        let computed_at = Instant::now() - Duration::from_secs(30);
        *corpus.changed_cache.write().await = Some(ChangedLawsCache {
            computed_at,
            law_ids: vec!["wet_b".to_string()],
        });
        corpus.record_changed_law("wet_a").await;
        corpus.record_changed_law("wet_a").await;
        let cache = corpus.changed_cache.read().await;
        let cached = cache.as_ref().unwrap();
        assert_eq!(
            cached.law_ids,
            vec!["wet_a".to_string(), "wet_b".to_string()]
        );
        assert_eq!(cached.computed_at, computed_at);
    }

    #[tokio::test]
    async fn sidecar_cache_round_trips_and_resets_per_snapshot() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_a", "own");
        let corpus = Arc::new(test_corpus(
            map,
            HashMap::from([(
                "own".to_string(),
                backend_entry(StubBackend::with_files(&[])),
            )]),
        ));

        // Miss, then positive and *negative* results both cache.
        assert!(corpus.cached_sidecar("ann:wet_a").await.is_none());
        corpus
            .store_sidecar("ann:wet_a".to_string(), Some("notes: []\n".to_string()))
            .await;
        corpus
            .store_sidecar("scn:wet_a/x.feature".to_string(), None)
            .await;
        assert_eq!(
            corpus.cached_sidecar("ann:wet_a").await,
            Some(Some("notes: []\n".to_string()))
        );
        assert_eq!(
            corpus.cached_sidecar("scn:wet_a/x.feature").await,
            Some(None)
        );

        // Invalidation drops a single key.
        corpus.invalidate_sidecar("ann:wet_a").await;
        assert!(corpus.cached_sidecar("ann:wet_a").await.is_none());

        // Scenario listings follow the same shape.
        corpus
            .store_scenario_list_read(
                "wet_a".to_string(),
                vec![ScenarioListEntry {
                    filename: "x.feature".to_string(),
                    target_law_ids: vec!["wet_a".to_string()],
                }],
                corpus.scenario_list_write_generation(),
            )
            .await;
        assert_eq!(
            corpus
                .cached_scenario_list("wet_a")
                .await
                .unwrap()
                .first()
                .unwrap()
                .filename,
            "x.feature"
        );

        // Saves upsert the cached listing in place (sorted), deletes
        // remove the one entry — never a drop-and-rebuild, which would
        // race GitHub's eventually-consistent directory view.
        corpus
            .record_scenario_saved("wet_a", "a.feature", vec!["wet_a".to_string()])
            .await;
        corpus
            .record_scenario_saved("wet_a", "x.feature", vec!["wet_b".to_string()])
            .await;
        let listing = corpus.cached_scenario_list("wet_a").await.unwrap();
        assert_eq!(
            listing
                .iter()
                .map(|e| e.filename.as_str())
                .collect::<Vec<_>>(),
            vec!["a.feature", "x.feature"]
        );
        assert_eq!(listing[1].target_law_ids, vec!["wet_b".to_string()]);
        corpus.record_scenario_deleted("wet_a", "x.feature").await;
        let listing = corpus.cached_scenario_list("wet_a").await.unwrap();
        assert_eq!(
            listing
                .iter()
                .map(|e| e.filename.as_str())
                .collect::<Vec<_>>(),
            vec!["a.feature"]
        );
        // Without a cached listing both records are no-ops: nothing to
        // update, the next listing rebuilds from the branch.
        corpus
            .record_scenario_saved("wet_other", "y.feature", vec![])
            .await;
        assert!(corpus.cached_scenario_list("wet_other").await.is_none());

        // A snapshot swap starts with empty sidecar caches: upstream
        // sidecar edits become visible within one TTL window, like law
        // bodies.
        corpus
            .store_sidecar("scn:wet_a/y.feature".to_string(), None)
            .await;
        let mut next_map = SourceMap::new("2026-06-01");
        metadata_entry(&mut next_map, "wet_a", "own");
        let next = next_snapshot(&corpus, next_map, false).await;
        assert!(next.cached_sidecar("scn:wet_a/y.feature").await.is_none());
    }

    #[tokio::test]
    async fn stale_read_store_is_dropped_after_a_write_bumps_the_generation() {
        let mut map = SourceMap::new("2026-06-01");
        metadata_entry(&mut map, "wet_a", "own");
        let corpus = Arc::new(test_corpus(
            map,
            HashMap::from([(
                "own".to_string(),
                backend_entry(StubBackend::with_files(&[])),
            )]),
        ));

        // A GET-path read starts (generation captured), then a save lands
        // before the read completes: the read's store must be dropped so
        // the pre-save bytes cannot mask the save (they'd otherwise serve
        // — with a pre-save ETag — until the snapshot swap).
        let gen_before = corpus.sidecar_write_generation();
        corpus
            .store_sidecar("scn:wet_a/x.feature".to_string(), Some("saved".to_string()))
            .await;
        corpus
            .store_sidecar_read(
                "scn:wet_a/x.feature".to_string(),
                Some("pre-save".to_string()),
                gen_before,
            )
            .await;
        assert_eq!(
            corpus.cached_sidecar("scn:wet_a/x.feature").await,
            Some(Some("saved".to_string()))
        );

        // Same guard for the listing cache: a listing computed before a
        // delete's in-place update must not overwrite it (the deleted
        // file would resurrect).
        corpus
            .store_scenario_list_read(
                "wet_a".to_string(),
                vec![ScenarioListEntry {
                    filename: "deleted.feature".to_string(),
                    target_law_ids: vec![],
                }],
                corpus.scenario_list_write_generation(),
            )
            .await;
        let gen_before = corpus.scenario_list_write_generation();
        corpus
            .record_scenario_deleted("wet_a", "deleted.feature")
            .await;
        corpus
            .store_scenario_list_read(
                "wet_a".to_string(),
                vec![ScenarioListEntry {
                    filename: "deleted.feature".to_string(),
                    target_law_ids: vec![],
                }],
                gen_before,
            )
            .await;
        assert!(
            corpus
                .cached_scenario_list("wet_a")
                .await
                .unwrap()
                .is_empty()
        );

        // An undisturbed read (no write in between) stores normally.
        let gen_before = corpus.sidecar_write_generation();
        corpus
            .store_sidecar_read("ann:wet_a".to_string(), None, gen_before)
            .await;
        assert_eq!(corpus.cached_sidecar("ann:wet_a").await, Some(None));

        // The two cache families have independent generations: a scenario
        // save/delete (listing counter) must not drop a concurrent
        // sidecar read, and an annotation save (sidecar counter) must not
        // drop a concurrent listing rebuild.
        let gen_before = corpus.sidecar_write_generation();
        corpus
            .record_scenario_saved("wet_a", "b.feature", vec![])
            .await;
        corpus
            .store_sidecar_read(
                "ann:wet_b".to_string(),
                Some("notes: []\n".to_string()),
                gen_before,
            )
            .await;
        assert_eq!(
            corpus.cached_sidecar("ann:wet_b").await,
            Some(Some("notes: []\n".to_string()))
        );
        let gen_before = corpus.scenario_list_write_generation();
        corpus
            .store_sidecar("ann:wet_b".to_string(), Some("notes: [x]\n".to_string()))
            .await;
        corpus
            .store_scenario_list_read("wet_b".to_string(), Vec::new(), gen_before)
            .await;
        assert!(
            corpus
                .cached_scenario_list("wet_b")
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn bounded_cache_remove_purges_the_order_entry() {
        let mut cache: BoundedCache<String> = BoundedCache::default();
        cache.insert("victim".to_string(), "v1".to_string());
        cache.remove("victim");
        cache.insert("victim".to_string(), "v2".to_string());
        // Fill to capacity; evictions must pop genuinely-oldest keys, not
        // a stale order duplicate of the re-inserted key (which would
        // evict the live value while its newer order entry survives).
        for i in 0..(BODY_CACHE_MAX_ENTRIES - 1) {
            cache.insert(format!("filler-{i}"), "x".to_string());
        }
        assert_eq!(cache.get("victim"), Some(&"v2".to_string()));
        // One past capacity: the oldest key ("victim", re-inserted first)
        // is evicted exactly once — no double-eviction from a stale
        // duplicate.
        cache.insert("overflow".to_string(), "x".to_string());
        assert!(cache.get("victim").is_none());
        assert_eq!(cache.get("filler-0"), Some(&"x".to_string()));
    }
}
