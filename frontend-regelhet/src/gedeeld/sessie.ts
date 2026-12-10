// How a call reaches the server and proves who sends it, in one place.
//
// The API clients (burger/api.ts, backoffice/api.ts) never say how: they
// call `haal` and `stuur` in http.ts, which hand the call to the session in
// use. In the browser that is the session cookie the server set at the login
// (`cookieSessie`). The citizen's entry (src/burgeromgeving/) puts the
// `Sessie` of its transport in place with `gebruikSessie`, so a transport
// other than the cookie changes no client.
import { apiFetchJson } from '@regelrecht/frontend-shared';
import { basis } from './basis';

/** How a call reaches the server and proves who sends it. */
export interface Sessie {
  /** `GET pad`, as JSON. */
  haal<T>(pad: string): Promise<T>;
  /**
   * `methode pad` with the JSON body `body`, as JSON. `sleutel`, when given,
   * is the idempotency key: the server answers a request sent again under the
   * same key as the first time and records nothing twice. `signaal` breaks
   * the call off, such as a preview a newer one replaces.
   */
  stuur<T>(methode: string, pad: string, body: unknown, sleutel?: string, signaal?: AbortSignal): Promise<T>;
}

/** What a screen says when the server could not be reached or answered with a page of the platform. */
export const NIET_BEREIKBAAR =
  'De server is op dit moment niet bereikbaar. Wat u hebt ingevuld blijft staan; probeer het over een moment opnieuw.';

/** What a screen says when the server itself refused for now, such as when it already computes as much as it may at once (503 with a reason). */
export const TE_DRUK =
  'De server is op dit moment te druk. Wat u hebt ingevuld blijft staan; probeer het over een moment opnieuw.';

/** What a screen says when the platform in front of the server stopped waiting for its answer (504). */
export const TE_LANG =
  'De server deed te lang over dit verzoek, en de verbinding is verbroken. Wat u hebt ingevuld blijft staan; probeer het over een moment opnieuw.';

/**
 * What a screen says when the server of a linked cell, whose answer a step
 * needed, did not give it (503) or refused the question (502): the server
 * names that cell (`koppeling`). Nothing was recorded.
 */
export function koppelingTekst(celNaam: string, status?: number): string {
  if (status === 502) {
    return `De server van ${celNaam} weigerde een vraag van deze server. Er is niets vastgelegd; meld dit aan de beheerder.`;
  }
  return `De server van ${celNaam} is op dit moment niet bereikbaar. Er is niets vastgelegd; wat u hebt ingevuld blijft staan. Probeer het later opnieuw.`;
}

/** The linked cell an error answer names (`koppeling`), if any. */
function koppelingVan(parsed: object): string | null {
  if (!('koppeling' in parsed) || !parsed.koppeling || typeof parsed.koppeling !== 'object') return null;
  const k = parsed.koppeling as Record<string, unknown>;
  if (typeof k.cel_naam === 'string') return k.cel_naam;
  return typeof k.cel === 'string' ? k.cel : null;
}

/**
 * The reason in an error answer of the server (`{ "fout": "<why>" }`), for a
 * screen to show. Any other body is never shown as it is: a 5xx is often an
 * HTML page of the platform in front of the server (a restart, a deploy),
 * and a 4xx without a reason is axum's own rejection, written for a
 * developer. Both transports take their messages from here.
 *
 * Two answers say what happened in words of their own. A 503 with a reason
 * is the server itself, too busy for one more request (`TE_DRUK`); a 503
 * without one is the platform, as any other page. A 503 or 502 that names a
 * linked cell (`koppeling`) is that cell's server, which did not answer or
 * refused (`koppelingTekst`). A 504 is the platform that
 * stopped waiting for the server (`TE_LANG`).
 */
export function reden(body: string, status?: number): string {
  try {
    const parsed: unknown = JSON.parse(body);
    if (parsed && typeof parsed === 'object' && 'fout' in parsed && typeof parsed.fout === 'string') {
      const koppeling = koppelingVan(parsed);
      if (koppeling) return koppelingTekst(koppeling, status);
      return status === 503 ? TE_DRUK : parsed.fout;
    }
  } catch {
    // Not JSON: a page of the platform, or axum's rejection in plain text.
  }
  if (status === 504) return TE_LANG;
  if (status !== undefined && status >= 400 && status < 500) {
    return `De server nam dit verzoek niet aan (status ${status}). Wat u hebt ingevuld blijft staan; probeer het opnieuw.`;
  }
  return NIET_BEREIKBAAR;
}

const errorMessage = (status: number, body: string) => reden(body, status);

/** A call that got no answer the screen can read: no answer at all, or a page that is not the JSON it asked for. */
export class Onbereikbaar extends Error {
  constructor(oorzaak: unknown) {
    super(NIET_BEREIKBAAR, { cause: oorzaak });
    this.name = 'Onbereikbaar';
  }
}

/**
 * `fetch` rejects with a TypeError when the request never reached the
 * server, and reading a 200 that is a page of the platform as JSON fails with
 * a SyntaxError. Both become `Onbereikbaar`; the original goes to the console
 * for whoever looks. Any other error passes on as it is.
 */
export function onbereikbaar(e: unknown): never {
  if (e instanceof TypeError || e instanceof SyntaxError) {
    console.error('a call to the server failed', e);
    throw new Onbereikbaar(e);
  }
  throw e;
}

/** The session cookie of this origin, which the browser sends along; `pad` is under the base of the build. */
export const cookieSessie: Sessie = {
  haal: <T>(pad: string) => apiFetchJson<T>(basis(pad), { credentials: 'same-origin', errorMessage }).catch(onbereikbaar),
  stuur: <T>(methode: string, pad: string, body: unknown, sleutel?: string, signaal?: AbortSignal) => {
    const headers: Record<string, string> = { 'content-type': 'application/json' };
    if (sleutel) headers['idempotency-key'] = sleutel;
    return apiFetchJson<T>(basis(pad), {
      method: methode,
      headers,
      body: JSON.stringify(body),
      credentials: 'same-origin',
      errorMessage,
      signal: signaal,
    }).catch(onbereikbaar);
  },
};

let huidige: Sessie = cookieSessie;

/** Use `sessie` for every call from now on. */
export function gebruikSessie(sessie: Sessie): void {
  huidige = sessie;
}

/** The session in use. */
export function sessie(): Sessie {
  return huidige;
}
