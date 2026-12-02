// The message of a decision sent by the screen that took the decision, where
// the message spec says so (`verzending.na_besluit`): only a complete message
// through the portal, after a decision that was recorded; what the banner
// says when it went and when it did not; and that a failure leaves the
// decision as it is. The names are made up.
import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import type { Berichtmodel } from '../gedeeld/bericht';
import type { Berichtenspec, Casus, Gram, Ik, Stand, Vormen } from '../gedeeld/types';
import type { Beslissing, Kroniek } from './api';
import BehandelenPaneel from './BehandelenPaneel.vue';
import { directeSleutel, nietDirect } from './verzenden';

const FEIT = 'regeling_x#9#bericht_verzonden';
function gram(id: string, kind: string, basis: string, refers_to?: string): Gram {
  return { id, kind, basis, refers_to, recorded_on: '2026-11-15', recording_actor: 'gemeente' };
}
const aanvraag = gram('c', 'AANVRAAG', 'wet#1');
const besluit = { ...gram('e', 'BESCHIKKING', 'wet#1', 'c'), outputs: { verleend: true } };
/** The message as the builder would give it: complete, through the portal. */
const compleet = { soort: 'beschikking', kanaal: { code: 'portaal', naam: 'In het portaal', grond: [] }, schendingen: [] } as unknown as Berichtmodel;
const stand = { model: compleet as Berichtmodel | null };

const beslissen = vi.fn(async (_b: Beslissing, _sleutel: string) => ({ besluit, waarom: { ingevuld: [], antwoorden: [], bevindingen: [] } }));
const verzend = vi.fn(async (..._a: unknown[]) => gram('v', 'EXECUTOGRAM', 'regeling_x#9'));
vi.mock('./api', () => ({
  backofficeApi: {
    beslissen: (b: Beslissing, s: string) => beslissen(b, s),
    voorvertoning: async () => ({ stil: [], voorlopig: { besluit: { ...gram('p', 'BESCHIKKING', 'wet#1', 'c'), outputs: { verleend: true } } } }),
    verzoeken: async () => ({ verzoeken: [] }),
    waarom: async () => ({ ingevuld: [], antwoorden: [], bevindingen: [] }),
    tijdlijn: async () => ({ stuk: 'c', grammen: [], stand: { rollen: {}, herroepen: {}, antwoorden: {} }, door_het_systeem: {}, volgende: [] }),
    notities: async () => [],
  },
  beheerApi: {},
}));
// The builder of a message has tests of its own (gedeeld/bericht.test.ts); here it gives what the test sets.
vi.mock('./verzenden', async (echt) => ({
  ...(await echt<typeof import('./verzenden')>()),
  berichtVan: () => stand.model,
  verzend: (...a: unknown[]) => verzend(...a),
}));

const casus: Casus = { id: 'voorbeeld', cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', artikel: 'wet#1', besluit: 'wet#1', uitkomst: 'verleend', andere_cellen: [], indieningen: [], vandaag: '2026-12-01' };
const beslisser: Ik = {
  sub: 'x',
  naam: null,
  burger: false,
  identiteit: null,
  niveau: 'beslisser',
  cellen: [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }],
  partijen_invoeren: false,
  klok_zetten: false,
};
const spec = (na_besluit?: boolean): Berichtenspec => ({ verzending: { feit: FEIT, ...(na_besluit === undefined ? {} : { na_besluit }) }, berichtsoorten: [] });
const vormen = (berichten: Berichtenspec) =>
  ({
    indieningen: { 'wet#1': { soort: 'AANVRAAG', basis: 'wet#1', besluit: 'wet#1', cel: 'gemeente', velden: [] } },
    besluiten: { 'wet#1': { soort: 'BESCHIKKING', basis: 'wet#1', cel: 'gemeente', ambtshalve: false, bevindingen: [], uitvoer: [] } },
    eigen: { cel: 'gemeente', handelingen: [] },
    andere_cellen: [],
    berichten,
  }) as unknown as Vormen;

enableAutoUnmount(afterEach);
async function rond() {
  await new Promise((r) => setTimeout(r, 0));
  await flushPromises();
}
/** The pane on the waiting application, decided through its sheet. */
async function besluitMet(berichten: Berichtenspec) {
  const wacht: Stand = { rollen: { c: 'indiening' }, herroepen: {}, antwoorden: { c: { soort: 'open' } } };
  const kroniek: Kroniek = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', kop: 1, grammen: [aanvraag], stand: wacht };
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/', component: { template: '<div />' } }] });
  const w = mount(BehandelenPaneel, {
    props: { cel: 'gemeente', id: 'c', casus, vormen: vormen(berichten), wie: beslisser, kronieken: [kroniek], open: [{ stuk: aanvraag }] },
    global: { stubs: { teleport: true }, plugins: [router] },
  });
  await rond();
  await w.findAll('nldd-button').find((b) => b.attributes('text') === 'Besluiten')!.trigger('click');
  await rond();
  await w.find('nldd-sheet nldd-button-group nldd-button').trigger('click');
  await rond();
  return w;
}
const banners = (w: Awaited<ReturnType<typeof besluitMet>>) => w.findAll('nldd-banner').map((b) => [b.attributes('text'), b.attributes('variant'), b.attributes('supporting-text')]);

beforeEach(() => {
  beslissen.mockClear();
  verzend.mockReset().mockResolvedValue(gram('v', 'EXECUTOGRAM', 'regeling_x#9'));
  stand.model = compleet;
});

describe('whether the screen sends the message itself', () => {
  it('only where the message spec says so, for a complete message through the portal', () => {
    expect(nietDirect(compleet, spec(true))).toBe('');
    // Without the key, or with it off: an act of its own, as before.
    expect(nietDirect(compleet, spec())).not.toBe('');
    expect(nietDirect(compleet, spec(false))).not.toBe('');
    expect(nietDirect(compleet, null)).not.toBe('');
    // No kind of message for this decision.
    expect(nietDirect(null, spec(true))).toContain('geen bericht');
    // On paper, or by a way the message does not name: the letter still has to go out.
    for (const code of ['papier', 'onbekend']) {
      expect(nietDirect({ ...compleet, kanaal: { code, naam: '', grond: [] } } as unknown as Berichtmodel, spec(true))).toContain('portaal');
    }
    expect(nietDirect({ ...compleet, kanaal: null }, spec(true))).toContain('portaal');
    // A remark of the spec about the template, such as a paragraph no part takes, holds nothing back.
    expect(nietDirect({ ...compleet, opmerkingen: ['the paragraph x stands in no part'] } as Berichtmodel, spec(true))).toBe('');
    // A violation of the template, such as a key without a value.
    const schending = { ...compleet, schendingen: [{ soort: 'sleutel_zonder_waarde', tekst: 'x' }] } as Berichtmodel;
    expect(nietDirect(schending, spec(true))).toContain('niet compleet');
  });

  it('uses one idempotency key per decision, within what the server takes', () => {
    expect(directeSleutel('e')).toBe(directeSleutel('e'));
    expect(directeSleutel('e')).not.toBe(directeSleutel('f'));
    expect(directeSleutel('01a2381e-f653-755f-8c5c-d339ddf94695')).toMatch(/^[\x21-\x7e]{1,128}$/);
  });
});

describe('the decision with its message', () => {
  it('sends the message right after a decision that was recorded, once, and says both', async () => {
    const w = await besluitMet(spec(true));
    expect(beslissen).toHaveBeenCalledTimes(1);
    expect(verzend).toHaveBeenCalledTimes(1);
    // The message of this decision, among the records with the decision, under the key of the decision.
    const [model, van, grammen, metSpec, sleutel] = verzend.mock.calls[0]!;
    expect(model).toBe(compleet);
    expect((van as Gram).id).toBe('e');
    expect((grammen as Gram[]).map((g) => g.id)).toEqual(['c', 'e']);
    expect((metSpec as Berichtenspec).verzending?.feit).toBe(FEIT);
    expect(sleutel).toBe(directeSleutel('e'));
    expect(beslissen.mock.invocationCallOrder[0]!).toBeLessThan(verzend.mock.invocationCallOrder[0]!);
    expect(banners(w)).toContainEqual(['Besluit genomen en bericht verzonden', 'success', undefined]);
    expect(w.emitted('besloten')).toHaveLength(1);
  });

  it('changes nothing without the key', async () => {
    const w = await besluitMet(spec());
    expect(beslissen).toHaveBeenCalledTimes(1);
    expect(verzend).not.toHaveBeenCalled();
    expect(banners(w)).toContainEqual(['Het besluit is genomen', 'success', undefined]);
  });

  it('does not send a letter on paper, and says the message is not sent yet', async () => {
    stand.model = { ...compleet, kanaal: { code: 'papier', naam: 'Op papier', grond: [] } } as Berichtmodel;
    const w = await besluitMet(spec(true));
    expect(beslissen).toHaveBeenCalledTimes(1);
    expect(verzend).not.toHaveBeenCalled();
    const banner = banners(w).find((b) => b[0] === 'Besluit genomen; het bericht is nog niet verzonden');
    expect(banner?.[1]).toBe('warning');
    expect(banner?.[2]).toContain('portaal');
  });

  it('does not send a message that violates its template', async () => {
    stand.model = { ...compleet, schendingen: [{ soort: 'sleutel_zonder_waarde', tekst: 'De sleutel bedrag heeft geen waarde.' }] } as Berichtmodel;
    const w = await besluitMet(spec(true));
    expect(verzend).not.toHaveBeenCalled();
    expect(banners(w).find((b) => b[0] === 'Besluit genomen; het bericht is nog niet verzonden')?.[2]).toContain('niet compleet');
  });

  it('keeps the decision when sending fails, and says why the message is not sent', async () => {
    verzend.mockRejectedValueOnce(new Error('the store is not reachable'));
    const w = await besluitMet(spec(true));
    expect(beslissen).toHaveBeenCalledTimes(1);
    expect(verzend).toHaveBeenCalledTimes(1);
    const banner = banners(w).find((b) => b[0] === 'Besluit genomen; het bericht is nog niet verzonden');
    expect(banner?.[2]).toContain('the store is not reachable');
    // The decision is taken: no banner says deciding failed, and the pane shows it.
    expect(banners(w).map((b) => b[0])).not.toContain('Dat lukt niet');
    expect(w.findAll('nldd-title').map((t) => t.attributes('text'))).toContain('Het besluit');
    expect(w.emitted('besloten')).toHaveLength(1);
  });
});
