import { describe, it, expect, vi, type Mock } from 'vitest';
import { holdsLaw, loadLawVersions } from '../composables/useEngine';
import { runScenario, runStatus, type RunEngine } from './run';
import type { EngineInputs } from './inputs';
import type { FormAssertion } from '../gherkin/formMapper';

// Each engine call as a mock, so a test can read and steer it.
type MockEngine = { [K in keyof RunEngine]: Mock<RunEngine[K]> };

function engine(execute: RunEngine['executeWithTrace']): MockEngine {
  return {
    hasLaw: vi.fn<RunEngine['hasLaw']>(() => true),
    clearDataSources: vi.fn<RunEngine['clearDataSources']>(),
    registerDataSource: vi.fn<RunEngine['registerDataSource']>(),
    registerDataSourceForLaw: vi.fn<RunEngine['registerDataSourceForLaw']>(),
    executeWithTrace: vi.fn<RunEngine['executeWithTrace']>(execute),
  };
}

const INPUTS: EngineInputs = {
  lawId: 'wet_a',
  outputName: 'heeft_recht',
  calculationDate: '2025-01-01',
  parameters: { inkomen: 1 },
  dataSources: [
    { sourceName: 'globaal', keyField: 'bsn', records: [{ bsn: 1 }] },
    { sourceName: 'per_wet', keyField: 'bsn', lawId: 'wet_b', records: [{ bsn: 2 }] },
  ],
};

const EXPECTS_TRUE: FormAssertion[] = [{ assertionType: 'boolean', outputName: 'heeft_recht', value: true }];

describe('runScenario', () => {
  it('registers the sources, global and per regelwerk, and executes the scenario', () => {
    const e = engine(() => ({ outputs: { heeft_recht: true }, trace_text: 'trace' }));
    const run = runScenario(e, INPUTS, EXPECTS_TRUE);
    expect(e.clearDataSources).toHaveBeenCalled();
    expect(e.registerDataSource).toHaveBeenCalledWith('globaal', 'bsn', [{ bsn: 1 }]);
    expect(e.registerDataSourceForLaw).toHaveBeenCalledWith('wet_b', 'per_wet', 'bsn', [{ bsn: 2 }]);
    expect(e.executeWithTrace).toHaveBeenCalledWith('wet_a', 'heeft_recht', { inkomen: 1 }, '2025-01-01');
    expect(run.traceText).toBe('trace');
    expect(run.error).toBeNull();
    expect(runStatus(run)).toBe('passed');
  });

  it('reports an engine error with its partial trace instead of throwing', () => {
    const e = engine(() => {
      throw { error: 'Law not found', trace_text: 'partial' };
    });
    const run = runScenario(e, INPUTS, EXPECTS_TRUE);
    expect(run.error).toBe('Law not found');
    expect(run.traceText).toBe('partial');
    expect(runStatus(run)).toBe('failed');
  });

  it('keeps the parts the engine gave of an error', () => {
    const diagnostics = [{ severity: 'error', kind: 'marking', law_id: 'wet_voorbeeld', article: '5', place: null, position: null, rule: null, message: 'm' }];
    const e = engine(() => {
      throw { error: 'Untranslatable construct', diagnostics, trace_text: 'partial' };
    });
    expect(runScenario(e, INPUTS, []).diagnostics).toEqual(diagnostics);
  });

  it('reads any thrown value as an error message', () => {
    expect(runScenario(engine(() => { throw 'kapot'; }), INPUTS, []).error).toBe('kapot');
    expect(runScenario(engine(() => { throw new Error('stuk'); }), INPUTS, []).error).toBe('stuk');
    expect(runScenario(engine(() => { throw null; }), INPUTS, []).error).toBe('null');
  });

  it('does not run a scenario that names no output', () => {
    const e = engine(() => ({}));
    const run = runScenario(e, { ...INPUTS, outputName: null }, []);
    expect(e.executeWithTrace).not.toHaveBeenCalled();
    expect(run.error).toBeTruthy();
  });
});

describe('a run before its regelwerk is in the engine', () => {
  it('waits instead of failing, and has no status', () => {
    const e = engine(() => ({ outputs: {} }));
    e.hasLaw.mockReturnValue(false);
    const run = runScenario(e, INPUTS, EXPECTS_TRUE);
    expect(e.executeWithTrace).not.toHaveBeenCalled();
    expect(run.pending).toBe(true);
    expect(run.error).toBeNull();
    expect(runStatus(run)).toBeNull();
  });

  it('fails, with the reason, once it is known the regelwerk will not arrive', () => {
    const e = engine(() => ({ outputs: {} }));
    e.hasLaw.mockReturnValue(false);
    const run = runScenario(e, INPUTS, EXPECTS_TRUE, 'invalid YAML');
    expect(e.executeWithTrace).not.toHaveBeenCalled();
    expect(run.pending).toBeFalsy();
    expect(run.error).toBe("Regelwerk 'wet_a' is niet geladen: invalid YAML");
    expect(runStatus(run)).toBe('failed');
  });

  it('fails with the reason even when a saved version is back in the engine', () => {
    const e = engine(() => ({ outputs: { heeft_recht: true } }));
    const run = runScenario(e, INPUTS, EXPECTS_TRUE, 'invalid YAML');
    expect(e.executeWithTrace).not.toHaveBeenCalled();
    expect(run.error).toBe("Regelwerk 'wet_a' is niet geladen: invalid YAML");
  });
});

describe('a refused version of a regelwerk', () => {
  const version = (from: string, rest = '  - machine_readable: {}') => `$id: wet_b\nvalid_from: '${from}'\narticles:\n${rest}\n`;
  const TOO_LARGE = version('2025-01-01', '  - machine_readable: {}\n    text: TE GROOT');

  /** An engine that used wet_b and was given its `versions`, of which it refuses a text TE GROOT. */
  function engineWith(versions: string[], trace = 'Reference: wet_b#x') {
    const loadLaw = vi.fn((text: string) => {
      if (text.includes('TE GROOT')) throw new Error('te groot');
    });
    const e = { ...engine(() => ({ outputs: { heeft_recht: true }, trace_text: trace })), loadLaw };
    loadLawVersions(e, versions, 'wet_b');
    return e;
  }
  const errorOn = (e: MockEngine, calculationDate: string) => runScenario(e, { ...INPUTS, calculationDate }, EXPECTS_TRUE).error;

  it('fails the run that an older version took over, with the version and the reason', () => {
    const e = engineWith([version('2026-01-01'), TOO_LARGE, version('2024-01-01')]);
    expect(errorOn(e, '2024-06-01')).toBeNull();
    expect(errorOn(e, '2025-06-01')).toBe("Regelwerk 'wet_b' is niet geladen in de versie van 2025-01-01: te groot");
    expect(errorOn(e, '2026-06-01')).toBeNull();
    // Not every version is in, so the next load offers them again.
    expect(holdsLaw(e, 'wet_b')).toBe(false);
  });

  it('leaves a run alone that does not use the regelwerk', () => {
    const e = engineWith([TOO_LARGE, version('2024-01-01')], 'Reference: wet_b_bis#x');
    expect(errorOn(e, '2025-06-01')).toBeNull();
  });

  it('keeps the place of a version with only text, without that text', () => {
    const e = engineWith([version('2025-01-01', '  - text: TE GROOT').replace('articles', "valid_to: '2025-12-31'\narticles"), version('2024-01-01')]);
    expect(e.loadLaw.mock.calls[1]?.[0]).toMatch(/valid_from: '2025-01-01'\nvalid_to: '2025-12-31'\n[^]*articles: \[\]/);
    expect(errorOn(e, '2025-06-01')).toBeNull();
    expect(holdsLaw(e, 'wet_b')).toBe(true);
  });
});

describe('runStatus', () => {
  it('fails a run whose output differs from the expectation', () => {
    const run = runScenario(engine(() => ({ outputs: { heeft_recht: false } })), INPUTS, EXPECTS_TRUE);
    expect(runStatus(run)).toBe('failed');
  });

  it('says so when the scenario expects nothing', () => {
    const run = runScenario(engine(() => ({ outputs: { heeft_recht: false } })), INPUTS, []);
    expect(runStatus(run)).toBe('no-expectations');
  });

  it('is null before a run', () => {
    expect(runStatus(null)).toBeNull();
  });
});
