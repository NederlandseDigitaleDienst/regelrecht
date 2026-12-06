import { beforeEach, describe, expect, it, vi } from 'vitest';

// Three runtimes under test control: each call returns a promise the test settles.
type Key = 'regelrecht' | 'catala' | 'openfisca';
type Call = { resolve: (v: unknown) => void; reject: (e: unknown) => void };
const calls: Record<Key, Call[]> = { regelrecht: [], catala: [], openfisca: [] };
const runner = (key: Key) => () =>
  new Promise((resolve, reject) => {
    calls[key].push({ resolve, reject });
  });
// The nth call to a runtime; a missing one fails the test with a readable message.
function call(key: Key, n: number): Call {
  const found = calls[key][n];
  if (!found) throw new Error(`${key} was not started ${n + 1} time(s)`);
  return found;
}

vi.mock('../../../docs/src/comparison/layer-runners', () => ({
  KEYS: ['regelrecht', 'catala', 'openfisca'],
  RUNNERS: { regelrecht: runner('regelrecht'), catala: runner('catala'), openfisca: runner('openfisca') },
}));
vi.mock('../../../docs/src/comparison/layer-sources', () => ({ LAYER_RUN: {} }));
vi.mock('../../../docs/src/comparison/runtimes', () => ({ message: (e: unknown) => String(e) }));

const flush = () => new Promise((r) => setTimeout(r, 0));

describe('the run behind the comparison slides', () => {
  beforeEach(() => {
    vi.resetModules();
    for (const key of Object.keys(calls) as Key[]) calls[key] = [];
  });

  it('starts each runtime once, however often the slides ask', async () => {
    const { useComparisonRun } = await import('./useComparisonRun');
    const run = useComparisonRun();
    run.load();
    run.load();
    run.reveal('open');
    expect(calls.regelrecht).toHaveLength(1);
    expect(calls.catala).toHaveLength(1);
    expect(calls.openfisca).toHaveLength(1);
  });

  it('retries only the runtime that failed, not one that is still loading', async () => {
    const { useComparisonRun } = await import('./useComparisonRun');
    const run = useComparisonRun();
    run.load();
    call('regelrecht', 0).resolve([{ zorgtoeslag: { amount: 1 } }]);
    call('catala', 0).reject('no interpreter');
    // openfisca is still loading
    await flush();
    expect(run.outcomes.catala).toEqual({ failed: 'no interpreter' });

    run.reveal('open');
    expect(calls.catala).toHaveLength(2);
    expect(calls.openfisca).toHaveLength(1);
    expect(calls.regelrecht).toHaveLength(1);
    expect(run.outcomes.regelrecht).toEqual({ steps: [{ zorgtoeslag: { amount: 1 } }] });

    call('catala', 1).resolve([]);
    await flush();
    expect(run.outcomes.catala).toEqual({ steps: [] });
  });
});
