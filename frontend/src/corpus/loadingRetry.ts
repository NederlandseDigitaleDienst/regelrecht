import { computed, ref, type Ref } from 'vue';
import { ApiError } from '../lib/apiFetch';
import type { CorpusTransport } from './transport';
import type { TrajectRef } from './types';

/** How long to wait between checks; the backend's `Retry-After` says the same. */
export const LOADING_POLL_MS = 2_000;
/** After this long, a read that waits fails with the backend's answer. */
export const LOADING_TIMEOUT_MS = 60_000;
/** A check without an answer by then counts as still loading. */
export const LOADING_CHECK_TIMEOUT_MS = 10_000;

/** Whether the backend has not loaded the global corpus yet (just after it started). */
function isCorpusLoading(e: unknown): boolean {
  return e instanceof ApiError && e.code === 'corpus_loading';
}

/**
 * `transport`, with every read of the global corpus waiting while the
 * backend loads it. Any other failure is passed on at once, other 503s
 * included. A traject does not depend on the global corpus, so its reads go
 * straight through.
 *
 * The waiting reads share one check per round, so typing in the search field
 * does not add a request per keystroke to every round. Once a check finds the
 * corpus loaded, each read is sent again. During a deploy that can still
 * reach a pod that is loading; the read then keeps waiting, up to its own
 * deadline. The deadline is on waiting for the corpus: a read that is sent
 * again takes as long as any other request.
 */
export function withLoadingRetry(transport: CorpusTransport): {
  transport: CorpusTransport;
  /** Whether a read is waiting for the corpus. */
  loading: Readonly<Ref<boolean>>;
} {
  const waiting = ref(0);
  let round: Promise<boolean> | null = null;

  /** Wait one round and check; whether it is worth sending the reads again. */
  async function check(): Promise<boolean> {
    await new Promise((resolve) => setTimeout(resolve, LOADING_POLL_MS));
    // Cleared before the check: a read that fails from here on needs a later one.
    round = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const noAnswer = new Promise<false>((resolve) => {
      timer = setTimeout(() => resolve(false), LOADING_CHECK_TIMEOUT_MS);
    });
    const answer = transport.list(null, { limit: 1 }).then(
      () => true,
      // Another failure is for the waiting reads to run into themselves.
      (e: unknown) => !isCorpusLoading(e),
    );
    try {
      return await Promise.race([answer, noAnswer]);
    } finally {
      clearTimeout(timer);
    }
  }

  async function waitAndRead<T>(request: () => Promise<T>, first: unknown): Promise<T> {
    const deadline = Date.now() + LOADING_TIMEOUT_MS;
    let last = first;
    waiting.value++;
    try {
      while (Date.now() < deadline) {
        round ??= check();
        if (!(await round)) continue;
        try {
          return await request();
        } catch (e) {
          if (!isCorpusLoading(e)) throw e;
          last = e;
        }
      }
      throw last;
    } finally {
      waiting.value--;
    }
  }

  function read<T>(trajectRef: TrajectRef, request: () => Promise<T>): Promise<T> {
    if (trajectRef) return request();
    return request().catch((e: unknown) => {
      if (!isCorpusLoading(e)) throw e;
      return waitAndRead(request, e);
    });
  }

  return {
    loading: computed(() => waiting.value > 0),
    transport: {
      law: (scope, id) => read(scope, () => transport.law(scope, id)),
      versions: (scope, id) => read(scope, () => transport.versions(scope, id)),
      outputs: (scope, id) => read(scope, () => transport.outputs(scope, id)),
      list: (scope, query) => read(scope, () => transport.list(scope, query)),
      // Only exist inside a traject.
      implementors: (scope, id) => transport.implementors(scope, id),
      changedLaws: (scope) => transport.changedLaws(scope),
      pickedLaws: (scope) => transport.pickedLaws(scope),
    },
  };
}
