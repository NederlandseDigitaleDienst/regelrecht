// The work queue shows what the account may do and nothing else: a decider
// gets the button to decide and the facts to record, a reader neither. The server still
// checks every call; this is what the screen hides. Its rows sit in lists, Te
// doen first, and what waits on someone else is kept out of Te doen. A fact
// the law requires the executor to record for an earlier record, such as
// handing out a card that was granted (`open_work`), is a row of Te doen.
import { flushPromises, mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import type { Kroniek } from './api';
import { menuactie } from '../gedeeld/schil';
import type { Gram, Ik, OpenWork, Vormen, Waiting } from '../gedeeld/types';
import FeitVastleggen from './FeitVastleggen.vue';
import WerkvoorraadView from './WerkvoorraadView.vue';
import { AANVRAAG, maakCasus } from '../testondersteuning/casus';

const casus = maakCasus({
  andere_cellen: [{ cel: 'adviseur', cel_naam: 'Adviseur Voorbeeld' }],
  indieningen: [AANVRAAG],
  titel: 'Vergunning',
});
const vormen: Vormen = {
  indieningen: {},
  besluiten: {},
  eigen: {
    cel: 'gemeente',
    cel_naam: 'gemeente Voorbeeld',
    handelingen: [{ feit: 'wet#9#betaling_ontvangen', velden: [{ naam: 'bedrag', type: 'amount' }] }],
  },
  andere_cellen: [
    {
      cel: 'adviseur',
      cel_naam: 'Adviseur Voorbeeld',
      handelingen: [{ feit: 'beleid#5#advies_uitgebracht', velden: [{ naam: 'advies', type: 'boolean' }] }],
    },
  ],
};
const aanvraag: Gram = {
  id: 'a',
  kind: 'AANVRAAG',
  basis: 'wet#1',
  recorded_on: '2026-10-13',
  recording_actor: 'gemeente',
};

const ik: { value: Ik } = {
  value: { sub: 'x', naam: null, burger: false, identiteit: null, niveau: null, cellen: [], klok_zetten: false },
};

vi.mock('./api', () => ({
  backofficeApi: {
    casus: async () => casus,
    formulier: async () => vormen,
    ik: async () => ik.value,
    kroniek: async (cel: string) => {
      await kroniekGeladen.value;
      return { cel, cel_naam: cel, kop: 1, grammen: cel === 'gemeente' ? kroniek.value : [], stand };
    },
    werkvoorraad: async () => ({ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', open: werk.value }),
    openWerk: async () => ({ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', open_work: openWerk.value, waiting_for: wachtOp.value }),
  },
}));

/**
 * What the kern says of the executor's chronicle: two decided applications,
 * each with its decision, and the granted application `g` with its decision
 * `b`, beside `a`.
 */
const stand: Kroniek['stand'] = {
  rollen: { a: 'indiening', r: 'vastlegging', t: 'indiening', bt: 'besluit', w: 'indiening', bw: 'besluit', g: 'indiening', b: 'besluit' },
  herroepen: {},
  antwoorden: { t: { soort: 'besloten', besluit: 'bt' }, w: { soort: 'besloten', besluit: 'bw' }, g: { soort: 'besloten', besluit: 'b' } },
};
/** The executor's chronicle and what the server says waits in it. */
const kroniek: { value: Gram[] } = { value: [aanvraag] };
/** What the chronicle waits for before it answers. */
const kroniekGeladen: { value: Promise<void> } = { value: Promise.resolve() };
const werk: { value: { stuk: Gram; na?: string }[] } = { value: [{ stuk: aanvraag }] };
/** What the law requires the executor to record by hand, and what its records wait for from another authority. */
const openWerk: { value: OpenWork[] } = { value: [] };
const wachtOp: { value: Waiting[] } = { value: [] };

/** An application of A. de Vries granted on 10 October, whose permit the executor still has to send. */
const toegekend: Gram = { ...aanvraag, id: 'g', recorded_on: '2026-10-10', fields: { naam_aanvrager: 'A. de Vries' } };
const toekenning: Gram = { id: 'b', kind: 'BESCHIKKING', basis: 'wet#1', refers_to: 'g', recorded_on: '2026-10-10', recording_actor: 'gemeente' };
const verzenden: OpenWork = {
  feit: 'beleid#5#vergunning_verzonden',
  velden: [{ naam: 'datum_verzending', type: 'date' }],
  record: 'b',
  from: null,
  given: { bsn_aanvrager: '999990032' },
};
/** Run `test` with the grant and its open work in the chronicle. */
async function metToekenning(test: () => Promise<void>) {
  kroniek.value = [toegekend, toekenning, aanvraag];
  openWerk.value = [verzenden];
  // The application's form has the login fill the applicant's name.
  vormen.indieningen['wet#1'] = { soort: 'AANVRAAG', basis: 'wet#1', besluit: 'wet#1', cel: 'gemeente', velden: [], systeem: { naam_aanvrager: { soort: 'inloggen', inlog: 'naam' } } };
  try {
    await test();
  } finally {
    kroniek.value = [aanvraag];
    openWerk.value = [];
    delete vormen.indieningen['wet#1'];
  }
}
/** The submission `a` waits on the advisor's advice. */
const advies: Waiting = { fact: 'beleid#5#advies_uitgebracht', record: 'a', authority: 'Adviseur', cell: 'adviseur' };

async function toon(cellen: Ik['cellen'], lijst?: string, open?: string, query: Record<string, string> = {}) {
  ik.value = { ...ik.value, cellen };
  const router = createRouter({ history: createMemoryHistory(), routes: [
      { path: '/backoffice/behandelen/:cel/:id', name: 'behandelen', component: { render: () => null } },
      { path: '/:p(.*)*', component: { render: () => null } },
    ],
  });
  await router.push({ path: open ? `/backoffice/behandelen/gemeente/${open}` : '/backoffice', query: { ...(lijst ? { lijst } : {}), ...query } });
  const w = mount(WerkvoorraadView, {
    props: open ? { cel: 'gemeente', id: open } : {},
    global: { plugins: [router], stubs: { teleport: true, BehandelenPaneel: true } },
  });
  await flushPromises();
  return Object.assign(w, { router });
}

type Scherm = Awaited<ReturnType<typeof toon>>;
const knoppen = (w: Scherm) => w.findAll('nldd-button').map((b) => b.attributes('text'));
/** What the Vastleggen menu offers in the shell's bar, as the screen last mounted set it. */
const vastleggen = (_w: Scherm) => menuactie.value?.opties.map((o) => o.tekst) ?? [];
/** The rows of the open list. */
const rijenVan = (w: Scherm, lijst = 'Te doen') => w.findAll(`nldd-list[accessible-label="${lijst}"] nldd-list-item`);
/** The rows of Te doen that open a submission beside it. */
const teOpenen = (w: Scherm) =>
  rijenVan(w).filter((r) => r.attributes('button') !== undefined && r.find('nldd-text-cell').attributes('supporting-text')?.startsWith('Ontvangen')).length;
/** The lists the sidebar offers, with how many rows each holds. */
const lijsten = (w: Scherm) =>
  w.findAll('nldd-list[accessible-label="Lijsten"] nldd-list-item').map((r) => r.findAll('nldd-text-cell').map((c) => c.attributes('text')).join(' '));
describe('the work queue', () => {
  it('keeps every submission in Alle aanvragen, the newest first, with the day each was decided', async () => {
    const besloten = (id: string, op: string): Gram[] => [
      { ...aanvraag, id, recorded_on: op },
      { id: `b${id}`, kind: 'BESLUIT', basis: 'wet#1', refers_to: id, recorded_on: op, recording_actor: 'gemeente' },
    ];
    kroniek.value = [...besloten('t', '2026-10-01'), ...besloten('w', '2026-10-05'), aanvraag];
    try {
      const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }], 'alle');
      expect(lijsten(w)).toContain('Alle aanvragen 3');
      // Te doen holds only what waits: decided submissions are found here.
      expect(lijsten(w)).toContain('Te doen 1');
      const rijen = rijenVan(w, 'Alle aanvragen');
      const regels = rijen.map((r) => r.find('nldd-text-cell').attributes('supporting-text'));
      expect(regels[0]).not.toContain('Besloten');
      expect(regels[1]).toContain('Besloten 5 oktober 2026');
      expect(regels[2]).toContain('Besloten 1 oktober 2026');
      // Each opens beside the list, as a row of Te doen does.
      await rijen[2]?.trigger('click');
      await flushPromises();
      expect(w.router.currentRoute.value.path).toBe('/backoffice/behandelen/gemeente/t');
      expect(w.router.currentRoute.value.query.lijst).toBe('alle');
    } finally {
      kroniek.value = [aanvraag];
    }
  });

  it('names a submission by what it asks for and the applicant, as its form has the login fill the name', async () => {
    vormen.indieningen['wet#1'] = { soort: 'AANVRAAG', basis: 'wet#1', besluit: 'wet#1', cel: 'gemeente', velden: [], systeem: { naam_aanvrager: { soort: 'inloggen', inlog: 'naam' } } };
    werk.value = [{ stuk: { ...aanvraag, fields: { naam_aanvrager: 'P. Voorbeeld' } } }];
    try {
      const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }]);
      expect(rijenVan(w).map((r) => r.find('nldd-text-cell').attributes('text'))).toContain('Vergunning · P. Voorbeeld');
    } finally {
      delete vormen.indieningen['wet#1'];
      werk.value = [{ stuk: aanvraag }];
    }
  });

  it('offers a search and a filter on the applicant and the status where the UI spec asks, kept in the address', async () => {
    const recht = [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }];
    vormen.indieningen['wet#1'] = { soort: 'AANVRAAG', basis: 'wet#1', besluit: 'wet#1', cel: 'gemeente', velden: [], systeem: { naam_aanvrager: { soort: 'inloggen', inlog: 'naam' } } };
    const noord = { ...aanvraag, id: 'n', fields: { naam_aanvrager: 'Vereniging Noord' } };
    const zuid = { ...aanvraag, id: 'z', recorded_on: '2026-10-14', fields: { naam_aanvrager: 'Stichting Zuid' } };
    werk.value = [{ stuk: noord }, { stuk: zuid }];
    kroniek.value = [noord, zuid];
    const teksten = (w: Scherm, lijst = 'Te doen') => rijenVan(w, lijst).map((r) => r.find('nldd-text-cell').attributes('text'));
    try {
      // Without the key the list has no search, and the address filters nothing.
      const zonder = await toon(recht, 'te-doen', undefined, { zoek: 'zuid' });
      expect(zonder.find('nldd-search-field').exists()).toBe(false);
      expect(teksten(zonder)).toHaveLength(2);
      vormen.werkvoorraad_zoeken = true;
      const w = await toon(recht, 'te-doen', undefined, { zoek: 'zuid' });
      expect(w.find('nldd-search-field').attributes('value')).toBe('zuid');
      expect(teksten(w)).toEqual(['Vergunning · Stichting Zuid']);
      expect(w.text()).toContain('1 van 2');
      // The sidebar still counts the whole list.
      expect(lijsten(w)).toContain('Te doen 2');
      // The applicants and the statuses of the list are the options.
      const opties = (label: string) => w.findAll(`nldd-dropdown[accessible-label="${label}"] option`).map((o) => o.text());
      expect(opties('Aanvrager')).toEqual(['Alle aanvragers', 'Stichting Zuid', 'Vereniging Noord']);
      expect(opties('Status')).toEqual(['Elke status', 'Wacht op besluit']);
      // The filters sit behind one button beside the title, which counts those that are on.
      expect(w.find('#lijst-titel nldd-button[slot="end"] nldd-popover[slot="popup"] nldd-dropdown[accessible-label="Status"]').exists()).toBe(true);
      expect(w.find('#lijst-titel nldd-button[slot="end"]').attributes('text')).toBe('Filter');
      const metAanvrager = await toon(recht, 'te-doen', undefined, { aanvrager: 'Stichting Zuid' });
      expect(metAanvrager.find('#lijst-titel nldd-button[slot="end"]').attributes('text')).toBe('Filter (1)');
      expect(metAanvrager.findAll('nldd-tag').map((t) => t.attributes('text'))).toContain('Stichting Zuid');
      // Typing changes the address in place.
      w.find('nldd-search-field').element.dispatchEvent(new CustomEvent('input', { detail: { value: 'noord' } }));
      await flushPromises();
      expect(w.router.currentRoute.value.query).toEqual({ lijst: 'te-doen', zoek: 'noord' });
      expect(teksten(w)).toEqual(['Vergunning · Vereniging Noord']);
      // Opening a row keeps the filter, and so does the way back to the list.
      await rijenVan(w)[0]?.trigger('click');
      await flushPromises();
      expect(w.router.currentRoute.value.path).toBe('/backoffice/behandelen/gemeente/n');
      expect(w.router.currentRoute.value.query).toEqual({ lijst: 'te-doen', zoek: 'noord' });
      // A status filter that nothing passes says so, with a way out.
      const leeg = await toon(recht, 'alle', undefined, { status: 'besloten' });
      expect(teksten(leeg, 'Alle aanvragen')).toEqual([]);
      expect(leeg.findAll('nldd-inline-dialog').map((d) => d.attributes('text'))).toContain('Geen aanvraag gevonden');
      await leeg.find('nldd-button[text="Filter wissen"]').trigger('click');
      await flushPromises();
      expect(leeg.router.currentRoute.value.query).toEqual({ lijst: 'alle' });
      expect(teksten(leeg, 'Alle aanvragen')).toHaveLength(2);
    } finally {
      delete vormen.werkvoorraad_zoeken;
      delete vormen.indieningen['wet#1'];
      werk.value = [{ stuk: aanvraag }];
      kroniek.value = [aanvraag];
    }
  });

  it('shows a submission whose decision was annulled as one to decide again, after the receipt', async () => {
    const ontvangst: Gram = {
      id: 'r',
      kind: 'EXECUTOGRAM',
      basis: 'awb#8:79',
      fact: 'afschrift_van_de_uitspraak',
      refers_to: 'b',
      recorded_on: '2026-11-20',
      recording_actor: 'gemeente',
    };
    kroniek.value = [aanvraag, ontvangst];
    werk.value = [{ stuk: aanvraag, na: 'r' }];
    try {
      const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }]);
      const rij = w.find('nldd-list[accessible-label="Te doen"] nldd-list-item:has(nldd-badge)');
      expect(rij.find('nldd-badge').attributes('text')).toBe('Opnieuw beslissen');
      expect(rij.find('nldd-text-cell').attributes('supporting-text')).toContain('Opnieuw beslissen na afschrift van de uitspraak');
      expect(rij.find('nldd-text-cell').attributes('supporting-text')).toContain('20 november 2026');
    } finally {
      kroniek.value = [aanvraag];
      werk.value = [{ stuk: aanvraag }];
    }
  });

  it('lets a decider of the cell open a submission to decide on it', async () => {
    const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }]);
    expect(teOpenen(w)).toBe(1);
    expect(vastleggen(w)).not.toContain('Uitgebracht advies');
  });

  it('opens nothing for an address that names no submission of the cell, and asks for a choice', async () => {
    const recht = [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }];
    const open = await toon(recht, 'alle', 'a');
    expect(open.findComponent({ name: 'BehandelenPaneel' }).props('id')).toBe('a');
    // Such as an address from before the test store was emptied.
    const weg = await toon(recht, 'alle', 'weg');
    expect(weg.findComponent({ name: 'BehandelenPaneel' }).exists()).toBe(false);
    expect(weg.find('[slot="main"]').attributes('empty')).toBe('true');
    expect(weg.findAll('nldd-inline-dialog').map((d) => d.attributes('text'))).toContain('Kies een aanvraag');
  });

  it('lets a reader open a submission to read it, and says a decider decides', async () => {
    const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: false, beslissen: false }]);
    expect(teOpenen(w)).toBe(1);
    expect(w.text()).toContain('Een beslisser neemt het besluit');
  });

  it('lets a handler handle the submissions and says a decider decides', async () => {
    const recht = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: false };
    const w = await toon([recht]);
    expect(teOpenen(w)).toBe(1);
    expect(w.text()).toContain('Een beslisser neemt het besluit; u behandelt de aanvragen.');
    // A handler records the facts the executor records on their own.
    expect(vastleggen(w)).toEqual(['Ontvangen betaling']);
  });

  it('offers a decider the facts the executor records, a reader nothing, and nobody an external party\'s', async () => {
    const recht = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true };
    const w = await toon([{ ...recht, behandelen: true, beslissen: true }]);
    expect(menuactie.value?.tekst).toBe('Vastleggen');
    expect(vastleggen(w)).toEqual(['Ontvangen betaling']);
    // The advisor's advice goes through the admin panel, not the work queue.
    expect(vastleggen(w)).not.toContain('Uitgebracht advies');
    // Choosing it opens the sheet of that fact.
    menuactie.value?.opties[0]?.kies();
    await flushPromises();
    expect(w.findComponent({ name: 'FeitVastleggen' }).props('keuze')?.handeling.feit).toBe('wet#9#betaling_ontvangen');
    // The sheet has an address on the screen it opened over, so a link to it opens it there.
    expect(w.router.currentRoute.value.hash).toBe('#vastleggen/gemeente/betaling_ontvangen');
    const opAanvraag = await toon([{ ...recht, behandelen: true, beslissen: true }], 'te-doen', 'a');
    await opAanvraag.router.push({ path: '/backoffice/behandelen/gemeente/a', hash: '#vastleggen/gemeente/betaling_ontvangen' });
    await flushPromises();
    expect(opAanvraag.findComponent({ name: 'FeitVastleggen' }).props('keuze')?.handeling.feit).toBe('wet#9#betaling_ontvangen');
    // An address for a fact this screen does not offer opens nothing.
    await opAanvraag.router.push({ path: '/backoffice', hash: '#vastleggen/gemeente/advies_uitgebracht' });
    await flushPromises();
    expect(opAanvraag.findComponent({ name: 'FeitVastleggen' }).props('keuze')).toBeNull();
    opAanvraag.unmount();
    const lezer = await toon([{ ...recht, behandelen: false, beslissen: false }]);
    expect(menuactie.value).toBeNull();
    expect(knoppen(lezer)).toEqual([]);
    lezer.unmount();
    expect(menuactie.value).toBeNull();
  });

  it('puts a fact the law requires for a grant in Te doen, and lets a handler record it from its row', async () => {
    const recht = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true };
    await metToekenning(async () => {
      const w = await toon([{ ...recht, behandelen: true, beslissen: false }]);
      const rij = rijenVan(w).find((r) => r.find('nldd-text-cell').attributes('text') === 'Vergunning voor A. de Vries');
      expect(rij).toBeDefined();
      // By name, as the application recorded it, with the decision it is required for.
      expect(rij!.find('nldd-text-cell').attributes('supporting-text')).toBe(
        'Besluit (beschikking) van 10 oktober 2026 · Volgende stap: Vergunning verzonden vastleggen',
      );
      expect(rij!.attributes('button')).toBeDefined();
      // It is never offered on its own.
      expect(vastleggen(w)).not.toContain('Verzonden vergunning');
      // The row opens the sheet of the fact, about the decision, with what it takes from it.
      await rij!.trigger('click');
      await flushPromises();
      expect(w.router.currentRoute.value.hash).toBe('#vastleggen/gemeente/vergunning_verzonden/b');
      expect(w.findComponent({ name: 'FeitVastleggen' }).props('keuze')).toMatchObject({
        cel: 'gemeente',
        verwijst_naar: 'b',
        titel: 'Vergunning verzonden vastleggen',
        gegeven: { bsn_aanvrager: '999990032' },
      });
      // A reader sees that it is open, without the button.
      const lezer = await toon([{ ...recht, behandelen: false, beslissen: false }]);
      const leesrij = rijenVan(lezer).find((r) => r.find('nldd-text-cell').attributes('text') === 'Vergunning voor A. de Vries');
      expect(leesrij?.attributes('button')).toBeUndefined();
    });
  });

  it('puts what waits on a step here in Te doen, what waited longest first', async () => {
    const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }]);
    // What the list holds is behind the button beside its title.
    const uitleg = w.find('#lijst-titel nldd-icon-button[slot="end"] nldd-popover[slot="popup"]');
    expect(uitleg.text()).toBe('Alles waarvan de volgende stap hier ligt, wat het langst wacht bovenaan.');
    expect(w.findAll('nldd-inline-dialog').map((d) => d.attributes('text'))).toContain('Kies een aanvraag');
  });

  it('puts the fact the law requires for a grant of 10 October before a submission of the 13th', async () => {
    await metToekenning(async () => {
      const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }]);
      const rijen = rijenVan(w).map((r) => r.find('nldd-text-cell'));
      expect(rijen.map((c) => c.attributes('text'))).toEqual(['Vergunning voor A. de Vries', 'Vergunning']);
      expect(rijen[1]?.attributes('supporting-text')).toContain('Ontvangen 13 oktober 2026');
      expect(lijsten(w)).toEqual(['Te doen 2', 'Alle aanvragen 2']);
    });
  });

  it('moves a submission that waits on a fact another authority establishes out of Te doen', async () => {
    const recht = [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }];
    wachtOp.value = [advies];
    try {
      const w = await toon(recht);
      expect(lijsten(w)).toEqual(['Te doen 0', 'Wacht op anderen 1', 'Alle aanvragen 1']);
      const wacht = await toon(recht, 'wacht');
      const rij = rijenVan(wacht, 'Wacht op anderen');
      expect(rij).toHaveLength(1);
      expect(rij[0]?.find('nldd-text-cell').attributes('supporting-text')).toContain('Wacht op Adviseur Voorbeeld');
      // Once the advice is recorded, it is to do again.
      wachtOp.value = [];
      expect(lijsten(await toon(recht))).toEqual(['Te doen 1', 'Alle aanvragen 1']);
    } finally {
      wachtOp.value = [];
    }
  });

  it('opens the list of the open submission when the address names none', async () => {
    wachtOp.value = [advies];
    try {
      const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }], undefined, 'a');
      expect(rijenVan(w, 'Wacht op anderen')).toHaveLength(1);
    } finally {
      wachtOp.value = [];
    }
  });

  it('closes the open submission when another list is chosen, and keeps it in its own', async () => {
    const recht = [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }];
    const kies = async (w: Scherm, lijst: string) => {
      const rij = w.findAll('nldd-list[accessible-label="Lijsten"] nldd-list-item').find((r) => r.find('nldd-text-cell').attributes('text') === lijst);
      expect(rij).toBeDefined();
      await rij?.trigger('click');
      await flushPromises();
      return w.router.currentRoute.value;
    };
    // A second submission waits on the advisor, so Wacht op anderen holds what `a` is not in.
    const ander: Gram = { ...aanvraag, id: 'x' };
    werk.value = [{ stuk: aanvraag }, { stuk: ander }];
    kroniek.value = [aanvraag, ander];
    wachtOp.value = [{ ...advies, record: 'x' }];
    try {
      const elders = await kies(await toon(recht, 'te-doen', 'a'), 'Wacht op anderen');
      expect(elders.path).toBe('/backoffice');
      expect(elders.query.lijst).toBe('wacht');
      const zelf = await kies(await toon(recht, 'wacht', 'a'), 'Te doen');
      expect(zelf.path).toBe('/backoffice/behandelen/gemeente/a');
      expect(zelf.query.lijst).toBe('te-doen');
    } finally {
      werk.value = [{ stuk: aanvraag }];
      kroniek.value = [aanvraag];
      wachtOp.value = [];
    }
  });

  it('does not say the work is done while a fact can still be recorded for a decision', async () => {
    werk.value = [];
    await metToekenning(async () => {
      openWerk.value = [];
      kroniek.value = [toegekend, toekenning];
      const rechten = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: false };
      const w = await toon([rechten]);
      const dialoog = w.find('nldd-inline-dialog');
      expect(dialoog.attributes('text')).toBe('Geen verplichte stappen');
      expect(dialoog.attributes('supporting-text')).toContain('nog kunt vastleggen: Ontvangen betaling.');
      expect(w.findComponent(FeitVastleggen).props('besluiten')).toEqual([
        { id: 'b', tekst: 'Besluit van 10 oktober 2026 voor A. de Vries (B)' },
      ]);
      // A reader records nothing, so for them nothing is left.
      const lezer = await toon([{ ...rechten, behandelen: false }]);
      expect(lezer.find('nldd-inline-dialog').attributes('text')).toBe('U bent helemaal klaar');
    });
    werk.value = [{ stuk: aanvraag }];
  });

  it('opens the sheet of a fact only once the chronicle with the decisions is there', async () => {
    let geladen = () => {};
    kroniekGeladen.value = new Promise((klaar) => (geladen = klaar));
    const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: false }]);
    await w.router.push({ path: '/backoffice', hash: '#vastleggen/gemeente/betaling_ontvangen' });
    await flushPromises();
    expect(w.findComponent(FeitVastleggen).props('keuze')).toBeNull();
    geladen();
    await flushPromises();
    expect(w.findComponent(FeitVastleggen).props('keuze')).not.toBeNull();
  });

  it('says the work is done when Te doen is empty, and what still waits on someone else', async () => {
    wachtOp.value = [advies];
    try {
      const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }]);
      const dialoog = w.find('nldd-inline-dialog');
      expect(dialoog.attributes('text')).toBe('U bent helemaal klaar');
      expect(dialoog.attributes('supporting-text')).toContain('Eén aanvraag wacht op een andere partij');
      // An empty state carries no icon.
      expect(dialoog.attributes('icon')).toBeUndefined();
      expect(dialoog.attributes('heading-level')).toBe('3');
      // No title and no description above an empty list: the dialog says what matters.
      expect(w.find('#lijst-titel').exists()).toBe(false);
      // Nothing to choose: no list column, and the main pane says it instead of asking for a choice.
      expect(w.find('[slot="secondary-sidebar"]').exists()).toBe(false);
      expect(dialoog.element.closest('[slot="main"]')).not.toBeNull();
      expect(w.findAll('nldd-inline-dialog').map((d) => d.attributes('text'))).not.toContain('Kies een aanvraag');
      // Stacked, the lists show until one is opened.
      expect(w.find('[slot="main"]').attributes('empty')).toBe('true');
      const open = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }], 'te-doen');
      expect(open.find('[slot="main"]').attributes('empty')).toBeUndefined();
      expect(w.findAll('nldd-text').map((t) => t.text())).not.toContain('Alles waarvan de volgende stap hier ligt, wat het langst wacht bovenaan.');
    } finally {
      wachtOp.value = [];
    }
  });
});
