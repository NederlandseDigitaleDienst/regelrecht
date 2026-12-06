/**
 * Sending a message: the message frozen with its hash, the fields of the fact that records the sending, and the
 * message read back from that fact.
 */
import { bronWaarde, templateVoor } from './bericht';
import type { Berichtmodel } from './bericht';
import { isBesluit, rolVan } from './keten';
import { sha256 } from './sha256';
import type { Berichtenspec, Gram, Stand } from './types';

/** A message as it was sent: its frozen content and the hash of it, as the fact of sending records them. */
export interface Bevroren {
  inhoud: string;
  hash: string;
}

/**
 * The message `model` frozen for sending: the message as the citizen reads it now, as text, and the hash of that
 * text. Sending is the step that makes it known, so the frozen message is no concept and stands as made known;
 * a later change of the spec, the text layer or the record does not change it.
 *
 * That the browser marks the message as made known here, and not the regelwerk, is knowledge of the
 * administrative process in the frontend: issue #2143.
 */
export function bevries(model: Berichtmodel): Bevroren {
  // Without the remarks about the template: they are for the employee, and the frozen message keeps its shape.
  const { opmerkingen: _opmerkingen, ...bericht } = model;
  const inhoud = JSON.stringify({ ...bericht, status: 'bekendgemaakt', onderwerp: model.onderwerp.replace(/^Concept: /, '') });
  return { inhoud, hash: sha256(inhoud) };
}

/**
 * The fields of the fact of sending (`verzending.feit`) for the message `model` of the record `gram`: the kind of
 * message, the record, the channel, the day, the frozen content and its hash, what it replaces, and the further
 * fields the spec names (`verzending.velden`, each read from its source as a key of a template is: `bronWaarde`).
 *
 * The names of the fixed fields (`inhoud`, `hash`, `vastlegging` and the rest) are set here, not by the regelwerk
 * that records the sending: issue #2143.
 */
export function verzendvelden(
  model: Berichtmodel,
  gram: Gram,
  grammen: Gram[],
  spec: Berichtenspec,
  dag: string,
  vervangt?: string | null,
): Record<string, unknown> {
  const { inhoud, hash } = bevries(model);
  const extra = Object.fromEntries(Object.entries(spec.verzending?.velden ?? {}).map(([naam, bron]) => [naam, bronWaarde(bron, gram, grammen) ?? null]));
  return {
    ...extra,
    berichtsoort: model.soort,
    vastlegging: gram.id,
    kanaal: model.kanaal?.code ?? null,
    verzonden_op: dag,
    inhoud,
    hash,
    vervangt: vervangt ?? null,
  };
}

/** Whether `gram` is a fact of sending or forwarding under `spec` (`verzending`). */
export function isVerzending(gram: Gram, spec?: Berichtenspec | null): boolean {
  const v = spec?.verzending;
  if (!v || !gram.fact) return false;
  const feit = `${gram.basis}#${gram.fact}`;
  if (feit === v.feit || feit === v.doorsturen) return true;
  // The receipt of a forwarded message: a fact of the same article that holds the frozen content.
  return !!v.doorsturen && gram.basis === v.doorsturen.split('#').slice(0, 2).join('#') && typeof gram.fields?.inhoud === 'string';
}

/** The bottom sheet of the letter about a record, over whatever is open: `#bericht/<id>` (BriefSheet.vue). */
export const BERICHT = '#bericht/';
export const berichtHash = (id: string) => `${BERICHT}${id}`;

/**
 * Whether a letter about `gram` is read apart from its page: a fact
 * of sending, or a record other than a decision that the message spec writes
 * about, such as the acknowledgement of an application. A decision is not one:
 * its page is the letter that makes it known.
 */
export function heeftBrief(gram: Gram, stand: Pick<Stand, 'rollen'>, spec?: Berichtenspec | null): boolean {
  if (isVerzending(gram, spec)) return true;
  return !isBesluit(gram, stand) && !!templateVoor(gram, rolVan(gram, stand), spec);
}

/** The hash of a frozen message as a short label, as the screens show it beside the letter. */
export function kortHash(hash: string): string {
  return hash.slice(0, 12);
}

/**
 * Whether `gram` holds a frozen message ([`Bevroren`]): a fact of sending or forwarding under `spec`, or a record
 * that carries the frozen content and its hash, such as the receipt of a forwarded message.
 */
export function houdtBevrorenBericht(gram: Gram, spec?: Berichtenspec | null): boolean {
  return isVerzending(gram, spec) || (typeof gram.fields?.inhoud === 'string' && typeof gram.fields?.hash === 'string');
}

/**
 * The fields of `gram` for a list of what it holds. A record that holds a frozen message ([`houdtBevrorenBericht`])
 * is shown with its letter, which renders the content, so the list leaves the content out and keeps the hash as a
 * short label: it shows the letter is frozen. Any other record, and one whose content no letter can be read from,
 * keeps its fields as they are.
 */
export function lijstvelden(gram: Gram, spec?: Berichtenspec | null): Record<string, unknown> {
  const velden = gram.fields ?? {};
  if (!houdtBevrorenBericht(gram, spec) || !verzondenBericht(gram)) return velden;
  const bevroren: Record<keyof Bevroren, (waarde: unknown) => unknown> = {
    inhoud: () => undefined,
    hash: (waarde) => (typeof waarde === 'string' ? kortHash(waarde) : waarde),
  };
  return Object.fromEntries(
    Object.entries(velden)
      .map(([naam, waarde]) => [naam, naam in bevroren ? bevroren[naam as keyof Bevroren](waarde) : waarde] as const)
      .filter(([, waarde]) => waarde !== undefined),
  );
}

/** The facts of sending of the record `id` among `grammen`, oldest first; the last one stands. */
export function verzendingenVan(id: string, grammen: Gram[], spec?: Berichtenspec | null): Gram[] {
  return grammen
    .filter((g) => isVerzending(g, spec) && g.fields?.vastlegging === id)
    .sort((a, b) => (a.recorded_on < b.recorded_on ? -1 : a.recorded_on > b.recorded_on ? 1 : 0));
}

/**
 * The message as it was sent, from the fact `gram` that holds it: its frozen content, never rebuilt. With the day
 * it went, the hash and what it replaced. Content that no longer matches its hash is shown with a violation.
 */
export function verzondenBericht(gram: Gram): Berichtmodel | null {
  const inhoud = gram.fields?.inhoud;
  if (typeof inhoud !== 'string') return null;
  let model: Berichtmodel;
  try {
    model = JSON.parse(inhoud) as Berichtmodel;
  } catch {
    return null;
  }
  const hash = String(gram.fields?.hash ?? '');
  model.verzonden = {
    op: String(gram.fields?.verzonden_op ?? gram.recorded_on),
    hash,
    vervangt: typeof gram.fields?.vervangt === 'string' ? gram.fields.vervangt : null,
    feit: gram.id,
  };
  if (sha256(inhoud) !== hash) {
    model.schendingen = [
      ...(model.schendingen ?? []),
      { soort: 'spec', tekst: 'De inhoud van het verzonden bericht klopt niet met de hash die bij het verzenden werd vastgelegd.' },
    ];
  }
  return model;
}
