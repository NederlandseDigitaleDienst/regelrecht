// An application that came in on paper, as an employee enters it on behalf of
// the applicant (`paper_intake` in the UI spec): the same form the applicant
// fills on the screen, without a prefill from a login, since there is none.
// What the login gives otherwise, the employee gives: the number that
// identifies the applicant, and their name where the form fills one from the
// login. The day of submission is the day it was received, and the field the
// UI spec names says it came in on paper. Nothing here names a field of a case.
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
 * `vorm` as an employee fills it from paper: without a prefill, which a source
 * gives for whoever logged in, and with the field that says by which channel
 * the application came in among what the system fills, with the value for
 * paper, so the form neither asks nor sends it.
 */
export function vormOpPapier(vorm: Indieningsvorm, invoer: PapierenInvoer): Indieningsvorm {
  const kanaal = invoer.kanaal;
  const systeem = { ...(vorm.systeem ?? {}) };
  if (kanaal && vorm.velden.some((v) => v.naam === kanaal.veld)) systeem[kanaal.veld] = { soort: 'waarde', waarde: kanaal.waarde };
  return { ...vorm, voorgevuld: undefined, systeem };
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
