// One application at a time (`single_open` in the UI spec, given as
// `een_lopend`): while an application of the applicant under the case's own
// article waits for a decision, the server refuses another one, and the
// portal shows a message with a link to it instead of an empty form. `per`
// names the fields that tell one period from another, such as a year: only an
// application with the same values in them stands in the way. The server
// decides (packages/poc-chronolexografie/src/aanvraagregels.rs); this reads
// the same from the dossier, so the applicant hears it before filling in a
// form.
import { ingevuld } from './formulier';
import { antwoordOp, isIndiening } from './keten';
import type { Casus, Gram, Stand, Vormen } from './types';

/** A value of a field of `per` as text: a year typed and a year computed are the same period. */
const kaal = (w: unknown): string | undefined =>
  w === undefined || w === null ? undefined : typeof w === 'string' ? w.trim() : typeof w === 'number' ? String(w) : JSON.stringify(w);

/**
 * The application in the dossier that stands in the way of a new one of the
 * case with `waarden` (what the form holds, with what the system fills): the
 * first application under the case's own article with the same values in the
 * fields of `per`, that waits for a decision, or that is decided on where the
 * UI spec keeps refusing then (`after_decision: refuse`). Undefined when
 * nothing does, when the UI spec has no such rule, and while a field of `per`
 * has no value yet: the period is not known then.
 */
export function inDeWeg(
  regel: Vormen['een_lopend'],
  casus: Pick<Casus, 'artikel'>,
  grammen: Gram[],
  stand: Stand,
  waarden: Record<string, unknown> = {},
): Gram | undefined {
  if (!regel) return undefined;
  const per = regel.per ?? [];
  if (per.some((p) => kaal(waarden[p]) === undefined || kaal(waarden[p]) === '')) return undefined;
  return grammen.find((g) => {
    if (g.basis !== casus.artikel || !isIndiening(g, stand)) return false;
    if (!per.every((p) => kaal(g.fields?.[p]) === kaal(waarden[p]))) return false;
    return wachtOpBesluit(g, stand) || regel.na_besluit === 'refuse';
  });
}

/** Whether the application `g` still waits for a decision: not decided on yet, or decided on by a decision that was revoked with a new one to follow. */
export function wachtOpBesluit(g: Gram, stand: Stand): boolean {
  const a = antwoordOp(g.id, stand);
  return !!a && (a.soort === 'open' || (a.soort === 'vervallen' && !!a.na));
}

/**
 * What the portal says in the place of the form: the UI spec's own text
 * (`message`), with `{field}` for a value of the application `g` that stands
 * in the way, or the screen's words where it gives none or names a field
 * `g` does not hold.
 */
export function lopendMelding(regel: Vormen['een_lopend'], g: Gram, stand: Stand): string {
  return (
    ingevuld(regel?.melding, g.fields ?? {}) ??
    (wachtOpBesluit(g, stand)
      ? 'U hebt al een aanvraag lopen. U kunt een nieuwe aanvraag doen zodra daarop is besloten.'
      : 'U hebt deze aanvraag al eerder gedaan. U kunt haar niet opnieuw doen.')
  );
}
