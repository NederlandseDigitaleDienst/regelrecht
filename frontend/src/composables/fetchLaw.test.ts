import { describe, it, expect, vi, beforeEach, afterEach } from 'vitest';
import { fetchLawIntoTraject } from './fetchLaw';

const { apiFetchJson, ApiErrorStub } = vi.hoisted(() => {
  class ApiErrorStub extends Error {
    constructor(readonly status: number, readonly code?: string) {
      super(`HTTP ${status}`);
    }
  }
  return { apiFetchJson: vi.fn(), ApiErrorStub };
});
vi.mock('../lib/apiFetch', () => ({ apiFetchJson, ApiError: ApiErrorStub }));

const TRAJECT = 'voorbeeld-abcd1234';
const base = `/api/trajects/${TRAJECT}/corpus/fetches`;

/** Let the request succeed and answer the polls in turn; the last one repeats. */
function answerPolls(...answers: (object | Error)[]) {
  apiFetchJson.mockImplementation(async (url: string) => {
    if (url === base) return { job_id: 'job-1' };
    const answer = answers.length > 1 ? answers.shift() : answers[0];
    if (answer instanceof Error) throw answer;
    return answer;
  });
}

async function run(onStep = vi.fn()) {
  const result = fetchLawIntoTraject(TRAJECT, 'BWBR0000001', onStep).then(
    (lawId) => lawId,
    (error: Error) => error,
  );
  await vi.runAllTimersAsync();
  return result;
}

describe('fetchLawIntoTraject', () => {
  beforeEach(() => {
    apiFetchJson.mockReset();
    vi.useFakeTimers();
  });
  afterEach(() => vi.useRealTimers());

  it('asks how far the job is until the law is in the traject', async () => {
    answerPolls({ status: 'waiting' }, { status: 'fetching' }, { status: 'done', law_id: 'wet_a' });
    const onStep = vi.fn();
    expect(await run(onStep)).toBe('wet_a');
    expect(onStep.mock.calls).toEqual([['waiting'], ['fetching']]);
    expect(apiFetchJson.mock.calls.map(([url]) => url)).toEqual([base, ...Array(3).fill(`${base}/job-1`)]);
  });

  it.each([
    [502, 'law_fetch_failed'],
    [409, 'law_exists'],
    [403, undefined],
  ])('stops at a final answer (%i %s)', async (status, code) => {
    const refusal = new ApiErrorStub(status, code);
    answerPolls(refusal);
    expect(await run()).toBe(refusal);
    expect(apiFetchJson).toHaveBeenCalledTimes(2);
  });

  it.each([
    ['a lost connection', new TypeError('offline')],
    ['an ingress without a backend', new ApiErrorStub(502)],
    ['another commit at the same time', new ApiErrorStub(409)],
  ])('survives %s, but not one that stays', async (_what, offline) => {
    answerPolls(offline, offline, { status: 'done', law_id: 'wet_a' });
    expect(await run()).toBe('wet_a');
    answerPolls(offline);
    expect(await run()).toBe(offline);
  });

  it('gives up on a queue that does not move', async () => {
    answerPolls({ status: 'waiting' });
    expect(await run()).toBeInstanceOf(Error);
  });
});
