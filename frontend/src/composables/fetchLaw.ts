// Fetching a law from wetten.overheid.nl into a traject. The backend queues
// it, and writes it to the traject's repository when asked how far it is once
// the text is there, so this keeps asking until the law is in.
import { trajectFetchUrl } from './corpusUrls';
import { apiFetchJson, ApiError } from '../lib/apiFetch';

const POLL_MS = 1500;
/** The worker does one job at a time, and a harvest before this one may take 20 minutes. */
const GIVE_UP_MS = 30 * 60 * 1000;
/** Polls in a row that may fail in a way that asking again can solve. */
const MAX_FAILURES = 5;

export type FetchStep = 'waiting' | 'fetching';
type FetchAnswer = { status: FetchStep } | { status: 'done'; law_id: string };

/**
 * Whether asking again can help: no connection, an ingress without a backend
 * during a deploy, or another commit at the same time. The backend gives its
 * own final answers on these statuses a code.
 */
function isPassing(error: unknown): boolean {
  if (!(error instanceof ApiError)) return true;
  return !error.code && [409, 502, 503, 504].includes(error.status);
}

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * The `$id` of the fetched law. Throws the `ApiError` that ended the fetch, or
 * an `Error` when it takes too long.
 */
export async function fetchLawIntoTraject(
  trajectRef: string,
  bwbId: string,
  onStep: (step: FetchStep) => void,
): Promise<string> {
  const { job_id: jobId } = await apiFetchJson<{ job_id: string }>(trajectFetchUrl(trajectRef), {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ bwb_id: bwbId }),
  });
  const deadline = Date.now() + GIVE_UP_MS;
  let failures = 0;
  while (Date.now() < deadline) {
    try {
      const answer = await apiFetchJson<FetchAnswer>(trajectFetchUrl(trajectRef, jobId), { method: 'POST' });
      if (answer.status === 'done') return answer.law_id;
      failures = 0;
      onStep(answer.status);
    } catch (e) {
      if (!isPassing(e) || ++failures >= MAX_FAILURES) throw e;
    }
    await wait(POLL_MS);
  }
  throw new Error(`fetching ${bwbId} takes too long`);
}
