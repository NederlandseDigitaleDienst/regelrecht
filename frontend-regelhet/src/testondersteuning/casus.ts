// The made-up case and records the tests of the screens start from: gemeente
// Voorbeeld deciding on an application under `wet#1`. A test overrides what
// it is about and leaves the rest.
import type { Casus, CasusIndiening, Gram } from '../gedeeld/types';

/** The application under the case's own article, at the municipality. */
export const AANVRAAG: CasusIndiening = { artikel: 'wet#1', besluit: 'wet#1', cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', soort: 'AANVRAAG' };

/** An objection to a decision of the municipality. */
export const BEZWAAR: CasusIndiening = { artikel: 'awb#7:11', besluit: 'awb#7:11', cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', soort: 'BEZWAAR' };

/** The case, with `overrides` over it. */
export function maakCasus(overrides: Partial<Casus> = {}): Casus {
  return {
    id: 'voorbeeld',
    cel: 'gemeente',
    cel_naam: 'gemeente Voorbeeld',
    artikel: 'wet#1',
    besluit: 'wet#1',
    andere_cellen: [],
    indieningen: [],
    vandaag: '2026-10-13',
    ...overrides,
  };
}

/** A record `id` of kind `kind` the municipality made under `wet#1`, with `extra` over it. */
export function maakGram(id: string, kind: string, extra: Partial<Gram> = {}): Gram {
  return { id, kind, basis: 'wet#1', recorded_on: '2026-10-13', recording_actor: 'gemeente', ...extra };
}
