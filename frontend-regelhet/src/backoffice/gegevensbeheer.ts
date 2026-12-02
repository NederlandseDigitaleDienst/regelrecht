// The executor's data as the panel Gegevens keeps it (GegevensView.vue): a
// table of the UI spec with `edit`, its rows the last record per key
// (`latest_per`). To change a row the form records the fact anew with the
// same keys, which show read-only; to add one (`add`), with keys of its own.
// The chronicle keeps every record before, so a change never overwrites one.
// Nothing here names a fact of a case: the fields come from the law, the
// keys from the UI spec.
import { zonderLeeg } from '@regelrecht/frontend-shared/chronolex/waarden';
import { beginwaarden, schermveld } from '../gedeeld/formulier';
import type { Formulierveld } from '../gedeeld/formulier';
import type { Gegevensrij, Gegevenstabel, Handeling, Vormen } from '../gedeeld/types';

/** What the sheet opens on: a table, and the row it changes, or none to add one. */
export interface Gegevenskeuze {
  tabel: Gegevenstabel;
  rij?: Gegevensrij;
}

/** The line under a key of a row that is changed: it stays as it is. */
export const SLEUTEL_HERKOMST = 'De sleutel van deze rij; die blijft gelijk.';

/**
 * Every field of the fact for the form, as the UI spec names them. On a
 * change the keys of the row show read-only with its values; a field the
 * system fills shows read-only with what the server records.
 */
export function gegevensvelden(handeling: Handeling, keuze: Gegevenskeuze, teksten?: Vormen['teksten']): Formulierveld[] {
  const sleutels = keuze.tabel.beheer.sleutels;
  const systeem = handeling.systeem ?? {};
  return handeling.velden.map((veld) => {
    const v: Formulierveld = { ...schermveld(veld, teksten), groep: '' };
    const naam = veld.naam;
    if (keuze.rij && sleutels.includes(naam)) return { ...v, systeem: { waarde: keuze.rij.velden[naam], herkomst: SLEUTEL_HERKOMST } };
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
 * the keys of the row, and without what the system fills, which the server
 * fills itself.
 */
export function teVersturen(waarden: Record<string, unknown>, keuze: Gegevenskeuze, handeling: Handeling): Record<string, unknown> {
  const velden = zonderLeeg({ ...waarden });
  if (keuze.rij) for (const k of keuze.tabel.beheer.sleutels) velden[k] = keuze.rij.velden[k];
  for (const naam of Object.keys(handeling.systeem ?? {})) delete velden[naam];
  return velden;
}

const gelijk = (a: unknown, b: unknown) => JSON.stringify(a ?? null) === JSON.stringify(b ?? null);

/**
 * Why the form does not record `velden`, in words, or nothing when it may: a
 * change that changes nothing would only add a record, and a new row with the
 * keys of a row that is there would change that row instead.
 */
export function bezwaar(velden: Record<string, unknown>, keuze: Gegevenskeuze, handeling: Handeling): string {
  const { sleutels } = keuze.tabel.beheer;
  if (keuze.rij) {
    const systeem = handeling.systeem ?? {};
    const rij = keuze.rij.velden;
    const namen = handeling.velden.map((v) => v.naam).filter((n) => !(n in systeem));
    return namen.every((n) => gelijk(velden[n], rij[n])) ? 'Er is niets gewijzigd.' : '';
  }
  const bestaand = keuze.tabel.rijen.find((r) => sleutels.every((k) => gelijk(r.velden[k], velden[k])));
  return bestaand ? 'Er is al een rij met deze sleutel. Wijzig die rij in de tabel.' : '';
}
