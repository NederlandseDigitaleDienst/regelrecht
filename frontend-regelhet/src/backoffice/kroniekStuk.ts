// A record of a chronicle as the employee's screens name it: by what the
// server says it is, by its number in the chronicle, and by the submission it
// is or answers to. Shared by the chronicle and the sheet that opens a record
// (KroniekView.vue, StukSheet.vue).
import { basis } from '../gedeeld/basis';
import { isBesluit, isIndiening, omschrijving, rolVan } from '../gedeeld/keten';
import type { Casus, Gram, Tabelbron } from '../gedeeld/types';
import type { Kroniek } from './api';

/** Record `g` of chronicle `k` in words, by what the server says it is. */
export const omschrijfStuk = (g: Gram, casus: Casus | null | undefined, k: Kroniek | undefined): string =>
  casus && k ? omschrijving(g, casus, rolVan(g, k.stand)) : g.kind;

/** Record `id` of chronicle `k` in words, by its number in the chronicle. */
export function noemStuk(id: string, casus: Casus | null | undefined, k: Kroniek | undefined): string {
  const i = k?.grammen.findIndex((g) => g.id === id) ?? -1;
  const g = k?.grammen[i];
  if (!g) return 'een stuk in een andere kroniek';
  return casus ? `nr. ${i + 1}, ${omschrijfStuk(g, casus, k).toLowerCase()}` : `nr. ${i + 1}`;
}

/**
 * Where the record a value of a table was looked up in opens in the chronicle
 * (KroniekView.vue, `?stuk=`): only for a record of a chronicle the employee
 * reads (`kronieken`), so a record of an external party gets no link. A
 * plain link the browser follows itself, so under the base of the build.
 */
export const stukLinkIn =
  (kronieken: Kroniek[]) =>
  (b: Tabelbron): string | undefined =>
    kronieken.some((k) => k.cel === b.cel && k.grammen.some((g) => g.id === b.stuk))
      ? basis(`/backoffice/kroniek/${encodeURIComponent(b.cel)}?stuk=${encodeURIComponent(b.stuk)}`)
      : undefined;

/** The submission record `g` is or answers to, in chronicle `k`: what its panel in the work queue shows. */
export function indieningVan(g: Gram, k: Kroniek | undefined): Gram | undefined {
  if (!k) return undefined;
  if (isIndiening(g, k.stand)) return g;
  // A decision leads to the submission it answers; a recorded fact to nothing.
  if (!isBesluit(g, k.stand)) return undefined;
  const op = k.grammen.find((x) => x.id === g.refers_to);
  return op && isIndiening(op, k.stand) ? op : undefined;
}
