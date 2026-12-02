// An application that came in on paper, as an employee enters it on behalf of
// the applicant (`paper_intake` in the UI spec): the same form the applicant
// fills on the screen, without a prefill from a login, since there is none.
// What the login gives otherwise, the employee gives: the number that
// identifies the applicant, and their name where the form fills one from the
// login. The day of submission is the day it was received, and the field the
// UI spec names says it came in on paper. A field the system fills otherwise
// that the paper form holds as the applicant wrote it, the employee types over
// where the UI spec says so (`typed`): an input like any other, never
// required, which the system fills when it is left empty. Nothing here names
// a field of a case.
import { doorInloggen } from '../gedeeld/formulier';
import type { Formulierveld } from '../gedeeld/formulier';
import type { Indieningsvorm, Vormen } from '../gedeeld/types';

/** The route for paper, where the UI spec has it. */
export type PapierenInvoer = NonNullable<Vormen['papieren_invoer']>;

/** The fields of `vorm` the login fills: the one that identifies the applicant, and the one with their name. */
export function inlogvelden(vorm: Indieningsvorm | undefined): { nummer?: string; naam?: string } {
  if (!vorm) return {};
  const login = doorInloggen(vorm);
  const systeem = vorm.systeem ?? {};
  return {
    nummer: [...login].find((n) => !systeem[n]?.inlog),
    naam: [...login].find((n) => systeem[n]?.inlog === 'naam'),
  };
}

/**
 * The fields of `vorm` the employee types over from the paper form (`typed` of
 * `paper_intake`): those the UI spec names that the system fills otherwise on
 * this form. Never the channel's field or a field the login fills, which the
 * server refuses there as well.
 */
export function overTeTypen(vorm: Indieningsvorm, invoer: PapierenInvoer): string[] {
  const systeem = vorm.systeem ?? {};
  return (invoer.overtypt ?? []).filter((naam) => {
    const hoe = systeem[naam];
    return !!hoe && hoe.soort !== 'inloggen' && naam !== invoer.kanaal?.veld && vorm.velden.some((v) => v.naam === naam);
  });
}

/**
 * `vorm` as an employee fills it from paper: without a prefill, which a source
 * gives for whoever logged in, and with the field that says by which channel
 * the application came in among what the system fills, with the value for
 * paper, so the form neither asks nor sends it. A field the employee types
 * over ([`overTeTypen`]) is a question of the form instead: shown also where
 * the UI spec hides it from the applicant, and never required, since the
 * system fills it when it is left empty.
 */
export function vormOpPapier(vorm: Indieningsvorm, invoer: PapierenInvoer): Indieningsvorm {
  const kanaal = invoer.kanaal;
  const systeem = { ...(vorm.systeem ?? {}) };
  if (kanaal && vorm.velden.some((v) => v.naam === kanaal.veld)) systeem[kanaal.veld] = { soort: 'waarde', waarde: kanaal.waarde };
  const getypt = overTeTypen(vorm, invoer);
  for (const naam of getypt) delete systeem[naam];
  return {
    ...vorm,
    voorgevuld: undefined,
    systeem,
    velden: vorm.velden.map((v) => (getypt.includes(v.naam) ? { ...v, mag_leeg: true } : v)),
    verborgen: vorm.verborgen?.filter((naam) => !getypt.includes(naam)),
  };
}

/** Under a field the employee types over: that it may stay empty, and what then fills it. */
export const OVERTYPEN = 'Neem over als het op de aanvraag staat. Laat u dit leeg, dan vult het systeem het in.';

/** The input of a field the employee types over ([`overTeTypen`]): named as the form names it, optional, with [`OVERTYPEN`] under it. */
export function overgetypt(veld: Formulierveld, getypt: string[]): Formulierveld {
  if (!getypt.includes(veld.veld.naam)) return veld;
  return { ...veld, verplicht: undefined, help: [veld.help, OVERTYPEN].filter(Boolean).join(' ') };
}

/** What the employee gives of the paper application beside the form. */
export interface Papiergegevens {
  aanvrager: string;
  naam: string;
  ontvangen: string;
}

/**
 * The known fields of the form as they will be on paper: the number and the
 * name as the employee gives them, the day of submission the day it was
 * received, another claim of a login and the means of login empty, and the
 * channel's field as the UI spec says. Each says so under it.
 */
export function opPapier(veld: Formulierveld, vorm: Indieningsvorm, invoer: PapierenInvoer, gegeven: Papiergegevens): Formulierveld {
  if (!veld.systeem) return veld;
  const naam = veld.veld.naam;
  const hoe = vorm.systeem?.[naam];
  const { nummer, naam: naamveld } = inlogvelden(vorm);
  const zet = (waarde: unknown, herkomst: string): Formulierveld => ({ ...veld, systeem: { waarde, herkomst } });
  if (naam === invoer.kanaal?.veld) return zet(invoer.kanaal.waarde, 'Deze aanvraag kwam op papier binnen.');
  if (naam === nummer) return zet(gegeven.aanvrager.trim() || undefined, 'Van de aanvraag op papier, hierboven.');
  if (naam === naamveld) return zet(gegeven.naam.trim() || undefined, 'Van de aanvraag op papier, hierboven.');
  if (hoe?.soort === 'inloggen') return zet(undefined, 'Niet bekend: op papier logt niemand in.');
  if (hoe?.soort === 'datum') return zet(gegeven.ontvangen || undefined, 'De dag waarop de aanvraag op papier binnenkwam.');
  if (hoe?.soort === 'inlogmiddel') return zet(undefined, 'Geen: op papier logt niemand in.');
  return veld;
}
