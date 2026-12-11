// The API client of the back office: what an employee's screens ask the
// server. The server checks every call against the roles of the account; this
// client only names the routes.
import { gedeeldApi } from '../gedeeld/api';
import { haal, stuur } from '../gedeeld/http';
import type { Gram, Klok, Kroniek, OpenWerk, OpenWork, Tabellen, Tijdlijn, Voorvertoning, Wachtend, Waarom, Werkvoorraad } from '../gedeeld/types';

// The shapes of the chronicle, the work queue and the open work live in gedeeld/types.ts.
export type { Kroniek, OpenWerk, OpenWork, Wachtend, Werkvoorraad };

/**
 * How a preview is asked. Without `waarom` it holds the outcome alone: why
 * takes the decision again with the engine's whole trace, which for a large
 * case is most of the server's memory, so a screen asks it only when someone
 * opens it. `signaal` breaks the call off once a newer preview replaces it.
 */
export interface VoorvertoningOpties {
  waarom?: boolean;
  signaal?: AbortSignal;
}

/** A decision on the submission `op`, with what the authority finds. */
export interface Beslissing {
  op: string;
  na?: string;
  bevindingen: Record<string, unknown>;
}

/** An external party as the admin panel shows it: what waits for it. */
export interface Partij {
  cel: string;
  cel_naam: string;
  /** The submissions in its chronicle that wait for its decision, with the record to decide after (`na`) when one was revoked. */
  open: Wachtend[];
  /** Its decisions of which no other cell received a copy yet. */
  toe_te_zenden: Gram[];
  /**
   * The facts the law requires it to record and nobody recorded yet, such as an advice the executor asks of it;
   * `null` when this server does not compute them, because a cell of the case runs on a server of its own.
   */
  open_work: OpenWork[] | null;
}

/** `GET /api/backoffice/beheer/partijen`: the executor, and per external party what waits for it. */
export interface Partijen {
  uitvoerder: { cel: string; cel_naam: string };
  partijen: Partij[];
  /** The cells that run on a server of their own: the panel enters nothing for them, and links to their screens (`voorkant`) if the server knows them. */
  gekoppeld?: { cel: string; cel_naam: string; voorkant?: string | null }[];
}

/** A fact the cell `cel` records. */
export interface Vastlegging {
  cel: string;
  feit: string;
  velden?: Record<string, unknown>;
  /** The record the law requires the fact for (`open_work`), by id. */
  verwijst_naar?: string;
}

/**
 * Previewing, taking a decision and recording a fact, under `prefix`: the
 * executor's own routes, or the admin panel's for the external parties.
 */
const beslisRoutes = (prefix: string) => ({
  /** What the decision `b` would come to; why only with `waarom` ({@link VoorvertoningOpties}). */
  voorvertoning: (b: Beslissing, o: VoorvertoningOpties = {}) =>
    stuur<Voorvertoning>('POST', `${prefix}/voorvertoning${o.waarom ? '?waarom=true' : ''}`, b, undefined, o.signaal),
  beslissen: (b: Beslissing, sleutel: string) => stuur<{ besluit: Gram; waarom: Waarom }>('POST', `${prefix}/besluiten`, b, sleutel),
  vastleggen: (v: Vastlegging, sleutel: string) => stuur<Gram>('POST', `${prefix}/vastleggingen`, v, sleutel),
});

export const backofficeApi = {
  ...gedeeldApi,
  werkvoorraad: () => haal<Werkvoorraad>('/api/backoffice/werkvoorraad'),
  kroniek: (cel: string) => haal<Kroniek>(`/api/backoffice/cellen/${encodeURIComponent(cel)}/kroniek`),
  waarom: (besluit: string) => haal<Waarom>(`/api/backoffice/waarom/${encodeURIComponent(besluit)}`),
  /** The tables of the UI spec beside the submission `id`, each row with the records it comes from. */
  tabellen: (id: string) => haal<Tabellen>(`/api/backoffice/tabellen/${encodeURIComponent(id)}`),
  /** The timeline of the application the record `id` belongs to: the executor's records. */
  tijdlijn: (id: string) => haal<Tijdlijn>(`/api/backoffice/tijdlijn/${encodeURIComponent(id)}`),
  uitkomsten: (id: string) => haal<Record<string, unknown>>(`/api/backoffice/uitkomsten/${encodeURIComponent(id)}`),
  ...beslisRoutes('/api/backoffice'),
  /** What the law requires the executor to record by hand (`open_work`), and what its records wait for from another authority (`waiting_for`). */
  openWerk: () => haal<OpenWerk>('/api/backoffice/open-werk'),
  klokZetten: (datum: string) => stuur<Klok>('PUT', '/api/backoffice/klok', { datum }),
  /** Empty the test setup, test mode only: every chronicle, the kept answers, the clock back on the start. */
  leegmaken: () => stuur<Klok>('POST', '/api/backoffice/testomgeving/leegmaken', {}),
};

/**
 * The admin panel: what an admin enters on behalf of an external party, such
 * as the GGD's advice or the court's judgment. The same steps as the
 * executor's, under routes that reach only the external parties' records.
 */
export const beheerApi = {
  partijen: () => haal<Partijen>('/api/backoffice/beheer/partijen'),
  ...beslisRoutes('/api/backoffice/beheer'),
  toezenden: (besluit: string, sleutel: string) =>
    stuur<Gram>('POST', '/api/backoffice/beheer/toezendingen', { besluit }, sleutel),
};
