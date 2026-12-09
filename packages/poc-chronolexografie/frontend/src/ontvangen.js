/**
 * What the confirmation after a submission says (AanvragerTab.vue, with
 * IndieningBevestiging.vue of frontend-shared): who received what, the
 * reference, and what happens now. The last comes from what the cell says is
 * open, never from a step of a particular law: a fact another authority is to
 * record for the submission (`waiting_for`, RFC-061), work the case's own cell
 * does for it by hand (`open_work`, RFC-060), and then the decision of the
 * cell that decides on this kind of submission (`casus.indieningen`). Where
 * the UI spec names the outcome that holds the last day to decide
 * (`deadline`, given as `uiterste_datum`), that day stands with the decision.
 */
import { celNaam } from './logboek.js';
import { factTitle, hoofdletter, kort, leesbaar, longDate } from './state.js';

/** What was submitted, in words: `aanvraag`, `bezwaar`. */
export const soortVan = (g) => leesbaar(String(g.kind).toLowerCase());

/** The heading: who received what. */
export const ontvangenKop = (g) => `${hoofdletter(celNaam(g.recording_actor))} heeft je ${soortVan(g)} ontvangen`;

/** Under the heading: the reference, and the day of submission, which is the cell's. */
export const ontvangenTekst = (g) =>
  `Je kenmerk is ${kort(g.id)}. Je diende je ${soortVan(g)} in op ${longDate(g.recorded_on)}; dat is de dagtekening.`;

/** A date the cell gives as text, if `w` is one. */
const datum = (w) => (typeof w === 'string' && /^\d{4}-\d{2}-\d{2}/.test(w) ? w : undefined);

/**
 * What happened to the submission `g` and what happens now, from the case and
 * the forms as the cell gives them now (`vormen`): the receipt first, then
 * what another authority or the own cell records for it, then the decision.
 * `uiterste` is the last day to decide on `g`, where the UI spec names one.
 */
export function ontvangenStappen(g, casus, vormen, uiterste) {
  const soort = soortVan(g);
  const ontvangst = {
    tekst: `${hoofdletter(soort)} ontvangen`,
    toelichting: `${longDate(g.recorded_on)} · ${celNaam(g.recording_actor)}`,
    gedaan: true,
  };
  const elders = (vormen?.eigen?.waiting_for ?? [])
    .filter((w) => w.record === g.id)
    .map((w) => ({
      tekst: factTitle(w.fact),
      toelichting: `Aan zet: ${w.cell ? celNaam(w.cell) : w.authority}`,
      gedaan: false,
    }));
  const zelf = (vormen?.eigen?.open_work ?? [])
    .filter((o) => o.record === g.id)
    .map((o) => ({ tekst: factTitle(o.feit), toelichting: `Aan zet: ${celNaam(casus.cel)}`, gedaan: false }));
  const beslisser = casus.indieningen?.find((i) => i.artikel === g.basis);
  const dag = datum(uiterste);
  const besluit = beslisser
    ? [
        {
          tekst: `Besluit op je ${soort}`,
          toelichting: `Aan zet: ${beslisser.cel_naam}${dag ? ` · Uiterlijk op ${longDate(dag)}` : ''}`,
          gedaan: false,
        },
      ]
    : [];
  return [ontvangst, ...elders, ...zelf, ...besluit];
}
