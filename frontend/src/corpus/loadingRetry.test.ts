import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { ref } from 'vue';
import { ApiError } from '../lib/apiFetch';
import { createMemoryTransport } from './memoryTransport';
import { createCorpusReader } from './reader';
import { LOADING_CHECK_TIMEOUT_MS, LOADING_POLL_MS, LOADING_TIMEOUT_MS } from './loadingRetry';

const TRAJECT = 'mijn-traject-1a2b3c4d';
const loadingError = () => new ApiError('laden', { status: 503, code: 'corpus_loading' });

/** A reader over a backend whose global corpus is loading until `finish()`. */
function setup(active: string | null = null) {
  const content = { laws: { wet_a: '$id: wet_a\n', wet_b: '$id: wet_b\n' } };
  const memory = createMemoryTransport({ '': content, [TRAJECT]: content });
  let failure: (() => Error) | null = loadingError;
  const list = vi.fn(async (...args: Parameters<typeof memory.list>) => {
    if (args[0] === null && failure) throw failure();
    return memory.list(...args);
  });
  const law = vi.fn(async (...args: Parameters<typeof memory.law>) => {
    if (args[0] === null && failure) throw failure();
    return memory.law(...args);
  });
  const trajectRef = ref<string | null>(active);
  const corpus = createCorpusReader({ transport: { ...memory, list, law }, trajectRef });
  return {
    corpus,
    list,
    law,
    trajectRef,
    finish: () => { failure = null; },
    failWith: (next: () => Error) => { failure = next; },
  };
}

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe('reads while the backend loads the corpus', () => {
  it('waits, says so, and answers once the corpus is in', async () => {
    const { corpus, finish } = setup();
    expect(corpus.loading).toBe(false);

    const read = corpus.law('wet_a');
    await vi.advanceTimersByTimeAsync(LOADING_POLL_MS);
    expect(corpus.loading).toBe(true);

    finish();
    await vi.advanceTimersByTimeAsync(LOADING_POLL_MS);
    expect((await read).law?.$id).toBe('wet_a');
    expect(corpus.loading).toBe(false);
  });

  it('checks once per round, however many reads wait', async () => {
    const { corpus, list, law, finish } = setup();
    const reads = Promise.all([corpus.law('wet_a'), corpus.law('wet_b'), corpus.searchLaws({ q: 'wet' })]);
    await vi.advanceTimersByTimeAsync(3 * LOADING_POLL_MS);
    // The search itself, then one check per round.
    expect(list).toHaveBeenCalledTimes(1 + 3);
    expect(law).toHaveBeenCalledTimes(2);

    finish();
    await vi.advanceTimersByTimeAsync(LOADING_POLL_MS);
    await reads;
    // One more check, and each read once more.
    expect(list).toHaveBeenCalledTimes(1 + 4 + 1);
    expect(law).toHaveBeenCalledTimes(4);
  });

  it('gives up after a while, and a later read starts waiting again', async () => {
    const { corpus, finish } = setup();
    const failed = expect(corpus.law('wet_a')).rejects.toMatchObject({ code: 'corpus_loading' });
    await vi.advanceTimersByTimeAsync(LOADING_TIMEOUT_MS + LOADING_POLL_MS);
    await failed;
    expect(corpus.loading).toBe(false);

    const read = corpus.law('wet_a');
    finish();
    await vi.advanceTimersByTimeAsync(LOADING_POLL_MS);
    expect((await read).law?.$id).toBe('wet_a');
  });

  it('keeps waiting when the read itself still reaches a backend that is loading', async () => {
    const { corpus, list, law, finish } = setup();
    // The check reaches a loaded pod, the read that follows a loading one.
    list.mockResolvedValueOnce({ laws: [], total: 0 });
    const read = corpus.law('wet_a');
    await vi.advanceTimersByTimeAsync(LOADING_POLL_MS);
    expect(law).toHaveBeenCalledTimes(2);
    expect(corpus.loading).toBe(true);

    finish();
    await vi.advanceTimersByTimeAsync(LOADING_POLL_MS);
    expect((await read).law?.$id).toBe('wet_a');
    expect(corpus.loading).toBe(false);
  });

  it('does not wait for a check that gets no answer', async () => {
    const { corpus, list, finish } = setup();
    list.mockImplementationOnce(() => new Promise(() => {}));
    const read = corpus.law('wet_a');
    await vi.advanceTimersByTimeAsync(LOADING_POLL_MS);
    expect(list).toHaveBeenCalledTimes(1);

    finish();
    await vi.advanceTimersByTimeAsync(LOADING_CHECK_TIMEOUT_MS + LOADING_POLL_MS);
    expect((await read).law?.$id).toBe('wet_a');
  });

  it('gives up when no check gets an answer', async () => {
    const { corpus, list } = setup();
    list.mockImplementation(() => new Promise(() => {}));
    const failed = expect(corpus.law('wet_a')).rejects.toMatchObject({ code: 'corpus_loading' });
    await vi.advanceTimersByTimeAsync(LOADING_TIMEOUT_MS + LOADING_CHECK_TIMEOUT_MS + LOADING_POLL_MS);
    await failed;
    expect(corpus.loading).toBe(false);
  });

  it('gives a read that joins late its own full wait', async () => {
    const { corpus } = setup();
    const early = expect(corpus.law('wet_a')).rejects.toMatchObject({ code: 'corpus_loading' });
    await vi.advanceTimersByTimeAsync(LOADING_TIMEOUT_MS - LOADING_POLL_MS);
    let lateFailed = false;
    const late = corpus.law('wet_b').catch(() => { lateFailed = true; });

    await vi.advanceTimersByTimeAsync(2 * LOADING_POLL_MS);
    await early;
    expect(lateFailed).toBe(false);
    expect(corpus.loading).toBe(true);

    await vi.advanceTimersByTimeAsync(LOADING_TIMEOUT_MS);
    await late;
    expect(lateFailed).toBe(true);
    expect(corpus.loading).toBe(false);
  });

  it('passes another 503 on at once', async () => {
    const { corpus, law, failWith } = setup();
    failWith(() => new ApiError('op', { status: 503, code: 'fetch_limit_reached' }));
    await expect(corpus.law('wet_a')).rejects.toMatchObject({ code: 'fetch_limit_reached' });

    // During a deploy the ingress answers 503 itself, without a code.
    failWith(() => new ApiError('', { status: 503 }));
    await expect(corpus.law('wet_a')).rejects.toMatchObject({ status: 503 });
    expect(law).toHaveBeenCalledTimes(2);
    expect(corpus.loading).toBe(false);
  });

  it('does not hold up a traject, nor show there that the public corpus loads', async () => {
    const { corpus, trajectRef, finish } = setup();
    const read = corpus.law('wet_a');
    await vi.advanceTimersByTimeAsync(0);
    expect(corpus.loading).toBe(true);

    trajectRef.value = TRAJECT;
    expect(corpus.loading).toBe(false);
    expect((await corpus.law('wet_b')).law?.$id).toBe('wet_b');

    finish();
    await vi.advanceTimersByTimeAsync(LOADING_POLL_MS);
    await read;
  });
});
