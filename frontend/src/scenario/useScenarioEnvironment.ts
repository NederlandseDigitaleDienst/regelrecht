/**
 * The laws a scenario run needs in the engine, and the column types of the data
 * sources they declare.
 *
 * The open regelwerk itself is the editor's to load (with its unsaved edits;
 * see EditorView). This loads what it depends on, plus what the scenarios
 * name: their `Given law ... is loaded` steps and the regelwerk each one
 * executes when that is another one. `revision` goes up each time a load has
 * settled, so a caller re-runs its scenarios on it.
 *
 * The open regelwerk's YAML changes on every keystroke while someone edits; the
 * load follows it ~300ms after the last change, so the panel does not flicker.
 */
import { onBeforeUnmount, ref, watch, type Ref } from 'vue';
import * as yaml from 'js-yaml';
import { useDependencies } from '../composables/useDependencies';
import { loadLawVersions, refusedVersionOn, useEngine, type EditorEngine } from '../composables/useEngine';
import { useEngineSet } from '../composables/useEngineSet';
import { useCorpus } from '../corpus';
import { useLatest } from '../lib/useLatest';
import { buildExternalFieldTypeMap, type FieldMeta } from '../utils/articleMapping';
import type { buildArticleMap } from '../utils/articleMapping';

/** An article as the article/type maps read it (the maps' own parameter type). */
export type MappedArticle = NonNullable<Parameters<typeof buildArticleMap>[0]>[number];

/** A law document as buildExternalFieldTypeMap reads it. */
type MappedLawDoc = { articles?: readonly MappedArticle[] | null };

export interface ScenarioEnvironmentInputs {
  engine: Readonly<Ref<EditorEngine | null>>;
  /** Whether the engine is initialised. */
  ready: Readonly<Ref<boolean>>;
  /** The open regelwerk's YAML, unsaved edits included; null while it loads. */
  lawYaml: Readonly<Ref<string | null>>;
  /** The open regelwerk's articles, for the data-source column types. */
  articles: Readonly<Ref<readonly MappedArticle[]>>;
  /** The regelwerken the scenarios name, beyond the open one. */
  scenarioLaws: Readonly<Ref<readonly string[]>>;
}

export function useScenarioEnvironment(inputs: ScenarioEnvironmentInputs) {
  const { loading, progress, error, loadAllDependencies, loadImplementors } = useDependencies();
  const corpus = useCorpus();
  /** True once the laws of the latest load are in the engine. */
  const ready = ref(false);
  /** Goes up each time a load has settled. */
  const revision = ref(0);
  const externalFieldTypeMap = ref(new Map<string, FieldMeta>());
  /** The scenario laws the latest load could not put in the engine, with why. */
  const failedLaws = ref(new Map<string, string>());
  const { lawLoadError } = useEngine();
  /** The regelwerken of the latest load. */
  let lawsInSet: () => string[] = () => [];
  const { activeRelease, describePart } = useEngineSet();

  // Every run records what it fetched: the column type map is built from
  // exactly the ruleworks of this run. The corpus reader caches the versions
  // per traject, so a warm engine does not refetch.
  function versionsFetcher(seen: Map<string, string[]>) {
    return async (lawId: string): Promise<string[]> => {
      const { yamls } = await corpus.versions(lawId);
      seen.set(lawId, yamls);
      return yamls;
    };
  }

  // Tolerates unparseable versions: the cached YAML is not schema-checked.
  function rebuildTypeMap(seen: ReadonlyMap<string, string[]>) {
    const docs: MappedLawDoc[] = [{ articles: inputs.articles.value }];
    for (const [lawId, versions] of seen) {
      for (const v of versions) {
        try {
          const doc = yaml.load(v);
          if (doc && typeof doc === 'object') docs.push(doc as MappedLawDoc);
        } catch (e) {
          console.warn(`Skipped an unparseable cached version of '${lawId}' while building the type map:`, e);
        }
      }
    }
    externalFieldTypeMap.value = buildExternalFieldTypeMap(docs);
  }

  const claim = useLatest();

  async function load() {
    const lawYaml = debouncedYaml.value;
    const engine = inputs.engine.value;
    if (!lawYaml || !inputs.ready.value || !engine) return;
    const isCurrent = claim();
    ready.value = false;
    const failed = new Map<string, string>();
    const seen = new Map<string, string[]>();
    const fetchVersions = versionsFetcher(seen);

    // Names the regelwerken fetched so far, and says whether this run may load
    // them into its engine. When the set needs another one, that engine becomes
    // the active one and the watch below starts a new run on it. A run that
    // another traject overtook loads nothing: the engines hold that one's now.
    const trajectRef = corpus.trajectRef ?? null;
    let mayLoad = true;
    const overtaken = () => !isCurrent() || (corpus.trajectRef ?? null) !== trajectRef;
    const describe = async (lawId: string | null, part: 'dependencies' | 'implementors') => {
      mayLoad = false;
      if (overtaken()) return false;
      await describePart(trajectRef, lawId, part, [...seen.values()].flat());
      if (overtaken()) return false;
      mayLoad = inputs.engine.value === engine;
      if (!mayLoad) ready.value = false;
      return mayLoad;
    };

    const scenarioLaws = new Map<string, string[]>();
    const mainLawId = await loadAllDependencies(lawYaml, engine, fetchVersions, async (mainId) => {
      for (const lawId of new Set(inputs.scenarioLaws.value)) {
        if (lawId === mainId) continue;
        try {
          scenarioLaws.set(lawId, await fetchVersions(lawId));
        } catch (e) {
          console.warn(`Failed to load scenario dependency '${lawId}':`, e);
          failed.set(lawId, e instanceof Error ? e.message : String(e));
        }
      }
      return describe(mainId, 'dependencies');
    });
    // Also when the engine did not start: `error` says so then.
    if (overtaken() || !mayLoad) return;
    for (const [lawId, yamls] of scenarioLaws) {
      if (!engine.hasLaw(lawId)) loadLawVersions(engine, yamls, lawId);
    }

    // The declared laws are in: the scenarios can run. Implementing
    // regulations (IoC) load in the background, because their corpus scan
    // can be slow and is best effort; the types are rebuilt once they settle.
    // Fire-and-forget is safe: Vue ignores ref writes after unmount and the
    // engine outlives this component.
    failedLaws.value = failed;
    lawsInSet = () => [...(mainLawId ? [mainLawId] : []), ...seen.keys()];
    ready.value = true;
    revision.value++;
    rebuildTypeMap(seen);
    if (mainLawId) {
      Promise.resolve(loadImplementors(mainLawId, engine, fetchVersions, (id) => describe(id, 'implementors')))
        .then(() => {
          if (!isCurrent()) return;
          rebuildTypeMap(seen);
          revision.value++;
        })
        .catch((e) => console.warn('Implementor load / re-type failed (non-fatal):', e));
    }
  }

  // The first YAML applies at once; a change from an existing one waits for
  // the typing to stop.
  const debouncedYaml = ref(inputs.lawYaml.value);
  let yamlTimer: ReturnType<typeof setTimeout> | undefined;
  watch(inputs.lawYaml, (val, prev) => {
    clearTimeout(yamlTimer);
    if (!prev) {
      debouncedYaml.value = val;
      return;
    }
    yamlTimer = setTimeout(() => { debouncedYaml.value = val; }, 300);
  });

  // The inputs settle on separate ticks while things load; a short delay
  // collapses that burst into one load instead of several abandoned ones.
  let loadTimer: ReturnType<typeof setTimeout> | undefined;
  function scheduleLoad() {
    clearTimeout(loadTimer);
    loadTimer = setTimeout(() => void load(), 30);
  }
  watch(
    [debouncedYaml, inputs.ready, inputs.engine, () => inputs.scenarioLaws.value.join('\n')],
    scheduleLoad,
    { immediate: true },
  );

  onBeforeUnmount(() => {
    clearTimeout(yamlTimer);
    clearTimeout(loadTimer);
  });

  /**
   * Why a scenario on `date` cannot run, once that is known: its regelwerk is
   * not in the engine, or the engine refused the version of a regelwerk in the
   * set that is in force then and would run an older one. Null while a
   * regelwerk may still arrive.
   */
  function loadErrorFor(lawId: string, date: string): string | null {
    const reason = lawLoadError(lawId, activeRelease.value) ?? failedLaws.value.get(lawId);
    if (reason) return `Regelwerk '${lawId}' is niet geladen: ${reason}`;
    const engine = inputs.engine.value;
    if (!engine) return null;
    for (const id of lawsInSet()) {
      const refused = refusedVersionOn(engine, id, date);
      if (refused) return `Regelwerk '${id}' is niet geladen in de versie van ${refused.validFrom}: ${refused.reason}`;
    }
    return null;
  }

  return { ready, revision, loading, progress, error, externalFieldTypeMap, loadErrorFor };
}
