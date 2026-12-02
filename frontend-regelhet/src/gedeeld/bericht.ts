/**
 * A record as a message to the citizen, by the template of the source (`berichten.rs` on the server, RFC-059). What
 * a message says follows from executing the law: a decision shows its outputs and every output of every hook on its
 * stage BEKENDMAKING, which the server checks have a place in the template. The template gives each output a place,
 * an element of the design system, a heading and words, and per value of an output a phrase; this module fills
 * those in from the record and knows no article and no legal phrase. What does not hold for this one record, such as
 * a value the template has no words for or an output the engine could not determine, is listed (`schendingen`); a
 * screen shows it and does not send the message.
 */
import { longDate } from './datum';
import { kaalSchermveld, stukWaarde } from './formulier';
import { artikelNaam, isBesluit, rolVan } from './keten';
import type { Berichtenspec, Gram, Rol, Stand, Template, Templatedeel, Uitvoeruitleg, Vormen, Waarom } from './types';

/** One step of the chain of a decision, as `waarom` gives it. */
type Stap = NonNullable<Waarom['keten']>[number];

/** `tekst` with a capital. */
const hoofdletter = (tekst: string): string => tekst.charAt(0).toUpperCase() + tekst.slice(1);

/** A field or output and its value, in words. */
export interface Berichtregel {
  naam: string;
  label: string;
  waarde: string;
  toelichting?: string;
}

/** A table of a message: an output whose value is a list of rows. */
export interface Berichttabel {
  kolommen: string[];
  rijen: string[][];
}

/** One part of the message as a screen shows it. */
export interface Berichtonderdeel {
  /** The output it shows, or the first of several. */
  id: string;
  titel?: string;
  /** The element of the design system that shows it. */
  nldd: string;
  alineas: string[];
  regels: Berichtregel[];
  tabel: Berichttabel | null;
}

/** Where the message stands: a concept before the decision, laid down, or made known by sending it. */
export type Berichtstatus = 'concept' | 'vastgesteld' | 'bekendgemaakt';

/** What does not hold for this message: what, and on what. */
export interface Schending {
  soort: 'geen_tekst' | 'onbepaald' | 'sleutel_zonder_waarde' | 'geen_keten' | 'spec';
  tekst: string;
}

/** The message as a screen shows it. */
export interface Berichtmodel {
  soort: string;
  naam: string;
  onderwerp: string;
  afzender: string;
  ondertekenaar?: string;
  geadresseerde: string[];
  datum: string;
  kenmerk: string;
  aanhef?: string;
  slot?: string;
  status: Berichtstatus;
  /** The way the message goes, from the output the template names (`kanaal`), and its name in the house style. */
  kanaal: { code: string; naam: string } | null;
  onderdelen: Berichtonderdeel[];
  schendingen: Schending[];
  /** The text in the band on top of the letter: the sender, never a logo (`briefhoofd.lint`). */
  lint?: string;
  /** The return address over the address block (`briefhoofd.retouradres`). */
  retouradres?: string;
  /** The lines of the footer (`briefhoofd.voettekst`). */
  voettekst?: string[];
  /** The day of the submission the message answers ("Uw brief van"). */
  uwBriefVan?: string;
  /** Set on a message read from the fact of sending: when it went, the hash, what it replaced, the fact. */
  verzonden?: { op: string; hash: string; vervangt: string | null; feit: string };
}

/** What a message is made from. */
export interface Berichtbronnen {
  gram: Gram;
  rol: Rol | undefined;
  vormen: Vormen | null;
  /** The records the reader may see, to find the submission the record answers. */
  grammen?: Gram[];
  /** Why the decision came out so (`waarom`), with its chain. */
  waarom?: Waarom | null;
  /** What a submission gives under its own article and the hooks on it (`uitkomsten`). */
  uitkomsten?: Record<string, unknown> | null;
  /** The name of the cell that wrote the record. */
  afzender: string;
  /** A preview: nothing recorded yet. */
  concept?: boolean;
}

/**
 * The template of `gram` in `spec`: for a decision the one of its article, for a submission the one of the article
 * that establishes it, for a fact the one of that fact. A record without one has no message: there is no fallback.
 */
export function templateVoor(gram: Gram, rol: Rol | undefined, spec?: Berichtenspec | null): Template | undefined {
  return spec?.templates?.find((t) =>
    rol === 'besluit'
      ? t.besluit === gram.basis
      : rol === 'indiening'
        ? t.indiening === gram.basis
        : rol === 'vastlegging' && t.feit === `${gram.basis}#${gram.fact ?? ''}`,
  );
}

/**
 * The records `gram` answers or is about, nearest first: what it refers to
 * or received, or the submission a fact names (`aanvraag`), up the chain.
 */
function voorgangers(gram: Gram, grammen: Gram[]): Gram[] {
  const uit: Gram[] = [];
  const gezien = new Set<string>([gram.id]);
  let g: Gram | undefined = gram;
  while (g) {
    const ouder: unknown = g.received?.id ?? g.refers_to ?? g.fields?.aanvraag;
    const volgende: Gram | undefined = typeof ouder === 'string' ? grammen.find((x) => x.id === ouder) : undefined;
    if (!volgende || gezien.has(volgende.id)) break;
    gezien.add(volgende.id);
    uit.push(volgende);
    g = volgende;
  }
  return uit;
}

/** What the law says of each output, over every form: decisions and submissions alike. */
function uitlegVan(vormen: Vormen | null): Record<string, Uitvoeruitleg> {
  const uit: Record<string, Uitvoeruitleg> = {};
  for (const v of Object.values(vormen?.indieningen ?? {})) Object.assign(uit, v.uitleg ?? {});
  for (const v of Object.values(vormen?.besluiten ?? {})) Object.assign(uit, v.uitleg ?? {});
  return uit;
}

/** An amount in eurocent as a message writes it: `€ 19.136,00`. */
export const euro = (cent: number): string =>
  new Intl.NumberFormat('nl-NL', { style: 'currency', currency: 'EUR' }).format(cent / 100);

/** Whether `v` is a value the engine could not determine. */
const onbepaald = (v: unknown): boolean => typeof v === 'object' && v !== null && '__unknown' in v;

/** Whether `v` says something: not empty, and not a value the engine could not determine. */
const zegtIets = (v: unknown): boolean => v !== null && v !== undefined && v !== '' && !onbepaald(v);

/** Whether `v` is a decision as a value (`decision`): an object with its article and its outputs. */
const isBesluitwaarde = (v: unknown): v is { basis?: string; outputs: Record<string, unknown> } =>
  typeof v === 'object' && v !== null && 'outputs' in v && typeof (v as { outputs: unknown }).outputs === 'object';

/** A reference to an article, `<regelwerk>#<article>`, as the law writes it. */
const ARTIKEL = /^[a-z0-9_]+#[^#\s]+$/;

/**
 * The chain of a decision as the content of its statement of reasons (Awb 3:47 in the corpus of the poc): per term
 * that was filled, its value and who filled it, a policy by its article. Generic over every chain; no article is
 * named here.
 */
function ketenregels(keten: Stap[] | undefined, inWoorden: (naam: string, v: unknown) => string, label: (naam: string) => string): Berichtregel[] {
  const uit: Berichtregel[] = [];
  const loop = (stappen: Stap[]) => {
    for (const s of stappen) {
      if (s.soort === 'begrip' && s.naam && s.ingevuld_door && !uit.some((r) => r.naam === s.naam)) {
        const door = s.ingevuld_door as unknown;
        const regeling = typeof door === 'object' && door !== null && 'regulation' in door ? (door as { regulation: { law_id: string; article: string } }).regulation : null;
        uit.push({
          naam: s.naam,
          label: label(s.naam),
          waarde: inWoorden(s.naam, s.waarde),
          toelichting: regeling
            ? `Volgens ${artikelNaam(`${regeling.law_id}#${regeling.article}`)}`
            : door === 'finding'
              ? 'Zo hebben wij het vastgesteld'
              : undefined,
        });
      }
      loop(s.stappen ?? []);
    }
  };
  loop(keten ?? []);
  return uit;
}

/**
 * The message of the record `gram` by the template `template`: per part the output it shows with the words the
 * template gives for it, every key in braces filled from the record, and what does not hold for this record.
 * `null` for a message about a submission that the output named under `volgt_uit` does not send.
 */
export function maakBericht(template: Template, b: Berichtbronnen, spec?: Berichtenspec | null): Berichtmodel | null {
  const { gram, vormen } = b;
  const huisstijl = spec?.tekstlaag;
  const grammen = b.grammen ?? [];
  const eerder = voorgangers(gram, grammen);
  const indieningen = Object.values(vormen?.indieningen ?? {});
  const aanvraag = eerder.find((g) => indieningen.some((v) => v.basis === g.basis && v.soort === g.kind)) ?? eerder.at(-1);
  const uitleg = uitlegVan(vormen);
  const schendingen: Schending[] = [];
  const meld = (s: Schending) => {
    if (!schendingen.some((x) => x.soort === s.soort && x.tekst === s.tekst)) schendingen.push(s);
  };

  /** The value of an output or field: the outputs of the record, what its submission gives, its fields, the records it answers. */
  const waarde = (naam: string): unknown => {
    const bronnen = [gram.outputs, b.uitkomsten ?? undefined, gram.fields, gram.findings, ...eerder.map((g) => g.fields)];
    const gevonden = bronnen.find((x) => x && naam in x);
    return gevonden?.[naam];
  };
  if (template.volgt_uit && waarde(template.volgt_uit) !== true) return null;

  const label = (naam: string) => kaalSchermveld(naam, vormen?.teksten).label;
  /** A value as a message writes it: by its kind and by what the law says of it, never by its meaning. */
  const inWoorden = (naam: string, v: unknown): string => {
    const u = uitleg[naam];
    if (typeof v === 'number' && (u?.eenheid === 'eurocent' || (u?.type === 'amount' && !u?.eenheid))) return euro(v);
    if (typeof v === 'string' && /^\d{4}-\d{2}-\d{2}$/.test(v)) return longDate(v);
    if (typeof v === 'string' && ARTIKEL.test(v)) return artikelNaam(v);
    if (typeof v === 'string') return v;
    return stukWaarde(naam, v, vormen?.teksten);
  };
  /** The keys in braces in `tekst`, each the value of an output in words, or a visible gap and a violation. */
  const vul = (tekst: string): string =>
    tekst.replace(/\{([A-Za-z0-9_]+)\}/g, (_, naam: string) => {
      const v = waarde(naam);
      if (onbepaald(v)) {
        meld({ soort: 'onbepaald', tekst: `De wet gaf geen waarde voor '${naam}'; zo gaat het bericht niet uit.` });
        return `[${naam} onbepaald]`;
      }
      if (!zegtIets(v)) {
        meld({ soort: 'sleutel_zonder_waarde', tekst: `De tekst noemt {${naam}}, maar de vastlegging geeft er geen waarde voor.` });
        return `[${naam} ontbreekt]`;
      }
      return inWoorden(naam, v);
    });
  /** The phrase of `tekst` for the value `v`: its own when it is one text, else the one for that value. */
  const zinBij = (tekst: Record<string, string>, naam: string, v: unknown): string => {
    const sleutel = String(v);
    const zin = tekst[sleutel];
    if (zin !== undefined) return zin;
    meld({ soort: 'geen_tekst', tekst: `Het template heeft geen tekst voor '${naam}' met de waarde ${sleutel}.` });
    return `[geen tekst voor ${naam}: ${sleutel}]`;
  };
  /** A value shown as fields: a decision by its outputs, another object by its entries, a value as itself. */
  const regelsVan = (naam: string, v: unknown): Berichtregel[] => {
    const rij = (n: string, w: unknown): Berichtregel[] =>
      zegtIets(w) ? [{ naam: n, label: label(n), waarde: inWoorden(n, w), toelichting: uitleg[n]?.beschrijving ?? undefined }] : [];
    if (isBesluitwaarde(v)) return Object.entries(v.outputs).flatMap(([n, w]) => rij(n, w));
    if (typeof v === 'object' && v !== null && !Array.isArray(v)) return Object.entries(v).flatMap(([n, w]) => rij(n, w));
    return rij(naam, v);
  };
  const tabelVan = (v: unknown[]): Berichttabel => {
    const rijen = v.filter((r): r is Record<string, unknown> => typeof r === 'object' && r !== null);
    const kolommen = [...new Set(rijen.flatMap((r) => Object.keys(r)))];
    return { kolommen: kolommen.map((k) => hoofdletter(label(k))), rijen: rijen.map((r) => kolommen.map((k) => (zegtIets(r[k]) ? inWoorden(k, r[k]) : ''))) };
  };

  const onderdeel = (d: Templatedeel): Berichtonderdeel | null => {
    const namen = typeof d.toont === 'string' ? [d.toont] : d.toont;
    const eerste = namen[0] ?? '';
    const deel: Berichtonderdeel = { id: eerste, titel: d.kop, nldd: d.nldd, alineas: [], regels: [], tabel: null };
    for (const n of namen) {
      if (onbepaald(waarde(n))) meld({ soort: 'onbepaald', tekst: `De wet gaf geen waarde voor '${n}'; zo gaat het bericht niet uit.` });
    }
    if (namen.length > 1) {
      deel.regels = namen.flatMap((n) => regelsVan(n, waarde(n)));
      return deel.regels.length ? deel : null;
    }
    const v = waarde(eerste);
    // An output the record does not hold at all is a gap, not "nothing to say": a hook that did not fire.
    if (v === undefined) {
      meld({ soort: 'sleutel_zonder_waarde', tekst: `De vastlegging heeft geen output '${eerste}'.` });
      return null;
    }
    // An output the law left undetermined is reported above; it gets no phrase.
    if (onbepaald(v)) return deel;
    // An output that is null asks no place: the hook says there is nothing to communicate.
    if (!zegtIets(v)) return null;
    if (typeof d.tekst === 'string') deel.alineas.push(vul(d.tekst));
    else if (d.tekst) {
      const zin = zinBij(d.tekst, eerste, v);
      if (zin === '') return null;
      deel.alineas.push(vul(zin));
    }
    if (d.uit === 'keten') {
      // The chain is the content of this part, such as the statement of reasons: without it the part would go out
      // empty. A chain that could not be fetched is a violation, never an empty part.
      if (!b.waarom?.keten) {
        meld({ soort: 'geen_keten', tekst: `De onderbouwing van het besluit ontbreekt, dus '${d.kop ?? eerste}' blijft leeg; zo gaat het bericht niet uit.` });
      }
      deel.regels = ketenregels(b.waarom?.keten, inWoorden, label);
    }
    else if (!d.tekst) {
      if (Array.isArray(v)) deel.tabel = tabelVan(v);
      else deel.regels = regelsVan(eerste, v);
    }
    return deel;
  };
  const onderdelen = template.delen.map(onderdeel).filter((o): o is Berichtonderdeel => o !== null);

  const kanaalcode = template.kanaal ? waarde(template.kanaal) : undefined;
  const kanaal = typeof kanaalcode === 'string' ? { code: kanaalcode, naam: huisstijl?.kanalen?.[kanaalcode] ?? kanaalcode } : null;
  if (template.kanaal && !kanaal) {
    meld({ soort: 'sleutel_zonder_waarde', tekst: `Het bericht zegt niet langs welke weg het gaat: '${template.kanaal}' heeft geen waarde.` });
  }
  const onderwerpV = template.onderwerp ? waarde(template.onderwerp.toont) : undefined;
  const onderwerp =
    template.onderwerp && zegtIets(onderwerpV)
      ? vul(zinBij(template.onderwerp.tekst, template.onderwerp.toont, onderwerpV))
      : template.titel;
  const geadresseerde = (template.geadresseerde ?? [])
    .map((n) => waarde(n))
    .filter((v): v is string => typeof v === 'string' && v !== '');
  const rol = template.ondertekenaar ? huisstijl?.afzender?.rollen?.[template.ondertekenaar] : undefined;
  const afzender = huisstijl?.afzender?.organisatie ?? b.afzender;
  return {
    soort: template.id,
    naam: template.naam ?? template.titel,
    onderwerp: b.concept ? `Concept: ${onderwerp}` : onderwerp,
    afzender,
    ondertekenaar: rol,
    geadresseerde,
    datum: longDate(gram.recorded_on),
    kenmerk: gram.id.slice(0, 8).toUpperCase(),
    aanhef: template.aanhef,
    slot: template.slot,
    status: b.concept ? 'concept' : 'vastgesteld',
    kanaal,
    onderdelen,
    schendingen,
    lint: huisstijl?.briefhoofd?.lint ?? afzender,
    retouradres: huisstijl?.briefhoofd?.retouradres,
    voettekst: huisstijl?.briefhoofd?.voettekst,
    uwBriefVan: aanvraag ? longDate(aanvraag.recorded_on) : undefined,
  };
}

/** SHA-256 of `tekst` (UTF-8), in hexadecimal: the hash of the frozen view of a message. */
export function sha256(tekst: string): string {
  const k = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01,
    0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc,
    0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147,
    0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08,
    0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
    0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
  ];
  const h = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
  const bytes = Array.from(new TextEncoder().encode(tekst));
  const lengte = bytes.length * 8;
  bytes.push(0x80);
  while (bytes.length % 64 !== 56) bytes.push(0);
  for (let i = 7; i >= 0; i--) bytes.push(Math.floor(lengte / 2 ** (8 * i)) & 0xff);
  const r = (x: number, n: number) => (x >>> n) | (x << (32 - n));
  const w = new Array<number>(64).fill(0);
  for (let o = 0; o < bytes.length; o += 64) {
    for (let i = 0; i < 16; i++) {
      w[i] = (bytes[o + 4 * i]! << 24) | (bytes[o + 4 * i + 1]! << 16) | (bytes[o + 4 * i + 2]! << 8) | bytes[o + 4 * i + 3]!;
    }
    for (let i = 16; i < 64; i++) {
      const s0 = r(w[i - 15]!, 7) ^ r(w[i - 15]!, 18) ^ (w[i - 15]! >>> 3);
      const s1 = r(w[i - 2]!, 17) ^ r(w[i - 2]!, 19) ^ (w[i - 2]! >>> 10);
      w[i] = (w[i - 16]! + s0 + w[i - 7]! + s1) | 0;
    }
    let [a, b, c, d, e, f, g, hh] = h as [number, number, number, number, number, number, number, number];
    for (let i = 0; i < 64; i++) {
      const t1 = (hh + (r(e, 6) ^ r(e, 11) ^ r(e, 25)) + ((e & f) ^ (~e & g)) + k[i]! + w[i]!) | 0;
      const t2 = ((r(a, 2) ^ r(a, 13) ^ r(a, 22)) + ((a & b) ^ (a & c) ^ (b & c))) | 0;
      hh = g;
      g = f;
      f = e;
      e = (d + t1) | 0;
      d = c;
      c = b;
      b = a;
      a = (t1 + t2) | 0;
    }
    [a, b, c, d, e, f, g, hh].forEach((x, i) => (h[i] = (h[i]! + x) | 0));
  }
  return h.map((x) => (x >>> 0).toString(16).padStart(8, '0')).join('');
}

/** A message as it was sent: its frozen content and the hash of it, as the fact of sending records them. */
export interface Bevroren {
  inhoud: string;
  hash: string;
}

/**
 * The message `model` frozen for sending: the message as the citizen reads it now, as text, and the hash of that
 * text. Sending is the step that makes it known, so the frozen message is no concept and stands as made known;
 * a later change of the spec, the text layer or the record does not change it.
 */
export function bevries(model: Berichtmodel): Bevroren {
  const inhoud = JSON.stringify({ ...model, status: 'bekendgemaakt', onderwerp: model.onderwerp.replace(/^Concept: /, '') });
  return { inhoud, hash: sha256(inhoud) };
}

/**
 * The fields of the fact of sending (`verzending.feit`) for the message `model` of the record `gram`: the kind of
 * message, the record, the channel, the day, the frozen content and its hash, what it replaces, and the further
 * fields the spec names (`verzending.velden`, each a field of the record or of the records it answers).
 */
export function verzendvelden(
  model: Berichtmodel,
  gram: Gram,
  grammen: Gram[],
  spec: Berichtenspec,
  dag: string,
  vervangt?: string | null,
): Record<string, unknown> {
  const { inhoud, hash } = bevries(model);
  const eerder = voorgangers(gram, grammen);
  const extra = Object.fromEntries(
    Object.entries(spec.verzending?.velden ?? {}).map(([naam, bron]) => {
      const veld = bron.veld;
      const waarde = veld ? [gram.fields, gram.findings, ...eerder.map((g) => g.fields)].map((x) => x?.[veld]).find(zegtIets) : undefined;
      return [naam, waarde ?? null];
    }),
  );
  return {
    ...extra,
    berichtsoort: model.soort,
    vastlegging: gram.id,
    kanaal: model.kanaal?.code ?? null,
    verzonden_op: dag,
    inhoud,
    hash,
    vervangt: vervangt ?? null,
  };
}

/** Whether `gram` is a fact of sending or forwarding under `spec` (`verzending`). */
export function isVerzending(gram: Gram, spec?: Berichtenspec | null): boolean {
  const v = spec?.verzending;
  if (!v || !gram.fact) return false;
  const feit = `${gram.basis}#${gram.fact}`;
  if (feit === v.feit || feit === v.doorsturen) return true;
  // The receipt of a forwarded message: a fact of the same article that holds the frozen content.
  return !!v.doorsturen && gram.basis === v.doorsturen.split('#').slice(0, 2).join('#') && typeof gram.fields?.inhoud === 'string';
}

/** The bottom sheet of the letter about a record, over whatever is open: `#bericht/<id>` (BriefSheet.vue). */
export const BERICHT = '#bericht/';
export const berichtHash = (id: string) => `${BERICHT}${id}`;

/**
 * Whether a letter about `gram` is read apart from its page: a fact
 * of sending, or a record other than a decision that the message spec writes
 * about, such as the acknowledgement of an application. A decision is not one:
 * its page is the letter that makes it known.
 */
export function heeftBrief(gram: Gram, stand: Pick<Stand, 'rollen'>, spec?: Berichtenspec | null): boolean {
  if (isVerzending(gram, spec)) return true;
  return !isBesluit(gram, stand) && !!templateVoor(gram, rolVan(gram, stand), spec);
}

/** The hash of a frozen message as a short label, as the screens show it beside the letter. */
export function kortHash(hash: string): string {
  return hash.slice(0, 12);
}

/**
 * Whether `gram` holds a frozen message ([`Bevroren`]): a fact of sending or forwarding under `spec`, or a record
 * that carries the frozen content and its hash, such as the receipt of a forwarded message.
 */
export function houdtBevrorenBericht(gram: Gram, spec?: Berichtenspec | null): boolean {
  return isVerzending(gram, spec) || (typeof gram.fields?.inhoud === 'string' && typeof gram.fields?.hash === 'string');
}

/**
 * The fields of `gram` for a list of what it holds. A record that holds a frozen message ([`houdtBevrorenBericht`])
 * is shown with its letter, which renders the content, so the list leaves the content out and keeps the hash as a
 * short label: it shows the letter is frozen. Any other record, and one whose content no letter can be read from,
 * keeps its fields as they are.
 */
export function lijstvelden(gram: Gram, spec?: Berichtenspec | null): Record<string, unknown> {
  const velden = gram.fields ?? {};
  if (!houdtBevrorenBericht(gram, spec) || !verzondenBericht(gram)) return velden;
  const bevroren: Record<keyof Bevroren, (waarde: unknown) => unknown> = {
    inhoud: () => undefined,
    hash: (waarde) => (typeof waarde === 'string' ? kortHash(waarde) : waarde),
  };
  return Object.fromEntries(
    Object.entries(velden)
      .map(([naam, waarde]) => [naam, naam in bevroren ? bevroren[naam as keyof Bevroren](waarde) : waarde] as const)
      .filter(([, waarde]) => waarde !== undefined),
  );
}

/** The facts of sending of the record `id` among `grammen`, oldest first; the last one stands. */
export function verzendingenVan(id: string, grammen: Gram[], spec?: Berichtenspec | null): Gram[] {
  return grammen
    .filter((g) => isVerzending(g, spec) && g.fields?.vastlegging === id)
    .sort((a, b) => (a.recorded_on < b.recorded_on ? -1 : a.recorded_on > b.recorded_on ? 1 : 0));
}

/**
 * The message as it was sent, from the fact `gram` that holds it: its frozen content, never rebuilt. With the day
 * it went, the hash and what it replaced. Content that no longer matches its hash is shown with a violation.
 */
export function verzondenBericht(gram: Gram): Berichtmodel | null {
  const inhoud = gram.fields?.inhoud;
  if (typeof inhoud !== 'string') return null;
  let model: Berichtmodel;
  try {
    model = JSON.parse(inhoud) as Berichtmodel;
  } catch {
    return null;
  }
  const hash = String(gram.fields?.hash ?? '');
  model.verzonden = {
    op: String(gram.fields?.verzonden_op ?? gram.recorded_on),
    hash,
    vervangt: typeof gram.fields?.vervangt === 'string' ? gram.fields.vervangt : null,
    feit: gram.id,
  };
  if (sha256(inhoud) !== hash) {
    model.schendingen = [
      ...(model.schendingen ?? []),
      { soort: 'spec', tekst: 'De inhoud van het verzonden bericht klopt niet met de hash die bij het verzenden werd vastgelegd.' },
    ];
  }
  return model;
}
