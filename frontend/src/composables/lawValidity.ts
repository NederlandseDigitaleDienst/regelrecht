/**
 * Whether a regelwerk still applies, asked just before it is added to a
 * traject. BWB decides for a law with a BWB id: a file in the corpus can
 * predate the end of its law. Any other regelwerk has only its own `valid_to`.
 */
import type { CorpusReader } from '../corpus';
import { apiFetchJson } from '../lib/apiFetch';
import { todayLocalIso } from '../lib/localDate';

/** `Validity` in packages/harvester/src/manifest.rs, plus `unknown` when nothing could be established. */
export type LawValidity =
  | { status: 'in_force' }
  | { status: 'ended'; last_day: string | null }
  | { status: 'not_yet_in_force' }
  | { status: 'unknown' };

// Someone is waiting to add a regelwerk; past this the answer is "unknown".
const TIMEOUT_MS = 10_000;

export async function bwbValidity(bwbId: string): Promise<LawValidity> {
  try {
    return await apiFetchJson<LawValidity>(
      `/api/harvest/validity?bwb_id=${encodeURIComponent(bwbId)}`,
      { signal: AbortSignal.timeout(TIMEOUT_MS) },
    );
  } catch {
    return { status: 'unknown' };
  }
}

export async function corpusLawValidity(
  corpus: Pick<CorpusReader, 'law'>,
  lawId: string,
): Promise<LawValidity> {
  let law: Record<string, unknown> | null;
  try {
    ({ law } = await corpus.law(lawId));
  } catch {
    return { status: 'unknown' };
  }
  const lastDay = typeof law?.valid_to === 'string' ? law.valid_to : null;
  if (lastDay && lastDay < todayLocalIso()) return { status: 'ended', last_day: lastDay };
  return typeof law?.bwb_id === 'string' ? bwbValidity(law.bwb_id) : { status: 'in_force' };
}
