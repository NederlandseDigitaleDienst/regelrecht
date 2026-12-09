// The timeline of an application: its records in the server's order, each
// opening its own screen where the side has one, and under them the next
// steps with who is to act, in the words of the records, the case and the
// UI spec.
import { flushPromises, mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import { artikelNaam } from './keten';
import TijdlijnLijst from './TijdlijnLijst.vue';
import type { Casus, Gram, Tijdlijn } from './types';
import { maakCasus, maakGram } from '../testondersteuning/casus';

const casus = maakCasus({
  uitkomst: 'verleend',
  andere_cellen: [{ cel: 'rechtbank', cel_naam: 'Rechtbank Voorbeeld' }],
  vandaag: '2026-10-20',
});
const aanvraag = maakGram('a', 'AANVRAAG');
const verzoek = maakGram('v', 'EXECUTOGRAM', { basis: 'beleid#9', fact: 'onderzoek_aangevraagd' });
const besluit = maakGram('b', 'BESCHIKKING', { refers_to: 'a', outputs: { verleend: true, termijn_einddatum: '2026-12-01' } });
const tijdlijn: Tijdlijn = {
  stuk: 'a',
  grammen: [aanvraag, verzoek, besluit],
  stand: {
    rollen: { a: 'indiening', v: 'vastlegging', b: 'besluit' },
    herroepen: {},
    antwoorden: { a: { soort: 'besloten', besluit: 'b' } },
  },
  door_het_systeem: { v: 'beleid#9' },
  volgende: [
    { soort: 'feit', wie: 'uitvoerder', cel: 'gemeente', op: 'b', feit: 'beleid#5#kaart_uitgereikt', vanaf: '2026-10-13' },
    { soort: 'termijn', wie: 'indiener', op: 'b', veld: 'termijn_einddatum', tot: '2026-12-01' },
  ],
};
const metGgd: Casus = { ...casus, andere_cellen: [...casus.andere_cellen, { cel: 'ggd', cel_naam: 'GGD Voorbeeld' }] };
const teksten = { termijn_einddatum: { label: 'Laatste dag voor bezwaar of beroep' } };

async function toon(props: Partial<InstanceType<typeof TijdlijnLijst>['$props']> = {}) {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: { template: '<div />' } },
      { path: '/stuk/:id', name: 'stuk', component: { template: '<div />' } },
    ],
  });
  await router.push('/');
  const w = mount(TijdlijnLijst, {
    props: { tijdlijn, casus, kant: 'burger', teksten, ...props },
    global: { plugins: [router] },
  });
  await flushPromises();
  return { w, router };
}

const cellen = (w: Awaited<ReturnType<typeof toon>>['w']) =>
  w.findAll('nldd-text-cell').map((c) => [c.attributes('overline') ?? '', c.attributes('text'), c.attributes('supporting-text')]);

describe('the timeline of an application', () => {
  it('shows the records in order, then the next steps, on one track', async () => {
    const { w } = await toon();
    expect(cellen(w)).toEqual([
      ['', 'Aanvraag', '13 oktober 2026 · gemeente Voorbeeld'],
      ['', 'Onderzoek aangevraagd', `13 oktober 2026 · gemeente Voorbeeld · Automatisch vastgelegd volgens ${artikelNaam('beleid#9')}`],
      ['', 'Besluit (beschikking)', '13 oktober 2026 · gemeente Voorbeeld'],
      ['Volgende stap', 'Kaart uitgereikt', 'Aan zet: gemeente Voorbeeld · Bij besluit (beschikking) van 13 oktober 2026 · Vanaf 13 oktober 2026'],
      ['Volgende stap', 'Laatste dag voor bezwaar of beroep: 1 december 2026', 'Aan zet: u · Bij besluit (beschikking) van 13 oktober 2026'],
    ]);
    const stappen = w.findAll('nldd-step-cell');
    expect(stappen.map((s) => s.attributes('status'))).toEqual(['past', 'past', 'past', 'current', 'future']);
    expect(stappen.map((s) => s.attributes('position'))).toEqual(['first', 'between', 'between', 'between', 'last']);
    // What is done carries a check mark, in a lane wide enough for it.
    expect(stappen.map((s) => s.attributes('icon') ?? '')).toEqual(['check-mark', 'check-mark', 'check-mark', '', '']);
    expect(new Set(stappen.map((s) => s.attributes('size')))).toEqual(new Set(['md']));
    expect(w.findAll('nldd-tag').map((t) => t.attributes('text'))).toEqual(['Toegewezen']);
  });

  it('names who acts as the employee reads it', async () => {
    const { w } = await toon({ kant: 'medewerker' });
    const volgende = cellen(w).filter(([o]) => o === 'Volgende stap');
    expect(volgende.map(([, , regel]) => regel?.split(' · ')[0])).toEqual(['Aan zet: gemeente Voorbeeld', 'Aan zet: de indiener']);
  });

  it('opens a record with a details button where the side can show it, but not the one on screen', async () => {
    const geopend: string[] = [];
    const opent = (g: Gram) => (g.kind === 'AANVRAAG' ? undefined : () => geopend.push(g.id));
    const { w } = await toon({ opent, huidig: 'b' });
    const rijen = w.findAll('nldd-list-item');
    // No row is a button itself.
    expect(rijen.some((r) => r.attributes('button') !== undefined)).toBe(false);
    // The decision is on screen: its row neither opens nor stands out.
    expect(rijen.map((r) => r.find('nldd-icon-button').exists())).toEqual([false, true, false, false, false]);
    expect(rijen.some((r) => r.attributes('current'))).toBe(false);
    const knop = rijen[1]!.find('nldd-icon-button');
    expect([knop.attributes('icon'), knop.attributes('text')]).toEqual(['info', 'Details']);
    await knop.trigger('click');
    expect(geopend).toEqual(['v']);
    w.unmount();
  });

  it('opens the letter about a record with an info button on its row, also on the record on screen', async () => {
    const gelezen: string[] = [];
    const geopend: string[] = [];
    const bericht = (g: Gram) => (g.kind === 'AANVRAAG' ? () => gelezen.push(g.id) : undefined);
    const opent = (g: Gram) => () => geopend.push(g.id);
    const { w } = await toon({ bericht, opent, huidig: 'a' });
    const rijen = w.findAll('nldd-list-item');
    const knoppen = rijen.map((r) => r.find('nldd-icon-button')).map((k) => (k.exists() ? k.attributes('text') : ''));
    // The application on screen has its letter; the other records still open.
    expect(knoppen).toEqual(['Bericht', 'Details', 'Details', '', '']);
    const knop = rijen[0]!.find('nldd-icon-button');
    expect([knop.attributes('icon'), knop.attributes('accessible-label')]).toEqual(['info', 'Bericht bij aanvraag']);
    await knop.trigger('click');
    expect(gelezen).toEqual(['a']);
    expect(geopend).toEqual([]);
    w.unmount();
  });

  it('puts a fact another authority establishes before the decision, as the step that is current', async () => {
    const open: Tijdlijn = {
      ...tijdlijn,
      grammen: [aanvraag],
      volgende: [
        { soort: 'feit', wie: 'externe_partij', cel: 'ggd', op: 'a', feit: 'beleid#5#advies_uitgebracht', vanaf: '2026-10-13' },
        { soort: 'besluit', wie: 'uitvoerder', cel: 'gemeente', op: 'a' },
      ],
    };
    const { w } = await toon({ tijdlijn: open, casus: metGgd, kant: 'medewerker' });
    expect(cellen(w)).toEqual([
      ['', 'Aanvraag', '13 oktober 2026 · gemeente Voorbeeld'],
      [
        'Volgende stap',
        'Advies uitgebracht',
        'Aan zet: GGD Voorbeeld, in te voeren in het beheerpaneel · Bij aanvraag van 13 oktober 2026 · Vanaf 13 oktober 2026',
      ],
      ['Volgende stap', 'Beslissen op aanvraag van 13 oktober 2026', 'Aan zet: gemeente Voorbeeld'],
    ]);
    expect(w.findAll('nldd-step-cell').map((c) => c.attributes('status'))).toEqual(['past', 'current', 'future']);
  });

  it('names the cell that recorded an answer to another cell\'s record, and the sender of a received copy', async () => {
    // The GGD's advice holds the application as `received` and refers to nothing (RFC-061).
    const advies = maakGram('n', 'EXECUTOGRAM', {
      basis: 'beleid#5',
      fact: 'advies_uitgebracht',
      recording_actor: 'ggd',
      received: { from: 'gemeente', id: 'a' },
    });
    // The receipt of a copy names what it received and refers to it (RFC-053).
    const afschrift = maakGram('u', 'EXECUTOGRAM', { basis: 'awb#8:79', fact: 'afschrift_ontvangen', refers_to: 'b', received: { from: 'rechtbank', id: 'x' } });
    const met: Tijdlijn = {
      ...tijdlijn,
      grammen: [aanvraag, advies, afschrift],
      stand: { ...tijdlijn.stand, rollen: { a: 'indiening', n: 'vastlegging', u: 'vastlegging' } },
      volgende: [],
    };
    const { w } = await toon({ tijdlijn: met, casus: metGgd });
    expect(cellen(w).map(([, tekst, regel]) => [tekst, regel?.split(' · ')[1]])).toEqual([
      ['Aanvraag', 'gemeente Voorbeeld'],
      ['Advies uitgebracht', 'GGD Voorbeeld'],
      ['Afschrift ontvangen', 'Rechtbank Voorbeeld'],
    ]);
  });

  it('shows no buttons where the side opens nothing', async () => {
    const { w } = await toon();
    expect(w.findAll('nldd-icon-button')).toHaveLength(0);
    expect(document.body.querySelector('nldd-sheet')).toBeNull();
    w.unmount();
  });

  it('says when nothing is open, and when it did not load', async () => {
    const { w } = await toon({ tijdlijn: { ...tijdlijn, volgende: [] } });
    expect(w.text()).toContain('Er staat nu niets open bij deze aanvraag.');
    const { w: fout } = await toon({ tijdlijn: null, fout: 'stuk' });
    expect(fout.find('nldd-inline-dialog').attributes('text')).toBe('De tijdlijn laadt niet');
  });
});
