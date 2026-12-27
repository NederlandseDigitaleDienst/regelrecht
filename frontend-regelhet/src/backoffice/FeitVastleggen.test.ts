// The sheet that records a fact. Opened on a fact the law requires for a
// record (`open_work`), it does not ask what it takes from that record, shows
// it instead, and sends the record along (`verwijst_naar`).
import { flushPromises, mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import SpecFormulier from '../gedeeld/SpecFormulier.vue';
import type { Gram, Handeling } from '../gedeeld/types';
import { createMemoryHistory, createRouter } from 'vue-router';
import { submit } from '../testondersteuning/formulier';
import FeitVastleggen from './FeitVastleggen.vue';

const handeling: Handeling = {
  feit: 'beleid#5#advies_uitgebracht',
  velden: [
    { naam: 'bsn_aanvrager', type: 'string', basis: 'beleid#5' },
    { naam: 'datum_onderzoek', type: 'date', basis: 'beleid#5' },
  ],
};

async function open(keuze: { cel: string; handeling: Handeling; verwijst_naar?: string; gegeven?: Record<string, unknown> }, besluiten?: { id: string; tekst: string }[]) {
  const vastleggen = vi.fn(async () => ({}) as Gram);
  const router = createRouter({ history: createMemoryHistory(), routes: [{ path: '/:p(.*)*', component: { render: () => null } }] });
  await router.push('/backoffice');
  const w = mount(FeitVastleggen, {
    props: { keuze: null, vastleggen, besluiten },
    global: { plugins: [router], stubs: { teleport: true } },
  });
  await w.setProps({ keuze });
  await flushPromises();
  return { w, vastleggen, router };
}

describe('FeitVastleggen', () => {
  it('asks every field of a fact recorded on its own', async () => {
    const { w } = await open({ cel: 'adviseur', handeling });
    const velden = w.findComponent(SpecFormulier).props('velden') as { veld: { naam: string } }[];
    expect(velden.map((v) => v.veld.naam)).toEqual(['bsn_aanvrager', 'datum_onderzoek']);
  });

  it('requires a field the law does not let be empty, but no checkbox and no field that may stay empty', async () => {
    const velden = [
      { naam: 'datum_onderzoek', type: 'date', basis: 'beleid#5' },
      { naam: 'toelichting', type: 'string', mag_leeg: true, basis: 'beleid#5' },
      { naam: 'loopbeperking', type: 'boolean', basis: 'beleid#5' },
    ];
    const { w } = await open({ cel: 'adviseur', handeling: { feit: 'beleid#5#advies_uitgebracht', velden } });
    const verplicht = (w.findComponent(SpecFormulier).props('velden') as { veld: { naam: string }; verplicht?: boolean }[]).map((v) => [v.veld.naam, !!v.verplicht]);
    expect(verplicht).toEqual([
      ['datum_onderzoek', true],
      ['toelichting', false],
      ['loopbeperking', false],
    ]);
  });

  it('takes from the record what the law fills from it, and sends only the rest with the record', async () => {
    const { w, vastleggen } = await open({ cel: 'adviseur', handeling, verwijst_naar: 'v1', gegeven: { bsn_aanvrager: '999990020' } });
    // Every field goes to the form; the one taken from the record is fixed there.
    const velden = w.findComponent(SpecFormulier).props('velden') as { veld: { naam: string }; systeem?: unknown }[];
    expect(velden.filter((v) => !v.systeem).map((v) => v.veld.naam)).toEqual(['datum_onderzoek']);
    // Shown as a row of a list, not as an input, with the record as its origin.
    const [rij, waarde] = w.findAll('nldd-list nldd-text-cell');
    expect(rij!.attributes('text')).toBe('Bsn aanvrager');
    expect(rij!.attributes('supporting-text')).toContain('Uit het stuk waarvoor de wet dit vraagt');
    expect(waarde!.attributes('text')).toBe('999990020');
    w.findComponent(SpecFormulier).vm.$emit('zet', 'datum_onderzoek', '2026-10-14');
    await submit(w, 'Leg vast');
    // The server fills the given field from the record itself.
    expect(vastleggen).toHaveBeenCalledWith(
      { cel: 'adviseur', feit: handeling.feit, velden: { datum_onderzoek: '2026-10-14' }, verwijst_naar: 'v1' },
      expect.any(String),
    );
  });

  it('asks which decision a fact without a record is about, and sends the answer along', async () => {
    const afgifte: Handeling = { feit: 'beleid#5#AFGIFTE', velden: [] };
    const { w, vastleggen } = await open({ cel: 'gemeente', handeling: afgifte }, [{ id: 'b1', tekst: 'Besluit van 13 oktober 2026' }]);
    expect(w.find('nldd-top-title-bar').attributes('text')).toBe('Afgifte vastleggen');
    const zoek = () => w.find('nldd-form-field[label="Bij besluit"] select');
    const keuze = zoek();
    // No answer yet, and the browser does not let the form go without one.
    expect((keuze.element as HTMLSelectElement).value).toBe('');
    expect(keuze.attributes('required')).toBeDefined();
    expect(w.find('nldd-form-field[label="Bij besluit"] nldd-validation-list').exists()).toBe(true);
    expect(keuze.findAll('option').map((o) => o.text())).toEqual(['Kies een besluit', 'Besluit van 13 oktober 2026', 'Geen besluit']);
    await keuze.setValue('b1');
    await submit(w, 'Leg vast');
    expect(vastleggen).toHaveBeenLastCalledWith({ cel: 'gemeente', feit: afgifte.feit, velden: {}, verwijst_naar: 'b1' }, expect.any(String));
    await zoek().setValue('geen');
    await submit(w, 'Leg vast');
    expect(vastleggen).toHaveBeenLastCalledWith({ cel: 'gemeente', feit: afgifte.feit, velden: {} }, expect.any(String));
    // Another fact starts without an answer.
    await w.setProps({ keuze: { cel: 'gemeente', handeling: { feit: 'beleid#5#BESTELLING', velden: [] } } });
    expect((zoek().element as HTMLSelectElement).value).toBe('');
  });

  it('asks for no decision when the fact is required for a record', async () => {
    const { w } = await open({ cel: 'adviseur', handeling, verwijst_naar: 'v1' }, [{ id: 'b1', tekst: 'Besluit' }]);
    expect(w.find('nldd-form-field[label="Bij besluit"]').exists()).toBe(false);
  });

  it('anchors the bar to a title in the page, and records with an imperative in the actions of the form', async () => {
    const { w } = await open({ cel: 'adviseur', handeling });
    const titel = w.find('nldd-title[heading-level="2"]');
    expect(titel.attributes('text')).toBe(w.find('nldd-top-title-bar').attributes('text'));
    expect(w.find('nldd-top-title-bar').attributes('collapse-anchor')).toBe(titel.attributes('id'));
    expect(w.find('nldd-form nldd-form-actions nldd-button-group nldd-button[type="submit"]').attributes('text')).toBe('Leg vast');
    expect(w.findComponent(SpecFormulier).props('artikelen')).toBe(false);
  });

  it('asks the fields in one flat list, without the group headings of the applicant\'s form', async () => {
    const { w } = await open({ cel: 'adviseur', handeling });
    await w.setProps({ teksten: { bsn_aanvrager: { group: 'Uw persoonsgegevens' } } });
    const velden = w.findComponent(SpecFormulier).props('velden') as { groep: string }[];
    expect(velden.map((v) => v.groep)).toEqual(['', '']);
    expect(w.text()).not.toContain('Uw persoonsgegevens');
  });

  it('lists per article what the fact asks and who fills it, on a page of its own', async () => {
    const { w, router } = await open({ cel: 'adviseur', handeling, verwijst_naar: 'v1', gegeven: { bsn_aanvrager: '999990020' } });
    const link = w.find('nldd-link a');
    // The page has an address of its own, beside the sheet's.
    expect(link.attributes('href')).toBe('#vastleggen-herkomst/adviseur/advies_uitgebracht/v1');
    await link.trigger('click');
    await flushPromises();
    expect(router.currentRoute.value.hash).toBe('#vastleggen-herkomst/adviseur/advies_uitgebracht/v1');
    const balk = w.find('nldd-top-title-bar');
    expect(balk.attributes('text')).toBe('Waar deze gegevens vandaan komen');
    expect(balk.attributes('back-text')).toBe('Advies uitgebracht vastleggen');
    expect(w.findAll('nldd-title[heading-level="3"]').map((t) => t.attributes('text'))).toHaveLength(1);
    expect(w.findAll('nldd-rich-text li').map((li) => li.text())).toEqual([
      expect.stringMatching(/: uit het stuk waarvoor de wet dit vraagt\.$/),
      expect.stringMatching(/: u vult dit in\.$/),
    ]);
    await balk.trigger('back');
    await flushPromises();
    expect(router.currentRoute.value.hash).toBe('#vastleggen/adviseur/advies_uitgebracht/v1');
    expect(w.find('nldd-top-title-bar').attributes('text')).toBe('Advies uitgebracht vastleggen');
  });
});
