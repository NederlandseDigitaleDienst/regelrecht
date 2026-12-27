/**
 * useEngine - one WasmEngine instance per engine, with lazy initialization.
 *
 * Provides the engine and helpers for loading laws and dependencies. Without a
 * release they work on the engine of this image; with the tag of an engine
 * release (engines.txt) on that release, which has laws of its own and is
 * fetched on first use.
 */
import { rawErrorText } from '../lib/userError';
import { diagnosticsOf, type EngineDiagnostic } from '../lib/engineDiagnostics';
import { asReleaseReads, validFromOf, withoutText } from '../lib/engineRelease';
import { ref, shallowReactive } from 'vue';
import { apiFetchText } from '../lib/apiFetch';
import { useCorpus } from '../corpus';
import { createLruMap, type LruMap } from '../lib/lruMap';
import type { GherkinEngine } from '@regelrecht/frontend-shared/gherkin';

/**
 * The `WasmEngine` methods the editor calls. A local structural type: the
 * generated declarations in public/wasm/pkg/ are a gitignored build artifact,
 * so they cannot be imported in code that must type-check without them.
 * Results the engine hands back as `any` are `unknown` here.
 */
export interface EditorEngine extends GherkinEngine {
  loadLaw(yaml: string): string;
  /**
   * Like `loadLaw`, but returns `{ law_id, warnings }` and throws
   * `{ error, diagnostics }` (lib/engineDiagnostics).
   */
  loadLawWithDiagnostics?(yaml: string): unknown;
  unloadLaw(lawId: string): boolean;
  listLaws(): string[];
  version(): string;
  clearDataSources(): void;
  executeWithTrace(
    lawId: string,
    outputName: string,
    parameters: Record<string, unknown>,
    calculationDate: string,
  ): unknown;
  resolveNote(lawId: string, selector: unknown, validFrom?: string | null): unknown;
  resolveNotes(lawId: string, annotationsYaml: string, validFrom?: string | null): unknown;
}

/** The wasm-bindgen JS glue module, as far as it is used here. */
interface WasmModule {
  default(moduleOrPath: string): Promise<unknown>;
  WasmEngine: new () => EditorEngine;
}

/** One engine: its instance, and the laws loaded into it. */
interface EngineSlot {
  instance: EditorEngine | null;
  init: Promise<EditorEngine> | null;
  loadedScopes: LruMap<string, string>;
  /**
   * Why a regelwerk the editor loaded is not in the engine: the engine refused
   * its YAML. Cleared once a load of it succeeds.
   */
  loadErrors: Map<string, string>;
}

// Per-law tracking of which traject scope a YAML was loaded under. The
// WASM engine itself only knows law id, so without this every scope
// would see whichever copy happened to be loaded first - switching
// trajects then runs scenarios against a stale dependency. Keyed by
// `lawId`, value is the `trajectRef || ''` the load used.
//
// LRU-capped. In practice `unloadAllLaws()` already clears the map on
// every traject switch, so the map only grows within one traject's
// session. The cap is a safety net for any future code path that
// loads a dependency without going through `unloadAllLaws` on scope
// change.
function createSlot(): EngineSlot {
  const slot: EngineSlot = {
    instance: null,
    init: null,
    loadedScopes: createLruMap<string, string>(50, {
      onEvict: (lawId) => {
        // Drop the WASM-side copy alongside the tracking entry - without
        // this the engine retains the law in memory even though our
        // scope-tracking forgot it, defeating the whole "safety net" of
        // the cap. `hasLaw` guards an unloadLaw call that the engine
        // would otherwise panic on if the law is already gone.
        if (slot.instance?.hasLaw(lawId)) slot.instance.unloadLaw(lawId);
      },
    }),
    loadErrors: shallowReactive(new Map<string, string>()),
  };
  return slot;
}

/** The engine of this image. */
const imageSlot = createSlot();
/** The engine releases in use, by tag. */
const releaseSlots = new Map<string, EngineSlot>();

function slotOf(release: string | null): EngineSlot {
  if (!release) return imageSlot;
  let slot = releaseSlots.get(release);
  if (!slot) releaseSlots.set(release, (slot = createSlot()));
  return slot;
}

const allSlots = (): EngineSlot[] => [imageSlot, ...releaseSlots.values()];

// `ready` and `initError` are about the engine of this image. A release that
// does not start rejects the call that asked for it.
const ready = ref(false);
const initError = ref<Error | null>(null);
/**
 * Goes up whenever the set of laws in the engine changes. A run that went
 * before a law arrived (the open regelwerk loads asynchronously) is out of
 * date then, so whoever shows runs re-runs on this.
 */
const lawsRevision = ref(0);

/** The engine of a release, whose loads all go through `asReleaseReads`. */
function releaseEngine(engine: EditorEngine, release: string): EditorEngine {
  const loadLaw = engine.loadLaw.bind(engine);
  const withDiagnostics = engine.loadLawWithDiagnostics?.bind(engine);
  engine.loadLaw = (text) => loadLaw(asReleaseReads(release, text));
  if (withDiagnostics) engine.loadLawWithDiagnostics = (text) => withDiagnostics(asReleaseReads(release, text));
  return engine;
}

async function initEngine(release: string | null = null): Promise<EditorEngine> {
  const slot = slotOf(release);
  if (slot.instance) return slot.instance;
  if (slot.init) return slot.init;

  slot.init = (async () => {
    try {
      // The WASM of this image lives in public/wasm/pkg/, that of a release in
      // public/wasm/<tag>/. Both are served as static assets.
      const base = `/wasm/${release || 'pkg'}`;
      // Use fetch + blob URL to load the JS glue, avoiding Vite's restriction
      // on importing files from /public in source code.
      const jsText = await apiFetchText(`${base}/regelrecht_engine.js`, {
        errorMessage: (status) => `Failed to fetch WASM JS glue: ${status}`,
      });
      const blob = new Blob([jsText], { type: 'application/javascript' });
      const blobUrl = URL.createObjectURL(blob);
      const wasm = (await import(/* @vite-ignore */ blobUrl)) as WasmModule;
      URL.revokeObjectURL(blobUrl);
      await wasm.default(`${base}/regelrecht_engine_bg.wasm`);
      slot.instance = release ? releaseEngine(new wasm.WasmEngine(), release) : new wasm.WasmEngine();
      if (slot === imageSlot) ready.value = true;
      return slot.instance;
    } catch (e) {
      // Everything on this path (fetch, import, WASM init) rejects with an Error.
      if (slot === imageSlot) initError.value = e as Error;
      // A release is fetched later, on demand: let the next call try again.
      else slot.init = null;
      throw e;
    }
  })();

  return slot.init;
}

/**
 * Fetch a law's YAML through the corpus reader and load it into the engine.
 * The read goes through the active traject (read-your-writes for in-progress
 * edits), and the scope recorded is the traject the versions came from.
 *
 * Loads **every** version of the law (not just today's-best) so the
 * engine's date-aware resolution can pick the one in force on a given
 * calculation date - the same contract the scenario dependency walker
 * uses. This keeps a single "load a law into the engine" semantic: any
 * caller (notes, gherkin steps) that brings a law into the shared engine
 * brings its full version set, so the `engine.hasLaw` skip guard never
 * leaves a law with only one (possibly future-dated) version loaded.
 *
 * If the law was previously loaded under a *different* scope, unload the
 * stale copy first (`unloadLaw` drops all of its versions) - otherwise
 * scenario runs after a traject switch would evaluate against the
 * previous scope's dependencies.
 */
async function loadDependency(lawId: string, release: string | null = null): Promise<void> {
  const engine = await initEngine(release);
  const { loadedScopes } = slotOf(release);
  const corpus = useCorpus();
  if (engine.hasLaw(lawId)) {
    if (loadedScopes.get(lawId) === (corpus.trajectRef ?? '')) return;
    engine.unloadLaw(lawId);
  }

  const { trajectRef, yamls } = await corpus.versions(lawId);
  // A switch of traject meanwhile emptied the engines for the next one.
  if (trajectRef !== corpus.trajectRef) return;
  // Only record the scope once a body actually loaded, so an empty result
  // (unknown law) - or one whose every version was unloadable - stays
  // retryable rather than masking the law as "loaded under this scope".
  // The scope is the traject the versions came from, not the one active now.
  if (loadLawVersions(engine, yamls, lawId, false)) {
    loadedScopes.set(lawId, trajectRef ?? '');
    lawsRevision.value++;
  }
}

/**
 * Per engine and law: the versions it was given by their first day, with why
 * the engine refused one, or null.
 */
const versionsGiven = new WeakMap<object, Map<string, Map<string, string | null>>>();

function givenOf(engine: object, lawId: string): Map<string, string | null> {
  const laws = versionsGiven.get(engine) ?? new Map<string, Map<string, string | null>>();
  versionsGiven.set(engine, laws);
  const versions = laws.get(lawId) ?? new Map<string, string | null>();
  laws.set(lawId, versions);
  return versions;
}

/** Whether the engine has the law with every version it was given; if not, a new load may do better. */
export function holdsLaw(engine: Pick<EditorEngine, 'hasLaw'>, lawId: string): boolean {
  return engine.hasLaw(lawId) && ![...givenOf(engine, lawId).values()].some(Boolean);
}

/**
 * The version that `trace` should have used on `date` and that the engine
 * refused, so that an older one ran, with the engine's reason. The trace names
 * every regelwerk of the run.
 */
export function replacedVersion(engine: Pick<EditorEngine, 'hasLaw'>, date: string, trace: string) {
  const named = new Set(trace.match(/[\w-]+/g));
  for (const [lawId, versions] of versionsGiven.get(engine) ?? []) {
    if (!named.has(lawId) || !engine.hasLaw(lawId)) continue;
    const [newest, ...older] = [...versions].filter(([from]) => from <= date).sort(([a], [b]) => (a < b ? 1 : -1));
    if (newest?.[1] && older.some(([, reason]) => !reason)) return { lawId, validFrom: newest[0], reason: newest[1] };
  }
  return null;
}

/**
 * Load a law's full version set into the engine, **isolating each version**.
 *
 * A single unloadable version must not prevent the engine from loading the
 * law's other, executable versions: a federated corpus routinely carries
 * versions the WASM engine can't parse (an older-schema or text-only
 * *harvested* version alongside a small executable one). Without isolation,
 * `engine.loadLaw` throwing on one version would abort the whole law and the
 * resolver would report "Law not found" even though a usable version existed.
 * The engine's date-aware `select_in` then picks the in-force version among
 * whatever loaded. A refused version with only text goes in without its text, so
 * no older version takes its place; `replacedVersion` finds the others.
 *
 * @param {object} engine - WasmEngine instance
 * @param {string[]} yamls - version YAMLs (any/empty tolerated)
 * @param {string} lawId - for diagnostics
 * @param {boolean} [placeholders] - false for notes, which need the text
 * @returns {boolean} true if at least one version loaded
 */
export function loadLawVersions(
  // Only `loadLaw` is called, and its return value is not used.
  engine: { loadLaw(yaml: string): unknown },
  yamls: unknown,
  lawId: string,
  placeholders = true,
): boolean {
  let anyLoaded = false;
  const given = givenOf(engine, lawId);
  given.clear();
  for (const versionYaml of (Array.isArray(yamls) ? yamls : []) as string[]) {
    try {
      engine.loadLaw(versionYaml);
      anyLoaded = true;
      given.set(validFromOf(versionYaml), null);
    } catch (e) {
      given.set(validFromOf(versionYaml), rawErrorText(e));
      const placeholder = placeholders ? withoutText(lawId, versionYaml) : null;
      try {
        if (placeholder) {
          engine.loadLaw(placeholder);
          given.set(validFromOf(versionYaml), null);
          continue;
        }
      } catch {
        // The reason of the file itself stands.
      }
      // A plain first argument: a law id is user-controlled text and must never
      // act as a console format string.
      console.warn('Skipped an unloadable version of a law:', lawId, e);
    }
  }
  return anyLoaded;
}

/**
 * Load a law YAML string into the engine and remember which scope it
 * came from. Callers that pass a raw YAML body (i.e. an edited law
 * being saved through the editor) should pass the scope they fetched
 * it under so a later `loadDependency` call doesn't think a copy from
 * another scope is still valid.
 *
 * Re-loads (same `lawId`) unload the previous copy first so the
 * engine sees the new YAML - `engine.loadLaw` on a known id is a no-op
 * in the WASM binding.
 *
 * Resolves to what the engine warns about in the regelwerk without refusing
 * it, such as an output that ends in a division with no rounding. They come
 * from the load itself, so the regelwerk is checked once. None from an
 * engine without the call (a test stub).
 */
async function loadLawYaml(
  yaml: string,
  lawId: string | null = null,
  trajectRef: string | null = null,
  /**
   * The regelwerk's other versions, as saved. They go in first, so a scenario
   * on another date finds the version in force then; `yaml` goes in last and
   * replaces the version with its own valid_from.
   */
  otherVersions: readonly string[] = [],
  release: string | null = null,
): Promise<EngineDiagnostic[]> {
  const engine = await initEngine(release);
  const { loadedScopes, loadErrors } = slotOf(release);
  // From every engine: another one may hold a copy from before this edit.
  if (lawId) unloadLaw(lawId);
  if (lawId) loadLawVersions(engine, otherVersions, lawId);
  try {
    // The regelwerk on screen: ask for the problems apart, so the editor can
    // point at them. An engine without the call (a test stub) loads as before.
    let warnings: EngineDiagnostic[] = [];
    if (engine.loadLawWithDiagnostics) warnings = warningsOf(engine.loadLawWithDiagnostics(yaml));
    else engine.loadLaw(yaml);
    if (lawId) {
      loadedScopes.set(lawId, trajectRef || '');
      loadErrors.delete(lawId);
      givenOf(engine, lawId).set(validFromOf(yaml), null);
    }
    return warnings;
  } catch (e) {
    if (lawId) {
      // Without the edited version, a scenario on its dates would run on an
      // older one and look right. Take the regelwerk out, and say why.
      if (engine.hasLaw(lawId)) engine.unloadLaw(lawId);
      loadErrors.set(lawId, rawErrorText(e));
    }
    throw e;
  } finally {
    lawsRevision.value++;
  }
}

/** The warnings in what `loadLawWithDiagnostics` returned; none when it gave no list. */
export function warningsOf(loaded: unknown): EngineDiagnostic[] {
  return diagnosticsOf({ diagnostics: (loaded as { warnings?: unknown } | null)?.warnings });
}

/**
 * Unload a law from every engine and forget its scope. Used when a
 * traject switch needs to flush a known dependency so the next
 * resolver call re-fetches from the new scope.
 */
function unloadLaw(lawId: string): void {
  for (const { instance, loadedScopes } of allSlots()) {
    if (!instance) continue;
    if (instance.hasLaw(lawId)) instance.unloadLaw(lawId);
    loadedScopes.delete(lawId);
    lawsRevision.value++;
  }
}

/**
 * Unload every law from every engine, also the ones a scenario's dependencies
 * put there without a scope. Cheaper than rebuilding the engines on every
 * traject switch in the editor, and good enough because the dependency walker
 * re-loads on demand.
 */
function unloadAllLaws(): void {
  for (const { instance, loadedScopes, loadErrors } of allSlots()) {
    if (instance) {
      for (const lawId of instance.listLaws()) instance.unloadLaw(lawId);
      lawsRevision.value++;
    }
    loadedScopes.clear();
    loadErrors.clear();
  }
}

export function useEngine() {
  return {
    /** Ref<boolean> - true when the engine of this image is ready */
    ready,
    /** Ref<Error|null> - set if init of the engine of this image failed */
    initError,
    /** Ref<number> - goes up whenever the engine's set of laws changes */
    lawsRevision,
    /** Why the engine refused a regelwerk the editor loaded; null when it did not. */
    lawLoadError: (lawId: string, release: string | null = null): string | null =>
      slotOf(release).loadErrors.get(lawId) ?? null,
    /** Initialize and return the engine instance */
    initEngine,
    /** Load a dependent law by ID via the API */
    loadDependency,
    /** Load raw YAML into the engine */
    loadLawYaml,
    /** The engine's warnings on raw YAML; loads nothing */
    /** Unload a single law from every engine */
    unloadLaw,
    /** Unload every law from every engine - used on traject switch to flush stale deps */
    unloadAllLaws,
    /** Get the engine instance (must be initialized first) */
    getEngine: (release: string | null = null): EditorEngine | null => slotOf(release).instance,
  };
}
