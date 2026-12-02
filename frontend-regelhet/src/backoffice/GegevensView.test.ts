// The panel Gegevens: the executor's data as it stands now, what it rests on,
// and a change of a row or a new row as a fact recorded anew, with the keys
// of a changed row read-only. The names are made up.
import { flushPromises, mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import SpecFormulier from '../gedeeld/SpecFormulier.vue';
import type { Gegevenstabel, Handeling, Wetlink } from '../gedeeld/types';
import { SLEUTEL_HERKOMST } from './gegevensbeheer';
import GegevensView from './GegevensView.vue';

const FEIT = 'regeling_x#3#lid_ingeschreven';
const handeling: Handeling = {
  feit: FEIT,
  velden: [
    { naam: 'lidnummer', type: 'string', basis: 'regeling_x#3' },
    { naam: 'naam', type: 'string', basis: 'regeling_x#3' },
    { naam: 'ingeschreven_op', type: 'date', basis: 'regeling_x#3' },
  ],
  systeem: { ingeschreven_op: { soort: 'datum', waarde: '2026-10-13' } },
  gegevensbeheer: true,
};
const tabel = (toevoegen: boolean): Gegevenstabel => ({
  beheer: { tabel: 'LEDEN', feit: FEIT, sleutels: ['lidnummer'], toevoegen, grondslag: ['regeling_x#3'] },
  tabel: { naam: 'LEDEN', rol: 'gegevensbeheerder', feit: FEIT, label: 'Leden', kolommen: [{ name: 'lidnummer', label: 'Lidnummer' }, { name: 'naam' }] },
  rijen: [
    {
      waarden: { lidnummer: 'L-1', naam: 'Anna Voorbeeld' },
      velden: { lidnummer: 'L-1', naam: 'Anna Voorbeeld', ingeschreven_op: '2026-10-01' },
      stuk: 'r2',
      op: '2026-10-02',
      eerder: 1,
    },
  ],
});
const stand: { toevoegen: boolean; wetlinks: Wetlink[] } = { toevoegen: true, wetlinks: [] };
const vastleggen = vi.fn(async () => ({ id: 'r3' }));
const gegevens = vi.fn(async () => [tabel(stand.toevoegen)]);

vi.mock('./api', () => ({
  backofficeApi: {
    casus: async () => ({ cel: 'vereniging', cel_naam: 'vereniging Voorbeeld' }),
    formulier: async () => ({ eigen: { cel: 'vereniging', cel_naam: 'vereniging Voorbeeld', handelingen: [handeling] }, andere_cellen: [], teksten: {}, wetlinks: stand.wetlinks }),
    ik: async () => ({ niveau: 'lezer', cellen: [{ cel: 'vereniging', cel_naam: 'vereniging Voorbeeld', lezen: true, behandelen: false, beslissen: false, gegevens_beheren: true }] }),
    kroniek: async () => ({ cel: 'vereniging', cel_naam: 'vereniging Voorbeeld', kop: 0, grammen: [] }),
    gegevens: () => gegevens(),
    vastleggen: (...a: unknown[]) => (vastleggen as (...a: unknown[]) => Promise<unknown>)(...a),
  },
}));

async function toon() {
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [{ path: '/backoffice/gegevens/:tabel?', name: 'gegevens', component: GegevensView, props: true }],
  });
  await router.push('/backoffice/gegevens');
  const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
  await flushPromises();
  return w;
}
type W = Awaited<ReturnType<typeof toon>>;
const knop = (w: W, tekst: string) => w.findAll('nldd-button').find((b) => b.attributes('text') === tekst);
const formulier = (w: W) => w.findComponent(SpecFormulier);

beforeEach(() => {
  vastleggen.mockClear();
  gegevens.mockClear();
  stand.toevoegen = true;
  stand.wetlinks = [];
});

describe('the panel Gegevens', () => {
  it('shows the current rows, the day of each and what the table rests on, as a link where the UI spec gives one', async () => {
    stand.wetlinks = [{ law: 'regeling_x', url: 'https://editor.example.org/{law}/{article}', surfaces: ['backoffice'] }];
    const w = await toon();
    const koppen = w.findAll('nldd-table-row[slot="header"] nldd-text-cell').map((c) => c.attributes('text'));
    expect(koppen).toEqual(['Lidnummer', 'Naam', 'Vastgelegd op', '']);
    const cellen = w.findAll('nldd-table-row:not([slot]) nldd-text-cell').map((c) => c.attributes('text'));
    expect(cellen[0]).toBe('L-1');
    expect(cellen[1]).toBe('Anna Voorbeeld');
    expect(cellen[2]).toContain('1× eerder gewijzigd');
    expect(w.text()).toContain('Op grond van');
    expect(w.find('a[href="https://editor.example.org/regeling_x/3"]').exists()).toBe(true);
  });

  it('changes a row: the form starts from the row, its key read-only, and records the fact anew with that key', async () => {
    const w = await toon();
    await knop(w, 'Wijzigen')!.trigger('click');
    await flushPromises();
    const velden = formulier(w).props('velden') as { veld: { naam: string }; systeem?: { waarde: unknown; herkomst: string } }[];
    const sleutel = velden.find((v) => v.veld.naam === 'lidnummer')!;
    expect(sleutel.systeem).toEqual({ waarde: 'L-1', herkomst: SLEUTEL_HERKOMST });
    expect(velden.find((v) => v.veld.naam === 'naam')!.systeem).toBeUndefined();
    expect(formulier(w).props('waarden')).toEqual({ naam: 'Anna Voorbeeld' });

    // Unchanged, it records nothing.
    await knop(w, 'Opslaan')!.trigger('click');
    await flushPromises();
    expect(vastleggen).not.toHaveBeenCalled();
    expect(w.find('nldd-inline-dialog[text="Niet vastgelegd"]').attributes('supporting-text')).toContain('niets gewijzigd');

    formulier(w).vm.$emit('zet', 'naam', 'Anna B. Voorbeeld');
    await knop(w, 'Opslaan')!.trigger('click');
    await flushPromises();
    expect(vastleggen).toHaveBeenCalledWith(
      { cel: 'vereniging', feit: FEIT, velden: { lidnummer: 'L-1', naam: 'Anna B. Voorbeeld' } },
      expect.any(String),
    );
    // The table loads again, and says what happened.
    expect(gegevens).toHaveBeenCalledTimes(2);
    expect(w.find('nldd-banner').attributes('text')).toContain('gewijzigd');
  });

  it('adds a row with a key of its own, and not one with the key of a row that is there', async () => {
    const w = await toon();
    await knop(w, 'Toevoegen')!.trigger('click');
    await flushPromises();
    const velden = formulier(w).props('velden') as { veld: { naam: string }; systeem?: unknown }[];
    expect(velden.filter((v) => !v.systeem).map((v) => v.veld.naam)).toEqual(['lidnummer', 'naam']);
    formulier(w).vm.$emit('zet', 'lidnummer', 'L-1');
    formulier(w).vm.$emit('zet', 'naam', 'Bram Proef');
    await knop(w, 'Opslaan')!.trigger('click');
    await flushPromises();
    expect(vastleggen).not.toHaveBeenCalled();
    expect(w.find('nldd-inline-dialog[text="Niet vastgelegd"]').attributes('supporting-text')).toContain('al een rij');

    formulier(w).vm.$emit('zet', 'lidnummer', 'L-2');
    await knop(w, 'Opslaan')!.trigger('click');
    await flushPromises();
    expect(vastleggen).toHaveBeenCalledWith({ cel: 'vereniging', feit: FEIT, velden: { lidnummer: 'L-2', naam: 'Bram Proef' } }, expect.any(String));
  });

  it('offers no new row without add', async () => {
    stand.toevoegen = false;
    const w = await toon();
    expect(knop(w, 'Wijzigen')).toBeDefined();
    expect(knop(w, 'Toevoegen')).toBeUndefined();
  });
});
