/**
 * Whether a regelwerk still applies, and what to say when it does not. BWB
 * decides for a law with a BWB id: a file in the corpus can predate the end of
 * its law. Any other regelwerk has only its own `valid_to`.
 */
import type { CorpusReader } from '../corpus';
import { apiFetchJson } from '../lib/apiFetch';
import { formatLawDate } from '../lib/lawDate';
import { todayLocalIso } from '../lib/localDate';

/** `Validity` in packages/harvester/src/manifest.rs, plus `unknown` when nothing could be established. */
export type LawValidity =
  | { status: 'in_force'; last_day?: string }
  | { status: 'ended'; last_day: string | null; repealed_on?: string }
  | { status: 'not_yet_in_force' }
  | { status: 'unknown' };

// Someone may be waiting to add a regelwerk; past this the answer is "unknown".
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

/** The same question about a regelwerk that is already read. */
export async function lawValidity(law: Record<string, unknown> | null): Promise<LawValidity> {
  const lastDay = typeof law?.valid_to === 'string' ? law.valid_to : null;
  const ended: LawValidity | null =
    lastDay && lastDay < todayLocalIso() ? { status: 'ended', last_day: lastDay } : null;
  if (typeof law?.bwb_id !== 'string') return ended ?? { status: 'in_force' };
  const bwb = await bwbValidity(law.bwb_id);
  // The file settles that it has ended; only BWB knows a repeal that reaches back.
  return ended && bwb.status !== 'ended' ? ended : bwb;
}

export async function corpusLawValidity(
  corpus: Pick<CorpusReader, 'law'>,
  lawId: string,
): Promise<LawValidity> {
  try {
    return await lawValidity((await corpus.law(lawId)).law);
  } catch {
    return { status: 'unknown' };
  }
}

export interface ValidityNotice {
  ended: boolean;
  /** On the row in the list, and on the open regelwerk. */
  text: string;
  bannerText: string;
  /** Whether the row in the list carries it. */
  inList: boolean;
}

function dayAfter(day: string): string {
  const next = new Date(`${day}T00:00:00Z`);
  next.setUTCDate(next.getUTCDate() + 1);
  return next.toISOString().slice(0, 10);
}

/**
 * What to say about a regelwerk, if anything, in the words of wetten.overheid.nl:
 * the date is the first day without force. A last day more than a year away
 * stays out of the list: a temporary law doing what it was made for is nothing
 * to look into.
 */
export function validityNotice(
  validity: LawValidity | undefined,
  today: string = todayLocalIso(),
): ValidityNotice | null {
  if (validity?.status !== 'ended' && validity?.status !== 'in_force') return null;
  const { last_day } = validity;
  // An answer remembered with a last day ends by itself.
  if (validity.status === 'ended' || (last_day && last_day < today)) {
    const repealedOn = validity.status === 'ended' ? validity.repealed_on : undefined;
    const date = formatLawDate(repealedOn ?? (last_day && dayAfter(last_day)));
    const lapsed = date ? `vervallen per ${date}` : 'vervallen';
    return {
      ended: true,
      text: `V${lapsed.slice(1)}`,
      bannerText: `Regeling ${lapsed}`,
      inList: true,
    };
  }
  if (!last_day) return null;
  // Our own words: the site's wording for an end still to come is not known.
  const text = `Vervalt per ${formatLawDate(dayAfter(last_day))}`;
  const aYearOn = `${Number(today.slice(0, 4)) + 1}${today.slice(4)}`;
  return { ended: false, text, bannerText: text, inList: last_day <= aYearOn };
}
