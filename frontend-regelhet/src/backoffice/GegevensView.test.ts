// The panel Gegevens: the executor's data as it stands now, what it rests on,
// and a change of a row or a new row as a fact recorded anew, with the keys
// of a changed row read-only; a column looked up in another record with the
// record it comes from, a field a change keeps (`readonly`), a field the
// server looks up (`derived`), and the search above a long table. The names
// are made up.
import { flushPromises, mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import SpecFormulier from '../gedeeld/SpecFormulier.vue';
import type { Afgeleid, Gegevenstabel, Handeling, Wetlink } from '../gedeeld/types';
import { SLEUTEL_HERKOMST, VAST_HERKOMST } from './gegevensbeheer';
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
const stand: { toevoegen: boolean; wetlinks: Wetlink[]; tabel?: Gegevenstabel; handeling: Handeling; grammen: { id: string }[] } = {
  toevoegen: true,
  wetlinks: [],
  handeling,
  grammen: [],
};
const vastleggen = vi.fn(async () => ({ id: 'r3' }));
const gegevens = vi.fn(async () => ({ gegevens: [stand.tabel ?? tabel(stand.toevoegen)], cel_namen: { registerhouder: 'Registerhouder Voorbeeld', vereniging: 'vereniging Voorbeeld' } }));
/** The register of another cell: the name per number, as the server would look it up. */
const REGISTER = 'register_x#2#persoon_geregistreerd';
const NAMEN: Record<string, string> = { 'P-1': 'Anna Voorbeeld', 'P-2': 'Bram Proef' };
const afgeleid = vi.fn(async (_tabel: string, velden: Record<string, unknown>): Promise<Afgeleid> => {
  const naam = NAMEN[String(velden.persoon)];
  return {
    afgeleid: { naam: naam ? { waarde: naam, herkomst: { cel: 'registerhouder', wat: REGISTER, stuk: `p-${String(velden.persoon)}`, op: '2026-02-01' } } : null },
    cel_namen: { registerhouder: 'Registerhouder Voorbeeld' },
  };
});

vi.mock('./api', () => ({
  backofficeApi: {
    casus: async () => ({ cel: 'vereniging', cel_naam: 'vereniging Voorbeeld' }),
    formulier: async () => ({ eigen: { cel: 'vereniging', cel_naam: 'vereniging Voorbeeld', handelingen: [stand.handeling] }, andere_cellen: [], teksten: {}, wetlinks: stand.wetlinks }),
    ik: async () => ({ niveau: 'lezer', cellen: [{ cel: 'vereniging', cel_naam: 'vereniging Voorbeeld', lezen: true, behandelen: false, beslissen: false, gegevens_beheren: true }] }),
    kroniek: async () => ({ cel: 'vereniging', cel_naam: 'vereniging Voorbeeld', kop: 0, grammen: stand.grammen }),
    gegevens: () => gegevens(),
    vastleggen: (...a: unknown[]) => (vastleggen as (...a: unknown[]) => Promise<unknown>)(...a),
    afgeleid: (t: string, v: Record<string, unknown>) => afgeleid(t, v),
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
  afgeleid.mockClear();
  stand.toevoegen = true;
  stand.wetlinks = [];
  stand.tabel = undefined;
  stand.handeling = handeling;
  stand.grammen = [];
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

  it('shows the rows per group in one plain table where the UI spec groups them, with the same form to change a row', async () => {
    const t = tabel(true);
    t.tabel.groep = { by: ['lidnummer'] };
    stand.tabel = t;
    const w = await toon();
    expect(w.find('nldd-table').exists()).toBe(false);
    expect(w.findAll('[data-groepstabel] table')).toHaveLength(1);
    expect(w.find('th[scope="rowgroup"]').text()).toBe('L-1');
    await knop(w, 'Wijzigen')!.trigger('click');
    await flushPromises();
    expect(formulier(w).props('waarden')).toEqual({ naam: 'Anna Voorbeeld' });
    // Without `group` the table is what it was.
    stand.tabel = tabel(true);
    expect((await toon()).find('[data-groepstabel]').exists()).toBe(false);
  });

  describe('with values from other records', () => {
    // A link between a person and a team: the person's name comes from the
    // register of another cell, the team's place from the executor's own record.
    const KOPPELING = 'regeling_x#4#koppeling_vastgelegd';
    const koppeling: Handeling = {
      feit: KOPPELING,
      velden: [
        { naam: 'team', type: 'string', basis: 'regeling_x#4' },
        { naam: 'persoon', type: 'string', basis: 'regeling_x#4' },
        { naam: 'naam', type: 'string', basis: 'regeling_x#4' },
        { naam: 'rol', type: 'string', basis: 'regeling_x#4' },
      ],
      gegevensbeheer: true,
    };
    const naamOpzoeken = { fact: REGISTER, match: { nummer: 'persoon' }, value: 'naam' };
    const rij = (team: string, persoon: string, rol: string, extra: Partial<Gegevenstabel['rijen'][number]> = {}) => ({
      waarden: { team, persoon, rol, naam_register: NAMEN[persoon] ?? null, plaats: 'Voorbeeldstad' },
      velden: { team, persoon, naam: NAMEN[persoon], rol },
      stuk: `k-${team}`,
      op: '2026-03-01',
      eerder: 0,
      opgezocht: {
        ...(NAMEN[persoon] ? { naam_register: { cel: 'registerhouder', wat: REGISTER, stuk: `p-${persoon}`, op: '2026-02-01' } } : {}),
        plaats: { cel: 'vereniging', wat: 'regeling_x#5#team_opgericht', stuk: `t-${team}`, op: '2026-01-05' },
      },
      ...extra,
    });
    const koppelingen = (rijen: Gegevenstabel['rijen']): Gegevenstabel => ({
      beheer: { tabel: 'KOPPELINGEN', feit: KOPPELING, sleutels: ['team'], toevoegen: true, grondslag: [], alleen_lezen: ['persoon'], afgeleid: { naam: naamOpzoeken } },
      tabel: {
        naam: 'KOPPELINGEN',
        rol: 'gegevensbeheerder',
        feit: KOPPELING,
        label: 'Koppelingen',
        kolommen: [
          { name: 'team', label: 'Team' },
          { name: 'persoon', label: 'Persoon' },
          { name: 'naam_register', label: 'Naam', lookup: naamOpzoeken },
          { name: 'plaats', label: 'Plaats', lookup: { fact: 'regeling_x#5#team_opgericht', match: { team: 'team' }, value: 'plaats' } },
          { name: 'rol', label: 'Rol' },
        ],
      },
      rijen,
    });
    beforeEach(() => {
      stand.handeling = koppeling;
      stand.tabel = koppelingen([rij('T-1', 'P-1', 'lid'), rij('T-2', 'P-9', 'lid')]);
    });

    it('shows a looked-up value read-only with the cell, the fact and the day it comes from, and links the record the account may open', async () => {
      stand.grammen = [{ id: 't-T-1' }];
      const w = await toon();
      const [eerste, tweede] = w.findAll('nldd-table-row:not([slot])');
      const opgezocht = eerste!.findAll('[data-opgezocht]');
      expect(opgezocht).toHaveLength(2);
      // From another cell: named, with its fact and day, but no link into a chronicle the account does not read.
      expect(opgezocht[0]!.text()).toContain('Anna Voorbeeld');
      expect(opgezocht[0]!.text()).toContain('Uit Registerhouder Voorbeeld, persoon geregistreerd, 1 februari 2026');
      expect(opgezocht[0]!.attributes('data-stuk')).toBe('p-P-1');
      expect(opgezocht[0]!.find('a').exists()).toBe(false);
      // From the executor's own chronicle: the line links to the record there.
      expect(opgezocht[1]!.text()).toContain('Uit vereniging Voorbeeld, team opgericht, 5 januari 2026');
      expect(opgezocht[1]!.find('a').attributes('href')).toBe('/backoffice/kroniek/vereniging?stuk=t-T-1');
      // Nobody registered P-9: an empty cell that names no record.
      const leeg = tweede!.findAll('[data-opgezocht]')[0]!;
      expect(leeg.text().trim()).toBe('');
      expect(leeg.attributes('data-stuk')).toBeUndefined();
      // The table scrolls within itself, and no column breaks a word letter by letter.
      const tabelEl = w.find('nldd-table');
      expect(tabelEl.attributes('columns')).toMatch(/^(minmax\(min-content, \d+ch\) ){5}minmax\(max-content, 1fr\) max-content$/);
      expect(tabelEl.attributes('columns')).not.toContain('fit-content');
      expect(tabelEl.attributes('style')).toContain('max-width: 100%');
    });

    it('changes a row with its readonly field kept and its derived field looked up, and sends neither as typed', async () => {
      const w = await toon();
      await knop(w, 'Wijzigen')!.trigger('click');
      await flushPromises();
      const velden = () => formulier(w).props('velden') as { veld: { naam: string }; systeem?: { waarde: unknown; herkomst: string } }[];
      const veld = (naam: string) => velden().find((v) => v.veld.naam === naam)!;
      expect(veld('team').systeem).toEqual({ waarde: 'T-1', herkomst: SLEUTEL_HERKOMST });
      expect(veld('persoon').systeem).toEqual({ waarde: 'P-1', herkomst: VAST_HERKOMST });
      // The derived field: the value the server looked up, and the record it comes from.
      expect(afgeleid).toHaveBeenCalledWith('KOPPELINGEN', { persoon: 'P-1' });
      expect(veld('naam').systeem?.waarde).toBe('Anna Voorbeeld');
      expect(veld('naam').systeem?.herkomst).toContain('Uit Registerhouder Voorbeeld, persoon geregistreerd, 1 februari 2026');
      // Only the rest is typed; no column that is looked up is a field of the form.
      expect(Object.keys(formulier(w).props('waarden') as object)).toEqual(['rol']);
      expect(velden().map((v) => v.veld.naam)).not.toContain('naam_register');

      formulier(w).vm.$emit('zet', 'rol', 'bestuur');
      await knop(w, 'Opslaan')!.trigger('click');
      await flushPromises();
      // The read-only field goes as the row holds it; the derived one the server fills.
      expect(vastleggen).toHaveBeenCalledWith({ cel: 'vereniging', feit: KOPPELING, velden: { team: 'T-1', persoon: 'P-1', rol: 'bestuur' } }, expect.any(String));
    });

    it('adds a row: the readonly field is typed, and the derived field follows it while it changes', async () => {
      const w = await toon();
      await knop(w, 'Toevoegen')!.trigger('click');
      await flushPromises();
      const velden = () => formulier(w).props('velden') as { veld: { naam: string }; systeem?: { waarde: unknown; herkomst: string } }[];
      const naam = () => velden().find((v) => v.veld.naam === 'naam')!.systeem!;
      expect(velden().filter((v) => !v.systeem).map((v) => v.veld.naam)).toEqual(['team', 'persoon', 'rol']);
      expect(naam().waarde).toBeUndefined();

      formulier(w).vm.$emit('zet', 'persoon', 'P-2');
      await flushPromises();
      expect(afgeleid).toHaveBeenLastCalledWith('KOPPELINGEN', { persoon: 'P-2' });
      expect(naam().waarde).toBe('Bram Proef');

      // A number nobody registered: no value, and the form says so rather than record.
      formulier(w).vm.$emit('zet', 'persoon', 'P-7');
      await flushPromises();
      expect(naam().waarde).toBeUndefined();
      expect(naam().herkomst).toContain('Niets gevonden bij persoon');
      formulier(w).vm.$emit('zet', 'team', 'T-3');
      await knop(w, 'Opslaan')!.trigger('click');
      await flushPromises();
      expect(vastleggen).not.toHaveBeenCalled();
      expect(w.find('nldd-inline-dialog[text="Niet vastgelegd"]').attributes('supporting-text')).toContain('Geen persoon geregistreerd gevonden bij persoon P-7');

      formulier(w).vm.$emit('zet', 'persoon', 'P-2');
      await flushPromises();
      await knop(w, 'Opslaan')!.trigger('click');
      await flushPromises();
      expect(vastleggen).toHaveBeenCalledWith({ cel: 'vereniging', feit: KOPPELING, velden: { team: 'T-3', persoon: 'P-2' } }, expect.any(String));
    });

    it('offers a search above a table of many rows, on what a row says and where its values come from', async () => {
      const w = await toon();
      expect(w.find('nldd-search-field').exists()).toBe(false);

      stand.tabel = koppelingen(Array.from({ length: 9 }, (_, i) => rij(`T-${i + 1}`, i === 4 ? 'P-2' : 'P-1', i === 6 ? 'bestuur' : 'lid')));
      const veel = await toon();
      const zoek = veel.find('nldd-search-field');
      expect(zoek.exists()).toBe(true);
      const rijen = () => veel.findAll('nldd-table-row:not([slot])');
      expect(rijen()).toHaveLength(9);
      await zoek.trigger('input', { detail: { value: 'bram' } });
      expect(rijen()).toHaveLength(1);
      expect(rijen()[0]!.text()).toContain('Bram Proef');
      expect(veel.text()).toContain('1 van 9 rijen');
      await zoek.trigger('input', { detail: { value: 'BESTUUR t-7' } });
      expect(rijen()).toHaveLength(1);
      await zoek.trigger('input', { detail: { value: 'niemand' } });
      expect(veel.find('nldd-table').exists()).toBe(false);
      expect(veel.text()).toContain('Geen rij met deze tekst.');
      await zoek.trigger('input', { detail: { value: '' } });
      expect(rijen()).toHaveLength(9);
    });
  });

  describe('with rows that start as a proposal', () => {
    // A proposed link between a list and a member, with the document it rests on.
    const VOORSTEL = 'regeling_x#4#koppeling_voorgesteld';
    const KOPPELING = 'regeling_x#4#koppeling_vastgelegd';
    const koppeling: Handeling = {
      feit: KOPPELING,
      velden: [
        { naam: 'lijst', type: 'string', basis: 'regeling_x#4' },
        { naam: 'lid', type: 'string', basis: 'regeling_x#4' },
        { naam: 'grond', type: 'string', basis: 'regeling_x#4' },
      ],
      gegevensbeheer: true,
    };
    const voorstel = (lijst: string, lid: string, url: string | null = 'https://voorbeeld.example/besluit-1'): Gegevenstabel['rijen'][number] => ({
      waarden: { lijst, lid, bron_omschrijving: 'Besluit van 1 maart' },
      velden: {},
      stuk: `v-${lijst}`,
      op: '2026-03-01',
      eerder: 0,
      bevestigd: null,
      te_bevestigen: { velden: { lijst, lid, grond: 'Besluit van 1 maart' }, document: { url, label: 'Besluit van 1 maart' } },
    });
    const bevestigd = (lijst: string, lid: string): Gegevenstabel['rijen'][number] => ({
      waarden: { lijst, lid, bron_omschrijving: 'Besluit van 1 maart' },
      velden: { lijst, lid, grond: 'Besluit van 1 maart' },
      stuk: `v-${lijst}`,
      op: '2026-03-01',
      eerder: 0,
      bevestigd: { stuk: `k-${lijst}`, op: '2026-03-02', door: 'gb-1' },
    });
    const voorstellen = (rijen: Gegevenstabel['rijen'], beheer: Partial<Gegevenstabel['beheer']> = {}): Gegevenstabel => ({
      beheer: {
        tabel: 'KOPPELINGEN',
        feit: KOPPELING,
        sleutels: ['lijst'],
        toevoegen: false,
        wijzigen: false,
        grondslag: [],
        bevestigen: { voorstel: VOORSTEL, velden: { lijst: 'lijst', lid: 'lid', grond: 'bron_omschrijving' }, document: { url: 'bron_url', label: 'bron_omschrijving' }, knop: 'Match' },
        ...beheer,
      },
      tabel: { naam: 'KOPPELINGEN', rol: 'gegevensbeheerder', feit: VOORSTEL, label: 'Koppelingen', kolommen: [{ name: 'lijst', label: 'Lijst' }, { name: 'lid', label: 'Lid' }, { name: 'bron_omschrijving', label: 'Bron' }] },
      rijen,
    });
    const paneel = (w: W) => w.find('[data-bevestigen]');
    beforeEach(() => {
      stand.handeling = koppeling;
      stand.tabel = voorstellen([voorstel('A', 'L-1'), bevestigd('B', 'L-2')]);
      stand.grammen = [{ id: 'k-B' }];
    });

    it('gives a proposal one button, in the words of the UI spec, and nothing else to do with a row', async () => {
      const w = await toon();
      const [open, klaar] = w.findAll('nldd-table-row:not([slot])');
      const knoppen = open!.findAll('nldd-button');
      expect(knoppen.map((b) => b.attributes('text'))).toEqual(['Match']);
      expect(knoppen[0]!.attributes('accessible-label')).toBe('Match: A');
      expect(open!.find('[data-status]').text()).toBe('Voorgesteld op 1 maart 2026');
      // Confirmed: by whom and when, with a link to the record in the chronicle; no button without `change`.
      expect(klaar!.findAll('nldd-button')).toHaveLength(0);
      const status = klaar!.find('[data-status]');
      expect(status.findAll('p').map((p) => p.text())).toEqual(['Bevestigd op 2 maart 2026', 'door gb-1']);
      expect(status.attributes('data-bevestigd')).toBe('k-B');
      expect(status.find('a').attributes('href')).toBe('/backoffice/kroniek/vereniging?stuk=k-B');
      // Neither a row to add nor one to change, as the UI spec turned neither on.
      expect(knop(w, 'Toevoegen')).toBeUndefined();
      expect(knop(w, 'Wijzigen')).toBeUndefined();
    });

    it('confirms in one panel: what is recorded, the document as a link, and one button that names the proposal alone', async () => {
      const w = await toon();
      expect(paneel(w).exists()).toBe(false);
      await knop(w, 'Match')!.trigger('click');
      await flushPromises();
      const p = paneel(w);
      expect(p.exists()).toBe(true);
      // What is recorded, as the server took it from the proposal.
      expect(p.html()).toContain('Besluit van 1 maart');
      expect(p.html()).toContain('L-1');
      expect(p.text()).toContain('koppeling vastgelegd');
      // The document opens beside the screen.
      const link = p.find('[data-document] a');
      expect(link.attributes('href')).toBe('https://voorbeeld.example/besluit-1');
      expect(link.attributes('target')).toBe('_blank');
      expect(link.attributes('rel')).toContain('noopener');
      expect(link.text()).toBe('Besluit van 1 maart');
      // One button, no form to type in and no dialog after it.
      expect(p.findAll('nldd-button').map((b) => b.attributes('text'))).toEqual(['Bevestigen']);
      expect(p.findComponent(SpecFormulier).exists()).toBe(false);
      expect(w.find('nldd-modal-dialog').exists()).toBe(false);

      stand.tabel = voorstellen([bevestigd('A', 'L-1'), bevestigd('B', 'L-2')]);
      await p.find('nldd-button').trigger('click');
      await flushPromises();
      expect(vastleggen).toHaveBeenCalledTimes(1);
      expect(vastleggen).toHaveBeenCalledWith({ cel: 'vereniging', feit: KOPPELING, bevestigt: 'v-A' }, expect.any(String));
      // The panel closes, the table loads again and the row is confirmed.
      expect(paneel(w).exists()).toBe(false);
      expect(w.find('nldd-banner').attributes('text')).toBe('A is bevestigd in Koppelingen');
      expect(knop(w, 'Match')).toBeUndefined();
      expect(w.findAll('[data-bevestigd]')).toHaveLength(2);
    });

    it('shows what is no web address as text, and a refusal of the server in the panel', async () => {
      stand.tabel = voorstellen([voorstel('A', 'L-1', null)]);
      const w = await toon();
      await knop(w, 'Match')!.trigger('click');
      await flushPromises();
      expect(paneel(w).find('[data-document]').text()).toContain('Besluit van 1 maart');
      expect(paneel(w).find('[data-document] a').exists()).toBe(false);
      vastleggen.mockRejectedValueOnce(new Error('the proposal is confirmed already'));
      await paneel(w).find('nldd-button').trigger('click');
      await flushPromises();
      expect(paneel(w).find('nldd-inline-dialog[text="Niet vastgelegd"]').attributes('supporting-text')).toContain('confirmed already');
      expect(paneel(w).exists()).toBe(true);
    });

    it('changes a confirmed row and adds one only where the UI spec turns that on', async () => {
      stand.tabel = voorstellen([voorstel('A', 'L-1'), bevestigd('B', 'L-2')], { wijzigen: true, toevoegen: true });
      const w = await toon();
      const [open, klaar] = w.findAll('nldd-table-row:not([slot])');
      // A proposal is confirmed first; a row that is kept is changed with the form it always had.
      expect(open!.findAll('nldd-button').map((b) => b.attributes('text'))).toEqual(['Match']);
      expect(klaar!.findAll('nldd-button').map((b) => b.attributes('text'))).toEqual(['Wijzigen']);
      expect(knop(w, 'Toevoegen')).toBeDefined();
      await knop(w, 'Wijzigen')!.trigger('click');
      await flushPromises();
      expect(formulier(w).props('waarden')).toEqual({ lid: 'L-2', grond: 'Besluit van 1 maart' });
    });
  });
});
