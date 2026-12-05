// The list Te beslissen of the work queue, where the UI spec has it
// (`decide_list`): an employee puts a submission before the decider with a
// note of the kind `voorgelegd`, with advice if there is any; the decider
// decides on it, or sends it back with a reason, a note of the kind
// `teruggestuurd`. The last of the two says where it stands. Neither is a
// record of the chronicle, and neither decides anything: deciding stays the
// decider's own act, in the decision sheet. The list may mark a share of what
// it holds as in the sample (`sample`), drawn from the submission's id.
import type { Notitie } from '../gedeeld/types';

export const VOORGELEGD = 'voorgelegd';
export const TERUGGESTUURD = 'teruggestuurd';

/** The last note that put the submission `id` before the decider or sent it back, if any. */
export function stapVan(notities: readonly Notitie[], id: string): Notitie | undefined {
  return notities
    .filter((n) => n.over === id && (n.soort === VOORGELEGD || n.soort === TERUGGESTUURD))
    .reduce<Notitie | undefined>((laatste, n) => (!laatste || n.nummer > laatste.nummer ? n : laatste), undefined);
}

/** Whether the submission `id` stands before the decider now. */
export const voorgelegd = (notities: readonly Notitie[], id: string): boolean => stapVan(notities, id)?.soort === VOORGELEGD;

/**
 * Whether the submission `id` is in a sample of `procent` percent: a fixed
 * draw from its id (FNV-1a), so a submission stays in or out on every screen
 * and every load, and nobody chooses it.
 */
export function inSteekproef(id: string, procent: number | null | undefined): boolean {
  if (!procent || procent <= 0) return false;
  let h = 0x811c9dc5;
  for (let i = 0; i < id.length; i++) {
    h ^= id.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h % 100 < procent;
}

/** Who wrote a note of the list and on which day, in words. */
export const doorWie = (n: Notitie, dag: (iso: string) => string): string => `${n.eigen ? 'u' : (n.auteur ?? 'een medewerker')} op ${dag(n.dag)}`;
