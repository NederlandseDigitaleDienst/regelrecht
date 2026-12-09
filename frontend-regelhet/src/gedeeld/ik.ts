// Who is logged in, for the whole app: asked once when the app opens and
// again after a login. The screens use it to hide what the account may not
// do; the server checks every call itself, so this is no security.
import { ref } from 'vue';
import { gedeeldApi } from './api';
import { ApiError } from '@regelrecht/frontend-shared';
import { foutTekst, nietIngelogd } from './http';
import type { Ik } from './types';

/** The account, or null when nobody is logged in. */
export const ik = ref<Ik | null>(null);
/** Why the app cannot open for the account: no role of this server (`rol`), or a server that fails (`storing`). */
export const geenToegang = ref<{ soort: 'rol' | 'storing'; kop: string; reden: string } | null>(null);

let geladen: Promise<Ik | null> | null = null;

/** Ask the server who is logged in; `opnieuw` asks again after a login. */
export function laadIk(opnieuw = false): Promise<Ik | null> {
  if (geladen && !opnieuw) return geladen;
  // Ask whether anyone is logged in first: `/api/ik` answers 401 without a
  // session, which the browser reports as an error in its console.
  const vraag: Promise<Ik | null> = gedeeldApi
    .status()
    .then((s) => (s.authenticated ? gedeeldApi.ik() : null))
    .then((wie) => {
      ik.value = wie;
      geenToegang.value = null;
      return wie;
    })
    .catch((e: unknown) => {
      ik.value = null;
      if (nietIngelogd(e)) geenToegang.value = null;
      else if (e instanceof ApiError && e.status === 403) {
        geenToegang.value = { soort: 'rol', kop: 'Geen toegang', reden: 'Dit account heeft geen rol in deze proefopstelling.' };
      } else {
        geenToegang.value = { soort: 'storing', kop: 'De server is niet bereikbaar', reden: foutTekst(e) };
        // A failure is no answer: the next screen asks again rather than
        // taking this one for "nobody logged in" until a reload. Only this
        // question is forgotten, not a newer one asked meanwhile.
        if (geladen === vraag) geladen = null;
      }
      return null;
    });
  geladen = vraag;
  return vraag;
}

/**
 * Whether the account works in the back office: it reads a cell, or it may set
 * the clock, or it holds a step of the ladder.
 */
export const isMedewerker = (wie: Ik | null): boolean =>
  !!wie &&
  (wie.cellen.length > 0 || wie.klok_zetten || (!wie.burger && !!wie.niveau));

/** Where the app opens for `wie`: its own side, or the login. */
export function startpagina(wie: Ik | null): string {
  if (wie?.burger) return '/burger';
  if (isMedewerker(wie)) return '/backoffice';
  return '/inloggen';
}
