// The routes both sides use: the case, its forms, the clock and who is
// logged in. The server answers them for a citizen and an employee alike.
// burger/api.ts and backoffice/api.ts each add their own routes to these.
import { haal } from './http';
import type { Casus, Ik, Klok, Vormen } from './types';
import { metWetswaarden } from './vorm';

export const gedeeldApi = {
  /** Whether a session is logged in at all; asked before `ik`, which answers 401 without one. */
  status: () => haal<{ authenticated: boolean }>('/auth/status'),
  ik: () => haal<Ik>('/api/ik'),
  casus: () => haal<Casus>('/api/casus'),
  /** The forms, with every value of a regelwerk their texts name filled in (`wetswaarden`). */
  formulier: () => haal<Vormen>('/api/formulier').then((v) => metWetswaarden(v, v.wetswaarden)),
  klok: () => haal<Klok>('/api/klok'),
};
