// The button that sends the message of a decision is there only when there is
// a message to send: a template for the decision without a violation. A
// statement of reasons that could not be fetched is such a violation, and
// templates the server refused, or a decision without one, give a sentence
// instead of a button that does nothing.
import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Berichtenspec, Gram, Vormen, Waarom } from '../gedeeld/types';
import BerichtVerzenden from './BerichtVerzenden.vue';

const vastleggen = vi.fn(async () => ({}));
vi.mock('./api', () => ({ backofficeApi: { vastleggen: (...a: unknown[]) => vastleggen(...(a as [])) } }));
vi.mock('../gedeeld/api', () => ({ gedeeldApi: { klok: async () => ({ datum: '2026-11-25' }) } }));

enableAutoUnmount(afterEach);
beforeEach(() => vastleggen.mockClear());

const besluit: Gram = {
  id: 'b',
  kind: 'BESCHIKKING',
  basis: 'wet#2',
  refers_to: 'a',
  outputs: { verleend: false },
  recorded_on: '2026-11-25',
  recording_actor: 'gemeente',
};

/** A fictional template whose one part shows the chain of the decision as its statement of reasons. */
const metTemplate = {
  verzending: { feit: 'beleid#9#bericht_verzonden' },
  templates: [{ id: 'beschikking', besluit: 'wet#2', titel: 'Besluit', delen: [{ toont: 'verleend', uit: 'keten', nldd: 'nldd-rich-text', kop: 'Waarom' }] }],
} as unknown as Berichtenspec;

const keten = {
  ingevuld: [],
  antwoorden: [],
  bevindingen: [],
  keten: [{ soort: 'begrip', naam: 'inkomen_laag', waarde: true, ingevuld_door: 'finding' }],
} as unknown as Waarom;

function toon(berichten: Berichtenspec, extra: { waarom?: Waarom | null; waaromLaadt?: boolean } = {}) {
  const vormen = { teksten: {}, indieningen: {}, besluiten: {}, berichten } as unknown as Vormen;
  return mount(BerichtVerzenden, {
    props: { gram: besluit, grammen: [besluit], vormen, celNaam: () => 'gemeente Voorbeeld', waarom: null, mag: true, ...extra },
  });
}
const knop = (w: ReturnType<typeof toon>) => w.find('nldd-button[text="Bericht verzenden"]');
const banners = (w: ReturnType<typeof toon>) => w.findAll('nldd-banner').map((b) => b.attributes('text'));

describe('sending the message of a decision', () => {
  it('sends a message whose statement of reasons is there', async () => {
    const w = toon(metTemplate, { waarom: keten });
    expect(knop(w).attributes('disabled')).toBeUndefined();
    await knop(w).trigger('click');
    await flushPromises();
    expect(vastleggen).toHaveBeenCalledOnce();
  });

  it('does not send a message whose statement of reasons could not be fetched, and says so on the click', async () => {
    const w = toon(metTemplate, { waarom: null });
    // The button stays on: a click says why the message does not go.
    expect(knop(w).attributes('disabled')).toBeUndefined();
    expect(banners(w)).toEqual(['Het bericht heeft een fout']);
    await knop(w).trigger('click');
    await flushPromises();
    expect(vastleggen).not.toHaveBeenCalled();
    expect(w.find('nldd-inline-dialog[icon-color="critical"]').attributes('text')).toContain('zolang het fouten heeft');
  });

  it('waits for the statement of reasons while it is fetched, without calling it a fault', async () => {
    const w = toon(metTemplate, { waarom: null, waaromLaadt: true });
    expect(knop(w).attributes('disabled')).toBeUndefined();
    expect(banners(w)).toEqual([]);
    expect(w.find('nldd-activity-indicator').exists()).toBe(true);
    await knop(w).trigger('click');
    await flushPromises();
    expect(vastleggen).not.toHaveBeenCalled();
  });

  it('shows why the server refused the templates instead of a button', () => {
    const geweigerd = { verzending: metTemplate.verzending, templates: [], weigering: ['the decision of wet#2 is made known and has no template'] } as unknown as Berichtenspec;
    const w = toon(geweigerd, { waarom: keten });
    expect(knop(w).exists()).toBe(false);
    expect(banners(w)).toEqual(['De berichten kunnen niet worden verzonden']);
    expect(w.findAll('nldd-list-item nldd-text-cell').map((c) => c.attributes('text'))).toEqual([
      'the decision of wet#2 is made known and has no template',
    ]);
  });

  it('says a decision without a template has no message, instead of a button', () => {
    const elders = { ...metTemplate, templates: [{ ...metTemplate.templates[0], besluit: 'wet#3' }] } as unknown as Berichtenspec;
    const w = toon(elders, { waarom: keten });
    expect(knop(w).exists()).toBe(false);
    expect(w.find('nldd-inline-dialog').attributes('text')).toBe('Voor dit besluit is geen bericht');
  });
});
