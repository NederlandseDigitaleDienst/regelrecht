import { afterEach, describe, it, expect, vi } from 'vitest';

// Mock the API layer so `initEngine` never does a real network/WASM load.
// `apiFetchText` rejects with a sentinel: the test asserts that sentinel
// surfaces, which only happens if `apiFetchText` is actually imported and
// called. A regression that dropped the import (it's used only on the WASM-
// init path, which the dependency-loader tests mock past) would instead make
// `initEngine` throw `ReferenceError: apiFetchText is not defined` - caught here.
vi.mock('../lib/apiFetch', () => ({
  apiFetchText: vi.fn().mockRejectedValue(new Error('SENTINEL_GLUE_FETCH')),
  apiFetchJson: vi.fn().mockResolvedValue([]),
}));

import { apiFetchText } from '../lib/apiFetch';
import { useEngine, warningsOf } from './useEngine';

describe('useEngine.initEngine', () => {
  it('uses apiFetchText to fetch the WASM glue (regression: import must exist)', async () => {
    const { initEngine, initError } = useEngine();
    await expect(initEngine()).rejects.toThrow('SENTINEL_GLUE_FETCH');
    // It reached the glue fetch and failed there - not a ReferenceError from a
    // missing import.
    expect(initError.value).toBeInstanceOf(Error);
    expect(initError.value?.message).toBe('SENTINEL_GLUE_FETCH');
  });
});

describe('an engine release', () => {
  const RELEASE = 'engine-v0.3.0';

  // A stand-in for the wasm-bindgen glue: every import of it is a module of its
  // own, with an engine that keeps the ids it loaded.
  const glue = `
    export default async (url) => { globalThis.wasmUrls.push(url); };
    export class WasmEngine {
      laws = new Set();
      loadLaw(yaml) { if (yaml === 'broken') throw new Error('refused'); this.laws.add(yaml); return yaml; }
      listLaws() { return [...this.laws]; }
      hasLaw(id) { return this.laws.has(id); }
      unloadLaw(id) { return this.laws.delete(id); }
    }`;
  const wasmUrls: string[] = [];

  async function freshEngine() {
    vi.resetModules();
    wasmUrls.length = 0;
    vi.stubGlobal('wasmUrls', wasmUrls);
    vi.mocked(apiFetchText).mockImplementation(async (url) => `${glue}\n// ${url}`);
    // Node cannot import a blob: URL; a data: URL is the same module.
    vi.spyOn(URL, 'createObjectURL').mockReturnValue('');
    vi.stubGlobal('Blob', class {
      constructor([text]: string[]) {
        vi.mocked(URL.createObjectURL).mockReturnValue(`data:text/javascript,${encodeURIComponent(text ?? '')}`);
      }
    });
    return (await import('./useEngine')).useEngine();
  }

  afterEach(() => {
    vi.unstubAllGlobals();
    vi.restoreAllMocks();
  });

  it('is fetched on first use, and once', async () => {
    const { initEngine } = await freshEngine();
    const main = await initEngine();
    expect(wasmUrls).toEqual(['/wasm/pkg/regelrecht_engine_bg.wasm']);

    const [release, again] = await Promise.all([initEngine(RELEASE), initEngine(RELEASE)]);
    expect(release).toBe(again);
    expect(release).not.toBe(main);
    expect(wasmUrls.slice(1)).toEqual([`/wasm/${RELEASE}/regelrecht_engine_bg.wasm`]);
  });

  it('shares no laws with the engine of the image, and unloadAllLaws empties both', async () => {
    const { getEngine, loadLawYaml, unloadAllLaws } = await freshEngine();
    await loadLawYaml('wet_a', 'wet_a');
    await loadLawYaml('wet_b', 'wet_b', null, [], RELEASE);
    const has = (id: string) => [getEngine()?.hasLaw(id), getEngine(RELEASE)?.hasLaw(id)];
    expect(has('wet_a')).toEqual([true, false]);
    expect(has('wet_b')).toEqual([false, true]);
    // A dependency of a scenario goes into the engine without a scope.
    getEngine(RELEASE)?.loadLaw('wet_c');

    unloadAllLaws();
    expect([...has('wet_a'), ...has('wet_b'), ...has('wet_c')]).toEqual(Array(6).fill(false));
  });

  it('loads a file with only text on a version it does not know', async () => {
    const { initEngine } = await freshEngine();
    const schema = (version: string) => `$schema: https://example.test/schema/${version}/schema.json`;
    const engine = await initEngine(RELEASE);
    engine.loadLaw(schema('v0.10.0'));
    expect(engine.listLaws()).toEqual([schema('v0.8.25')]);
  });

  it('keeps its own reason for refusing a regelwerk', async () => {
    const { lawLoadError, loadLawYaml, unloadAllLaws } = await freshEngine();
    await expect(loadLawYaml('broken', 'wet_a', null, [], RELEASE)).rejects.toThrow('refused');
    await loadLawYaml('wet_a', 'wet_a');
    expect(lawLoadError('wet_a')).toBeNull();
    expect(lawLoadError('wet_a', RELEASE)).toContain('refused');
    unloadAllLaws();
    expect(lawLoadError('wet_a', RELEASE)).toBeNull();
  });

  it('that does not start leaves the engine of the image alone, and can be tried again', async () => {
    const { initEngine, initError, ready } = await freshEngine();
    await initEngine();
    vi.mocked(apiFetchText).mockRejectedValueOnce(new Error('no such release'));
    await expect(initEngine(RELEASE)).rejects.toThrow('no such release');
    expect(ready.value).toBe(true);
    expect(initError.value).toBeNull();
    await expect(initEngine(RELEASE)).resolves.toBeDefined();
  });
});

describe('warningsOf', () => {
  const warning = {
    severity: 'warning', kind: 'type_check', law_id: 'wet_a', article: '2',
    place: { kind: 'output', name: 'hoogte' }, position: null, rule: 'P2', message: 'the engine says',
  };

  it('takes the warnings out of what a load returned', () => {
    expect(warningsOf({ law_id: 'wet_a', warnings: [warning] })).toEqual([warning]);
    expect(warningsOf({ law_id: 'wet_a', warnings: [] })).toEqual([]);
  });

  it('has none for an engine that returns only the id of the regelwerk', () => {
    expect(warningsOf('wet_a')).toEqual([]);
    expect(warningsOf(null)).toEqual([]);
    expect(warningsOf(undefined)).toEqual([]);
  });
});
