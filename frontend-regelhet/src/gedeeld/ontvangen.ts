// What the page after a submission says (burger/OntvangenPaneel.vue): what
// happened, the reference to quote, and what happens now. The last comes from
// the server, never from a step of a particular law: the timeline of the
// submission (`Tijdlijn`) holds what happened about it and what is open, and
// this only names it with the words of the timeline beside a record
// (tijdlijn.ts). Where the UI spec names the outcome that holds the last day
// to decide (`deadline`, given as `uiterste_datum`), the decision names that
// day from what the submission gives under its own article (`uitkomsten`).
import type { BevestigingStap } from '@regelrecht/frontend-shared/stappen';
import { hoofdletter, leesbaar } from '@regelrecht/frontend-shared/chronolex/waarden';
import { longDate } from './datum';
import { celNaam, kenmerk } from './keten';
import { regels, stap } from './tijdlijn';
import type { Casus, Gram, Tijdlijn, Veldtekst, VolgendeStap } from './types';

/** What was submitted, in words: `aanvraag`, `bezwaar`. */
export const soortVan = (g: Gram): string => leesbaar(g.kind.toLowerCase());

/**
 * The heading: who received what. The executor whose screens these are speaks
 * as "we"; another cell, such as a court, by its name.
 */
export function ontvangenKop(g: Gram, casus: Casus): string {
  const soort = soortVan(g);
  return g.recording_actor === casus.cel
    ? `We hebben uw ${soort} ontvangen`
    : `${hoofdletter(celNaam(g.recording_actor, casus))} heeft uw ${soort} ontvangen`;
}

/** Under the heading: the reference, and the day of submission, which is the server's. */
export const ontvangenTekst = (g: Gram): string =>
  `Uw kenmerk is ${kenmerk(g)}. U diende uw ${soortVan(g)} in op ${longDate(g.recorded_on)}; dat is de dagtekening.`;

/**
 * The order in which what is open comes: a fact a record waits for and a copy
 * still to send come before the decision, which takes them; a deadline to
 * object runs only once there is a decision.
 */
const VOLGORDE: Record<VolgendeStap['soort'], number> = { feit: 0, toezending: 1, besluit: 2, termijn: 3 };

/** A date the server gives as text, if `w` is one. */
const datum = (w: unknown): string | undefined => (typeof w === 'string' && /^\d{4}-\d{2}-\d{2}/.test(w) ? w : undefined);

/**
 * What happened about the submission `g` and what happens now, from its
 * timeline `t`: the records first, then what is open. `uiterste` is the last
 * day to decide on `g`, where the UI spec names one.
 */
export function ontvangenStappen(
  g: Gram,
  t: Tijdlijn,
  casus: Casus,
  teksten?: Record<string, Veldtekst>,
  uiterste?: unknown,
): BevestigingStap[] {
  const dag = datum(uiterste);
  const gedaan = regels(t, casus).map((r) => ({ tekst: r.tekst, toelichting: r.regel, gedaan: true }));
  const open = [...t.volgende]
    .sort((a, b) => VOLGORDE[a.soort] - VOLGORDE[b.soort])
    .map((s) => {
      const woorden = stap(s, t, casus, 'burger', teksten);
      const toelichting = s.soort === 'besluit' && s.op === g.id && dag ? `${woorden.regel} · Uiterlijk op ${longDate(dag)}` : woorden.regel;
      return { tekst: woorden.tekst, toelichting, gedaan: false };
    });
  return [...gedaan, ...open];
}
