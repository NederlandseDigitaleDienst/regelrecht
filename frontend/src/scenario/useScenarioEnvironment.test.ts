import { beforeEach, describe, expect, it, vi } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import { computed, defineComponent, ref } from 'vue';
import { installTestCorpus } from '../test-utils/corpusSetup';
import { stubFetch } from '../test-utils/fetchStubs';
import type { EditorEngine } from '../composables/useEngine';

const RELEASE = 'engine-v0.3.0';
const TRAJECT = 'tr-12345678';
const OTHER = 'ander-12345678';

/** An engine that keeps the ids it loaded and refuses what `refuses` matches. */
function fakeEngine(refuses: RegExp) {
  const laws = new Set<string>();
  return {
    laws,
    hasLaw: (id: string) => laws.has(id),
    loadLaw: (text: string) => {
      if (refuses.test(text)) throw new Error('unsupported schema version');
      laws.add(/\$id: (\S+)/.exec(text)![1]!);
    },
  };
}
let engines: Record<string, ReturnType<typeof fakeEngine>>;
let failing: string | undefined;

vi.mock('../composables/useEngine', async (original) => ({
  ...(await original<typeof import('../composables/useEngine')>()),
  useEngine: () => ({
    lawLoadError: () => null,
    getEngine: () => ({ version: () => 'fake' }),
    initEngine: async (release: string | null) => {
      if (release === failing) throw new Error('engine not reachable');
    },
  }),
}));

const rulework = (id: string, version: string, needs?: string) => `$schema: https://example.test/schema/${version}/schema.json
$id: ${id}
articles:
  - number: '1'
    machine_readable:
      execution:
        input: ${needs ? `[{ name: x, source: { regulation: ${needs}, output: x } }]` : '[]'}
`;

/** Runs the environment of `wet_open` as the editor does, on the active engine. */
async function run(
  open: string,
  laws: Record<string, string | string[]>,
  implementors: string[] = [],
  openFiles = [open],
  scanned?: (trajectRef: { value: string | null }) => void,
) {
  const { transport, trajectRef } = installTestCorpus({ [TRAJECT]: { laws, implementors: { wet_open: implementors } }, [OTHER]: { laws } }, TRAJECT);
  const scan = transport.implementors;
  transport.implementors = async (...args) => {
    const ids = await scan(...args);
    scanned?.(trajectRef);
    return ids;
  };
  const fetchSpy = vi.fn();
  stubFetch(fetchSpy);
  const { useEngineSet } = await import('../composables/useEngineSet');
  const { useScenarioEnvironment } = await import('./useScenarioEnvironment');
  const set = useEngineSet();
  await set.describePart(TRAJECT, 'wet_open', 'open', openFiles);
  let environment!: ReturnType<typeof useScenarioEnvironment>;
  mount(defineComponent({
    setup() {
      environment = useScenarioEnvironment({
        engine: computed(() => engines[set.activeRelease.value ?? 'image'] as unknown as EditorEngine),
        ready: ref(true),
        lawYaml: ref(open),
        articles: ref([]),
        scenarioLaws: ref([]),
      });
      return () => null;
    },
  }));
  for (let i = 0; i < 6; i++) {
    await flushPromises();
    await vi.advanceTimersByTimeAsync(50);
  }
  return { set, environment, transport, fetchSpy };
}

beforeEach(() => {
  vi.resetModules();
  vi.useFakeTimers();
  failing = undefined;
  engines = { image: fakeEngine(/never/), [RELEASE]: fakeEngine(/v0\.10\.0/) };
});

describe('useScenarioEnvironment', () => {
  it('runs a set of older regelwerken on the release', async () => {
    const { set, environment } = await run(rulework('wet_open', 'v0.8.25', 'wet_b'), { wet_b: rulework('wet_b', 'v0.5.0') });
    expect(set.activeRelease.value).toBe(RELEASE);
    expect(environment.ready.value).toBe(true);
    expect(engines[RELEASE]!.laws).toContain('wet_b');
    expect(engines.image!.laws.size).toBe(0);
  });

  it('keeps a mix on the engine of the image, and requests no harvest', async () => {
    const { set, environment, fetchSpy } = await run(rulework('wet_open', 'v0.8.25', 'wet_b'), { wet_b: rulework('wet_b', 'v0.10.0') });
    expect(set.activeRelease.value).toBeNull();
    expect(set.runningIn(TRAJECT)).toEqual({ versions: ['v0.8.25', 'v0.10.0'], engine: 'fake', release: null });
    expect(set.runningIn(OTHER)).toBeNull();
    expect(environment.ready.value).toBe(true);
    expect(engines.image!.laws).toContain('wet_b');
    expect(fetchSpy).not.toHaveBeenCalled();
  });

  it('starts again on the other engine when an implementor arrives later', async () => {
    const { set, environment } = await run(
      rulework('wet_open', 'v0.8.25', 'wet_b'),
      { wet_b: rulework('wet_b', 'v0.5.0'), regeling_c: rulework('regeling_c', 'v0.10.0') },
      ['regeling_c'],
    );
    expect(set.activeRelease.value).toBeNull();
    expect(environment.ready.value).toBe(true);
    expect([...engines.image!.laws].sort()).toEqual(['regeling_c', 'wet_b']);
  });

  it('loads no implementor once another traject is active', async () => {
    const laws = { wet_b: rulework('wet_b', 'v0.10.0'), regeling_c: rulework('regeling_c', 'v0.10.0') };
    const open = rulework('wet_open', 'v0.10.0', 'wet_b');
    await run(open, laws, ['regeling_c'], [open], (trajectRef) => { trajectRef.value = OTHER; });
    expect([...engines.image!.laws]).toEqual(['wet_b']);
  });

  it('gives the reason on the dates of a refused version that an older one would replace', async () => {
    engines.image = fakeEngine(/TE GROOT/);
    const version = (from: string, extra = '') => `${rulework('wet_b', 'v0.10.0')}valid_from: '${from}'\n${extra}`;
    const onlyText = "$id: wet_c\nvalid_from: '2026-01-01'\narticles:\n  - text: TE GROOT\n";
    const { environment } = await run(rulework('wet_open', 'v0.10.0', 'wet_b'), {
      wet_b: [version('2024-01-01'), version('2025-01-01', '# TE GROOT'), version('2026-01-01')],
    });
    expect(environment.loadErrorFor('wet_open', '2024-06-01')).toBeNull();
    expect(environment.loadErrorFor('wet_open', '2025-06-01')).toBe(
      "Regelwerk 'wet_b' is niet geladen in de versie van 2025-01-01: unsupported schema version",
    );
    expect(environment.loadErrorFor('wet_open', '2026-06-01')).toBeNull();

    // Only text: it goes in without that text, so nothing older replaces it.
    const { loadLawVersions, refusedVersionOn } = await import('../composables/useEngine');
    const loaded = vi.spyOn(engines.image, 'loadLaw');
    loadLawVersions(engines.image, [rulework('wet_c', 'v0.10.0'), onlyText], 'wet_c');
    expect(loaded.mock.lastCall?.[0]).toMatch(/valid_from: '2026-01-01'\n[^]*articles: \[\]/);
    expect(refusedVersionOn(engines.image, 'wet_c', '2026-06-01')).toBeNull();
  });

  it('says so when the set can run without the release that did not start', async () => {
    failing = RELEASE;
    const { useEngineSet } = await import('../composables/useEngineSet');
    const { activeRelease, describePart, recovered } = useEngineSet();
    await expect(describePart(TRAJECT, 'wet_open', 'open', [rulework('wet_open', 'v0.5.0')])).rejects.toThrow('engine not reachable');
    expect(recovered.value).toBe(0);
    await describePart(TRAJECT, 'wet_open', 'dependencies', [rulework('wet_b', 'v0.10.0')]);
    expect(activeRelease.value).toBeNull();
    expect(recovered.value).toBe(1);
  });

  it('runs nothing when the release does not start', async () => {
    failing = RELEASE;
    // Only the dependency makes the set need the release.
    const { environment } = await run(rulework('wet_open', 'v0.8.25', 'wet_b'), { wet_b: rulework('wet_b', 'v0.5.0') }, [], []);
    expect(environment.error.value).toBe('engine not reachable');
    expect(environment.ready.value).toBe(false);
  });
});
