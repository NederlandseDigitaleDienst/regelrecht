// What an invulhulp shows, from what the kern derives from the law and what
// the UI spec says of it (`assist`, packages/poc-chronolexografie/src/ui_spec/
// invulhulp.rs). Nothing here names a field or an article of a case: a screen
// asks the parameters of its article, or the fields of the submission it is
// the form of, and the texts come from the UI spec by field name, as on every
// form of RegelHet (frontend-regelhet/src/gedeeld/formulier.ts, reused here).
// A field the UI spec binds to an earlier screen (`fill: {from}`) takes the
// output that screen gave; nothing is executed again and nothing is recorded.
// How a value stands on the screen is the UI spec's to say as well: an amount
// it gives in euros (`format: euro`) is typed and shown in euros, and the
// article gets eurocent (`vorm.ts` of RegelHet).
import { zonderLeeg } from '@regelrecht/frontend-shared/chronolex/waarden';
import { aanvraagformulier, artikelVan, beginwaarden, onbeantwoord, schermveld, voorgevuldeWaarden } from 'regelrecht-frontend-regelhet/src/gedeeld/formulier';
import { inVorm, inWoorden, vormfouten } from 'regelrecht-frontend-regelhet/src/gedeeld/vorm';
import type { Formulierveld } from 'regelrecht-frontend-regelhet/src/gedeeld/formulier';
import { artikelNaam, waardeTekst } from 'regelrecht-frontend-regelhet/src/gedeeld/keten';
import type { Indieningsvorm, Veld, Vormen } from 'regelrecht-frontend-regelhet/src/gedeeld/types';

/** An output of the article of a screen, as the kern gives it. */
export interface Uitvoerveld {
  naam: string;
  type: string | null;
  eenheid?: string | null;
  beschrijving?: string | null;
}

/** A screen of an invulhulp, as the kern gives it (`kern::invulhulpen`). */
export interface Invulscherm {
  id: string;
  titel?: string;
  help?: string;
  /** Set on a screen that executes an article, `<regelwerk>#<article>`. */
  artikel?: string;
  /** Set on a screen that is the form of a submission, `<regelwerk>#<article>`. */
  indiening?: string;
  /** Per field, the output of an earlier screen it takes (`fill`), `<regelwerk>#<article>#<output>`. */
  koppelingen?: Record<string, string>;
  /** The fields the law asks on this screen. */
  velden?: Veld[];
  /** The outputs of the article, on a screen that executes one. */
  uitvoer?: Uitvoerveld[];
  /** Why the law gives this screen nothing, if so. */
  fout?: string;
}

/** An invulhulp of the UI spec, as the kern gives it. */
export interface Invulhulp {
  id: string;
  titel?: string;
  aanhef?: string;
  schermen: Invulscherm[];
}

/** What an output came to: the value, or why there is none. */
export interface Uitkomst {
  bron?: string;
  waarde: unknown;
  fout?: string;
}

/** Per article an earlier screen executed, what each of its outputs came to. */
export type Uitkomsten = Record<string, Record<string, Uitkomst>>;

/** The article a screen asks the inputs of. */
export const schermArtikel = (s: Invulscherm): string => s.artikel ?? s.indiening ?? '';

/**
 * Per field of `s` bound to an earlier screen (`fill`), the value that screen
 * gave and its source. A source that gave nothing yet binds nothing: the
 * field is then asked as any other.
 */
export function gebonden(s: Invulscherm, uitkomsten: Uitkomsten): Record<string, { waarde: unknown; bron: string }> {
  const uit: Record<string, { waarde: unknown; bron: string }> = {};
  for (const [veld, bron] of Object.entries(s.koppelingen ?? {})) {
    const output = bron.split('#')[2] ?? '';
    const waarde = uitkomsten[artikelVan(bron)]?.[output]?.waarde;
    if (waarde !== undefined && waarde !== null) uit[veld] = { waarde, bron };
  }
  return uit;
}

/** Where a bound value comes from, in words. */
export const uitEerdereStap = (bron: string): string => `Uit een vorige stap, volgens ${artikelNaam(artikelVan(bron))}.`;

/**
 * The fields of a screen that executes an article, as the form shows them:
 * each parameter with the texts the UI spec gives it on that article's form
 * (`on_form`) and the shape it gives it (`format`), and a bound one as known,
 * with where it comes from.
 */
export function artikelVelden(s: Invulscherm, teksten: Vormen['teksten'] = {}, uitkomsten: Uitkomsten = {}, veldvorm: Vormen['veldvorm'] = {}): Formulierveld[] {
  const vast = gebonden(s, uitkomsten);
  return (s.velden ?? []).map((v) => {
    const vorm = veldvorm?.[v.naam];
    const veld = { ...schermveld(v, teksten, false, [schermArtikel(s)]), ...(vorm ? { vorm } : {}) };
    const b = vast[v.naam];
    return b ? { ...veld, systeem: { waarde: b.waarde, herkomst: uitEerdereStap(b.bron) } } : veld;
  });
}

/**
 * The form of a submission screen: the submission's own form as the case
 * gives it (`indieningen`), with each bound field as a prefill from the
 * earlier screen, which the user may change, as RegelHet shows a prefill.
 * Undefined when the case has no form under that article.
 */
export function indieningsvorm(s: Invulscherm, vormen: Vormen | null, uitkomsten: Uitkomsten): Indieningsvorm | undefined {
  const vorm = s.indiening ? vormen?.indieningen[s.indiening] : undefined;
  if (!vorm) return undefined;
  return { ...vorm, voorgevuld: { ...vorm.voorgevuld, ...gebonden(s, uitkomsten) } };
}

/** The application form of a submission screen, in groups, with what it starts with. */
export function indieningsformulier(vorm: Indieningsvorm, vormen: Vormen | null, bewerkt: ReadonlySet<string>) {
  const formulier = aanvraagformulier(vorm, vormen?.teksten, null, vormen?.volgorde, vormen?.delen, vormen?.verplicht, bewerkt);
  const begin = { ...beginwaarden(formulier.invullen), ...voorgevuldeWaarden(vorm, vormen?.teksten) };
  return { formulier, begin };
}

/** What a screen that executes an article starts with: a yes-or-no the law requires at no. */
export const beginVan = (velden: Formulierveld[]): Record<string, unknown> => beginwaarden(velden.filter((v) => !v.systeem));

/**
 * What the article of a screen gets: what the form holds, each value of a
 * shape as the law holds it (an amount in euros in eurocent), and every
 * bound value.
 */
export function invoer(velden: Formulierveld[], waarden: Record<string, unknown>, veldvorm: Vormen['veldvorm'] = {}): Record<string, unknown> {
  const vast = Object.fromEntries(velden.filter((v) => v.systeem).map((v) => [v.veld.naam, v.systeem?.waarde]));
  return { ...inVorm(veldvorm, zonderLeeg(waarden)), ...vast };
}

/**
 * Per field the form holds against what it holds, before the article is
 * executed: a question with yes and no left unanswered, a value of another
 * shape than the UI spec asks. Empty when the form may be computed.
 */
export function invulfouten(velden: Formulierveld[], waarden: Record<string, unknown>, veldvorm: Vormen['veldvorm'] = {}): Record<string, string> {
  const gevraagd = new Set(velden.filter((v) => !v.systeem).map((v) => v.veld.naam));
  const vorm = Object.fromEntries(Object.entries(veldvorm ?? {}).filter(([n]) => gevraagd.has(n)));
  return { ...vormfouten(vorm, waarden), ...onbeantwoord(velden, waarden) };
}

/** An output of a screen as a row shows it: its name, its value in words, and why it has none. */
export interface Uitkomstrij {
  naam: string;
  label: string;
  tekst: string;
  fout?: string;
}

/**
 * The outputs of a screen that executed its article, in the order of the
 * law: named as the UI spec names them on that article's form, a yes or a
 * no in its words (`when_true`, `when_false`), an amount in euros where the
 * UI spec gives it so (`format: euro`).
 */
export function uitkomstrijen(s: Invulscherm, teksten: Vormen['teksten'] = {}, uitkomsten: Uitkomsten = {}, veldvorm: Vormen['veldvorm'] = {}): Uitkomstrij[] {
  const gegeven = uitkomsten[schermArtikel(s)] ?? {};
  return (s.uitvoer ?? []).map((o) => {
    const scherm = schermveld({ naam: o.naam, type: o.type }, teksten, false, [schermArtikel(s)]);
    const u = gegeven[o.naam];
    const w = u?.waarde;
    const tekst =
      typeof w === 'boolean' ? ((w ? scherm.ja : scherm.nee) ?? (w ? 'Ja' : 'Nee')) : w == null ? 'Geen uitkomst' : (inWoorden(veldvorm?.[o.naam], w) ?? waardeTekst(w));
    return { naam: o.naam, label: scherm.label, tekst, ...(u?.fout ? { fout: u.fout } : {}) };
  });
}
