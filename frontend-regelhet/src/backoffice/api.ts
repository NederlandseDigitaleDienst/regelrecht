// The API client of the back office: what an employee's screens ask the
// server. The server checks every call against the roles of the account; this
// client only names the routes.
import { gedeeldApi } from '../gedeeld/api';
import { haal, stuur } from '../gedeeld/http';
import type { Afgeleid, EigenVerzoek, Gegevenstabel, Gram, Klok, Kroniek, Notitie, Tabellen, Tijdlijn, Vervolgstand, Voorvertoning, Wachtend, Waarom, Werkvoorraad } from '../gedeeld/types';

// The chronicle and the work queue are read by the organisation's front too
// (src/organisatie/), so their shapes live in gedeeld/types.ts.
export type { EigenVerzoek, Kroniek, Wachtend, Werkvoorraad };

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

/**
 * A request of the executor that an external party received and did not
 * answer yet: its receipt in the party's chronicle, which holds for whom it
 * is, and the fact that answers it.
 */
export interface OpenVerzoek {
  verzoek: Gram;
  antwoordfeit: string;
}

/** An external party as the admin panel shows it: what waits for it. */
export interface Partij {
  cel: string;
  cel_naam: string;
  /** It has a server of its own; an admin enters for it here only when that does not work. */
  nooduitweg?: boolean;
  /** The submissions in its chronicle that wait for its decision, with the record to decide after (`na`) when one was revoked. */
  open: Wachtend[];
  /** Its decisions of which no other cell received a copy yet. */
  toe_te_zenden: Gram[];
  /** The requests of the executor it has not answered yet. */
  verzoeken: OpenVerzoek[];
  /** The requests it answered, each with its answer, latest first; only on the party's own server. */
  beantwoord?: { verzoek: Gram; antwoord: Gram }[];
}

/** `GET /api/backoffice/beheer/partijen`: the executor, and per external party what waits for it. */
export interface Partijen {
  uitvoerder: { cel: string; cel_naam: string };
  partijen: Partij[];
  /** The parties with a server of their own, linked with this one, each with where its own screens are when this server knows. */
  gekoppeld?: { cel: string; cel_naam: string; voorkant?: string | null }[];
  /** The facts by which a party answers a request, such as the GGD's advice: with a request open, it records them from that request. */
  antwoord_op_verzoek: string[];
}

/** A fact the cell `cel` records. */
export interface Vastlegging {
  cel: string;
  feit: string;
  /** None on a fact that confirms a proposal: the server takes them from the proposal. */
  velden?: Record<string, unknown>;
  verwijst_naar?: string;
  /** The proposal this fact confirms (`confirm_from` of the UI spec), by id. */
  bevestigt?: string;
  /** The receipt of the request this fact answers; the fields it shares with the request come from it. */
  verzoek?: string;
}

/**
 * An application that came in on paper, as an employee enters it: the number
 * that identifies the applicant (what the login gives otherwise), their name
 * if the form names it, the day it was received, and what the applicant
 * filled in.
 */
export interface PapierenAanvraag {
  aanvrager: string;
  naam?: string;
  ontvangen: string;
  velden: Record<string, unknown>;
}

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
  /** What the decision `b` would come to; why only with `waarom` ({@link VoorvertoningOpties}). */
  voorvertoning: (b: Beslissing, o: VoorvertoningOpties = {}) =>
    stuur<Voorvertoning>('POST', `/api/backoffice/voorvertoning${o.waarom ? '?waarom=true' : ''}`, b, undefined, o.signaal),
  beslissen: (b: Beslissing, sleutel: string) =>
    stuur<{ besluit: Gram; waarom: Waarom }>('POST', '/api/backoffice/besluiten', b, sleutel),
  vastleggen: (v: Vastlegging, sleutel: string) => stuur<Gram>('POST', '/api/backoffice/vastleggingen', v, sleutel),
  /** The executor's data the role `gegevensbeheerder` keeps (`edit`): per table the last record per key. */
  gegevens: () => haal<{ gegevens: Gegevenstabel[]; cel_namen?: Record<string, string> }>('/api/backoffice/gegevens'),
  /** What the server would look up for the derived fields of a row of the table `tabel` that holds `velden`; records nothing. */
  afgeleid: (tabel: string, velden: Record<string, unknown>) => stuur<Afgeleid>('POST', '/api/backoffice/gegevens/afgeleid', { tabel, velden }),
  /** The requests the executor's policy made, and whether the answer came back. */
  verzoeken: () => haal<{ verzoeken: EigenVerzoek[] }>('/api/backoffice/verzoeken'),
  /** Every grant of the executor and how far the acts that follow it are. */
  vervolg: () => haal<{ vervolg: Vervolgstand[] }>('/api/backoffice/vervolg').then((v) => v.vervolg),
  klokZetten: (datum: string) => stuur<Klok>('PUT', '/api/backoffice/klok', { datum }),
  /** Empty the test setup, test mode only: every chronicle, the kept answers, the clock back on the start. */
  leegmaken: () => stuur<Klok>('POST', '/api/backoffice/testomgeving/leegmaken', {}),
  /** A draft explanation of the decision `besluit` in plain language, by Vlam; nothing is recorded. */
  /** The notes beside the executor's records, where the UI spec keeps them (`notes`). */
  notities: () => haal<{ notities: Notitie[] }>('/api/backoffice/notities').then((n) => n.notities),
  /** Keep a note beside the record `over`; nothing is recorded in the chronicle. */
  notitieSchrijven: (over: string, tekst: string, soort?: string) =>
    stuur<Notitie>('POST', '/api/backoffice/notities', soort ? { over, tekst, soort } : { over, tekst }),
  /** Enter an application received on paper on behalf of the applicant (`paper_intake`); it counts from the day it was received. */
  papierenAanvraag: (a: PapierenAanvraag, sleutel: string) => stuur<Gram>('POST', '/api/backoffice/indieningen', a, sleutel),
  concepttoelichting: (besluit: string) =>
    stuur<{ concept: string; model: string }>('POST', '/api/backoffice/concepttoelichting', { besluit }),
};

/**
 * The admin panel: what an admin enters on behalf of an external party, such
 * as the GGD's advice or the court's judgment. The same steps as the
 * executor's, under routes that reach only the external parties' records.
 */
export const beheerApi = {
  partijen: () => haal<Partijen>('/api/backoffice/beheer/partijen'),
  voorvertoning: (b: Beslissing, o: VoorvertoningOpties = {}) =>
    stuur<Voorvertoning>('POST', `/api/backoffice/beheer/voorvertoning${o.waarom ? '?waarom=true' : ''}`, b, undefined, o.signaal),
  beslissen: (b: Beslissing, sleutel: string) =>
    stuur<{ besluit: Gram; waarom: Waarom }>('POST', '/api/backoffice/beheer/besluiten', b, sleutel),
  vastleggen: (v: Vastlegging, sleutel: string) => stuur<Gram>('POST', '/api/backoffice/beheer/vastleggingen', v, sleutel),
  toezenden: (besluit: string, sleutel: string) =>
    stuur<Gram>('POST', '/api/backoffice/beheer/toezendingen', { besluit }, sleutel),
};
