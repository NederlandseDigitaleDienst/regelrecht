// What a form shows, from what the server derives from the law (`velden`)
// and what the UI spec of the case says of each field (`systeem`,
// `verborgen`, `teksten`, `volgorde`). Nothing here names a field of a case:
// without a UI spec every field the law asks is on the form, in the order
// of the law and named after the regelwerk, and the UI spec only orders,
// groups, names, fills or hides.
import { hoofdletter, leesbaar, zonderLeeg } from '@regelrecht/frontend-shared/chronolex/waarden';
import { tegenBesluit } from '@regelrecht/frontend-shared/chronolex/voorinvulling';
import { artikelNaam, omschrijving, waardeTekst } from './keten';
import type { Casus, Controleuitkomst, Gram, Indieningsvorm, Systeemvulling, Toon, Veld, Veldtekst, Voorwaarde, Vormen } from './types';

/** A field as a screen shows it. */
export interface Schermveld {
  veld: Veld;
  /** The name on the screen: the UI spec's `label`, or the field's name. */
  label: string;
  /** The line under it: the UI spec's `help`, or nothing. */
  help: string;
  /** The heading of the group it stands under: the UI spec's `group`, or none. */
  groep: string;
  /** A yes and a no in words (`when_true`, `when_false`), where the UI spec gives them. */
  ja?: string;
  nee?: string;
  /** The lines its input shows (`lines`), where the UI spec gives them. */
  regels?: number;
  /**
   * A yes-or-no the form of a party asks as one checkbox (`widget:
   * checkbox`), also where the law lets it be empty and with a help line
   * under it. Unchecked to start, whatever a source prefills; unchecked is no.
   */
  vinkje?: boolean;
  /**
   * A yes-or-no the form asks as a question with the answers yes and no
   * (`widget: choice`), neither chosen to start with.
   */
  keuze?: boolean;
  /** The shape of the field's value (`format`), where the UI spec gives one. */
  vorm?: string;
}

/**
 * `veld` as a screen shows it, with the texts the UI spec gives it. A form
 * speaks to whoever fills it in; a screen that shows a recorded submission
 * (`stuk`) takes the UI spec's `record` texts, and the form's where it gives
 * none. A form names itself in `formulier`, its kind first and then its
 * article, such as `['decision', 'wet#107']`: the texts the UI spec gives the
 * field on that kind of form and on that form (`on_form`) go over its own, the
 * form's own over its kind's.
 */
export function schermveld(veld: Veld, teksten: Vormen['teksten'] = {}, stuk = false, formulier: string[] = []): Schermveld {
  const eigen: Veldtekst = teksten?.[veld.naam] ?? {};
  const hier = formulier.map((f) => eigen.on_form?.[f]).filter((t) => !!t);
  // The server leaves out what the UI spec does not give, so a key `record` lacks keeps the form's.
  const tekst: Veldtekst = stuk ? { ...eigen, ...eigen.record } : Object.assign({}, eigen, ...hier);
  return {
    // The article a field comes from, in words for the screen, such as `Awb artikel 4:2`.
    veld: veld.basis ? { ...veld, basis: artikelNaam(veld.basis) } : veld,
    label: tekst.label ?? hoofdletter(leesbaar(veld.naam)),
    help: tekst.help ?? '',
    groep: tekst.group ?? '',
    ja: tekst.when_true,
    nee: tekst.when_false,
    regels: eigen.lines,
    ...(eigen.widget === 'checkbox' && veld.type === 'boolean' ? { vinkje: true } : {}),
    ...(eigen.widget === 'choice' && veld.type === 'boolean' ? { keuze: true } : {}),
  };
}

/** The field `naam` of a record as a screen that shows it names it, where the law's own description is not at hand. */
export const kaalSchermveld = (naam: string, teksten: Vormen['teksten'] = {}): Schermveld =>
  schermveld({ naam, type: null }, teksten, true);

/**
 * The value `v` of the field `naam` of a record in words, as it stands on its
 * own in a row: a yes or no as the UI spec names it (under `record`, else on
 * the form), an article as a screen names one (`names_article`, such as the
 * decision an application asks for: "Wet X artikel 12"), anything else
 * as `waardeTekst` does, with a capital.
 */
export function stukWaarde(naam: string, v: unknown, teksten: Vormen['teksten'] = {}, noem?: (id: string) => string | undefined): string {
  const t = teksten?.[naam];
  const ja = t?.record?.when_true ?? t?.when_true;
  const nee = t?.record?.when_false ?? t?.when_false;
  if (v === true && ja) return ja;
  if (v === false && nee) return nee;
  // An article, such as the decision an application asks for: by its name, not its id.
  if (t?.names_article && typeof v === 'string' && v.includes('#')) return artikelNaam(v);
  return hoofdletter(waardeTekst(v, noem));
}

/** The fields the login fills: those the system fills without a value or a source. */
export const doorInloggen = (vorm: Indieningsvorm): Set<string> =>
  new Set(
    Object.entries(vorm.systeem ?? {})
      .filter(([, hoe]) => (hoe.soort ? hoe.soort === 'inloggen' : !('waarde' in hoe) && !hoe.bron))
      .map(([naam]) => naam),
  );

/**
 * The field of the form `vorm` that holds the applicant's name: the one the
 * UI spec marks as such (`display_name`, given here as `weergavenaam`) when
 * the form has it, else the one the login fills with the name (`inlog:
 * naam`), if the form has one.
 */
export function naamVeld(vorm: Indieningsvorm | undefined, weergavenaam?: string | null): string | undefined {
  if (weergavenaam && vorm?.velden.some((v) => v.naam === weergavenaam)) return weergavenaam;
  return Object.entries(vorm?.systeem ?? {}).find(([, hoe]) => hoe.soort === 'inloggen' && hoe.inlog === 'naam')?.[0];
}

/**
 * Whether a submission is an application: one that refers to no other
 * record. An objection or an appeal refers to the decision it contests.
 */
export function isAanvraag(g: Gram): boolean {
  return !g.refers_to && !g.received;
}

/**
 * What a submission asks for, in words: for the case's own application the
 * title of the case; for anything else, such as an objection, its kind before
 * that title.
 */
export function gevraagd(g: Gram, casus: Casus): string {
  const soort = omschrijving(g, casus, 'indiening');
  if (!casus.titel) return soort;
  return isAanvraag(g) ? casus.titel : `${soort} ${casus.titel.toLowerCase()}`;
}

/**
 * The applicant's name a submission carries, in the field the UI spec marks
 * as the name or that its form has the login fill ([`naamVeld`]); else the
 * name on the record it links to (`refers_to`, `after`,
 * `received`), however many links away: an objection is about the decision
 * on an application, and that application holds the name.
 */
export function aanvragerNaam(g: Gram, vormen: Vormen | null | undefined, grammen: Gram[]): string | undefined {
  const opId = new Map(grammen.map((x) => [x.id, x]));
  const gezien = new Set<string>();
  const wachtrij = [g];
  for (let x = wachtrij.shift(); x; x = wachtrij.shift()) {
    if (gezien.has(x.id)) continue;
    gezien.add(x.id);
    const veld = naamVeld(vormen?.indieningen[x.basis], vormen?.weergavenaam);
    const naam = veld ? x.fields?.[veld] : undefined;
    if (typeof naam === 'string' && naam.trim()) return naam.trim();
    for (const id of [x.refers_to, x.after, x.received?.id]) {
      const volgende = id ? opId.get(id) : undefined;
      if (volgende) wachtrij.push(volgende);
    }
  }
  return undefined;
}

/**
 * What a submission is called on a list and on its own screen: what it asks
 * for and who asks it, `Gehandicaptenparkeerkaart · P. Voorbeeld`. What it
 * asks for alone when no name is known.
 */
export function indieningTitel(g: Gram, casus: Casus, vormen: Vormen | null | undefined, grammen: Gram[] = []): string {
  const wat = gevraagd(g, casus);
  const naam = aanvragerNaam(g, vormen, grammen);
  return naam ? `${wat} · ${naam}` : wat;
}

/** `<regelwerk>#<article>#<name>` without its last part: the article of a rule or a fact. */
export const artikelVan = (bron: string): string => bron.split('#').slice(0, 2).join('#');

/**
 * Where the value of a field the system fills comes from, as a line under
 * it: the login, the clock, a fixed value, the decision the law names, the
 * means of login, or the article of the rule whose outcome it is.
 */
export function herkomst(hoe: Systeemvulling): string {
  if (hoe.bron) return `Volgt uit ${artikelNaam(artikelVan(hoe.bron))}.`;
  switch (hoe.soort) {
    case 'datum':
      return 'De dag van indiening, volgens de klok van het systeem.';
    case 'gevraagd_besluit':
      return 'Het besluit dat de wet bij deze aanvraag noemt.';
    case 'verwezen':
      return 'Het besluit waarover deze aanvraag gaat.';
    case 'inlogmiddel':
      return 'Het middel waarmee de aanvrager inlogde.';
    case 'waarde':
      return 'Hetzelfde bij elke aanvraag.';
    default:
      return 'waarde' in hoe && hoe.soort !== 'inloggen' ? 'Hetzelfde bij elke aanvraag.' : 'Uit de inlog van de aanvrager.';
  }
}

/** A field of the application form: one the applicant fills, or one the system fills, shown as it is filled. */
export interface Formulierveld extends Schermveld {
  /**
   * Set when the system fills the field: its value and where it comes from.
   * With `aanpasbaar` it is a prefill (`fill: {from}`): the applicant may
   * change it, and the form sends it as theirs.
   */
  systeem?: { waarde: unknown; herkomst: string; aanpasbaar?: boolean };
  /** Set on an input of a field the screen asks in parts: the law field it answers, and the part. */
  deel?: { veld: string; naam: string; autocomplete?: string; keyboard?: string; width?: string };
  /** The form does not submit without it (`required` in the UI spec); a part of such a field is too. */
  verplicht?: boolean;
  /** Set on the checkbox that confirms the prefill of a field (`confirm_prefill`): that field. */
  bevestigt?: string;
}

/** How the applicant confirms a prefill, per prefilled field (`confirm_prefill`, given as `bevestig_voorinvulling`). */
export type Bevestigingen = NonNullable<Vormen['bevestig_voorinvulling']>;

/**
 * The confirmations of prefills the form of `vorm` asks: per prefilled field
 * that has a value and a `confirm_prefill`, the key the checkbox holds its
 * value under (the field `as`, else one of its own), the fields it confirms
 * (the field and `with`), and whether it is checked in `waarden`.
 */
export function bevestigingen(
  vorm: Indieningsvorm | undefined,
  spec: Vormen['bevestig_voorinvulling'] = {},
  waarden: Record<string, unknown> = {},
): { veld: string; sleutel: string; velden: string[]; bevestigd: boolean }[] {
  const voorgevuld = vorm?.voorgevuld ?? {};
  return Object.entries(spec ?? {})
    .filter(([veld]) => voorgevuld[veld]?.waarde != null && vorm?.velden.some((v) => v.naam === veld))
    .map(([veld, b]) => {
      const sleutel = b.as || `${veld}.bevestigd`;
      return { veld, sleutel, velden: [veld, ...(b.with ?? [])], bevestigd: waarden[sleutel] === true };
    });
}

/** The key a part of `veld` holds its value under, which is no field of the law. */
export const deelsleutel = (veld: string, deel: string): string => `${veld}.${deel}`;

/** `veld` as the screen asks it: itself, or one input per part the UI spec names. */
function metDelen(veld: Formulierveld, delen: Vormen['delen'] = {}): Formulierveld[] {
  const stukken = delen?.[veld.veld.naam];
  if (!stukken?.length) return [veld];
  return stukken.map((d) => ({
    ...veld,
    veld: { ...veld.veld, naam: deelsleutel(veld.veld.naam, d.naam) },
    label: d.label ?? d.naam,
    help: d.help ?? '',
    regels: undefined,
    deel: { veld: veld.veld.naam, naam: d.naam, autocomplete: d.autocomplete, keyboard: d.keyboard, width: d.width },
  }));
}

/** Fields under one heading, as the UI spec groups them (`group`); a field without one has no heading. */
export interface Veldgroep<V = Formulierveld> {
  titel: string;
  velden: V[];
}

/** The application form of `vorm`: its fields in groups, and those of them the applicant fills. */
export interface Aanvraagformulier {
  groepen: Veldgroep[];
  /** The fields the applicant fills: a part of a field is one of them. */
  invullen: Formulierveld[];
}

/**
 * `velden` in the order the UI spec names them (`volgorde`); a field it does
 * not name follows, in the order it came in. `naam` gives a field's name.
 */
export function opVolgorde<V extends { naam: string }>(velden: V[], volgorde?: string[]): V[];
export function opVolgorde<V>(velden: V[], volgorde: string[] | undefined, naam: (v: V) => string): V[];
export function opVolgorde<V>(
  velden: V[],
  volgorde: string[] = [],
  // The overloads above make a caller without `naam` pass fields that have one.
  naam: (v: V) => string = (v) => (v as { naam: string }).naam,
): V[] {
  const plek = (v: V) => {
    const i = volgorde.indexOf(naam(v));
    return i < 0 ? volgorde.length : i;
  };
  return velden
    .map((v, i) => ({ v, i }))
    .sort((a, b) => plek(a.v) - plek(b.v) || a.i - b.i)
    .map(({ v }) => v);
}

/**
 * `velden`, already in order, under the headings of their groups. A group
 * stands where its first field stands, and every later field of it joins it
 * there, so an order that interrupts a group never shows its heading twice.
 * A field without a group stays where it stands, under no heading.
 */
export function inGroepen<V extends { groep: string }>(velden: V[]): Veldgroep<V>[] {
  const groepen: Veldgroep<V>[] = [];
  for (const veld of velden) {
    const laatste = groepen[groepen.length - 1];
    const groep = veld.groep ? groepen.find((g) => g.titel === veld.groep) : laatste?.titel === '' ? laatste : undefined;
    if (groep) groep.velden.push(veld);
    else groepen.push({ titel: veld.groep, velden: [veld] });
  }
  return groepen;
}

/** `velden` of a form in the order of the UI spec, under the headings of its groups. */
export const geordend = <V extends Schermveld>(velden: V[], volgorde?: string[]): Veldgroep<V>[] =>
  inGroepen(opVolgorde(velden, volgorde, (s) => s.veld.naam));

/**
 * Per field of the application `vorm` that the system fills, where its value
 * comes from ([`herkomst`]): for a screen that shows a recorded application.
 */
export const herkomsten = (vorm: Indieningsvorm | undefined): Record<string, string> =>
  Object.fromEntries(Object.entries(vorm?.systeem ?? {}).map(([naam, hoe]) => [naam, herkomst(hoe)]));

/**
 * [`herkomsten`] for a screen that shows one recorded submission: only a
 * value a rule derived, with the article of that rule, which a decider may
 * want to follow. The rest says how the form works (the login, the clock, a
 * value that is the same on every submission) and nothing about this one.
 */
export const herkomstenOpStuk = (vorm: Indieningsvorm | undefined): Record<string, string> =>
  Object.fromEntries(Object.entries(vorm?.systeem ?? {}).flatMap(([naam, hoe]) => (hoe.bron ? [[naam, herkomst(hoe)]] : [])));

/**
 * The application form of `vorm`. Every field of the law but those the UI
 * spec hides, in the order of the UI spec and under the headings of its
 * groups. The applicant fills a field the system does not; a field the
 * system fills shows read-only with the value the server will record (the
 * server gives it to a citizen with the forms), or for the login field the
 * identifier of the login (`identiteit`), and where that value comes from.
 * The form never sends such a field ([`aanvraagVelden`]). A field the UI
 * spec requires (`verplicht`) the applicant has to fill, every part of it.
 */
export function aanvraagformulier(
  vorm: Indieningsvorm,
  teksten: Vormen['teksten'] = {},
  identiteit: string | null = null,
  volgorde: string[] = [],
  delen: Vormen['delen'] = {},
  verplicht: Vormen['verplicht'] = [],
  bewerkt: ReadonlySet<string> = new Set(),
  bevestigen: { spec?: Vormen['bevestig_voorinvulling']; waarden?: Record<string, unknown> } = {},
): Aanvraagformulier {
  const systeem = vorm.systeem ?? {};
  const voorgevuld = vorm.voorgevuld ?? {};
  const verborgen = vorm.verborgen ?? [];
  const inloggen = doorInloggen(vorm);
  const teBevestigen = bevestigingen(vorm, bevestigen.spec, bevestigen.waarden);
  const prefills = Object.fromEntries(Object.entries(voorgevuld).map(([naam, v]) => [naam, v.waarde]));
  const velden: Formulierveld[] = opVolgorde(
    vorm.velden.filter((v) => !verborgen.includes(v.naam)),
    volgorde,
  ).flatMap((v): Formulierveld[] => {
    const hoe = systeem[v.naam];
    const veld: Formulierveld = schermveld(v, teksten, false, ['application', vorm.basis]);
    const voor = voorgevuld[v.naam];
    // A prefill the applicant confirms (`confirm_prefill`): a checkbox with
    // the prefilled value in its text, where the field stands. Checked, the
    // form sends the prefill; unchecked, the field and those confirmed with
    // it are inputs, and the field itself is required. They start empty, or
    // with the prefill where the checkbox starts checked (`checked`,
    // [`voorgevuldeWaarden`]).
    const bevestiging = teBevestigen.find((b) => b.velden.includes(v.naam));
    if (!hoe && bevestiging) {
      const eigen: Formulierveld = verplicht?.includes(v.naam) || bevestiging.veld === v.naam ? { ...veld, verplicht: true } : veld;
      const invoer = bevestiging.bevestigd ? [] : [eigen];
      if (bevestiging.veld !== v.naam) return invoer;
      const b = bevestigen.spec?.[v.naam];
      const vinkje: Formulierveld = {
        veld: { naam: bevestiging.sleutel, type: 'boolean', mag_leeg: false, basis: veld.veld.basis },
        label: ingevuld(b?.label, prefills) ?? `${veld.label}: ${waardeTekst(voor?.waarde)}. Dit klopt nog.`,
        help: b?.help ?? '',
        groep: veld.groep,
        vinkje: true,
        bevestigt: v.naam,
      };
      return [vinkje, ...invoer];
    }
    // A prefill with a value shows as known, read-only with its source, until
    // the applicant chooses to change it (UI pattern edit-in-a-sheet). Not a
    // checkbox: a statement is made by checking it, never by a prefill.
    if (!hoe && voor && voor.waarde != null && !bewerkt.has(v.naam) && !veld.vinkje) {
      const bron = voor.bron ? ` uit ${artikelNaam(artikelVan(voor.bron))}` : '';
      return [{ ...veld, systeem: { waarde: voor.waarde, herkomst: `Vooringevuld${bron}; u kunt het aanpassen.`, aanpasbaar: true } }];
    }
    if (!hoe) return [verplicht?.includes(v.naam) ? { ...veld, verplicht: true } : veld];
    const ruw = 'waarde' in hoe ? hoe.waarde : inloggen.has(v.naam) && !hoe.inlog ? identiteit : undefined;
    // The decision the application asks for is an article: named, not its id. The form does not send it.
    const waarde = hoe.soort === 'gevraagd_besluit' && typeof ruw === 'string' && ruw.includes('#') ? artikelNaam(ruw) : ruw;
    return [{ ...veld, systeem: { waarde, herkomst: herkomst(hoe) } }];
  })
    .flatMap((v) => (v.systeem ? [v] : metDelen(v, delen)));
  return { groepen: inGroepen(velden), invullen: velden.filter((v) => !v.systeem) };
}

/**
 * A text of the UI spec with `{naam}` for the value of the field `naam` in
 * `waarden`, such as the opening sentence of a form (`intro`). A number
 * stands as it is, so a year reads 2028; any other value as `waardeTekst`
 * says it. Undefined when a field it names has no value (yet): a sentence
 * with a hole reads worse than the screen's own.
 */
export function ingevuld(sjabloon: string | null | undefined, waarden: Record<string, unknown>): string | undefined {
  if (!sjabloon) return undefined;
  let compleet = true;
  const tekst = sjabloon.replace(/\{([^{}\s]+)\}/g, (_, naam: string) => {
    const w = waarden[naam];
    if (w === undefined || w === null || (typeof w === 'string' && !w.trim())) {
      compleet = false;
      return '';
    }
    return typeof w === 'number' ? String(w) : waardeTekst(w);
  });
  return compleet ? tekst : undefined;
}

/** A row of what is already known: the field, and the fields its button opens, if it has one. */
export interface Bekenderij {
  veld: Formulierveld;
  /** The fields the button "Aanpassen" on this row opens: the field itself, or every field of its set (`edit_with`). */
  aanpassen?: string[];
}

/**
 * What is already known (`velden`, each with `systeem`, already in order),
 * one list per `group` in the order of the fields, the fields without a group
 * in one list without a heading. A set the applicant changes together
 * (`samen`, `edit_with`: per field the others) stands together where its first
 * field stands, in that field's list, with one button on its first row that
 * opens every field of it; a prefill outside a set has a button of its own.
 */
export function bekendeLijsten(velden: Formulierveld[], samen: Vormen['samen_aanpassen'] = {}): Veldgroep<Bekenderij>[] {
  const aanpasbaar = new Map(velden.filter((v) => v.systeem?.aanpasbaar).map((v) => [v.veld.naam, v]));
  const setVan = new Map<string, string[]>();
  for (const [veld, met] of Object.entries(samen ?? {})) {
    const set = [veld, ...met].filter((n) => aanpasbaar.has(n));
    if (set.length > 1) for (const n of set) setVan.set(n, set);
  }
  const lijsten: Veldgroep<Bekenderij>[] = [];
  const lijst = (titel: string) => {
    let l = lijsten.find((x) => x.titel === titel);
    if (!l) lijsten.push((l = { titel, velden: [] }));
    return l;
  };
  const geplaatst = new Set<string>();
  for (const v of velden) {
    if (geplaatst.has(v.veld.naam)) continue;
    const set = setVan.get(v.veld.naam);
    const l = lijst(v.groep);
    if (!set) {
      geplaatst.add(v.veld.naam);
      l.velden.push({ veld: v, ...(v.systeem?.aanpasbaar ? { aanpassen: [v.veld.naam] } : {}) });
      continue;
    }
    // The set in the order of the fields, from here.
    const leden = velden.filter((x) => set.includes(x.veld.naam));
    leden.forEach((x, i) => {
      geplaatst.add(x.veld.naam);
      l.velden.push({ veld: x, ...(i === 0 ? { aanpassen: leden.map((y) => y.veld.naam) } : {}) });
    });
  }
  return lijsten;
}

/** The message of a check under a field (`check`): how it sounds and what it says. */
export interface Controlemelding {
  toon: Toon;
  tekst: string;
}

/** The variant of `nldd-banner` for the tone of a message: it went well, it says something, it warns, or something is wrong. */
const VARIANTEN = { success: 'success', info: 'neutral', warning: 'warning', error: 'critical' } as const satisfies Record<Toon, string>;
export const meldingVariant = (toon: Toon) => VARIANTEN[toon];

/** What the rules of the checks gave, and on which fields of the form (`POST /api/formulier/systeem`). */
export interface Gecontroleerd {
  velden: Record<string, unknown>;
  uitkomsten: Record<string, Controleuitkomst>;
}

const leeg = (w: unknown) => w === undefined || w === null || (typeof w === 'string' && !w.trim()) || (Array.isArray(w) && !w.length);

/**
 * Per field a rule checks (`controles`), the message the form shows under it
 * now. `nu` are the fields as the form would send them now ([`aanvraagVelden`]),
 * `gerekend` what the rules gave and on what. A field without a value shows
 * nothing. An outcome counts while the field still holds what it was computed
 * on, so a message does not speak of a value the applicant has since changed;
 * until the new one is in, and while the rule gives nothing, the field shows
 * the check's `pending` text, if any. A value without a message shows
 * nothing. `{naam}` in a text is the value of that field in `bekend` (what
 * the form holds and the system fills); a text that names a field without a
 * value leaves that field out. A message only says something: it never stops
 * a submission.
 */
export function controlemeldingen(
  controles: Vormen['controles'] = {},
  nu: Record<string, unknown> = {},
  gerekend?: Gecontroleerd,
  bekend: Record<string, unknown> = nu,
): Record<string, Controlemelding> {
  // Every value the text names that the form holds; one it does not hold drops out, with the space before it.
  const tekst = (sjabloon: string) =>
    sjabloon
      .replace(/\{([^{}\s]+)\}/g, (_, naam: string) => ingevuld(`{${naam}}`, bekend) ?? '')
      .replace(/\s+([.,;:!?])/g, '$1')
      .replace(/\s+/g, ' ')
      .trim();
  const uit: Record<string, Controlemelding> = {};
  for (const [veld, c] of Object.entries(controles ?? {})) {
    const waarde = nu[veld];
    if (leeg(waarde)) continue;
    const actueel = gerekend && JSON.stringify(gerekend.velden[veld]) === JSON.stringify(waarde);
    const uitkomst = actueel ? gerekend.uitkomsten[veld]?.waarde : undefined;
    if (uitkomst === undefined || uitkomst === null) {
      if (c.pending) uit[veld] = { toon: 'info', tekst: tekst(c.pending) };
      continue;
    }
    const sleutel = typeof uitkomst === 'string' ? uitkomst : typeof uitkomst === 'boolean' || typeof uitkomst === 'number' ? String(uitkomst) : undefined;
    const m = sleutel === undefined ? undefined : c.messages[sleutel];
    if (m) uit[veld] = { toon: m.tone, tekst: tekst(m.text) };
  }
  return uit;
}

/**
 * Whether the form shows the field `naam` with the values it holds now: a
 * field the UI spec shows on a condition (`visible_when`) while the field it
 * names holds the value it names, and only while that field shows itself; a
 * field without a condition always. An empty value counts as `null`.
 */
export function zichtbaar(naam: string, voorwaarden: Vormen['voorwaarden'] = {}, waarden: Record<string, unknown> = {}, gezien: string[] = []): boolean {
  const v = voorwaarden?.[naam];
  if (!v) return true;
  // A loop of conditions shows nothing of it rather than hang the form.
  if (gezien.includes(naam)) return false;
  return geldt(v, waarden) && zichtbaar(v.field, voorwaarden, waarden, [...gezien, naam]);
}

/**
 * Whether the condition `als` of the UI spec holds on `waarden`: the field it
 * names holds the value it names. An empty value counts as `null`.
 */
export const geldt = (als: Voorwaarde, waarden: Record<string, unknown> = {}): boolean =>
  JSON.stringify(waarden[als.field] ?? null) === JSON.stringify(als.equals ?? null);

/**
 * What the form starts with besides its empty fields: the value of every
 * prefill (`voorgevuld`), but for a checkbox (`widget: checkbox` in
 * `teksten`), which starts unchecked whatever a source gives, and for a field
 * whose prefill the applicant confirms (`bevestigen`): its input starts empty,
 * and the confirmation sends the prefill ([`aanvraagVelden`]). A confirmation
 * that starts checked (`checked`) is checked here, and its fields keep their
 * prefill, so that unchecked they are inputs that hold it, to change.
 */
export const voorgevuldeWaarden = (
  vorm: Indieningsvorm | undefined,
  teksten: Vormen['teksten'] = {},
  bevestigen: Vormen['bevestig_voorinvulling'] = {},
): Record<string, unknown> => {
  const teBevestigen = bevestigingen(vorm, bevestigen);
  const aan = teBevestigen.filter((b) => bevestigen?.[b.veld]?.checked);
  const leegTeBeginnen = new Set(teBevestigen.filter((b) => !aan.includes(b)).flatMap((b) => b.velden));
  return {
    ...Object.fromEntries(
      Object.entries(vorm?.voorgevuld ?? {})
        .filter(([naam, v]) => v.waarde != null && teksten?.[naam]?.widget !== 'checkbox' && !leegTeBeginnen.has(naam))
        .map(([naam, v]) => [naam, v.waarde]),
    ),
    ...Object.fromEntries(aan.map((b) => [b.sleutel, true])),
  };
};

/**
 * The fields of a submission against the decision `besluit`, as the screen
 * shows them (`tegenBesluit`): without what the decision or its announcement
 * in `dossier` already holds.
 */
export const tegenBesluitVelden = (
  vorm: Indieningsvorm,
  besluit: Partial<Pick<Gram, 'id' | 'basis' | 'outputs' | 'fields'>>,
  teksten: Vormen['teksten'],
  dossier: Gram[] = [],
): Schermveld[] =>
  tegenBesluit(vorm.velden, besluit, dossier).map((v) => schermveld(v, teksten, false, ['application', vorm.basis]));

/**
 * What a form starts with: a yes-or-no the law requires, or one the UI spec
 * asks as a checkbox, starts at no, as an untouched checkbox shows it. Every
 * other field starts empty, and one the law lets be empty may stay so; so
 * does a question with yes and no (`widget: choice`), which nobody answered.
 */
export function beginwaarden(velden: Schermveld[]): Record<string, unknown> {
  return Object.fromEntries(
    velden.filter((s) => s.veld.type === 'boolean' && !s.keuze && (!s.veld.mag_leeg || s.vinkje)).map((s) => [s.veld.naam, false]),
  );
}

/**
 * Per question with yes and no the law requires (`widget: choice`) that
 * `waarden` leaves unanswered, what the form says under it.
 */
export function onbeantwoord(velden: Formulierveld[], waarden: Record<string, unknown>): Record<string, string> {
  return Object.fromEntries(
    velden.filter((s) => s.keuze && !s.systeem && !s.veld.mag_leeg && typeof waarden[s.veld.naam] !== 'boolean').map((s) => [s.veld.naam, 'Kies ja of nee']),
  );
}

/**
 * The fields of an application as the server takes them: the form's values
 * without the empty ones, with the prefill of each field the applicant
 * confirmed (`bevestigen`), without any field the form does not show on its
 * condition (`voorwaarden`), and without any field the system fills, which
 * the server fills itself and refuses from the request.
 */
export function aanvraagVelden(
  vorm: Indieningsvorm,
  waarden: Record<string, unknown>,
  delen: Vormen['delen'] = {},
  voorwaarden: Vormen['voorwaarden'] = {},
  bevestigen: Vormen['bevestig_voorinvulling'] = {},
): Record<string, unknown> {
  const uit: Record<string, unknown> = zonderLeeg(waarden);
  // A confirmed prefill sends what the source gave, for the field and those
  // confirmed with it; the checkbox itself only where the law asks a field of
  // its name, so the chronicle records the confirmation.
  for (const b of bevestigingen(vorm, bevestigen, waarden)) {
    if (b.bevestigd) {
      for (const naam of b.velden) {
        const w = vorm.voorgevuld?.[naam]?.waarde;
        if (w != null) uit[naam] = w;
        else delete uit[naam];
      }
    }
    if (!vorm.velden.some((v) => v.naam === b.sleutel)) delete uit[b.sleutel];
  }
  // A field the form does not show now ([`zichtbaar`]) is no answer, whatever it held before.
  for (const naam of Object.keys(voorwaarden ?? {})) {
    if (zichtbaar(naam, voorwaarden, waarden)) continue;
    delete uit[naam];
    for (const d of delen?.[naam] ?? []) delete uit[deelsleutel(naam, d.naam)];
  }
  // A field the screen asks in parts holds its value per part; the law asks
  // one, so the parts join in the order the UI spec names them.
  for (const [veld, stukken] of Object.entries(delen ?? {})) {
    const samen = stukken
      .map((d) => uit[deelsleutel(veld, d.naam)])
      .filter((w) => w !== undefined && w !== null && String(w).trim() !== '')
      .map((w) => String(w).trim())
      .join(', ');
    for (const d of stukken) delete uit[deelsleutel(veld, d.naam)];
    if (samen) uit[veld] = samen;
  }
  for (const naam of Object.keys(vorm.systeem ?? {})) delete uit[naam];
  return uit;
}
