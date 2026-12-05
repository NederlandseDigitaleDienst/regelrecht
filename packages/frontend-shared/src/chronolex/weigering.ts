/**
 * A refusal of the cell in Dutch, for what a form can cause: a finding or a
 * value the decision needs and did not get, or one the law does not ask. The
 * cell is to give such a refusal structured (a `Weigering`): its
 * kind, the field, and the article of the case's law that declares or asks
 * that field. This module says it in words from that structure and never
 * reads the English message, so no wording of the cell or the engine is
 * copied here. For the chronolexografie poc (melding.js) and RegelHet, once
 * the cell structures its refusals.
 */
import { hoofdletter } from './waarden';

/** The kinds of refusal the cell structures (`Weigeringsoort`). */
export type Weigeringsoort =
  | 'ontbreekt_in_aanvraag'
  | 'bevinding_ontbreekt'
  | 'past_niet'
  | 'niet_gevraagd'
  | 'beleid_laat_over'
  | 'niet_beoordeeld';

/** A refusal as the cell structures it. */
export interface Weigering {
  soort: Weigeringsoort;
  /** The field or finding it is about. */
  veld: string;
  /** The article that declares or asks it, `<regelwerk>#<article>`. */
  artikel: string;
  /** For a field the law does not ask: the kind of submission it was given in. */
  indiening?: string;
  /** The message in English, for Details and a log. */
  bericht: string;
}

/** How an app names a field and an article, and who decides (`casus.rol`). */
export interface Woorden {
  veld: (naam: string) => string;
  rol: string;
  /** An article reference in words, such as `Awb artikel 4:2`; without it, the reference as it is. */
  artikel?: (ref: string) => string;
}

const zinnen: Record<Weigeringsoort, (w: Weigering, n: Woorden) => string> = {
  ontbreekt_in_aanvraag: (w, n) =>
    `De aanvraag mist "${n.veld(w.veld)}", en het besluit onder ${(n.artikel ?? String)(w.artikel)} heeft dat nodig. Vul het aan in een nieuwe aanvraag.`,
  bevinding_ontbreekt: (w, n) => `Het bestuursorgaan heeft "${n.veld(w.veld)}" nog niet gegeven, en het besluit heeft dat nodig.`,
  past_niet: (w, n) => `De waarde van "${n.veld(w.veld)}" past niet bij wat de wet vraagt.`,
  niet_gevraagd: (w, n) => `De wet vraagt niet om "${n.veld(w.veld)}" bij deze indiening.`,
  beleid_laat_over: (w, n) => `De regels laten "${n.veld(w.veld)}" voor deze aanvraag aan ${n.rol} over. Geef die bevinding.`,
  niet_beoordeeld: (w, n) =>
    `${hoofdletter(n.rol)} heeft "${n.veld(w.veld)}" nog niet beoordeeld, en het besluit heeft die bevinding nodig.`,
};

/** The Dutch sentence for the refusal `w`. */
export function weigeringInWoorden(w: Weigering, n: Woorden): string {
  // A kind this table does not know yet (a newer cell, an older page) gets a general sentence.
  const zin = zinnen[w.soort] ?? ((x: Weigering, m: Woorden) => `De cel weigert deze stap om "${m.veld(x.veld)}".`);
  return zin(w, n);
}

/**
 * The finding a refusal names that the authority still has to judge, so a
 * form can mark that question rather than the whole form.
 */
export function ontbrekendeBevinding(w: Weigering | null | undefined): string | null {
  return w && (w.soort === 'beleid_laat_over' || w.soort === 'niet_beoordeeld') ? w.veld : null;
}

/** What follows the message of a refusal the cell throws in the browser, on a line of its own, once the cell gives it structured. */
const REGEL = '\nweigering: ';

/**
 * The structured refusal an error carries, if any: from the line the cell in
 * the browser puts under its message, or from the body of a server's answer
 * (`{ fout, weigering }`), as an object or as its JSON text.
 */
export function weigeringUit(fout: unknown): Weigering | null {
  // The body of an answer as text, such as an ApiError gives it.
  if (typeof fout === 'string' && fout.trimStart().startsWith('{')) {
    try {
      return weigeringUit(JSON.parse(fout) as unknown);
    } catch {
      return null;
    }
  }
  if (fout && typeof fout === 'object' && 'weigering' in fout) {
    const w = (fout as { weigering: unknown }).weigering;
    if (w && typeof w === 'object' && 'soort' in w) return w as Weigering;
  }
  const tekst = fout instanceof Error ? fout.message : String(fout);
  const i = tekst.lastIndexOf(REGEL);
  if (i < 0) return null;
  try {
    const w = JSON.parse(tekst.slice(i + REGEL.length)) as unknown;
    return w && typeof w === 'object' && 'soort' in w ? (w as Weigering) : null;
  } catch {
    return null;
  }
}
