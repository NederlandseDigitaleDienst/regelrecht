// Sending the message of a decision (`verzending` in the message spec): the
// one way a screen does it, by the button "Bericht verzenden"
// (BerichtVerzenden.vue) and, where the message spec says so
// (`verzending.na_besluit`), by the screen that took the decision, right after
// it (BehandelenPaneel.vue). The message is built in the browser from the
// template of the decision, as the citizen will read it, and recorded frozen
// with its hash (gedeeld/verzending.ts); the server builds no message.
import { gedeeldApi } from '../gedeeld/api';
import { maakBericht, templateVoor } from '../gedeeld/bericht';
import type { Berichtmodel } from '../gedeeld/bericht';
import { verzendvelden } from '../gedeeld/verzending';
import type { Berichtenspec, Gram, Vormen, Waarom } from '../gedeeld/types';
import { backofficeApi } from './api';

/** What a message of a decision is built from. */
export interface Besluitbericht {
  /** The decision. */
  gram: Gram;
  /** The records around it, the decision among them. */
  grammen: Gram[];
  vormen: Vormen | null;
  waarom?: Waarom | null;
  celNaam: (cel: string) => string;
}

/** The message of the decision as it would go now, from the template bound to that decision; none without such a template. */
export function berichtVan(b: Besluitbericht): Berichtmodel | null {
  const spec = b.vormen?.berichten;
  const template = spec ? templateVoor(b.gram, 'besluit', spec) : undefined;
  if (!spec || !template) return null;
  return maakBericht(
    template,
    { gram: b.gram, rol: 'besluit', vormen: b.vormen, grammen: b.grammen, waarom: b.waarom, afzender: b.celNaam(b.gram.recording_actor) },
    spec,
  );
}

/**
 * Record the fact of sending for `model`, the message of the decision `gram`,
 * on the day of the server's clock, under the idempotency key `sleutel`:
 * sent again under that key, the server answers with the first record. A
 * message with a violation does not go out: the law left a value
 * undetermined or the template has no words for it.
 */
export async function verzend(model: Berichtmodel, gram: Gram, grammen: Gram[], spec: Berichtenspec, sleutel: string, vervangt?: string | null): Promise<Gram> {
  if (!spec.verzending) throw new Error('De berichtenspec noemt geen feit van verzending.');
  if (model.schendingen.length) throw new Error('Het bericht heeft een fout en gaat zo niet uit.');
  const { datum } = await gedeeldApi.klok();
  const velden = verzendvelden(model, gram, grammen, spec, datum, vervangt ?? null);
  return backofficeApi.vastleggen({ cel: gram.recording_actor, feit: spec.verzending.feit, velden }, sleutel);
}

/**
 * Why the screen that took a decision does not send its message itself, in
 * words; nothing when it may. It sends only where the message spec says so
 * (`verzending.na_besluit`), a message that is complete (no violation of its
 * template, so no output without a value either), and one that reaches the
 * citizen in the portal: a letter on paper still has to go out of the door,
 * which is an act of a person.
 */
export function nietDirect(model: Berichtmodel | null, spec: Berichtenspec | null | undefined): string {
  if (!spec?.verzending?.na_besluit) return 'De berichtenspec laat het verzenden aan een medewerker.';
  if (!model) return 'Bij dit besluit hoort geen bericht.';
  if (model.schendingen.length) return 'Het bericht is niet compleet. Toon brief laat zien wat ontbreekt.';
  if (model.kanaal?.code !== 'portaal') return 'Dit bericht gaat niet via het portaal: verzend het wanneer de brief de deur uit gaat.';
  return '';
}

/** The idempotency key of the sending the screen does right after the decision `besluit`: one per decision, so a second try sends nothing twice. */
export const directeSleutel = (besluit: string) => `verzend-na-besluit-${besluit}`;
