// The transport of the citizen's web environment: plain HTTP with the
// session cookie of the login, as the combined web build has it. See
// ../vervoer.ts. Not deployed yet; the build is `--mode burger`.
import { createWebHistory } from 'vue-router';
import { foutTekst, nietIngelogd } from '../../gedeeld/http';
import { appBasis } from '../../gedeeld/basis';
import { cookieSessie } from '../../gedeeld/sessie';
import type { Sessie } from '../../gedeeld/sessie';
import type { Ik } from '../../gedeeld/types';
import { inloggenApi } from '../../inloggen/api';
import type { Vervoer } from '../vervoer';

export const vervoer: Vervoer = {
  sessie(bijGeenToegang): Sessie {
    const bewaakt = <T>(p: Promise<T>) =>
      p.catch((e: unknown) => {
        if (nietIngelogd(e)) bijGeenToegang('niet_ingelogd');
        throw e;
      });
    return {
      haal: (pad) => bewaakt(cookieSessie.haal(pad)),
      stuur: (methode, pad, body, sleutel, signaal) =>
        bewaakt(cookieSessie.stuur(methode, pad, body, sleutel, signaal)),
    };
  },
  async toegang() {
    // `/api/ik` answers 401 without a session; ask whether there is one first.
    // Only "not logged in" means not in: an outage is reported, not taken for a logout.
    try {
      const status = await cookieSessie.haal<{ authenticated: boolean }>('/auth/status');
      const ik = status.authenticated ? await cookieSessie.haal<Ik>('/api/ik') : null;
      return { binnen: !!ik?.burger, naam: ik ? (ik.naam ?? ik.sub) : null };
    } catch (e) {
      if (nietIngelogd(e)) return { binnen: false, naam: null };
      return { binnen: false, naam: null, storing: foutTekst(e) };
    }
  },
  toegangScherm: () => import('../../inloggen/DigidSimulatieView.vue'),
  afmelden: {
    tekst: 'Uitloggen',
    // The browser leaves for /auth/logout, which ends the session and sends
    // it back to the start. The promise never settles: a route change of
    // the shell after it could cut that navigation short.
    doe: () => {
      inloggenApi.uitloggen();
      return new Promise<void>(() => {});
    },
  },
  onderschrift: () => '',
  history: () => createWebHistory(appBasis()),
};
