// The search and the filters of the work queue (WerkvoorraadView.vue), where
// the UI spec turns them on (`queue_search`): a search field over what a row
// says, and a filter on the applicant's name (the field the UI spec marks with
// `display_name`, else the name the login fills) and on the status of a row.
// The filter lives in the address (`?zoek=`, `?aanvrager=`, `?status=`), so it
// stays when a submission opens, and a link to the list keeps it.
import type { LocationQuery } from 'vue-router';

/** Where a row stands, in the words of the filter. */
export const STATUSSEN = [
  { naam: 'open', tekst: 'Wacht op besluit' },
  { naam: 'teruggestuurd', tekst: 'Terug van de beslisser' },
  { naam: 'voorgelegd', tekst: 'Voorgelegd aan de beslisser' },
  { naam: 'opnieuw', tekst: 'Opnieuw beslissen' },
  { naam: 'wacht', tekst: 'Wacht op anderen' },
  { naam: 'besloten', tekst: 'Besloten' },
  { naam: 'na-toekenning', tekst: 'Na toekenning' },
] as const;

export type Status = (typeof STATUSSEN)[number]['naam'];

/** The search and the filters as the address holds them; an empty string filters nothing. */
export interface Filter {
  zoek: string;
  aanvrager: string;
  status: Status | '';
}

export const GEEN_FILTER: Filter = { zoek: '', aanvrager: '', status: '' };

/** What a row needs to be found: what it says, the applicant's name, and where it stands. */
export interface Vindbaar {
  tekst: string;
  regel: string;
  naam?: string;
  status: Status;
}

const tekstVan = (v: unknown): string => (typeof v === 'string' ? v : Array.isArray(v) && typeof v[0] === 'string' ? v[0] : '');

/** The filter the address holds; a status the filter does not know filters nothing. */
export function filterVan(query: LocationQuery): Filter {
  const status = tekstVan(query.status);
  return {
    zoek: tekstVan(query.zoek),
    aanvrager: tekstVan(query.aanvrager),
    status: STATUSSEN.find((s) => s.naam === status)?.naam ?? '',
  };
}

/** A filter as the part of the address that holds it: only what filters something. */
export function filterQuery(f: Filter | KroniekFilter): Record<string, string> {
  return Object.fromEntries(Object.entries(f).filter(([, v]) => typeof v === 'string' && v !== ''));
}

/** Whether a filter filters anything. */
export const filtert = (f: Filter | KroniekFilter): boolean => Object.keys(filterQuery(f)).length > 0;

/** `s` in lower case without accents, so "Fryslân" is found by "fryslan". */
export const plat = (s: string): string =>
  s
    .normalize('NFD')
    .replace(/\p{Diacritic}/gu, '')
    .toLocaleLowerCase('nl');

/**
 * The rows the filter lets through: each word of the search somewhere in what
 * the row says or in the name, the name the filter chose, the status it chose.
 */
export function gefilterd<T extends Vindbaar>(rijen: readonly T[], f: Filter): T[] {
  const woorden = woordenVan(f.zoek);
  return rijen.filter((r) => {
    if (f.aanvrager && r.naam !== f.aanvrager) return false;
    if (f.status && r.status !== f.status) return false;
    return vindt(woorden, [r.tekst, r.regel, r.naam ?? '']);
  });
}

/** The words of a search, flattened as [`plat`] flattens what they are looked for in. */
const woordenVan = (zoek: string): string[] => plat(zoek).split(/\s+/).filter(Boolean);

/** Whether every word is somewhere in `teksten`. */
const vindt = (woorden: string[], teksten: string[]): boolean => {
  const hooi = plat(teksten.join(' '));
  return woorden.every((w) => hooi.includes(w));
};

// The chronicle (KroniekView.vue), where the UI spec turns its filter on
// (`chronicle_filter`): a search over what a record says and holds, and a
// filter on its kind and on the article it rests on (its `basis`). In the
// address too: `?zoek=`, `?soort=`, `?artikel=`.

/** The search and the filters of the chronicle as the address holds them. */
export interface KroniekFilter {
  zoek: string;
  /** A record's kind in words, as the chronicle names it. */
  soort: string;
  /** The article a record rests on, `<regelwerk>#<article>`. */
  artikel: string;
}

export const GEEN_KRONIEKFILTER: KroniekFilter = { zoek: '', soort: '', artikel: '' };

/** What a record needs to be found: its kind in words, its article, and what it says and holds. */
export interface VindbaarStuk {
  soort: string;
  artikel: string;
  teksten: string[];
}

export function kroniekFilterVan(query: LocationQuery): KroniekFilter {
  return { zoek: tekstVan(query.zoek), soort: tekstVan(query.soort), artikel: tekstVan(query.artikel) };
}

/** The records the filter lets through. */
export function gefilterdeStukken<T extends VindbaarStuk>(stukken: readonly T[], f: KroniekFilter): T[] {
  const woorden = woordenVan(f.zoek);
  return stukken.filter((s) => (!f.soort || s.soort === f.soort) && (!f.artikel || s.artikel === f.artikel) && vindt(woorden, [s.soort, ...s.teksten]));
}

/** The kinds and the articles among `stukken`, each once: the kinds alphabetically, the articles by `naam`. */
export function stukKeuzes(stukken: readonly VindbaarStuk[], naam: (artikel: string) => string): { soorten: string[]; artikelen: { waarde: string; tekst: string }[] } {
  const soorten = [...new Set(stukken.map((s) => s.soort))].sort((a, b) => a.localeCompare(b, 'nl'));
  const artikelen = [...new Set(stukken.map((s) => s.artikel))]
    .map((waarde) => ({ waarde, tekst: naam(waarde) }))
    .sort((a, b) => a.tekst.localeCompare(b.tekst, 'nl', { numeric: true }));
  return { soorten, artikelen };
}

/** The applicants' names among `rijen`, each once, in alphabetical order. */
export function namenVan(rijen: readonly Vindbaar[]): string[] {
  return [...new Set(rijen.flatMap((r) => (r.naam ? [r.naam] : [])))].sort((a, b) => a.localeCompare(b, 'nl'));
}

/** The statuses among `rijen`, in the order of the filter. */
export function statussenVan(rijen: readonly Vindbaar[]): (typeof STATUSSEN)[number][] {
  return STATUSSEN.filter((s) => rijen.some((r) => r.status === s.naam));
}
