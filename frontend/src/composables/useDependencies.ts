/**
 * useDependencies - recursive dependency graph walker for law YAML files.
 *
 * Parses a law's YAML structure to find all `source.regulation` references,
 * fetches each dependency via the API, loads it into the engine, and recurses.
 * Implementing regulations (the IoC reverse link) are loaded separately via
 * `loadImplementors`, which calls the backend `implementors` endpoint - kept
 * OFF the critical path because that corpus scan can be slow on a large
 * federated corpus and scenarios already declare the regulations they need.
 */
import { ref } from 'vue';
import * as yaml from 'js-yaml';
import { useBwbHarvest } from './useBwbHarvest';
import { holdsLaw, loadLawVersions } from './useEngine';
import { useCorpus } from '../corpus';

/** The fields of a parsed law that the dependency walk reads. */
interface LawDependencyFields {
  $id?: string | null;
  articles?:
    | {
        machine_readable?: {
          execution?: {
            input?: { source?: { regulation?: string | null; article?: unknown } | null }[] | null;
          } | null;
        } | null;
      }[]
    | null;
}

/** The engine methods the walk calls; loadLaw's return value is unused. */
interface DependencyEngine {
  hasLaw(lawId: string): boolean;
  loadLaw(yaml: string): unknown;
}

type FetchLawVersions = (lawId: string) => Promise<string[]>;
type BeforeLoad = (mainLawId: string | null) => Promise<boolean>;

/**
 * Extract all unique `source.regulation` references from a parsed law object,
 * and the regulation of a fixed `source.article` target (`<regulation>#<article>`,
 * schema v0.8.4). A `$`-target names its article only at run time, so it has
 * no regulation to preload. Skips self-references (where regulation === the
 * law's own $id).
 *
 * @param {object} law - Parsed law YAML object
 * @returns {string[]} Array of unique law IDs referenced
 */
export function extractRegulationRefs(law: LawDependencyFields): string[] {
  const refs = new Set<string>();
  const selfId = law.$id;

  for (const article of law.articles || []) {
    const inputs = article.machine_readable?.execution?.input || [];
    for (const input of inputs) {
      const target = input.source?.article;
      const reg =
        input.source?.regulation ??
        (typeof target === 'string' && !target.startsWith('$') ? target.split('#')[0] : null);
      if (reg && reg !== selfId) {
        refs.add(reg);
      }
    }
  }

  return [...refs];
}

/**
 * Composable for loading all dependencies of a law recursively.
 */
export function useDependencies() {
  const loading = ref(false);
  const loadedDeps = ref<string[]>([]);
  const progress = ref('');
  const error = ref<string | null>(null);
  const { requestHarvestBatch } = useBwbHarvest();

  // Guards `loadImplementors` so a re-render / re-trigger of the scenario
  // panel doesn't restart the corpus-wide implementor scan for a law it
  // already scanned. Keyed on `{trajectRef}::{lawId}`.
  // The implementors scan for one (traject, law), shared by every run for it.
  // Null when the scan failed, so the next trigger retries it.
  let implementorsKey: string | null = null;
  let implementorsScan: Promise<string[] | null> | null = null;

  /**
   * Load a law's direct + transitive `source.regulation` dependencies into
   * the engine. Returns the law's `$id` (or null) so the caller can kick off
   * the off-critical-path `loadImplementors` scan.
   *
   * `fetchLawVersions` already resolves through the active traject, so no
   * traject ref is needed here. It returns **all** versions of a law (the
   * engine keys versions by `($id, valid_from)`, so several bodies of one law
   * coexist), and the engine picks the version in force on the scenario's
   * calculation date - a referenced law that has a future-dated version would
   * otherwise load only that future version and fail "not yet in force".
   *
   * @param {string} lawYamlText - Raw YAML text of the main law
   * @param {object} engine - WasmEngine instance
   * @param {(lawId: string) => Promise<string[]>} fetchLawVersions - Fetch all version YAMLs by ID
   * @param {(lawId: string|null) => Promise<boolean>} [beforeLoad] - Called when
   *   everything is fetched and nothing is loaded; false stops there.
   * @returns {Promise<string|null>} The main law's `$id`.
   */
  async function loadAllDependencies(
    lawYamlText: string,
    engine: DependencyEngine,
    fetchLawVersions: FetchLawVersions,
    beforeLoad: BeforeLoad = async () => true,
  ): Promise<string | null> {
    loading.value = true;
    error.value = null;
    loadedDeps.value = [];
    progress.value = 'Afhankelijkheden analyseren...';

    let mainLawId: string | null = null;
    try {
      // A body that is not a mapping throws on `.$id` and lands in the catch.
      const mainLaw = yaml.load(lawYamlText) as LawDependencyFields;
      mainLawId = mainLaw.$id || null;
      const visited = new Set<string>();
      const toLoad: string[] = [];

      collectDeps(mainLaw, visited, toLoad);

      // Phase 1: fetch the versions of everything reachable. Nothing is loaded
      // yet, because which engine runs the set follows from all its versions.
      // Fetched even for a law already in the engine: the versions also feed
      // the scan below and the caller's data-source type map, and the engine
      // outlives a scenario panel. The corpus reader caches them.
      const fetched = new Map<string, string[]>();
      for (const lawId of toLoad) {
        try {
          // Tolerates a reader that knows no such law.
          fetched.set(lawId, (await fetchLawVersions(lawId)) ?? []);
        } catch (e) {
          console.warn(`Failed to fetch the versions of '${lawId}':`, e);
        }
        // Collect from every version: a `source.regulation` reference can
        // appear in one version and not another, and a scenario may be
        // evaluated at any calculation date. This can over-fetch a transitive
        // law that no in-force version needs; that is a bounded cost.
        for (const versionYaml of fetched.get(lawId) ?? []) {
          try {
            collectDeps(yaml.load(versionYaml) as LawDependencyFields, visited, toLoad);
          } catch (e) {
            console.warn(`Skipped transitive-ref scan of an unparseable version of '${lawId}':`, e);
          }
        }
        progress.value = `${fetched.size}/${toLoad.length} regelwerken opgehaald`;
      }
      if (!(await beforeLoad(mainLawId))) return mainLawId;

      // Phase 2: load every version (isolating each), so the engine's
      // date-aware selection can pick the one in force on the scenario's
      // calculation date.
      const total = toLoad.length;
      const missingDeps: string[] = [];
      for (const lawId of toLoad) {
        const yamls = fetched.get(lawId) ?? [];
        if (holdsLaw(engine, lawId) || loadLawVersions(engine, yamls, lawId)) {
          loadedDeps.value = [...loadedDeps.value, lawId];
        } else if (yamls.length === 0) {
          // Not in the corpus. A regelwerk that is there and that the engine
          // refuses is not missing: a harvest would not change that.
          missingDeps.push(lawId);
        }
        progress.value = `${loadedDeps.value.length}/${total} regelwerken geladen`;
      }

      // Phase 3: Request harvest for missing dependencies
      const defaultProgress = total > 0
        ? `${loadedDeps.value.length}/${total} regelwerken geladen`
        : 'Geen afhankelijkheden';

      if (missingDeps.length > 0) {
        const harvestResult = await requestHarvestBatch(missingDeps);
        const requested = harvestResult?.results?.filter(
          (r) => r.status === 'queued' || r.status === 'already_queued',
        ) ?? [];
        progress.value = requested.length > 0
          ? `${defaultProgress} \u2014 ${requested.length === 1 ? '1 ontbrekend regelwerk' : `${requested.length} ontbrekende regelwerken`} aangevraagd`
          : defaultProgress;
      } else {
        progress.value = defaultProgress;
      }
    } catch (e) {
      error.value = (e as Error).message || String(e);
    } finally {
      loading.value = false;
    }
    return mainLawId;
  }

  /**
   * Load implementing regulations (the IoC reverse link) into the engine.
   *
   * Deliberately OFF the critical path: the backend implementors scan can be
   * slow on a large federated corpus, and scenarios declare the regulations
   * they need explicitly (their `Given law "x" is loaded` background), so the
   * scenario panel must not block on this. The caller fires it without
   * awaiting, after the panel is already usable. The scan runs at most once
   * per `(active traject, lawId)`, so re-renders don't restart it; every run
   * still hands the implementors' versions to `fetchLawVersions`, because the
   * caller builds its type map per run.
   *
   * @param {string|null} lawId - The `$id` of the law to find implementors of.
   * @param {object} engine - WasmEngine instance.
   * @param {(lawId: string) => Promise<string[]>} fetchLawVersions - Fetch all version YAMLs.
   * @param {(lawId: string|null) => Promise<boolean>} [beforeLoad] - As in `loadAllDependencies`.
   */
  async function loadImplementors(
    lawId: string | null,
    engine: DependencyEngine,
    fetchLawVersions: FetchLawVersions,
    beforeLoad: BeforeLoad = async () => true,
  ): Promise<void> {
    if (!lawId) return;
    const corpus = useCorpus();
    const key = `${corpus.trajectRef ?? ''}::${lawId}`;
    if (implementorsKey !== key || !implementorsScan) {
      // Claim the key up front so a concurrent re-trigger joins this scan;
      // reset it on failure so a transient error (network blip, throttled
      // backend) can be retried on the next trigger rather than suppressed
      // for the component's lifetime.
      implementorsKey = key;
      implementorsScan = corpus.implementors(lawId).catch(() => {
        // Best-effort: explicitly-declared deps still cover the common case.
        if (implementorsKey === key) implementorsScan = null;
        return null;
      });
    }
    const implementors = await implementorsScan;
    if (!implementors) return;
    // Fetched even when the engine already has it, like the explicit
    // dependencies above. The reader caches them.
    const fetched = new Map<string, string[]>();
    for (const implId of implementors) {
      try {
        fetched.set(implId, await fetchLawVersions(implId));
      } catch (e) {
        console.warn(`Failed to fetch implementing regulation '${implId}':`, e);
      }
    }
    if (!(await beforeLoad(lawId))) return;
    for (const [implId, yamls] of fetched) {
      if (!holdsLaw(engine, implId) && loadLawVersions(engine, yamls, implId)) {
        loadedDeps.value = [...loadedDeps.value, implId];
      }
    }
  }

  return { loading, loadedDeps, progress, error, loadAllDependencies, loadImplementors };
}

/**
 * Recursively collect dependency law IDs from a parsed law.
 * Mutates `visited` and `toLoad` in place.
 */
function collectDeps(law: LawDependencyFields, visited: Set<string>, toLoad: string[]): void {
  const selfId = law.$id;
  if (selfId) visited.add(selfId);

  const refs = extractRegulationRefs(law);
  for (const depId of refs) {
    if (!visited.has(depId)) {
      visited.add(depId);
      toLoad.push(depId);
    }
  }
}
