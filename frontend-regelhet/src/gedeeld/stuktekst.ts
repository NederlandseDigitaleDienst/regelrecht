// What a screen that shows a record says where the app fills in the words
// otherwise (packages/poc-chronolexografie/src/ui_spec/stuktekst.rs): the
// value of a field (`record: {text}` in the UI spec, per form `record.on_form`)
// and the row that names what the record rests on (`record_ground`, given as
// `grondslag`). In such a text `{field}` is the value of a field of the
// record, `{<regelwerk>#<article>}` the name of that article and
// `{<regelwerk>#<article>|words}` those words; an article is a link where the
// UI spec links its regelwerk (`law_links`). A form is the article of the
// record shown. Without a text the screen shows what it showed before.
import { artikelLink, artikelNaam, waardeTekst } from './keten';
import type { Tekststuk } from './keten';
import type { Vormen } from './types';

/**
 * The text `sjabloon` in pieces, with the values of `waarden` and the
 * articles it names. Undefined without a text, and when a field it names has
 * no value: a text with a hole reads worse than what the screen shows itself.
 */
export function stukTekst(
  sjabloon: string | null | undefined,
  waarden: Record<string, unknown> = {},
  noem?: (id: string) => string | undefined,
): Tekststuk[] | undefined {
  if (!sjabloon) return undefined;
  const uit: Tekststuk[] = [];
  const woorden = (tekst: string) => {
    if (!tekst) return;
    const laatste = uit.at(-1);
    if (typeof laatste === 'string') uit[uit.length - 1] = laatste + tekst;
    else uit.push(tekst);
  };
  let vanaf = 0;
  for (const m of sjabloon.matchAll(/\{([^{}]+)\}/g)) {
    woorden(sjabloon.slice(vanaf, m.index));
    vanaf = m.index + m[0].length;
    const binnen = m[1] ?? '';
    if (binnen.includes('#')) {
      const streep = binnen.indexOf('|');
      const artikel = streep < 0 ? binnen : binnen.slice(0, streep);
      const naam = streep < 0 ? artikelNaam(artikel) : binnen.slice(streep + 1);
      const link = artikelLink(artikel);
      if (link) uit.push({ naam, link });
      else woorden(naam);
      continue;
    }
    const w = waarden[binnen];
    if (w === undefined || w === null || (typeof w === 'string' && !w.trim())) return undefined;
    woorden(typeof w === 'number' ? String(w) : waardeTekst(w, noem));
  }
  woorden(sjabloon.slice(vanaf));
  return uit;
}

/** The pieces of a text as words alone, for a place that takes no link. */
export const platteTekst = (stukken: Tekststuk[]): string => stukken.map((s) => (typeof s === 'string' ? s : s.naam)).join('');

/**
 * The text the UI spec gives the value of the field `naam` on a record of the
 * form `formulier` (the article of the record): that form's own
 * (`record.on_form`), else the field's (`record.text`).
 */
export const veldSjabloon = (naam: string, teksten: Vormen['teksten'], formulier?: string): string | undefined => {
  const record = teksten?.[naam]?.record;
  return (formulier ? record?.on_form?.[formulier] : undefined) ?? record?.text;
};

/** A row that names what a record rests on, as Gegevens.vue takes it among its rows that are no field (`bij`). */
export interface Grondrij {
  naam: string;
  label: string;
  waarde: string;
  stukken?: Tekststuk[];
}

/**
 * The row "Op grond van" of a record under the article `basis` with the
 * fields `waarden`: the text the UI spec gives that form (`record_ground`),
 * such as an article with the ones it is read with, or else the name of the
 * article, as before.
 */
export function grondRij(basis: string, vormen: Pick<Vormen, 'grondslag'> | null | undefined, waarden: Record<string, unknown> = {}): Grondrij {
  const stukken = stukTekst(vormen?.grondslag?.[basis], waarden);
  const rij = { naam: 'grondslag', label: 'Op grond van' };
  return stukken ? { ...rij, waarde: platteTekst(stukken), stukken } : { ...rij, waarde: artikelNaam(basis) };
}
