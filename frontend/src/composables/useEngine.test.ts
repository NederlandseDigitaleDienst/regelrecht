import { describe, it, expect, vi } from 'vitest';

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
