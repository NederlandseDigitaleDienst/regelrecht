// The page after a submission, as the confirmation pattern of the design
// system asks: what happened as the h1, which takes the focus, the reference
// under it, what happens now from the timeline the server gives, one way on,
// and the outcome in the page title.
import { flushPromises, mount } from '@vue/test-utils';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import { paginatitel, schermtitel } from '../gedeeld/schil';
import type { Gram, Tijdlijn } from '../gedeeld/types';
import { burgerRoutes } from './routes';
import { AANVRAAG, maakCasus, maakGram } from '../testondersteuning/casus';

const casus = maakCasus({
  uitkomst: 'verleend',
  indieningen: [AANVRAAG],
  andere_cellen: [{ cel: 'adviseur', cel_naam: 'Adviesdienst Voorbeeld' }],
});
const aanvraag: Gram = maakGram('0a1b2c3d-0000', 'AANVRAAG');
const besluit: Gram = maakGram('b0000000-0000', 'BESLUIT');
/** The timeline as the server gives it: the application, an advice it waits for and the decision on it. */
const tijdlijn: Tijdlijn = {
  stuk: aanvraag.id,
  grammen: [aanvraag],
  stand: { rollen: { [aanvraag.id]: 'indiening' }, herroepen: {}, antwoorden: { [aanvraag.id]: { soort: 'open' } } },
  door_het_systeem: {},
  // The server lists the decision first; the page puts the advice before it, as the decision takes it.
  volgende: [
    { soort: 'besluit', wie: 'uitvoerder', cel: 'gemeente', op: aanvraag.id },
    { soort: 'feit', wie: 'externe_partij', cel: 'adviseur', op: aanvraag.id, feit: 'beleid#5#advies_uitgebracht', vanaf: '2026-10-13' },
  ],
};

let vormenErbij: Record<string, unknown> = {};
const uitkomsten = vi.fn(async (_id: string): Promise<Record<string, unknown>> => ({ laatste_dag: '2026-12-08' }));
const tijdlijnVan = vi.fn(async (_id: string): Promise<Tijdlijn> => tijdlijn);
vi.mock('./api', () => ({
  burgerApi: {
    casus: async () => casus,
    formulier: async () => ({ indieningen: {}, besluiten: {}, teksten: {}, ...vormenErbij }),
    ik: async () => null,
    dossier: async () => ({ grammen: [aanvraag, besluit], stand: tijdlijn.stand }),
    tijdlijn: (id: string) => tijdlijnVan(id),
    uitkomsten: (id: string) => uitkomsten(id),
  },
}));

async function toon(id = aanvraag.id) {
  const router = createRouter({ history: createMemoryHistory(), routes: burgerRoutes });
  await router.push({ name: 'ontvangen', params: { ontvangen: id } });
  const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } }, attachTo: document.body });
  await flushPromises();
  return { w, router };
}
const stappen = (w: Awaited<ReturnType<typeof toon>>['w']) =>
  w.findAll('nldd-list[accessible-label="Wat er nu gebeurt"] nldd-list-item').map((r) => ({
    status: r.find('nldd-step-cell').attributes('status'),
    tekst: r.find('nldd-text-cell').attributes('text'),
    toelichting: r.find('nldd-text-cell').attributes('supporting-text'),
  }));

let open: ReturnType<typeof mount> | undefined;
beforeEach(() => {
  vormenErbij = {};
  uitkomsten.mockClear();
});
afterEach(() => open?.unmount());

describe('the page after a submission', () => {
  it('says what happened as the h1, with the reference under it, and focuses the heading', async () => {
    const { w } = await toon();
    open = w;
    const kop = w.find('h1');
    expect(kop.text()).toBe('We hebben uw aanvraag ontvangen');
    expect(document.activeElement).toBe(kop.element);
    expect(w.find('nldd-text').attributes('text')).toBe('Uw kenmerk is 0A1B2C3D. U diende uw aanvraag in op 13 oktober 2026; dat is de dagtekening.');
    expect(paginatitel([schermtitel.value, 'Mijn aanvragen'])).toBe('Aanvraag ontvangen · Mijn aanvragen · RegelHet');
  });

  it('lists what happens now from the timeline: the receipt done, then the advice, then the decision', async () => {
    const { w } = await toon();
    open = w;
    expect(tijdlijnVan).toHaveBeenCalledWith(aanvraag.id);
    expect(stappen(w)).toEqual([
      { status: 'past', tekst: 'Aanvraag', toelichting: '13 oktober 2026 · gemeente Voorbeeld' },
      { status: 'current', tekst: 'Advies uitgebracht', toelichting: expect.stringMatching(/^Aan zet: Adviesdienst Voorbeeld · /) },
      { status: 'future', tekst: 'Beslissen op aanvraag van 13 oktober 2026', toelichting: 'Aan zet: gemeente Voorbeeld' },
    ]);
    // Without a deadline in the UI spec the server is not asked for one.
    expect(uitkomsten).not.toHaveBeenCalled();
  });

  it('names the last day to decide where the UI spec names the outcome that holds it', async () => {
    vormenErbij = { uiterste_datum: 'laatste_dag' };
    const { w } = await toon();
    open = w;
    expect(stappen(w).at(-1)?.toelichting).toBe('Aan zet: gemeente Voorbeeld · Uiterlijk op 8 december 2026');
  });

  it('offers one way on, to the citizen\'s applications', async () => {
    const { w, router } = await toon();
    open = w;
    const knoppen = w.findAll('nldd-button');
    expect(knoppen).toHaveLength(1);
    expect(knoppen[0]!.attributes()).toMatchObject({ appearance: 'secondary', text: 'Naar mijn aanvragen', href: '/burger' });
    await knoppen[0]!.trigger('click');
    await flushPromises();
    expect(router.currentRoute.value.name).toBe('dossier');
  });

  it('confirms nothing for a record that is not in the dossier', async () => {
    const { w } = await toon('onbekend');
    open = w;
    expect(w.find('h1').exists()).toBe(false);
    expect(w.find('nldd-inline-dialog').attributes('text')).toBe('Dit stuk staat niet in uw dossier');
  });

  it('confirms no record that is not a submission, such as a decision in the dossier', async () => {
    const { w } = await toon(besluit.id);
    open = w;
    expect(w.find('h1').exists()).toBe(false);
    expect(w.find('nldd-inline-dialog').attributes('text')).toBe('Dit stuk staat niet in uw dossier');
  });

  it('keeps the last day of the address it shows, when an earlier answer comes late', async () => {
    vormenErbij = { uiterste_datum: 'laatste_dag' };
    let laat: (v: Record<string, unknown>) => void = () => {};
    uitkomsten.mockImplementationOnce(() => new Promise((r) => (laat = r)));
    const { w, router } = await toon();
    open = w;
    // The first answer is still out; the reader opens the page again.
    await router.push({ name: 'ontvangen', params: { ontvangen: besluit.id } });
    await router.push({ name: 'ontvangen', params: { ontvangen: aanvraag.id } });
    await flushPromises();
    laat({ laatste_dag: '2026-01-01' });
    await flushPromises();
    expect(stappen(w).at(-1)?.toelichting).toBe('Aan zet: gemeente Voorbeeld · Uiterlijk op 8 december 2026');
  });
});
