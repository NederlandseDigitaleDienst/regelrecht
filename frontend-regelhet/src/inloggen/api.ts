// The login, apart from the API clients: the accounts of the test login, and logging in and out. This is the one module
// that knows the server logs in with a session cookie; the clients do not.
import { apiFetch, apiFetchJson } from '@regelrecht/frontend-shared';
import { basis } from '../gedeeld/basis';
import { onbereikbaar } from '../gedeeld/sessie';

/** An account of the test login (`GET /auth/testpersonen`). */
export interface Persona {
  soort: 'burger' | 'medewerker' | 'beheerder';
  sub: string;
  rollen: string[];
  claims?: Record<string, unknown>;
  identiteit?: string;
  /** What the number is called: BSN, or KvK-nummer for a business. */
  label?: string;
  /** A citizen's or a business's made-up name. */
  naam?: string;
  niveau?: string;
  cel?: string | null;
  cel_naam?: string | null;
}

/**
 * What the simulated login of the citizens' side asks (`GET /auth/simulatie`):
 * the number that identifies an applicant, and for a case with a login step
 * what that step offers.
 */
export interface Simulatie {
  identiteit: {
    claim: string;
    label: string;
    soort: 'bsn' | 'kvk' | 'anders';
    cijfers: number | null;
  };
  inlogstap: {
    cel: string;
    cel_naam: string;
    dienst: string;
    wachtwoord: string;
    gebruikersnamen: string[];
  } | null;
}

/** A login through the test login (`POST /auth/testlogin`); `body` says which of its kinds. */
const testlogin = (body: Record<string, unknown>) =>
  apiFetch(basis('/auth/testlogin'), {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(body),
  }).catch(onbereikbaar);

export const inloggenApi = {
  testpersonen: () => apiFetchJson<Persona[]>(basis('/auth/testpersonen'), { credentials: 'same-origin' }).catch(onbereikbaar),
  simulatie: () => apiFetchJson<Simulatie>(basis('/auth/simulatie'), { credentials: 'same-origin' }).catch(onbereikbaar),
  testlogin: (p: Persona, naam: string) => testlogin({ sub: p.sub, rollen: p.rollen, claims: p.claims ?? {}, naam }),
  /**
   * An applicant of the simulated DigiD or eHerkenning, by number and name.
   * The server checks the number (a BSN of the test range, or eight digits
   * for a KvK number) and gives the account the citizen's role and no other.
   */
  digid: (nummer: string, naam: string) => testlogin({ nummer, naam }),
  /**
   * Through the login step of the case: the cell of the step checks the user
   * name and the password and records the authentication.
   */
  inlogstap: (gebruikersnaam: string, wachtwoord: string) => testlogin({ gebruikersnaam, wachtwoord }),
  /**
   * The server ends the session and sends the browser back to the start of
   * the app. Not `useAuth().logout()`: that one leaves for `/auth/logout` at
   * the root, outside the app when it runs under a prefix.
   */
  uitloggen: () => {
    window.location.href = basis('/auth/logout');
  },
};
