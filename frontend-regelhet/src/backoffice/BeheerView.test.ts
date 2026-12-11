// The admin panel lists the external parties with how much waits for each,
// and offers for the chosen one what the process asks of it now: the facts
// the law requires of it (`open_work`), the facts it records on its own, a
// decision on what waits for it, and a copy of a decision not sent yet. A
// party of which nothing is asked says so.
import { flushPromises, mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import type { Gram, Ik, Vormen } from '../gedeeld/types';
import type { Partijen } from './api';
import { menuactie } from '../gedeeld/schil';
import BeheerView from './BeheerView.vue';
import { maakCasus, maakGram } from '../testondersteuning/casus';

const casus = maakCasus({
  andere_cellen: [
    { cel: 'adviseur', cel_naam: 'Adviseur Voorbeeld' },
    { cel: 'rechter', cel_naam: 'Rechtbank Voorbeeld' },
  ],
  indieningen: [{ artikel: 'awb#8:70', besluit: 'awb#8:70', cel: 'rechter', cel_naam: 'Rechtbank Voorbeeld', soort: 'BEROEP' }],
});
const vormen: Vormen = {
  indieningen: {},
  besluiten: {},
  eigen: { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', handelingen: [] },
  andere_cellen: [
    {
      cel: 'adviseur',
      cel_naam: 'Adviseur Voorbeeld',
      handelingen: [{ feit: 'beleid#5#advies_uitgebracht', velden: [{ naam: 'advies', type: 'boolean' }] }],
    },
    { cel: 'rechter', cel_naam: 'Rechtbank Voorbeeld', handelingen: [] },
  ],
};
const gram = (id: string, kind: string): Gram => maakGram(id, kind, { basis: 'awb#8:70', recording_actor: 'rechter' });
const ik: Ik = {
  sub: 'beheerder',
  naam: null,
  burger: false,
  identiteit: null,
  niveau: 'admin',
  cellen: [],
  klok_zetten: false,
};
const panel: { value: Partijen } = {
  value: { uitvoerder: { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld' }, partijen: [] },
};

vi.mock('./api', () => ({
  backofficeApi: { casus: async () => casus, formulier: async () => vormen, ik: async () => ik, kroniek: async () => null },
  beheerApi: { partijen: async () => panel.value },
}));

async function toon(cel: string | undefined, partijen: Partijen['partijen'], gekoppeld: Partijen['gekoppeld'] = []) {
  panel.value = { ...panel.value, partijen, gekoppeld };
  const leeg = { render: () => null };
  const router = createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/backoffice/beheer/:cel?', name: 'beheer', component: leeg },
      { path: '/backoffice/beheer/behandelen/:cel/:id', name: 'beheer-behandelen', component: leeg },
      { path: '/:p(.*)*', component: leeg },
    ],
  });
  await router.push(cel ? `/backoffice/beheer/${cel}` : '/backoffice/beheer');
  const w = mount(BeheerView, { props: { cel }, global: { plugins: [router], stubs: { teleport: true } } });
  await flushPromises();
  return w;
}

/** The parties in the sidebar, each with how much waits for it. */
const lijst = (w: Awaited<ReturnType<typeof toon>>) =>
  w.findAll('nldd-list[accessible-label="Partijen"] nldd-list-item').map((r) => r.findAll('nldd-text-cell').map((c) => c.attributes('text')).join(' '));
const knoppen = (w: Awaited<ReturnType<typeof toon>>) => w.findAll('nldd-button').map((b) => b.attributes('text'));
/** What the Vastleggen menu in the shell's bar offers, per party. */
const menu = () => menuactie.value?.opties.map((o) => `${o.groep}: ${o.tekst}`) ?? [];

describe('the admin panel', () => {
  it('offers the facts a party records, a decision on what waits, and a copy to send', async () => {
    const partijen = [
      { cel: 'adviseur', cel_naam: 'Adviseur Voorbeeld', open: [], toe_te_zenden: [], open_work: [] },
      { cel: 'rechter', cel_naam: 'Rechtbank Voorbeeld', open: [{ stuk: gram('b1', 'BEROEP') }], toe_te_zenden: [gram('u1', 'UITSPRAAK')], open_work: [] },
    ];
    // Before a party is chosen, the sidebar lists them all, with how much waits for each.
    const geen = await toon(undefined, partijen);
    expect(lijst(geen)).toEqual(['Adviseur Voorbeeld 0', 'Rechtbank Voorbeeld 2']);
    expect(geen.find('nldd-inline-dialog').attributes('text')).toBe('Kies een partij');
    expect(knoppen(geen)).toEqual([]);

    const w = await toon('rechter', partijen);
    expect(w.findAll('nldd-list-item[current]')).toHaveLength(1);
    // What a party records on its own sits in the Vastleggen menu, under the party's name.
    expect(knoppen(w)).toEqual(['Afschrift toezenden']);
    expect(menu()).toEqual(['Adviseur Voorbeeld: Uitgebracht advies']);
    menuactie.value?.opties[0]?.kies();
    await flushPromises();
    expect(w.findComponent({ name: 'FeitVastleggen' }).props('keuze')?.cel).toBe('adviseur');
    // The appeal opens beside the panel, to decide on the court's behalf.
    const werk = w.findAll('nldd-list:not([accessible-label="Partijen"]) nldd-list-item');
    expect(werk.filter((r) => r.attributes('button') !== undefined)).toHaveLength(1);
    // The panel explains itself and each party behind an info button.
    const adviseur = await toon('adviseur', partijen);
    expect(adviseur.findAll('nldd-icon-button[icon="info"]').map((b) => b.attributes('text'))).toEqual(['Over het beheerpaneel', 'Over Adviseur Voorbeeld']);
  });

  it('records a fact the law requires of a party from its row, with what it takes from the record', async () => {
    const w = await toon('adviseur', [
      {
        cel: 'adviseur',
        cel_naam: 'Adviseur Voorbeeld',
        open: [],
        toe_te_zenden: [],
        open_work: [
          {
            feit: 'beleid#5#advies_uitgebracht',
            velden: [{ naam: 'advies', type: 'boolean' }],
            record: 'a1',
            from: 'gemeente',
            given: { bsn_aanvrager: '999990020' },
          },
        ],
      },
    ]);
    // The row counts in the sidebar.
    expect(lijst(w)).toEqual(['Adviseur Voorbeeld 1']);
    const rij = w.find('nldd-list[accessible-label="Wat de wet van Adviseur Voorbeeld vraagt"] nldd-list-item');
    const cel = rij.find('nldd-text-cell');
    expect(cel.attributes('text')).toBe('Advies uitgebracht');
    expect(cel.attributes('supporting-text')).toBe('Voor Bsn aanvrager 999990020 · gevraagd door gemeente Voorbeeld');
    await rij.trigger('click');
    await flushPromises();
    // The sheet opens on the fact, with the record and what it gives, at an address of its own.
    const sheet = w.findComponent({ name: 'FeitVastleggen' });
    expect(sheet.props('keuze')).toMatchObject({ cel: 'adviseur', verwijst_naar: 'a1', gegeven: { bsn_aanvrager: '999990020' } });
    const router = w.vm.$router;
    expect(router.currentRoute.value.hash).toBe('#vastleggen/adviseur/advies_uitgebracht/a1');
    expect(router.currentRoute.value.path).toBe('/backoffice/beheer/adviseur');
    // Closing the sheet takes the address away again.
    sheet.vm.$emit('sluit');
    await flushPromises();
    expect(router.currentRoute.value.hash).toBe('');
    expect(w.findComponent({ name: 'FeitVastleggen' }).props('keuze')).toBeNull();
  });

  it('marks a cell with a server of its own as linked, enters nothing for it and points to its system', async () => {
    const elders = [{ cel: 'adviseur', cel_naam: 'Adviseur Voorbeeld', voorkant: 'https://adviseur.example.invalid/' }];
    const w = await toon('adviseur', [], elders);
    expect(lijst(w)).toEqual(['Adviseur Voorbeeld Gekoppeld']);
    const melding = w.find('nldd-inline-dialog');
    expect(melding.attributes('text')).toBe('Adviseur Voorbeeld is gekoppeld');
    expect(melding.attributes('supporting-text')).toContain('U voert hier niets voor haar in');
    const naar = w.findAll('nldd-button').find((b) => b.attributes('text') === 'Naar het systeem van Adviseur Voorbeeld');
    expect(naar?.attributes('href')).toBe('https://adviseur.example.invalid/');
    expect(naar?.attributes('target')).toBe('_blank');
    expect(w.findAll('nldd-list[accessible-label^="Wat de wet"]')).toHaveLength(0);

    // Without an address of its screens, it says so without a link.
    const zonder = await toon('adviseur', [], [{ cel: 'adviseur', cel_naam: 'Adviseur Voorbeeld', voorkant: null }]);
    expect(knoppen(zonder)).not.toContain('Naar het systeem van Adviseur Voorbeeld');
  });

  it('says so when this server does not compute what the law asks of a party', async () => {
    const w = await toon('rechter', [{ cel: 'rechter', cel_naam: 'Rechtbank Voorbeeld', open: [], toe_te_zenden: [], open_work: null }]);
    expect(w.findAll('nldd-inline-dialog').map((d) => d.attributes('text'))).toEqual(['Wat de wet van Rechtbank Voorbeeld vraagt, staat hier niet']);
  });

  it('says so when the process asks nothing of a party', async () => {
    const w = await toon('rechter', [{ cel: 'rechter', cel_naam: 'Rechtbank Voorbeeld', open: [], toe_te_zenden: [], open_work: [] }]);
    expect(knoppen(w)).toEqual([]);
    expect(w.findAll('nldd-inline-dialog').map((d) => d.attributes('text'))).toEqual(['Op dit moment vraagt het proces niets van Rechtbank Voorbeeld']);
  });

});
