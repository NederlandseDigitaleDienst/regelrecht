// A table from the chronicle (TabelUitKroniek.vue): which columns it shows,
// what a cell says, and where a row comes from, in words.
import { hoofdletter, leesbaar } from '@regelrecht/frontend-shared/chronolex/waarden';
import { longDate } from './datum';
import { waardeTekst } from './keten';
import type { Tabel, Tabelbron, Tabelkolom, Tabelrij } from './types';

/**
 * A value as rows of a table, when it is a non-empty list of records; a row
 * holds no sources then: it is what a form or a record holds itself.
 */
export function alsRijen(waarde: unknown): Tabelrij[] | undefined {
  if (!Array.isArray(waarde) || !waarde.length) return undefined;
  if (!waarde.every((r) => r !== null && typeof r === 'object' && !Array.isArray(r))) return undefined;
  return waarde.map((r) => ({ waarden: r as Record<string, unknown>, herkomst: [] }));
}

/** The columns of `tabel`: those the UI spec names, or else every key of the rows, in the order they come. */
export function kolommen(tabel: Tabel, rijen: Tabelrij[]): Tabelkolom[] {
  if (tabel.kolommen.length) return tabel.kolommen;
  const namen: string[] = [];
  for (const r of rijen) for (const k of Object.keys(r.waarden)) if (!namen.includes(k)) namen.push(k);
  return namen.map((name) => ({ name }));
}

/** The heading of a column: its label in the UI spec, or else its key in words. */
export const kop = (k: Tabelkolom) => k.label ?? hoofdletter(leesbaar(k.name));

/** What a cell says: empty for a value the row does not hold. */
export const cel = (v: unknown) => (v === null || v === undefined ? '' : waardeTekst(v));

const isRecord = (v: unknown): v is Record<string, unknown> => v !== null && typeof v === 'object' && !Array.isArray(v);

const gevuld = (v: unknown) => v !== null && v !== undefined && v !== '';

/**
 * A record in one line: each key the column names (`labels`, its `columns`)
 * with its label, `Lijst: Noord · Aantal: 3`, in their order; any other key by
 * its value alone, never by its name in the law. Empty keys stay out.
 */
const recordRegel = (r: Record<string, unknown>, labels: Tabelkolom[] = []) =>
  [
    ...labels.filter((k) => gevuld(r[k.name])).map((k) => `${kop(k)}: ${cel(r[k.name])}`),
    ...Object.entries(r)
      .filter(([k, v]) => gevuld(v) && !labels.some((l) => l.name === k))
      .map(([, v]) => cel(v)),
  ].join(' · ');

/**
 * What a cell of `kolom` says, line by line: a list of records in a cell,
 * such as the lists of a result, a line per record, and a single record one
 * line, rather than their JSON, with the labels the column gives the keys of
 * an item ([`recordRegel`]); any other value one line, as `cel` says it.
 */
export function celRegels(v: unknown, kolom?: Tabelkolom): string[] {
  if (Array.isArray(v) && v.length && v.every(isRecord)) return v.map((r) => recordRegel(r, kolom?.columns));
  if (isRecord(v) && !('basis' in v)) return [recordRegel(v, kolom?.columns)];
  return [cel(v)];
}

/**
 * The track list of a table (`columns` of `nldd-table`): every column at
 * least wide enough for its longest word and at most a readable measure, so a
 * word never breaks letter by letter and one long value does not push the rest
 * out; the column of where a row comes from takes the rest, never less than
 * its tag, fact and day. A table wider than its place scrolls within itself.
 * `vullend` spreads the columns over the width where no such column takes it.
 */
export function kolombreedtes(aantal: number, metHerkomst: boolean, vullend = false): string {
  const kolom = vullend && !metHerkomst ? 'minmax(min-content, 1fr)' : KOLOM;
  return [...Array.from({ length: aantal }, () => kolom), ...(metHerkomst ? ['minmax(16rem, 1fr)'] : [])].join(' ');
}

/** The track of one column of values: as wide as its longest word at least, a readable measure at most. */
export const KOLOM = 'fit-content(20rem)';

/** The title of a table: its label, the field's label, the fact its rows come from, or else its element in words. */
export function tabelTitel(tabel: Tabel, veldlabel?: string): string {
  if (tabel.label) return tabel.label;
  if (veldlabel) return veldlabel;
  if (tabel.feit) return watTekst(tabel.feit);
  return hoofdletter(leesbaar(tabel.element ?? tabel.naam));
}

/** The fact or article a source records, in words: the last part of `<regelwerk>#<artikel>#<feit>`. */
export function watTekst(wat: string): string {
  const delen = wat.split('#');
  return hoofdletter(leesbaar(delen[delen.length - 1] ?? wat));
}

/** Where a looked-up value comes from, in a line under it: `Uit Telbureau, telling ontvangen, 2 februari 2026`. */
export const opgezochtTekst = (b: Tabelbron, celNaam: (cel: string) => string) =>
  `Uit ${celNaam(b.cel)}, ${watTekst(b.wat).toLowerCase()}, ${longDate(b.op)}`;

/** A text without case and accents, to search in. */
const plat = (s: string) =>
  s
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase();

/**
 * The rows that hold every word of `zoek` somewhere in what their cells say
 * (`kols`, as the table shows them) or in `meer`, what a screen shows beside
 * them; every row when `zoek` is empty.
 */
export function gezochteRijen<T extends { waarden: Record<string, unknown> }>(rijen: T[], kols: Tabelkolom[], zoek: string, meer: (r: T) => string[] = () => []): T[] {
  const woorden = plat(zoek).split(/\s+/).filter(Boolean);
  if (!woorden.length) return rijen;
  return rijen.filter((r) => {
    const hooi = plat([...kols.flatMap((k) => celRegels(r.waarden[k.name], k)), ...meer(r)].join(' '));
    return woorden.every((w) => hooi.includes(w));
  });
}

/** From how many rows a table gets a search field above it. */
export const ZOEKEN_VANAF = 8;

/** Where a row comes from, in a line: `Telbureau · telling ontvangen · 2 februari 2026`. */
export const bronTekst = (b: Tabelbron, celNaam: (cel: string) => string) =>
  `${celNaam(b.cel)} · ${watTekst(b.wat).toLowerCase()} · ${longDate(b.op)}`;
