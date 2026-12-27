/**
 * Values of the chronolexografie kern in words, for the apps that run its
 * steps: the poc (packages/poc-chronolexografie/frontend) and the
 * RegelHet. A name from the law, a yes or no,
 * a decimal as a chronolexogram holds it, an unknown value (RFC-036), and a
 * decision held as a value.
 */
import type { InjectionKey } from 'vue';
import { isUnknown, missingFacts } from '../values';

/** A name from the law readable: `laatste_verlofdag` → `laatste verlofdag`. */
export const leesbaar = (naam: unknown): string => String(naam).replaceAll('_', ' ');

/**
 * What a number field accepts, as a Dutch reader writes a number: a comma
 * before the fraction, and a point between groups of three digits ("30.000",
 * "1.234,56"). A single point before one, two or more than three digits is
 * the fraction too ("3.5", "12.50"), as a keyboard without a comma types it,
 * and so is a point after a lone zero ("0.125").
 * Anchored, as the `match` of nldd-validation-item is not.
 */
export const GETAL = '^\\s*-?([1-9][0-9]{0,2}(\\.[0-9]{3})+(,[0-9]+)?|[0-9]+([.,][0-9]+)?)\\s*$';

/**
 * A typed number as a number, read the Dutch way (`GETAL`): "30.000" is
 * thirty thousand, not thirty, and "1.234,56" is 1234.56. Undefined for an
 * empty text and for a text that is no number.
 */
export function leesGetal(invoer: string): number | undefined {
  const t = invoer.trim();
  if (!new RegExp(GETAL).test(t)) return undefined;
  const groepen = /^-?[1-9][0-9]{0,2}(\.[0-9]{3})+(,[0-9]+)?$/.test(t);
  return Number((groepen ? t.replaceAll('.', '') : t).replace(',', '.'));
}

/** `verlof verleend` → `Verlof verleend`. */
export const hoofdletter = (tekst: string): string => tekst.charAt(0).toUpperCase() + tekst.slice(1);

/** Regelwerken that go by their abbreviation everywhere. */
const AFKORTINGEN: Record<string, string> = {
  algemene_wet_bestuursrecht: 'Awb',
  besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw: 'BABW',
};

/**
 * `Verlof verleend` → `verlof verleend`, to go on within a sentence. An
 * abbreviation keeps its capitals: one in capitals (`BSN`), and one from
 * `AFKORTINGEN` (`Awb`).
 */
export function kleineLetter(tekst: string): string {
  const woord = tekst.split(/\s/, 1)[0] ?? '';
  if (Object.values(AFKORTINGEN).includes(woord) || !/^\p{Lu}\p{Ll}/u.test(tekst)) return tekst;
  return tekst.charAt(0).toLowerCase() + tekst.slice(1);
}

/**
 * The name of a regelwerk: its abbreviation, the name it carries itself
 * (`naamVan`, from the case), or its `$id` readable with a capital. A name
 * that refers to a value of the regelwerk (`'#wet_naam'`) is no name.
 */
export function wetNaam(wet: string, naamVan?: (wet: string) => string | null | undefined): string {
  const afkorting = AFKORTINGEN[wet];
  if (afkorting) return afkorting;
  const naam = naamVan?.(wet);
  if (naam && !naam.startsWith('#')) return naam;
  return hoofdletter(leesbaar(wet));
}

// A kind or variant of another regelwerk, written in full (schema v0.10.0):
// `<$id>#<NAAM>`, such as `algemene_wet_bestuursrecht#AFWIJZING`.
const VOLLE_NAAM = /^([a-z0-9_]+)#([A-Z][A-Z0-9_]*)$/;

// An article reference of the same shape: an article numbered with one
// letter and digits (`B1`), or in Roman numerals (`II`, `IV`).
const ARTIKELNUMMER = /^(?:[A-Z][0-9]+|M{0,4}(?:CM|CD|D?C{0,3})(?:XC|XL|L?X{0,3})(?:IX|IV|V?I{0,3}))$/;

/**
 * A kind or variant written in full as its regelwerk and its short name:
 * `algemene_wet_bestuursrecht#AFWIJZING` → `{ wet: 'algemene_wet_bestuursrecht',
 * naam: 'AFWIJZING' }`. Null for anything else: a short name, and an article
 * reference whose number has the same capitals (`<regelwerk>#B1`,
 * `<regelwerk>#II`).
 */
export function volleNaam(v: unknown): { wet: string; naam: string } | null {
  const m = typeof v === 'string' ? VOLLE_NAAM.exec(v) : null;
  return m && !ARTIKELNUMMER.test(m[2]!) ? { wet: m[1]!, naam: m[2]! } : null;
}

/**
 * A kind or variant as a reader sees it: a full name as its short name with
 * its regelwerk as a label, `algemene_wet_bestuursrecht#AFWIJZING` →
 * `AFWIJZING (Awb)`, the regelwerk named by `noem`. A short name, which the
 * regelwerk at hand declares itself (`TOEKENNING`), and any other text stay
 * as they are.
 */
export function soortNaam(v: string, noem: (wet: string) => string = (wet) => wetNaam(wet)): string {
  const vol = volleNaam(v);
  return vol ? `${vol.naam} (${noem(vol.wet)})` : v;
}

/**
 * The name of a fact in words, by the last part of its address:
 * `beleid_x#5#advies_uitgebracht` → `Advies uitgebracht`. An act of a kind
 * goes by that kind, which the law writes in capitals: `beleid_x#5#AFGIFTE`
 * → `Afgifte`.
 */
export function feitNaam(feit: string): string {
  const naam = feit.split('#').at(-1) ?? feit;
  return hoofdletter(leesbaar(naam === naam.toUpperCase() ? naam.toLowerCase() : naam));
}

/** `leerplichtwet_1969`, `13a` → `Leerplichtwet 1969 artikel 13a`. */
export const artikelNaam = (wet: string, artikel: string, naamVan?: (wet: string) => string | null | undefined): string =>
  `${wetNaam(wet, naamVan)} artikel ${artikel}`;

/**
 * The article a field rests on (`basis`, `<regelwerk>#<article>`) in words:
 * `algemene_wet_bestuursrecht#4:2` → `Awb artikel 4:2`. A basis without `#`
 * is already words and stays as it is.
 */
export function basisNaam(basis: string, naamVan?: (wet: string) => string | null | undefined): string {
  const i = basis.indexOf('#');
  return i < 0 ? basis : artikelNaam(basis.slice(0, i), basis.slice(i + 1), naamVan);
}

/**
 * How the form fields name the article they rest on (`VeldInvoer`,
 * `OordeelKeuze`). An app that names a regelwerk its own way, such as by the
 * name a case gives it, provides its own; without it they use `basisNaam`.
 */
export const BASIS_NAAM: InjectionKey<(basis: string) => string> = Symbol('basisNaam');

/** An outcome readable: `true` → `ja`, `false` → `nee`. */
export const jaNee = (v: unknown): string => (v === true ? 'ja' : v === false ? 'nee' : String(v));

/**
 * A number that is not an integer, as a chronolexogram holds it:
 * `{"__decimal": "12.5"}`, or `{"__fraction": "1/3"}` when no finite decimal
 * holds it.
 */
export type Decimaal = { __decimal: string } | { __fraction: string };

/** Whether `v` is a number that is not an integer, as a chronolexogram holds it. */
export const isDecimaal = (v: unknown): v is Decimaal =>
  v !== null &&
  typeof v === 'object' &&
  Object.keys(v).length === 1 &&
  ('__decimal' in v || '__fraction' in v);

/** The text a stored number holds: its digits, or its fraction. */
export const decimaalTekst = (v: Decimaal): string => ('__decimal' in v ? v.__decimal : v.__fraction);

/**
 * A stored number as a JavaScript number; a fraction as a double close to it.
 * The division is done on whole numbers of any size, because a numerator and
 * a denominator can each be beyond the range of a double while their quotient
 * is not, and the quotient keeps 64 significant bits whatever its size.
 */
export function decimaalGetal(v: Decimaal): number {
  if ('__decimal' in v) return Number(v.__decimal);
  const [tellerTekst, noemerTekst] = v.__fraction.split('/');
  if (tellerTekst === undefined || noemerTekst === undefined) throw new Error(`not a fraction: ${v.__fraction}`);
  const teller = BigInt(tellerTekst);
  const noemer = BigInt(noemerTekst);
  if (teller === 0n) return 0;
  const grootte = teller < 0n ? -teller : teller;
  const bits = (x: bigint): number => x.toString(2).length;
  // Scale by a power of two so the whole-number quotient has 64 bits.
  const schaal = 64 - (bits(grootte) - bits(noemer));
  const quotient =
    schaal >= 0 ? (grootte << BigInt(schaal)) / noemer : grootte / (noemer << BigInt(-schaal));
  // Scale back in two halves, so neither factor leaves the range of a double
  // while the product is still inside it.
  const helft = Math.trunc(schaal / 2);
  const waarde = (Number(quotient) / 2 ** helft) / 2 ** (schaal - helft);
  return teller < 0n ? -waarde : waarde;
}

/** A decision held as a value (`{basis, fields, findings, outputs}`). */
export interface Besluitwaarde {
  basis: string;
  fields: Record<string, unknown>;
  findings: Record<string, unknown>;
  outputs: Record<string, unknown>;
}

/**
 * Whether `v` is a decision held as a value, such as the judgment holds when
 * the court provides in the case itself (Awb 8:72, third paragraph, under b).
 */
export const isBesluitwaarde = (v: unknown): v is Besluitwaarde => {
  if (v === null || typeof v !== 'object') return false;
  const o = v as Record<string, unknown>;
  return (
    typeof o.basis === 'string' &&
    ['fields', 'findings', 'outputs'].every((k) => o[k] !== null && typeof o[k] === 'object')
  );
};

/**
 * A value readable: a decimal as its number, a kind or variant written in
 * full as its short name (`soortNaam`), a decision held as a value as
 * its basis with its outputs (a decision in those the same, in brackets), an
 * unknown value (RFC-036) as unknown with what it misses, the rest as JSON.
 */
export function waarde(v: unknown): string {
  if (isDecimaal(v)) return decimaalTekst(v);
  if (volleNaam(v)) return soortNaam(v as string);
  if (isUnknown(v)) {
    // As the editor (outputFormat.ts) and the demo (format.ts) write it, each
    // name once: the engine may report one fact from two laws.
    const ontbreekt = [...new Set(missingFacts(v).map((f) => leesbaar(f.name)))];
    return ontbreekt.length ? `onbekend (ontbreekt: ${ontbreekt.join(', ')})` : 'onbekend';
  }
  if (isBesluitwaarde(v)) {
    const uitvoer = Object.entries(v.outputs).map(([naam, w]) => {
      const tekst = waarde(w);
      return `${leesbaar(naam)}: ${isBesluitwaarde(w) ? `(${tekst})` : tekst}`;
    });
    return [`besluit onder ${v.basis}`, ...uitvoer].join('; ');
  }
  return JSON.stringify(v);
}

/** A value from the chain in words: yes, no, a date or a number. */
export function toon(v: unknown): string {
  if (v === true) return 'ja';
  if (v === false) return 'nee';
  if (v == null) return 'geen waarde';
  if (Array.isArray(v)) return v.length ? v.map((x) => toon(x)).join(', ') : 'geen';
  if (typeof v === 'object' && 'basis' in v) return `een besluit onder ${String((v as { basis: unknown }).basis)}`;
  if (typeof v === 'string') return soortNaam(v);
  return waarde(v);
}

/** Fields without the empty ones (`undefined`): a submission leaves those out. */
export const zonderLeeg = (velden: Record<string, unknown>): Record<string, unknown> =>
  Object.fromEntries(Object.entries(velden).filter(([, v]) => v !== undefined));
