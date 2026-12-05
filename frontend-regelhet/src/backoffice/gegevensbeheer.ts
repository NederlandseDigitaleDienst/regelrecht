// The executor's data as the panel Gegevens keeps it (GegevensView.vue): a
// table of the UI spec with `edit`, its rows the last record per key
// (`latest_per`). To change a row the form records the fact anew with the
// same keys, which show read-only; to add one (`add`), with keys of its own.
// The chronicle keeps every record before, so a change never overwrites one.
// A field under `readonly` shows read-only on a change, as the keys do, and
// is typed on a new row. A field under `derived` is never typed: it shows
// what the server looks up in another record for the fields the form holds,
// with the record that comes from, and the server fills it when it records.
// Nothing here names a fact of a case: the fields come from the law, the
// keys from the UI spec.
import { leesbaar, zonderLeeg } from '@regelrecht/frontend-shared/chronolex/waarden';
import { beginwaarden, schermveld } from '../gedeeld/formulier';
import type { Formulierveld } from '../gedeeld/formulier';
import { longDate } from '../gedeeld/datum';
import { cel, opgezochtTekst, watTekst } from '../gedeeld/tabel';
import type { Afgeleid, Gegevensrij, Gegevenstabel, Handeling, Vormen } from '../gedeeld/types';

/** What the sheet opens on: a table, and the row it changes, or none to add one. */
export interface Gegevenskeuze {
  tabel: Gegevenstabel;
  rij?: Gegevensrij;
}

/** Whether the panel changes a row of `tabel` (`change`): as before unless the UI spec says not, and with `confirm_from` only where it says so. */
export const magWijzigen = (tabel: Gegevenstabel) => tabel.beheer.wijzigen !== false;

/** A row in words, by its keys: what it holds, or for a proposal nobody confirmed what confirming would record. */
export const rijNaam = (tabel: Gegevenstabel, rij: Gegevensrij) => {
  const velden = rij.te_bevestigen?.velden ?? rij.velden;
  return tabel.beheer.sleutels.map((k) => cel(velden[k])).join(', ');
};

/** When a row was recorded, in a line: the day, and how often it was changed; for a proposal nobody confirmed, the day it was proposed. */
export const rijRegel = (r: Gegevensrij) =>
  r.bevestigd === null ? `Voorgesteld op ${longDate(r.op)}` : `${longDate(r.op)}${r.eerder ? ` · ${r.eerder}× eerder gewijzigd` : ''}`;

/** The line under a key of a row that is changed: it stays as it is. */
export const SLEUTEL_HERKOMST = 'De sleutel van deze rij; die blijft gelijk.';
/** The line under a field of a row that a change keeps (`readonly`). */
export const VAST_HERKOMST = 'Dit gegeven van de rij is niet te wijzigen.';

/** What the server looked up for the derived fields of the row in the form, with the names of the cells; nothing before it answered. */
export type Opzoekstand = Afgeleid | null;

/** The fields of the row the derived fields are looked up on (`match` of each `derived`), each once. */
export const zoekvelden = (tabel: Gegevenstabel): string[] => [...new Set(Object.values(tabel.beheer.afgeleid ?? {}).flatMap((l) => Object.values(l.match)))];

/** The line under a derived field: where its value comes from, or why there is none yet. */
function afgeleidHerkomst(naam: string, keuze: Gegevenskeuze, stand: Opzoekstand, label: (veld: string) => string): string {
  const lookup = keuze.tabel.beheer.afgeleid?.[naam];
  const gevonden = stand?.afgeleid[naam];
  if (gevonden) return `${opgezochtTekst(gevonden.herkomst, (c) => stand?.cel_namen[c] ?? c)}. Vult het systeem in bij het vastleggen.`;
  const op = Object.values(lookup?.match ?? {})
    .map(label)
    .join(' en ');
  return stand ? `Niets gevonden bij ${op}.` : `Zoekt het systeem op bij ${op}.`;
}

/**
 * Every field of the fact for the form, as the UI spec names them. On a
 * change the keys of the row and its `readonly` fields show read-only with
 * its values; a derived field shows read-only with what the server looked up
 * (`stand`); a field the system fills shows read-only with what the server
 * records.
 */
export function gegevensvelden(handeling: Handeling, keuze: Gegevenskeuze, teksten?: Vormen['teksten'], stand: Opzoekstand = null): Formulierveld[] {
  const { sleutels, alleen_lezen: vast = [], afgeleid = {} } = keuze.tabel.beheer;
  const systeem = handeling.systeem ?? {};
  const scherm = (naam: string) => handeling.velden.find((v) => v.naam === naam);
  const label = (naam: string) => {
    const veld = scherm(naam);
    return veld ? schermveld(veld, teksten).label.toLowerCase() : naam;
  };
  return handeling.velden.map((veld) => {
    const v: Formulierveld = { ...schermveld(veld, teksten), groep: '' };
    const naam = veld.naam;
    // Until the server answered, a row that is changed shows what it holds.
    if (naam in afgeleid) return { ...v, systeem: { waarde: stand ? stand.afgeleid[naam]?.waarde : keuze.rij?.velden[naam], herkomst: afgeleidHerkomst(naam, keuze, stand, label) } };
    if (keuze.rij && sleutels.includes(naam)) return { ...v, systeem: { waarde: keuze.rij.velden[naam], herkomst: SLEUTEL_HERKOMST } };
    if (keuze.rij && vast.includes(naam)) return { ...v, systeem: { waarde: keuze.rij.velden[naam], herkomst: VAST_HERKOMST } };
    const hoe = systeem[naam];
    if (!hoe) return v;
    return {
      ...v,
      systeem: {
        waarde: hoe.waarde,
        herkomst: hoe.soort === 'datum' ? 'De dag van vastleggen, volgens de klok van het systeem.' : 'Vult het systeem in.',
      },
    };
  });
}

/** What the form starts with: on a change what the row holds, else what an empty form starts with. */
export function gegevensBegin(velden: Formulierveld[], keuze: Gegevenskeuze): Record<string, unknown> {
  const vrij = velden.filter((v) => !v.systeem);
  if (!keuze.rij) return beginwaarden(vrij);
  const rij = keuze.rij.velden;
  return Object.fromEntries(vrij.filter((v) => rij[v.veld.naam] != null).map((v) => [v.veld.naam, rij[v.veld.naam]]));
}

/**
 * The fields the fact is recorded with: what the form holds, on a change with
 * the keys of the row and its `readonly` fields, and without what the system
 * fills or looks up (`derived`), which the server fills itself.
 */
export function teVersturen(waarden: Record<string, unknown>, keuze: Gegevenskeuze, handeling: Handeling): Record<string, unknown> {
  const { sleutels, alleen_lezen: vast = [], afgeleid = {} } = keuze.tabel.beheer;
  const velden = zonderLeeg({ ...waarden });
  if (keuze.rij) {
    for (const k of [...sleutels, ...vast]) {
      if (keuze.rij.velden[k] == null) delete velden[k];
      else velden[k] = keuze.rij.velden[k];
    }
  }
  for (const naam of [...Object.keys(handeling.systeem ?? {}), ...Object.keys(afgeleid)]) delete velden[naam];
  return velden;
}

const gelijk = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

/**
 * Why the form does not record `velden`, in words, or nothing when it may: a
 * derived field no record gives a value for, which the server would refuse; a
 * change that changes nothing, which would only add a record (a derived value
 * that became another is a change); and a new row with the keys of a row that
 * is there, which would change that row instead. Before the server answered
 * (`stand` null) the derived fields raise no objection: the server checks.
 */
export function bezwaar(velden: Record<string, unknown>, keuze: Gegevenskeuze, handeling: Handeling, stand: Opzoekstand = null): string {
  const { sleutels, afgeleid = {} } = keuze.tabel.beheer;
  if (stand) {
    for (const [naam, lookup] of Object.entries(afgeleid)) {
      if (stand.afgeleid[naam]?.waarde != null) continue;
      const bij = Object.values(lookup.match)
        .map((v) => `${leesbaar(v)} ${cel(velden[v]) || '(leeg)'}`)
        .join(', ');
      return `Geen ${watTekst(lookup.fact).toLowerCase()} gevonden bij ${bij}. Zonder kan de rij niet worden vastgelegd.`;
    }
  }
  if (keuze.rij) {
    const systeem = handeling.systeem ?? {};
    const rij = keuze.rij.velden;
    const namen = handeling.velden.map((v) => v.naam).filter((n) => !(n in systeem) && !(n in afgeleid));
    const anders = Object.keys(afgeleid).some((n) => stand && !gelijk(stand.afgeleid[n]?.waarde, rij[n]));
    return namen.every((n) => gelijk(velden[n], rij[n])) && !anders ? 'Er is niets gewijzigd.' : '';
  }
  const bestaand = keuze.tabel.rijen.find((r) => sleutels.every((k) => gelijk(r.velden[k], velden[k])));
  return bestaand ? 'Er is al een rij met deze sleutel. Wijzig die rij in de tabel.' : '';
}
