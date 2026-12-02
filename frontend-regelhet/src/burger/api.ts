// The API client of the public side: everything a citizen's screens ask the
// server, and nothing of the back office. It says nothing of how a request
// proves who sends it (gedeeld/sessie.ts), so the same client runs behind
// another login. It calls only routes a citizen may use: the shared ones
// (`/api/casus`, `/api/formulier`, `/api/klok`, `/api/ik`) and the citizen's
// own (`/api/dossier`, `/api/dossier/...`, `/api/indieningen`).
import { gedeeldApi } from '../gedeeld/api';
import { haal, stuur } from '../gedeeld/http';
import { leesDossier } from '../gedeeld/dossier';
import type { DossierAntwoord } from '../gedeeld/dossier';
import type { Controleuitkomst, Gram, Tijdlijn, Waarom } from '../gedeeld/types';

/** A submission as a citizen sends it: under `artikel` (the case's own application when left out), about the record `op`. */
export interface Indiening {
  artikel?: string;
  op?: string;
  velden: Record<string, unknown>;
}

/** What `POST /api/formulier/systeem` answers: a form before it is submitted. */
export interface Formuliervoorbeeld {
  systeem: Record<string, unknown>;
  systeem_fout?: string;
  controles?: Record<string, Controleuitkomst>;
}

export const burgerApi = {
  /**
   * What the form of a submission under `artikel` shows on what it holds now:
   * what the system would fill (`systeem`; with `systeem_fout` when it cannot
   * say), and per field a rule checks what that rule says (`controles`).
   */
  systeemwaarden: (artikel: string, velden: Record<string, unknown>) =>
    stuur<Formuliervoorbeeld>('POST', '/api/formulier/systeem', { artikel, velden }),
  ...gedeeldApi,
  /**
   * The records about the citizen, what the kern says of them (`stand`), and
   * how far the acts after each of their grants are, and per request of the
   * policy the ids of its records in the dossier.
   */
  dossier: () => haal<DossierAntwoord>('/api/dossier').then(leesDossier),
  waarom: (besluit: string) => haal<Waarom>(`/api/dossier/waarom/${encodeURIComponent(besluit)}`),
  /** What the submission `id` of the dossier gives under its own article, such as the last day of the period to decide. */
  uitkomsten: (id: string) => haal<Record<string, unknown>>(`/api/dossier/uitkomsten/${encodeURIComponent(id)}`),
  /** The timeline of the application the record `id` of the dossier belongs to. */
  tijdlijn: (id: string) => haal<Tijdlijn>(`/api/dossier/tijdlijn/${encodeURIComponent(id)}`),
  indienen: (indiening: Indiening, sleutel: string) =>
    stuur<Gram>('POST', '/api/indieningen', indiening, sleutel),
};
