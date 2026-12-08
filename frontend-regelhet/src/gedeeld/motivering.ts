// The standard motivation of a decision, as the UI spec gives it per outcome
// (`motivation`): the finding that holds the motivation, a text per outcome
// that the screen puts before what the decider adds, and the outcomes on
// which the decider must add something, such as a refusal (Awb 3:46). Nothing
// here names an outcome of a case: an outcome is `toekennen` or `afwijzen`
// for an application, `besluit` for any other decision, or the name of an
// output of the decision that is true.
import { ingevuld } from './formulier';
import type { Vormen } from './types';

export type Motiveringsspec = NonNullable<Vormen['motivering']>;

/**
 * The outcomes a decision has, most specific first: each output that is
 * true, in the order the decision gives them, then `toekennen` or `afwijzen`
 * when it grants or refuses an application (`toewijzing`), else `besluit`.
 */
export function uitkomsten(outputs: Record<string, unknown> | undefined, toewijzing: boolean | undefined): string[] {
  const waar = Object.entries(outputs ?? {})
    .filter(([, w]) => w === true)
    .map(([naam]) => naam);
  return [...waar, toewijzing === true ? 'toekennen' : toewijzing === false ? 'afwijzen' : 'besluit'];
}

/** The motivation of a decision with these outcomes, as the UI spec gives it. */
export interface Motivering {
  /** The finding that holds the motivation. */
  veld: string;
  /** The standard text, filled with the values it names; empty when the UI spec gives none for these outcomes. */
  standaard: string;
  /** Whether the decider must add to it on these outcomes (`required_on`). */
  verplicht: boolean;
  /** The name of the field while a standard text applies. */
  label: string;
}

/**
 * The motivation `spec` gives a decision with the outcomes `uitkomst`: the
 * text of the first outcome it has one for, filled with `waarden`, and
 * whether the decider must add to it. A text that names a value not known
 * yet stays out, as does every text when the UI spec gives no `motivation`.
 */
export function motivering(spec: Vormen['motivering'], uitkomst: string[], waarden: Record<string, unknown>): Motivering | null {
  if (!spec?.field) return null;
  const sleutel = uitkomst.find((u) => spec.templates?.[u]);
  return {
    veld: spec.field,
    standaard: (sleutel && ingevuld(spec.templates?.[sleutel], waarden)) || '',
    verplicht: uitkomst.some((u) => spec.required_on?.includes(u)),
    label: spec.label || 'Aanvullende motivering',
  };
}

/**
 * The findings as the decision takes them: the motivation the standard text
 * followed by what the decider added, a blank line between. Without a
 * standard text the findings stay as they are.
 */
export function metMotivering(bevindingen: Record<string, unknown>, m: Motivering | null): Record<string, unknown> {
  if (!m?.standaard) return bevindingen;
  const eigen = bevindingen[m.veld];
  const aanvulling = typeof eigen === 'string' ? eigen.trim() : '';
  return { ...bevindingen, [m.veld]: aanvulling ? `${m.standaard}\n\n${aanvulling}` : m.standaard };
}

/** Whether the decider still has to add a motivation: the UI spec requires it on this outcome and the field is empty. */
export const motiveringOntbreekt = (bevindingen: Record<string, unknown>, m: Motivering | null): boolean => {
  if (!m?.verplicht) return false;
  const eigen = bevindingen[m.veld];
  return !(typeof eigen === 'string' && eigen.trim());
};
