// Sending the message of a decision (`verzending` in the message spec): the
// one way a screen does it, by the button "Bericht verzenden"
// (BerichtVerzenden.vue) and, where the message spec says so
// (`verzending.na_besluit`), by the screen that took the decision, right after
// it (BehandelenPaneel.vue). The message is built in the browser, as the
// citizen will read it, and recorded frozen with its hash (gedeeld/bericht.ts);
// the server builds no message.
import { gedeeldApi } from '../gedeeld/api';
import { berichtsoortVoor, maakBericht, verzendvelden } from '../gedeeld/bericht';
import type { Berichtmodel } from '../gedeeld/bericht';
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

/** The message of the decision as it would go now, of the kind the spec binds to that decision; none without such a kind. */
export function berichtVan(b: Besluitbericht): Berichtmodel | null {
  const spec = b.vormen?.berichten;
  const soort = spec ? berichtsoortVoor(b.gram, 'besluit', spec) : undefined;
  if (!spec || !soort) return null;
  return maakBericht(soort, { gram: b.gram, rol: 'besluit', vormen: b.vormen, grammen: b.grammen, waarom: b.waarom, afzender: b.celNaam(b.gram.recording_actor), celNaam: b.celNaam }, spec);
}

/**
 * Record the fact of sending for `model`, the message of the decision `gram`,
 * on the day of the server's clock, under the idempotency key `sleutel`:
 * sent again under that key, the server answers with the first record.
 */
export async function verzend(model: Berichtmodel, gram: Gram, grammen: Gram[], spec: Berichtenspec, sleutel: string, vervangt?: string | null): Promise<Gram> {
  if (!spec.verzending) throw new Error('De berichtenspec noemt geen feit van verzending.');
  const { datum } = await gedeeldApi.klok();
  const velden = verzendvelden(model, gram, grammen, spec, datum, vervangt ?? null);
  return backofficeApi.vastleggen({ cel: gram.recording_actor, feit: spec.verzending.feit, velden }, sleutel);
}

/**
 * Why the screen that took a decision does not send its message itself, in
 * words; nothing when it may. It sends only where the message spec says so
 * (`verzending.na_besluit`), a message that is complete (no violation of its
 * template, so no key without a value either), and one that reaches the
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
