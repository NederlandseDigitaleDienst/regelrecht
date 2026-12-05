// The work queue shows what the account may do and nothing else: a decider
// gets the button to decide and the facts to record, a reader neither. The server still
// checks every call; this is what the screen hides. Its rows sit in lists, Te
// doen first, and what waits on someone else is kept out of Te doen.
import { flushPromises, mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import type { EigenVerzoek, Kroniek } from './api';
import { menuactie } from '../gedeeld/schil';
import type { Casus, Gram, Ik, Notitie, Vervolgstand, Vormen } from '../gedeeld/types';
import PapierenAanvraag from './PapierenAanvraag.vue';
import WerkvoorraadView from './WerkvoorraadView.vue';
import { AANVRAAG, maakCasus } from '../testondersteuning/casus';

const casus = maakCasus({
  andere_cellen: [{ cel: 'adviseur', cel_naam: 'Adviseur Voorbeeld' }],
  indieningen: [AANVRAAG],
  titel: 'Vergunning',
  // What follows a grant: two acts, each with the button that records it.
  na_toekenning: {
    stand: 'Uw vergunning is verleend.',
    handelingen: [
      { feit: 'beleid#5#vergunning_gedrukt', knop: 'Vergunning drukken', stand: 'Uw vergunning wordt gedrukt.' },
      { feit: 'beleid#5#vergunning_verzonden', knop: 'Vergunning verzenden', stand: 'Verzonden op {datum}.' },
    ],
  },
});
const vormen: Vormen = {
  indieningen: {},
  besluiten: {},
  eigen: {
    cel: 'gemeente',
    cel_naam: 'gemeente Voorbeeld',
    handelingen: [
      { feit: 'wet#9#betaling_ontvangen', velden: [{ naam: 'bedrag', type: 'amount' }] },
      { feit: 'beleid#5#vergunning_gedrukt', velden: [{ naam: 'datum_druk', type: 'date' }], systeem: { datum_druk: { soort: 'datum', waarde: '2026-10-13' } } },
      { feit: 'beleid#5#vergunning_verzonden', velden: [{ naam: 'datum_verzending', type: 'date' }] },
      // The executor's data, which the panel Gegevens keeps.
      { feit: 'register#2#lid_ingeschreven', velden: [{ naam: 'lidnummer', type: 'string' }], gegevensbeheer: true },
    ],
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

// One grant, of which the first act is done.
const vervolg: Vervolgstand[] = [
  {
    besluit: 'b',
    toekenning: 'b',
    stappen: [
      { feit: 'beleid#5#vergunning_gedrukt', gedaan: '2026-10-14' },
      { feit: 'beleid#5#vergunning_verzonden', gedaan: null },
    ],
    kan: ['beleid#5#vergunning_verzonden'],
    toegekend_op: '2026-10-13',
    aanvrager: '999990032',
    naam: 'A. de Vries',
  },
  // A grant whose acts are all done no longer waits.
  { besluit: 'c', toekenning: 'c', stappen: [], kan: [], toegekend_op: '2026-10-13', aanvrager: '999990020' },
];

const ik: { value: Ik } = {
  value: { sub: 'x', naam: null, burger: false, identiteit: null, niveau: null, cellen: [], partijen_invoeren: false, klok_zetten: false },
};

vi.mock('./api', () => ({
  backofficeApi: {
    casus: async () => casus,
    formulier: async () => vormen,
    ik: async () => ik.value,
    vervolg: async () => vervolg,
    verzoeken: async () => ({ verzoeken: verzoeken.value }),
    kroniek: async (cel: string) => ({ cel, cel_naam: cel, kop: 1, grammen: cel === 'gemeente' ? kroniek.value : [], stand }),
    werkvoorraad: async () => ({ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', open: werk.value }),
    notities: async () => notities.value,
  },
}));

/** What the kern says of the executor's chronicle: two decided applications, each with its decision, beside `a`. */
const stand: Kroniek['stand'] = {
  rollen: { a: 'indiening', r: 'vastlegging', t: 'indiening', bt: 'besluit', w: 'indiening', bw: 'besluit' },
  herroepen: {},
  antwoorden: { t: { soort: 'besloten', besluit: 'bt' }, w: { soort: 'besloten', besluit: 'bw' } },
};
/** The executor's chronicle and what the server says waits in it. */
const kroniek: { value: Gram[] } = { value: [aanvraag] };
const werk: { value: { stuk: Gram; na?: string }[] } = { value: [{ stuk: aanvraag }] };
/** The requests the executor's policy made. */
const verzoeken: { value: EigenVerzoek[] } = { value: [] };
/** The notes beside the executor's records. */
const notities: { value: Notitie[] } = { value: [] };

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
const verzoek: EigenVerzoek = {
  verzoek: { id: 'v', kind: 'EXECUTOGRAM', basis: 'beleid#5', fact: 'onderzoek_gevraagd', fields: { aanvraag: 'a' }, recorded_on: '2026-10-13', recording_actor: 'gemeente' },
  aan: 'adviseur',
  aan_naam: 'Adviseur Voorbeeld',
  open: true,
  antwoord_ontvangen: null,
};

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
      expect(lijsten(w)).toContain('Te doen 2');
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
      expect(teksten(zonder)).toHaveLength(3);
      vormen.werkvoorraad_zoeken = true;
      const w = await toon(recht, 'te-doen', undefined, { zoek: 'zuid' });
      expect(w.find('nldd-search-field').attributes('value')).toBe('zuid');
      expect(teksten(w)).toEqual(['Vergunning · Stichting Zuid']);
      expect(w.text()).toContain('1 van 3');
      // The sidebar still counts the whole list.
      expect(lijsten(w)).toContain('Te doen 3');
      // The applicants and the statuses of the list are the options.
      const opties = (label: string) => w.findAll(`nldd-dropdown[accessible-label="${label}"] option`).map((o) => o.text());
      expect(opties('Aanvrager')).toEqual(['Alle aanvragers', 'A. de Vries', 'Stichting Zuid', 'Vereniging Noord']);
      expect(opties('Status')).toEqual(['Elke status', 'Wacht op besluit', 'Na toekenning']);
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

  it('gives a decider a list Te beslissen of what was put before them, marking the sample there alone', async () => {
    const recht = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true };
    const b = { ...aanvraag, id: 'b2', recorded_on: '2026-10-14' };
    const c = { ...aanvraag, id: 'c2', recorded_on: '2026-10-15' };
    werk.value = [{ stuk: aanvraag }, { stuk: b }, { stuk: c }];
    kroniek.value = [aanvraag, b, c];
    const notitie = (nummer: number, over: string, soort: string, tekst = ''): Notitie => ({
      nummer, over, soort, tekst, auteur: 'A. Behandelaar', eigen: false, geschreven: '2026-10-16T09:00:00Z', dag: '2026-10-16',
    });
    notities.value = [notitie(1, 'b2', 'voorgelegd'), notitie(2, 'c2', 'voorgelegd'), notitie(3, 'c2', 'teruggestuurd', 'Motivering ontbreekt.')];
    const teksten = (w: Scherm, lijst: string) => rijenVan(w, lijst).map((r) => r.find('nldd-text-cell').attributes('supporting-text'));
    try {
      // Without the key there is no such list, and every submission is to do.
      const zonder = await toon([{ ...recht, beslissen: true }]);
      expect(lijsten(zonder)).toEqual(['Te doen 4', 'Na toekenning 1', 'Alle aanvragen 3']);
      vormen.beslislijst = { steekproef: 100 };
      const w = await toon([{ ...recht, beslissen: true }], 'te-beslissen');
      expect(lijsten(w)).toEqual(['Te doen 3', 'Te beslissen 1', 'Na toekenning 1', 'Alle aanvragen 3']);
      expect(teksten(w, 'Te beslissen')).toEqual(['Ontvangen 14 oktober 2026 · Voorgelegd 16 oktober 2026']);
      expect(rijenVan(w, 'Te beslissen')[0]?.find('nldd-badge').attributes('text')).toBe('In steekproef');
      // A row of Te beslissen opens the submission; where the decision is one screen (`decision_flow: direct`), that screen at once.
      await rijenVan(w, 'Te beslissen')[0]!.trigger('click');
      await flushPromises();
      expect(w.router.currentRoute.value.hash).toBe('');
      (vormen as { besluit_direct?: boolean }).besluit_direct = true;
      const direct = await toon([{ ...recht, beslissen: true }], 'te-beslissen');
      await rijenVan(direct, 'Te beslissen')[0]!.trigger('click');
      await flushPromises();
      expect(direct.router.currentRoute.value.params.id).toBe('b2');
      expect(direct.router.currentRoute.value.hash).toBe('#besluiten');
      delete (vormen as { besluit_direct?: boolean }).besluit_direct;
      // What was sent back is to do again, with the reason.
      const doen = await toon([{ ...recht, beslissen: true }], 'te-doen');
      const terug = rijenVan(doen, 'Te doen').find((r) => r.find('nldd-badge').exists());
      expect(terug?.find('nldd-badge').attributes('text')).toBe('Terug van de beslisser');
      expect(terug?.find('nldd-text-cell').attributes('supporting-text')).toContain('Teruggestuurd 16 oktober 2026: Motivering ontbreekt.');
      // Nobody sees the sample outside Te beslissen.
      const alle = await toon([{ ...recht, beslissen: true }], 'alle');
      expect(rijenVan(alle, 'Alle aanvragen').map((r) => r.find('nldd-badge').exists())).toEqual([false, false, false]);
      // A reader has no list Te beslissen, not even by its address.
      const lezer = await toon([{ ...recht, behandelen: false, beslissen: false }], 'te-beslissen');
      expect(lijsten(lezer)).toEqual(['Te doen 3', 'Na toekenning 1', 'Alle aanvragen 3']);
      expect(lezer.find('nldd-list[accessible-label="Te beslissen"]').exists()).toBe(false);
    } finally {
      delete vormen.beslislijst;
      notities.value = [];
      werk.value = [{ stuk: aanvraag }];
      kroniek.value = [aanvraag];
    }
  });

  it('lets a handler enter an application on paper where the UI spec has it, and opens it in Te doen', async () => {
    const recht = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: false };
    const KNOP = 'Aanvraag op papier invoeren';
    try {
      // Without the key there is no such button.
      expect(knoppen(await toon([recht]))).not.toContain(KNOP);
      vormen.papieren_invoer = { kanaal: { veld: 'kanaal', waarde: 'papier' } };
      // A reader enters nothing.
      expect(knoppen(await toon([{ ...recht, behandelen: false }]))).not.toContain(KNOP);
      const w = await toon([recht]);
      const sheet = w.findComponent(PapierenAanvraag);
      expect(sheet.props('open')).toBe(false);
      await w.find(`nldd-button[text="${KNOP}"]`).trigger('click');
      expect(sheet.props('open')).toBe(true);
      const nieuw: Gram = { ...aanvraag, id: 'p', recorded_on: '2026-10-12' };
      kroniek.value = [aanvraag, nieuw];
      werk.value = [{ stuk: aanvraag }, { stuk: nieuw }];
      sheet.vm.$emit('ingevoerd', nieuw);
      await flushPromises();
      expect(sheet.props('open')).toBe(false);
      expect(w.router.currentRoute.value.params).toEqual({ cel: 'gemeente', id: 'p' });
      expect(w.router.currentRoute.value.query).toEqual({ lijst: 'te-doen' });
    } finally {
      delete vormen.papieren_invoer;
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
    w.unmount();
    // And opens the next act after a grant from its row.
    const naToekenning = await toon([recht], 'na-toekenning');
    const rij = naToekenning.find('nldd-list[accessible-label="Na toekenning"] nldd-list-item');
    expect(rij.attributes('button')).toBeDefined();
    expect(rij.find('nldd-text-cell').attributes('supporting-text')).toContain('Volgende stap: Vergunning verzenden');
  });

  it('offers a decider the facts the executor records, a reader nothing, and nobody an external party\'s', async () => {
    const recht = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true };
    const w = await toon([{ ...recht, behandelen: true, beslissen: true }]);
    expect(menuactie.value?.tekst).toBe('Vastleggen');
    expect(vastleggen(w)).toEqual(['Ontvangen betaling']);
    // The advisor's advice goes through the admin panel, not the work queue,
    // and the executor's data through the panel Gegevens.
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

  it('shows each grant that still waits and how far it is, and lets a decider open its next act', async () => {
    const recht = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true };
    const decider = await toon([{ ...recht, behandelen: true, beslissen: true }]);
    const rijen = rijenVan(decider, 'Na toekenning');
    expect(rijen).toHaveLength(0);
    const naToekenning = await toon([{ ...recht, behandelen: true, beslissen: true }], 'na-toekenning');
    expect(rijenVan(naToekenning, 'Na toekenning')).toHaveLength(1);
    rijen.push(...rijenVan(naToekenning, 'Na toekenning'));
    // The row opens the sheet of the next act.
    expect(rijen[0]?.attributes('button')).toBeDefined();
    const cel = rijen[0]?.find('nldd-text-cell');
    // By name, as the application recorded it; the number only where there is no name.
    expect(cel?.attributes('text')).toBe('Vergunning voor A. de Vries');
    expect(cel?.attributes('supporting-text')).toBe('Vergunning gedrukt op 14 oktober 2026 · Volgende stap: Vergunning verzenden');
    // An act after a grant is never offered on its own.
    expect(vastleggen(decider)).not.toContain('Gedrukt vergunning');
    expect(vastleggen(decider)).not.toContain('Verzonden vergunning');
    // A reader sees how far it is, without the button.
    const lezer = await toon([{ ...recht, behandelen: false, beslissen: false }], 'na-toekenning');
    const rij = lezer.find('nldd-list[accessible-label="Na toekenning"] nldd-list-item');
    expect(rij.find('nldd-text-cell').attributes('supporting-text')).toBe('Vergunning gedrukt op 14 oktober 2026');
    expect(rij.attributes('button')).toBeUndefined();
    expect(knoppen(lezer)).toEqual([]);
  });

  it('gives a grant a row for each act its state allows, more than one at once', async () => {
    // The server says from the state of the grant which acts can come; the
    // order of the case plays no part, so both can be possible together.
    const bewaard = vervolg.splice(0);
    vervolg.push({
      besluit: 'd',
      toekenning: 'd',
      stappen: [
        { feit: 'beleid#5#vergunning_gedrukt', gedaan: null },
        { feit: 'beleid#5#vergunning_verzonden', gedaan: null },
      ],
      kan: ['beleid#5#vergunning_gedrukt', 'beleid#5#vergunning_verzonden'],
      toegekend_op: '2026-10-13',
      naam: 'B. Jansen',
    });
    try {
      const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }], 'na-toekenning');
      const rijen = rijenVan(w, 'Na toekenning');
      expect(rijen.map((r) => r.find('nldd-text-cell').attributes('supporting-text'))).toEqual([
        'Toegekend op 13 oktober 2026 · Volgende stap: Vergunning drukken',
        'Toegekend op 13 oktober 2026 · Volgende stap: Vergunning verzenden',
      ]);
      // Each row opens the sheet of its own act, about the grant.
      await rijen[1]?.trigger('click');
      await flushPromises();
      expect(decodeURIComponent(w.router.currentRoute.value.hash)).toContain('vergunning_verzonden');
      expect(w.router.currentRoute.value.hash.endsWith('/d')).toBe(true);
    } finally {
      vervolg.splice(0, vervolg.length, ...bewaard);
    }
  });

  it('puts what waits on a step here in Te doen, what waited longest first', async () => {
    const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }]);
    // What the list holds is behind the button beside its title.
    const uitleg = w.find('#lijst-titel nldd-icon-button[slot="end"] nldd-popover[slot="popup"]');
    expect(uitleg.text()).toBe('Alles waarvan de volgende stap hier ligt, wat het langst wacht bovenaan.');
    expect(w.findAll('nldd-inline-dialog').map((d) => d.attributes('text'))).toContain('Kies een aanvraag');
    // The grant waits since its last act, 14 October; the submission came in on the 13th.
    const rijen = rijenVan(w).map((r) => r.find('nldd-text-cell'));
    expect(rijen).toHaveLength(2);
    expect(rijen[0]?.attributes('supporting-text')).toContain('Ontvangen 13 oktober 2026');
    expect(rijen[1]?.attributes('text')).toBe('Vergunning voor A. de Vries');
    expect(lijsten(w)).toEqual(['Te doen 2', 'Na toekenning 1', 'Alle aanvragen 1']);
  });

  it('moves a submission that waits on the answer to a request out of Te doen', async () => {
    verzoeken.value = [verzoek];
    try {
      const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }]);
      expect(lijsten(w)).toEqual(['Te doen 1', 'Na toekenning 1', 'Wacht op anderen 1', 'Alle aanvragen 1']);
      const wacht = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }], 'wacht');
      const rij = rijenVan(wacht, 'Wacht op anderen');
      expect(rij).toHaveLength(1);
      expect(rij[0]?.find('nldd-text-cell').attributes('supporting-text')).toContain('Wacht op Adviseur Voorbeeld');
      // Once the answer is in, it is to do again.
      verzoeken.value = [{ ...verzoek, open: false }];
      expect(lijsten(await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }]))).toEqual([
        'Te doen 2',
        'Na toekenning 1',
        'Alle aanvragen 1',
      ]);
    } finally {
      verzoeken.value = [];
    }
  });

  it('opens the list of the open submission when the address names none', async () => {
    verzoeken.value = [verzoek];
    try {
      const w = await toon([{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: true }], undefined, 'a');
      expect(rijenVan(w, 'Wacht op anderen')).toHaveLength(1);
    } finally {
      verzoeken.value = [];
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
    const elders = await kies(await toon(recht, 'te-doen', 'a'), 'Na toekenning');
    expect(elders.path).toBe('/backoffice');
    expect(elders.query.lijst).toBe('na-toekenning');
    const zelf = await kies(await toon(recht, 'na-toekenning', 'a'), 'Te doen');
    expect(zelf.path).toBe('/backoffice/behandelen/gemeente/a');
    expect(zelf.query.lijst).toBe('te-doen');
  });

  it('says the work is done when Te doen is empty, and what still waits on someone else', async () => {
    const bewaard = vervolg.splice(0);
    verzoeken.value = [verzoek];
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
      vervolg.push(...bewaard);
      verzoeken.value = [];
    }
  });
});
