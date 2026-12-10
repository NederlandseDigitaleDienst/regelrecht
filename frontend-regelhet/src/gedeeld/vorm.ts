// The shape of what a field holds (`format` in the UI spec, given as
// `veldvorm`): an e-mail address, an IBAN, or an amount in euros. A form
// shows what is wrong under the field and does not submit while a value has
// another shape. A shape is a row of `VORMEN`: a new one, such as a postcode,
// is a function that reads a text. A shape this screen does not know is left
// to the server.
//
// The text shapes follow the server rule for rule
// (packages/poc-chronolexografie/src/ui_spec/vorm.rs), which refuses a
// submission that holds another shape. An amount in euros (`euro`) is the
// exception: only the screens of an invulhulp convert it, so the server never
// sees it. It is typed in euros, with at most two decimals, and held as the
// whole number of eurocent the engine counts in; a screen shows it in euros
// (`inWoorden`). The factor of 100 is that of eurocent: the server refuses
// `format: euro` on a field the law gives another unit than `eurocent`. A
// submission form converts nothing (`opIndiening`): its prefill and its
// record stay in eurocent.
import { isDecimaal, decimaalGetal } from '@regelrecht/frontend-shared/chronolex/waarden';
import { euro as euroTekst } from './bericht';
import type { Vormen, Wetswaarde } from './types';

/** A text read as a shape: the value as a record holds it, or what is wrong with it. */
export type Gelezen = { waarde: string | number } | { fout: string };

const EMAIL_LOKAAL = /^[A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]+$/;
const DOMEINLABEL = /^[A-Za-z0-9]([A-Za-z0-9-]*[A-Za-z0-9])?$/;
const EMAIL_FOUT = 'Geen geldig e-mailadres, zoals naam@voorbeeld.nl';

/**
 * A strict, simple e-mail address: one `@`, before it letters, digits and the
 * usual signs without a dot at either end or two in a row, after it a domain
 * of at least two labels, the last one letters only.
 */
function email(tekst: string): Gelezen {
  const adres = tekst.trim();
  const delen = adres.split('@');
  const [lokaal, domein] = delen;
  if (delen.length !== 2 || adres.length > 254 || !lokaal || lokaal.length > 64 || !domein) return { fout: EMAIL_FOUT };
  if (!EMAIL_LOKAAL.test(lokaal) || lokaal.startsWith('.') || lokaal.endsWith('.') || lokaal.includes('..')) return { fout: EMAIL_FOUT };
  const labels = domein.split('.');
  if (labels.length < 2 || !labels.every((l) => l.length <= 63 && DOMEINLABEL.test(l))) return { fout: EMAIL_FOUT };
  if (!/^[A-Za-z]{2,}$/.test(labels.at(-1) ?? '')) return { fout: EMAIL_FOUT };
  return { waarde: adres };
}

/** How long the IBAN of a country is, by its country code (the IBAN registry of SWIFT). */
const IBAN_LENGTES: Record<string, number> = {
  AD: 24, AE: 23, AL: 28, AT: 20, AZ: 28, BA: 20, BE: 16, BG: 22, BH: 22, BI: 27, BR: 29, BY: 28, CH: 21, CR: 22,
  CY: 28, CZ: 24, DE: 22, DJ: 27, DK: 18, DO: 28, EE: 20, EG: 29, ES: 24, FI: 18, FK: 18, FO: 18, FR: 27, GB: 22,
  GE: 22, GI: 23, GL: 18, GR: 27, GT: 28, HR: 21, HU: 28, IE: 22, IL: 23, IQ: 23, IS: 26, IT: 27, JO: 30, KW: 30,
  KZ: 20, LB: 28, LC: 32, LI: 21, LT: 20, LU: 20, LV: 21, LY: 25, MC: 27, MD: 24, ME: 22, MK: 19, MN: 20, MR: 27,
  MT: 31, MU: 30, NI: 28, NL: 18, NO: 15, OM: 23, PK: 24, PL: 28, PS: 29, PT: 25, QA: 29, RO: 24, RS: 22, RU: 33,
  SA: 24, SC: 31, SD: 18, SE: 24, SI: 19, SK: 24, SM: 27, SO: 23, ST: 25, SV: 28, TL: 23, TN: 24, TR: 26, UA: 29,
  VA: 22, VG: 24, XK: 20, YE: 30,
};

/**
 * An IBAN: a country code, the length of that country, two check digits, and
 * the check of ISO 7064 (the number with its first four characters moved to
 * the end and each letter read as 10 to 35 leaves 1 when divided by 97).
 * Spaces are left out and letters become capitals.
 */
function iban(tekst: string): Gelezen {
  const nummer = tekst.replace(/\s+/g, '').toUpperCase();
  if (!/^[A-Z0-9]*$/.test(nummer)) return { fout: 'Een IBAN bestaat alleen uit letters en cijfers' };
  const land = nummer.slice(0, 2);
  const lengte = Object.hasOwn(IBAN_LENGTES, land) ? IBAN_LENGTES[land] : undefined;
  if (!lengte) return { fout: 'Een IBAN begint met een landcode, zoals NL' };
  if (nummer.length !== lengte) return { fout: `Een IBAN uit ${land} heeft ${lengte} tekens, dit zijn er ${nummer.length}` };
  if (!/^\d\d$/.test(nummer.slice(2, 4))) return { fout: 'Na de landcode van een IBAN staan twee controlecijfers' };
  let rest = 0;
  for (const teken of nummer.slice(4) + nummer.slice(0, 4)) {
    const cijfer = parseInt(teken, 36);
    rest = (rest * (cijfer > 9 ? 100 : 10) + cijfer) % 97;
  }
  return rest === 1 ? { waarde: nummer } : { fout: 'Dit IBAN klopt niet: controleer of u het goed hebt overgenomen' };
}

/**
 * An amount in euros, with a comma or a point before at most two decimals,
 * held as the whole number of eurocent: `12,50` is 1250.
 */
function euro(tekst: string): Gelezen {
  const bedrag = tekst.trim().replace(',', '.');
  if (!/^-?\d+(\.\d{1,2})?$/.test(bedrag)) return { fout: "Een bedrag in euro's, met hoogstens twee cijfers achter de komma, zoals 12,50" };
  return { waarde: Math.round(Number(bedrag) * 100) };
}

/** Every shape by the name the UI spec gives it. */
export const VORMEN = { email, iban, euro } satisfies Record<string, (tekst: string) => Gelezen>;

/**
 * A value of the shape `vorm` as a screen writes it: an amount in eurocent
 * in euros, `€ 1.330,84`. Undefined for any other shape or value, which a
 * screen writes as it writes every value.
 */
export function inWoorden(vorm: string | undefined, waarde: unknown): string | undefined {
  if (vorm !== 'euro') return undefined;
  const cent = typeof waarde === 'number' ? waarde : isDecimaal(waarde) ? decimaalGetal(waarde) : undefined;
  return cent === undefined ? undefined : euroTekst(cent);
}

/** The function that reads the shape the UI spec names `vorm`, if this screen knows it. */
const lezer = (vorm: string): ((tekst: string) => Gelezen) | undefined =>
  Object.hasOwn(VORMEN, vorm) ? VORMEN[vorm as keyof typeof VORMEN] : undefined;

const leeg = (w: unknown) => w === undefined || w === null || (typeof w === 'string' && !w.trim());

/**
 * Per field of `velden` with a shape (`veldvorm`) whose value has another
 * shape, what is wrong with it. A field without a value has none to check:
 * whether it may stay empty is `required`'s to say.
 */
export function vormfouten(veldvorm: Vormen['veldvorm'], velden: Record<string, unknown>): Record<string, string> {
  const uit: Record<string, string> = {};
  for (const [naam, vorm] of Object.entries(veldvorm ?? {})) {
    const lees = lezer(vorm);
    const w = velden[naam];
    if (!lees || leeg(w)) continue;
    const gelezen = lees(String(w));
    if ('fout' in gelezen) uit[naam] = gelezen.fout;
  }
  return uit;
}

/** `velden` with each value of a shape as a record holds it, such as an IBAN without spaces. */
export function inVorm(veldvorm: Vormen['veldvorm'], velden: Record<string, unknown>): Record<string, unknown> {
  const uit = { ...velden };
  for (const [naam, vorm] of Object.entries(veldvorm ?? {})) {
    const lees = lezer(vorm);
    if (!lees || leeg(uit[naam])) continue;
    const gelezen = lees(String(uit[naam]));
    if ('waarde' in gelezen) uit[naam] = gelezen.waarde;
  }
  return uit;
}

/**
 * The shapes a submission form holds its fields to: every shape but an amount
 * in euros, which a submission keeps in eurocent, as its prefill and its
 * record do.
 */
export const opIndiening = (veldvorm: Vormen['veldvorm']): Vormen['veldvorm'] =>
  Object.fromEntries(Object.entries(veldvorm ?? {}).filter(([, vorm]) => vorm !== 'euro'));

/** A reference to a value of a regelwerk in a text: `{<regelwerk>#<article>#<name>}`. */
const VERWIJZING = /\{([^{}#\s]+#[^{}#\s]+#[^{}#\s]+)\}/g;

/**
 * A value of a regelwerk as a text writes it: an amount in `unit: eurocent`
 * in euros, as a field with `format: euro` shows it, and a number the Dutch
 * way.
 */
export function wetswaardeTekst(w: Wetswaarde): string {
  const euro = inWoorden(w.eenheid === 'eurocent' ? 'euro' : undefined, w.waarde);
  if (euro !== undefined) return euro;
  return typeof w.waarde === 'number' ? w.waarde.toLocaleString('nl-NL') : String(w.waarde);
}

/**
 * `v` with every reference in its texts (`VERWIJZING`), at any depth,
 * replaced by the value it names (`wetswaarden`), so a label states no
 * amount the law gives. A reference the server did not resolve stays as it
 * is; loading the case refuses one.
 */
export function metWetswaarden<T>(v: T, wetswaarden: Record<string, Wetswaarde> | undefined): T {
  if (!wetswaarden || !Object.keys(wetswaarden).length) return v;
  const vervang = (x: unknown): unknown => {
    if (typeof x === 'string') return x.replace(VERWIJZING, (heel, ref: string) => (wetswaarden[ref] ? wetswaardeTekst(wetswaarden[ref]) : heel));
    if (Array.isArray(x)) return x.map(vervang);
    if (x && typeof x === 'object') return Object.fromEntries(Object.entries(x).map(([k, w]) => [k, vervang(w)]));
    return x;
  };
  return vervang(v) as T;
}

/**
 * `vormen` with the references in the texts of its fields (`teksten`) and of
 * its invulhulpen filled in (`metWetswaarden`). Only those two sections may
 * carry one: they are the ones the server checks when it loads the case.
 */
export function vormenMetWetswaarden<V extends Pick<Vormen, 'teksten' | 'wetswaarden'> & { invulhulpen?: unknown }>(vormen: V): V {
  const { wetswaarden } = vormen;
  return {
    ...vormen,
    teksten: metWetswaarden(vormen.teksten, wetswaarden),
    ...(vormen.invulhulpen === undefined ? {} : { invulhulpen: metWetswaarden(vormen.invulhulpen, wetswaarden) }),
  };
}
