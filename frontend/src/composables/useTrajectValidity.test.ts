import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { effectScope, nextTick, ref, type EffectScope } from 'vue';
import { flushPromises } from '@vue/test-utils';
import { CHECKS_AT_ONCE, useTrajectValidity } from './useTrajectValidity';
import type { LawValidity } from './lawValidity';
import type { CorpusReader } from '../corpus';
import { apiFetchJson } from '../lib/apiFetch';

vi.mock('../lib/apiFetch', () => ({ apiFetchJson: vi.fn() }));
const fetchJson = vi.mocked(apiFetchJson);

const ENDED: LawValidity = { status: 'ended', last_day: '2025-12-31' };
const KEY = 'regelrecht-law-validity:traject-1234abcd';

const law = vi.fn(async (lawId: string) => ({ law: { $id: lawId, bwb_id: 'BWBR0000001' }, rawYaml: '' }));
const corpus = { law } as unknown as Pick<CorpusReader, 'law'>;

const scopes: EffectScope[] = [];
beforeEach(() => {
  localStorage.clear();
  law.mockClear();
  fetchJson.mockReset().mockResolvedValue(ENDED);
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(new Date('2026-12-22T12:00:00'));
});
afterEach(() => {
  scopes.splice(0).forEach((scope) => scope.stop());
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function setup(ids: string[] = ['wet_a']) {
  const trajectRef = ref<string | null>('traject-1234abcd');
  const shown = ref(ids);
  const scope = effectScope();
  scopes.push(scope);
  const validity = scope.run(() => useTrajectValidity(trajectRef, shown, corpus))!;
  return { trajectRef, shown, ...validity };
}

const remember = (lawId: string, day: string) =>
  localStorage.setItem(KEY, JSON.stringify({ [lawId]: { validity: ENDED, day } }));

describe('useTrajectValidity', () => {
  it('checks the regelwerken that are shown, and remembers the answers', async () => {
    const { answers, shown } = setup(['wet_a']);
    await flushPromises();
    expect(answers.value).toEqual({ wet_a: ENDED });
    expect(JSON.parse(localStorage.getItem(KEY)!)).toEqual({ wet_a: { validity: ENDED, day: '2026-12-22' } });

    shown.value = ['wet_a', 'wet_b'];
    await flushPromises();
    expect(law.mock.calls.map(([id]) => id)).toEqual(['wet_a', 'wet_b']);
  });

  it(`checks at most ${CHECKS_AT_ONCE} at a time`, async () => {
    const waiting: ((validity: LawValidity) => void)[] = [];
    fetchJson.mockImplementation(() => new Promise((resolve) => waiting.push(resolve as never)));
    setup(['wet_a', 'wet_b', 'wet_c', 'wet_d', 'wet_e']);
    await flushPromises();
    expect(law).toHaveBeenCalledTimes(CHECKS_AT_ONCE);

    waiting.shift()!(ENDED);
    await flushPromises();
    expect(law).toHaveBeenCalledTimes(CHECKS_AT_ONCE + 1);
  });

  it.each([
    ['2026-12-16', 0],
    ['2026-12-15', 1],
  ])('counts an answer of %s for a week', async (day, checks) => {
    remember('wet_a', day);
    setup();
    await flushPromises();
    expect(law).toHaveBeenCalledTimes(checks);
  });

  it('does not remember that it could not tell', async () => {
    fetchJson.mockRejectedValue(new Error('502'));
    const { answers } = setup();
    await flushPromises();
    expect(answers.value).toEqual({});
    expect(localStorage.getItem(KEY)).toBeNull();
  });

  it('asks again about the regelwerk that is opened', async () => {
    remember('wet_a', '2026-12-22');
    const { answers, check } = setup();
    await check('wet_a', async () => ({ status: 'in_force' }));
    expect(answers.value).toEqual({ wet_a: { status: 'in_force' } });
  });

  it('drops the answer of a regelwerk that is removed or added', async () => {
    remember('wet_a', '2026-12-22');
    const { answers, shown, forget } = setup();
    forget('wet_a');
    expect(answers.value).toEqual({});

    shown.value = [];
    await nextTick();
    shown.value = ['wet_a'];
    await flushPromises();
    expect(law).toHaveBeenCalledTimes(1);
  });

  it('keeps the answers per traject', async () => {
    remember('wet_a', '2026-12-22');
    const { answers, trajectRef, shown } = setup();
    shown.value = [];
    trajectRef.value = 'ander-5678abcd';
    await nextTick();
    expect(answers.value).toEqual({});
  });

  it('works without a storage that takes anything', async () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new Error('denied'); });
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('full'); });
    const { answers } = setup();
    await flushPromises();
    expect(answers.value).toEqual({ wet_a: ENDED });
  });
});
