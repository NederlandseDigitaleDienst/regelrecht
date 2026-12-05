// A submission whose decision a later record revoked: with nothing in its
// place the decider decides again, after that record; with a new decision in
// its place that one holds and nothing waits. What answers the submission
// comes from the server's `stand`; whether it waits for a decision, and so
// shows the button, from the server's queue (`open`) alone.
import { artikelNaam } from '../gedeeld/keten';
import { longDate } from '../gedeeld/datum';
import { enableAutoUnmount, flushPromises, mount } from '@vue/test-utils';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import type { Casus, Gram, Ik, Stand, Tabellen, Tijdlijn, Voorvertoning, Vormen } from '../gedeeld/types';
import type { Beslissing, EigenVerzoek, Kroniek, VoorvertoningOpties, Wachtend } from './api';
import BehandelenPaneel from './BehandelenPaneel.vue';
import Bericht from '../gedeeld/Bericht.vue';
import { maakCasus, maakGram } from '../testondersteuning/casus';

const beslissen = vi.fn(async (b: Beslissing) => ({
  besluit: { ...gram('e', 'BESCHIKKING', 'awb#7:11', b.op), after: b.na, outputs: { verleend: true } },
  waarom: { ingevuld: [], antwoorden: [], bevindingen: [] },
}));
const voorvertoning = vi.fn(async (_b: Beslissing, _o?: VoorvertoningOpties): Promise<Voorvertoning> => ({ stil: [] }));
const verzoeken = vi.fn(async (): Promise<{ verzoeken: EigenVerzoek[] }> => ({ verzoeken: [] }));
const tijdlijn = vi.fn(
  async (): Promise<Tijdlijn> => ({ stuk: 'c', grammen: [], stand: { rollen: {}, herroepen: {}, antwoorden: {} }, door_het_systeem: {}, volgende: [] }),
);
const waarom = vi.fn(async (_besluit: string) => ({ ingevuld: [], antwoorden: [], bevindingen: [] }));
const notitieSchrijven = vi.fn(async (over: string, tekst: string, soort?: string) => ({ nummer: 1, over, tekst, soort: soort ?? 'notitie', dag: '2026-12-01', auteur: null, eigen: true }));
const tabellen = vi.fn(async (): Promise<Tabellen> => ({ tabellen: [], cel_namen: {} }));
vi.mock('./api', () => ({
  backofficeApi: {
    beslissen: (b: Beslissing) => beslissen(b),
    voorvertoning: (b: Beslissing, o?: VoorvertoningOpties) => voorvertoning(b, o),
    verzoeken: () => verzoeken(),
    waarom: (besluit: string) => waarom(besluit),
    tijdlijn: () => tijdlijn(),
    tabellen: () => tabellen(),
    notities: async () => [],
    notitieSchrijven: (over: string, tekst: string, soort?: string) => notitieSchrijven(over, tekst, soort),
  },
  beheerApi: {},
}));

const casus = maakCasus({
  uitkomst: 'verleend',
  andere_cellen: [{ cel: 'rechtbank', cel_naam: 'Rechtbank Voorbeeld' }],
  vandaag: '2026-12-01',
});
const gram = (id: string, kind: string, basis: string, refers_to?: string): Gram => maakGram(id, kind, { basis, refers_to, recorded_on: '2026-11-15' });
const bezwaar = gram('c', 'BEZWAAR', 'awb#7:11', 'b');
const opBezwaar = { ...gram('d', 'BESCHIKKING', 'awb#7:11', 'c'), outputs: { bestreden_besluit_herroepen: false } };
const ontvangst = { ...gram('r', 'EXECUTOGRAM', 'awb#8:79', 'd'), fact: 'afschrift_van_de_uitspraak', recorded_on: '2026-11-20' };
const rollen: Stand['rollen'] = { c: 'indiening', d: 'besluit', r: 'vastlegging' };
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

// A pane left mounted keeps its timer, which would call the shared mocks in the next test.
enableAutoUnmount(afterEach);

/**
 * Let the pane settle. It asks for its preview on a timer, and
 * `flushPromises` alone resolves through `setImmediate`, which Node may run
 * before that timer: first let a timer pass, then the answer.
 */
async function rond() {
  await new Promise((r) => setTimeout(r, 0));
  await flushPromises();
}

/** The pane on the submission `c`, with `open` as the server's work queue. */
function toon(stand: Stand, grammen: Gram[], open: Wachtend[] = [], r = router(), vormen: Vormen | null = null, wie: Ik = beslisser) {
  const kroniek: Kroniek = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', kop: grammen.length, grammen, stand };
  return mount(BehandelenPaneel, {
    props: { cel: 'gemeente', id: 'c', casus, vormen, wie, kronieken: [kroniek], open },
    global: { stubs: { teleport: true }, plugins: [r] },
  });
}
/** A router with the screens a sheet over the pane leads to. */
function router() {
  const leeg = { template: '<div />' };
  return createRouter({
    history: createMemoryHistory(),
    routes: [
      { path: '/', component: leeg },
      { path: '/behandelen/:cel/:id', name: 'behandelen', component: leeg },
    ],
  });
}
/** The button under the title that opens the sheet to decide in. */
const knop = (w: ReturnType<typeof toon>) => w.findAll('nldd-button').find((b) => b.attributes('text') === 'Besluiten');
/** The button in the sheet that takes the decision. */
const inSheet = (w: ReturnType<typeof toon>) => w.find('nldd-sheet nldd-button-group nldd-button');
describe('the decision button', () => {
  const besloten: Stand = { rollen, herroepen: {}, antwoorden: { c: { soort: 'besloten', besluit: 'd' } } };

  it('does not show on a submission whose decision stands', async () => {
    const w = toon(besloten, [bezwaar, opBezwaar]);
    await rond();
    expect(knop(w)).toBeUndefined();
    expect(w.findAll('nldd-banner').map((b) => b.attributes('text'))).toContain('Op deze aanvraag is besloten op 15 november 2026');
  });

  it('says so when what an earlier decision rests on cannot be fetched, as when the server is busy', async () => {
    waarom.mockRejectedValueOnce(new Error('De server rekent al zoveel als hij mag'));
    const w = toon(besloten, [bezwaar, opBezwaar]);
    await rond();
    const banner = w.findAll('nldd-banner').find((b) => b.attributes('text') === 'De onderbouwing lukt niet');
    expect(banner?.attributes('supporting-text')).toContain('De server rekent al zoveel als hij mag');
  });

  it('does not show when the queue no longer holds it, also while the chronicle the screen loaded still says it is open', async () => {
    // Another employee decided after this screen loaded its chronicle.
    const verouderd: Stand = { rollen, herroepen: {}, antwoorden: { c: { soort: 'open' } } };
    const w = toon(verouderd, [bezwaar], []);
    await rond();
    expect(knop(w)).toBeUndefined();
  });

  it('shows after an annulment with an order for a new decision, to decide after the receipt', async () => {
    const vernietigd: Stand = { rollen, herroepen: { d: 'r' }, herroepen_woord: { d: 'Vernietigd' }, antwoorden: { c: { soort: 'vervallen', besluit: 'd', door: 'r', na: 'r' } } };
    const w = toon(vernietigd, [bezwaar, opBezwaar, ontvangst], [{ stuk: bezwaar, na: 'r' }]);
    await rond();
    expect(knop(w)).toBeDefined();
  });
});

describe('a submission whose decision was revoked', () => {
  it('waits for nothing when a decision revoked it without one in its place, such as a withdrawal', async () => {
    const intrekking = { ...gram('i', 'BESCHIKKING', 'wet#3', 'd'), recorded_on: '2026-11-20' };
    const w = toon(
      { rollen: { ...rollen, i: 'besluit' }, herroepen: { d: 'i' }, herroepen_woord: { d: 'Herroepen' }, antwoorden: { c: { soort: 'vervallen', besluit: 'd', door: 'i' } } },
      [bezwaar, opBezwaar, intrekking],
    );
    await rond();
    expect(w.find('nldd-badge').attributes('text')).toBe('Herroepen');
    expect(knop(w)).toBeUndefined();
    expect(w.findAll('nldd-inline-dialog').map((d) => d.attributes('text'))).not.toContain('Een beslisser van deze cel neemt het besluit');
  });

  it('is decided again after the receipt that annulled its decision', async () => {
    voorvertoning.mockResolvedValueOnce({ stil: [], voorlopig: { besluit: { ...gram('p', 'BESCHIKKING', 'awb#7:11', 'c'), outputs: {} } } });
    const w = toon(
      { rollen, herroepen: { d: 'r' }, herroepen_woord: { d: 'Vernietigd' }, antwoorden: { c: { soort: 'vervallen', besluit: 'd', door: 'r', na: 'r' } } },
      [bezwaar, opBezwaar, ontvangst],
      [{ stuk: bezwaar, na: 'r' }],
    );
    await rond();
    // The earlier decision, marked as annulled, and the form to decide again.
    expect(w.find('nldd-badge').attributes('text')).toBe('Vernietigd');
    const banners = w.findAll('nldd-banner').map((b) => b.attributes('text'));
    expect(banners).toContain('Het besluit van 15 november 2026 geldt niet meer');
    expect(banners).toContain('Opnieuw beslissen');
    expect(knop(w)).toBeDefined();
    await knop(w)?.trigger('click');
    await rond();
    await inSheet(w).trigger('click');
    await rond();
    expect(beslissen).toHaveBeenCalledWith(expect.objectContaining({ op: 'c', na: 'r' }));
    expect(w.findAll('nldd-banner').map((b) => b.attributes('text'))).toContain('Het besluit is genomen');
  });

  it('shows the new decision taken in its place as the one that holds, and offers no form', async () => {
    const opnieuw = { ...gram('e', 'BESCHIKKING', 'awb#7:11', 'c'), recorded_on: '2026-12-01' };
    const aanvraag = gram('a', 'AANVRAAG', 'wet#1');
    const geweigerd = { ...gram('b', 'BESCHIKKING', 'wet#1', 'a'), outputs: { verleend: false } };
    const w = mount(BehandelenPaneel, {
      props: {
        cel: 'gemeente',
        id: 'a',
        casus,
        vormen: null,
        wie: beslisser,
        kronieken: [
          {
            cel: 'gemeente',
            cel_naam: 'gemeente Voorbeeld',
            kop: 3,
            grammen: [aanvraag, geweigerd, opnieuw],
            stand: {
              rollen: { a: 'indiening', b: 'besluit', e: 'besluit' },
              herroepen: { b: 'e' }, herroepen_woord: { b: 'Herroepen' },
              antwoorden: {
                a: {
                  soort: 'in_de_plaats',
                  besluit: 'b',
                  door: 'e',
                  uitvoer: 'nieuw_besluit',
                  nieuw: { outputs: { verleend: true }, recorded_on: '2026-12-01' },
                },
              },
            },
          },
        ],
      },
      global: { plugins: [router()] },
    });
    await rond();
    const titels = w.findAll('nldd-title').map((t) => t.attributes('text'));
    expect(titels).toContain('Het eerdere besluit');
    expect(titels).toContain('Het geldende besluit');
    expect(w.find('nldd-badge').attributes('text')).toBe('Herroepen');
    expect(knop(w)).toBeUndefined();
  });
});

describe('the decision as it would be taken', () => {
  const wacht: Stand = { rollen, herroepen: {}, antwoorden: { c: { soort: 'open' } } };
  const keten = [
    {
      soort: 'artikel',
      wet: 'awb',
      artikel: '7:11',
      stappen: [{ soort: 'uitkomst', naam: 'verleend', waarde: true, ontbreekt: [], stappen: [] }],
    },
  ];

  it('shows without a click, as a preview, with its outcome, why and the full chain beside the button', async () => {
    voorvertoning.mockClear().mockResolvedValueOnce({
      stil: [],
      voorlopig: {
        besluit: { ...gram('p', 'BESCHIKKING', 'awb#7:11', 'c'), outputs: { verleend: true } },
        waarom: { ingevuld: [], antwoorden: [], bevindingen: [], keten },
      },
    });
    const w = toon(wacht, [bezwaar], [{ stuk: bezwaar }]);
    await rond();
    expect(voorvertoning).toHaveBeenCalledWith(expect.objectContaining({ op: 'c' }), expect.anything());
    const titels = w.findAll('nldd-title').map((t) => t.attributes('text'));
    expect(titels).toContain('Voorvertoning van het besluit');
    // The outcome is the output in the list; an objection is no application, so no tag beside the title.
    const uitkomst = w.findAll('nldd-list[accessible-label="Uitkomst van de voorvertoning"] nldd-list-item');
    expect(uitkomst.map((r) => r.findAll('nldd-text-cell').map((c) => c.attributes('text')))).toEqual([
      ['Op grond van', artikelNaam('awb#7:11')],
      ['Verleend', 'Ja'],
    ]);
    expect(w.find('nldd-title nldd-tag').exists()).toBe(false);
    // Not inline: a link in a sentence opens a sheet of its own with the steps.
    const meer = w.find('nldd-link a[href="#volledige-keten"]');
    expect(meer.exists()).toBe(true);
    const ketenSheet = () => w.findAll('nldd-sheet').find((x) => x.attributes('accessible-label') === 'Volledige keten')!;
    expect(ketenSheet().attributes('open')).toBeUndefined();
    await meer.trigger('click');
    expect(ketenSheet().attributes('open')).toBe('true');
    expect(ketenSheet().find('nldd-list[type="tree"]').findAll('nldd-list-item').length).toBeGreaterThan(0);
    await ketenSheet().trigger('close');
    expect(ketenSheet().attributes('open')).toBeUndefined();
    // An objection is no application: its button does not speak of granting one.
    expect(w.findAll('nldd-button').map((b) => b.attributes('text'))).toEqual(['Besluiten', 'Neem besluit']);
  });

  const aanvraag = gram('c', 'AANVRAAG', 'wet#1');
  const afgewezen = { stil: [], voorlopig: { besluit: { ...gram('p', 'BESCHIKKING', 'wet#1', 'c'), outputs: { verleend: false } } } };

  it('decides in one click, by the outcome it would have, with no question after it', async () => {
    beslissen.mockClear();
    voorvertoning.mockClear().mockResolvedValue(afgewezen);
    const r = router();
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], r);
    await rond();
    await knop(w)?.trigger('click');
    await rond();
    expect(w.find('nldd-sheet').attributes('open')).toBeDefined();
    // The sheet has an address of its own, so the back button closes it.
    expect(r.currentRoute.value.hash).toBe('#besluiten');
    expect(inSheet(w).attributes('text')).toBe('Wijs aanvraag af');
    expect(inSheet(w).attributes('appearance')).toBe('destructive');
    // The bar sticks and takes over the title once it scrolls away.
    expect(w.find('nldd-sheet nldd-page').attributes('sticky-header')).toBeDefined();
    // It names the submission decided on, as the title of the pane does.
    const balk = w.find('nldd-sheet nldd-top-title-bar');
    const kop = w.find(`nldd-sheet nldd-title[id="${balk.attributes('collapse-anchor')}"]`);
    const titel = `${w.find('nldd-title#indiening-titel').attributes('text')} · ${longDate(aanvraag.recorded_on)}`;
    // A decision that asks no findings opens on its summary, with no way back to them.
    expect([kop.attributes('text'), kop.attributes('supporting-text')]).toEqual(['Samenvatting', titel]);
    expect(balk.attributes('text')).toBe(`Samenvatting: ${titel.charAt(0).toLowerCase()}${titel.slice(1)}`);
    expect(balk.attributes('back-text')).toBeFalsy();
    // Above the button, in words, what it does.
    expect(w.findAll('nldd-sheet nldd-text').map((t) => t.text())).toContain(
      'Met de knop hieronder wordt de aanvraag afgewezen zoals hierboven staat, met de bevindingen en de kroniek van dit moment. Het besluit wordt direct vastgelegd en is niet terug te draaien.',
    );
    // The summary names the outcome and the article the decision is taken under.
    const voorvertoond = w.find('nldd-sheet nldd-title[text="Voorvertoning van het besluit"] nldd-tag');
    expect([voorvertoond.attributes('text'), voorvertoond.attributes('color')]).toEqual(['Afgewezen', 'critical']);
    const grondslag = w.findAll('nldd-sheet nldd-list[accessible-label="Uitkomst van de voorvertoning"] nldd-list-item')
      .map((x) => x.findAll('nldd-text-cell').map((c) => c.attributes('text')))
      .find((x) => x[0] === 'Op grond van');
    expect(grondslag).toEqual(['Op grond van', artikelNaam('wet#1')]);
    // No concept letter: the summary is the decision, not the message that makes it known.
    expect(w.findComponent(Bericht).exists()).toBe(false);
    // One click records it: no question opens first.
    await inSheet(w).trigger('click');
    await rond();
    expect(w.find('nldd-modal-dialog').exists()).toBe(false);
    expect(beslissen).toHaveBeenCalledTimes(1);
    expect(beslissen).toHaveBeenCalledWith(expect.objectContaining({ op: 'c' }));
    // The pane then shows the decision as recorded, in the same short form.
    expect(w.findAll('nldd-banner').map((b) => b.attributes('text'))).toContain('Het besluit is genomen');
    expect(w.findAll('nldd-title').map((t) => t.attributes('text'))).toContain('Het besluit');
    expect(w.findComponent(Bericht).exists()).toBe(false);
    expect(w.find('nldd-sheet').attributes('open')).toBeUndefined();
    expect(r.currentRoute.value.hash).toBe('');
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('lets a handler prepare the decision, with the preview and why, but not take it', async () => {
    const behandelaar: Ik = {
      ...beslisser,
      niveau: 'behandelaar',
      cellen: [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: false }],
    };
    beslissen.mockClear();
    voorvertoning.mockClear().mockResolvedValue(afgewezen);
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], router(), null, behandelaar);
    await rond();
    // The preview runs for a handler as well.
    expect(voorvertoning).toHaveBeenCalledWith(expect.objectContaining({ op: 'c' }), expect.anything());
    // Under the title: preparing, not deciding.
    expect(knop(w)).toBeUndefined();
    const voorbereiden = w.findAll('nldd-button').find((b) => b.attributes('text') === 'Besluit voorbereiden');
    expect(voorbereiden).toBeDefined();
    await voorbereiden!.trigger('click');
    await rond();
    expect(w.find('nldd-sheet').attributes('open')).toBeDefined();
    // The summary shows the decision as it would be taken, and why can be asked.
    expect(w.findAll('nldd-sheet nldd-title').map((t) => t.attributes('text'))).toContain('Voorvertoning van het besluit');
    expect(w.find('nldd-sheet nldd-link a[href="#waarop-het-besluit-rust"]').exists()).toBe(true);
    // No button takes the decision; the sheet says who does.
    expect(w.findAll('nldd-sheet nldd-button').map((b) => b.attributes('text'))).not.toContain('Wijs aanvraag af');
    expect(w.findAll('nldd-sheet nldd-inline-dialog').map((d) => d.attributes('text'))).toContain('Een beslisser van deze cel neemt het besluit');
    expect(beslissen).not.toHaveBeenCalled();
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('asks a confirmation first where the UI spec asks one, with what the decision rests on', async () => {
    beslissen.mockClear();
    voorvertoning.mockClear().mockResolvedValue(afgewezen);
    const vormen = {
      indieningen: { 'wet#1': { soort: 'AANVRAAG', basis: 'wet#1', besluit: 'wet#1', cel: 'gemeente', velden: [] } },
      besluiten: { 'wet#1': { soort: 'BESCHIKKING', basis: 'wet#1', cel: 'gemeente', ambtshalve: false, bevindingen: [], uitvoer: [] } },
      eigen: { cel: 'gemeente', handelingen: [] },
      andere_cellen: [],
      bevestiging: { cancel: 'Nee, terug' },
    } as unknown as Vormen;
    const r = router();
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], r, vormen);
    await rond();
    await knop(w)?.trigger('click');
    await rond();
    const dialoog = () => w.find('nldd-modal-dialog');
    expect(dialoog().attributes('open')).toBeUndefined();
    await inSheet(w).trigger('click');
    await rond();
    // Nothing is recorded yet: the dialog asks, in the screen's own words where the UI spec gives none.
    expect(beslissen).not.toHaveBeenCalled();
    expect(dialoog().attributes('open')).toBeDefined();
    expect(dialoog().attributes('text')).toBe('Weet u zeker dat u dit besluit neemt?');
    const rijen = dialoog().findAll('nldd-list-item').map((x) => x.findAll('nldd-text-cell').map((c) => c.attributes('text')));
    expect(rijen.map((x) => x[0])).toEqual(['Besluit over', 'Uitkomst', 'Op grond van']);
    expect(rijen[1]).toEqual(['Uitkomst', 'Afwijzen']);
    const knoppen = dialoog().findAll('nldd-button');
    // The way back first, in the words of the UI spec; then the button that takes the decision.
    expect(knoppen.map((b) => b.attributes('text'))).toEqual(['Nee, terug', 'Wijs aanvraag af']);
    await knoppen[0]!.trigger('click');
    expect(dialoog().attributes('open')).toBeUndefined();
    expect(beslissen).not.toHaveBeenCalled();
    await inSheet(w).trigger('click');
    await rond();
    await dialoog().findAll('nldd-button')[1]!.trigger('click');
    await rond();
    expect(beslissen).toHaveBeenCalledTimes(1);
    expect(r.currentRoute.value.hash).toBe('');
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('names a finding as the UI spec names it on this decision (on_form), not as on the application', async () => {
    voorvertoning.mockClear().mockResolvedValue(afgewezen);
    const vormen = {
      indieningen: { 'wet#1': { soort: 'AANVRAAG', basis: 'wet#1', besluit: 'wet#1', cel: 'gemeente', velden: [] } },
      besluiten: {
        'wet#1': {
          soort: 'BESCHIKKING',
          basis: 'wet#1',
          cel: 'gemeente',
          ambtshalve: false,
          bevindingen: [{ naam: 'bereikbaar', type: 'boolean', mag_leeg: true, basis: 'wet#1' }],
          uitvoer: [],
        },
      },
      eigen: { cel: 'gemeente', handelingen: [] },
      andere_cellen: [],
      teksten: { bereikbaar: { label: 'Ik ben bereikbaar', on_form: { decision: { label: 'Aanvrager elektronisch bereikbaar' } } } },
    } as unknown as Vormen;
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], router(), vormen);
    await rond();
    await knop(w)?.trigger('click');
    await rond();
    expect(w.findComponent({ name: 'OordeelKeuze' }).props('label')).toBe('Aanvrager elektronisch bereikbaar');
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('names today and the last day to decide in the heading of the findings, where the UI spec names that outcome (deadline)', async () => {
    voorvertoning.mockClear().mockResolvedValue({
      stil: [],
      voorlopig: { besluit: { ...gram('p', 'BESCHIKKING', 'wet#1', 'c'), outputs: { verleend: true, laatste_dag: '2027-01-26' } } },
    });
    const vormen = {
      indieningen: { 'wet#1': { soort: 'AANVRAAG', basis: 'wet#1', besluit: 'wet#1', cel: 'gemeente', velden: [] } },
      besluiten: {
        'wet#1': {
          soort: 'BESCHIKKING',
          basis: 'wet#1',
          cel: 'gemeente',
          ambtshalve: false,
          bevindingen: [{ naam: 'motivering', type: 'string', mag_leeg: true, basis: 'wet#1' }],
          uitvoer: [],
        },
      },
      eigen: { cel: 'gemeente', handelingen: [] },
      andere_cellen: [],
      teksten: { laatste_dag: { label: 'Uiterste beslisdatum' } },
      uiterste_datum: 'laatste_dag',
    } as unknown as Vormen;
    const kop = async (v: Vormen | null) => {
      const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], router(), v);
      await rond();
      await knop(w)?.trigger('click');
      await rond();
      return w.findAll('nldd-sheet nldd-text').map((t) => t.text());
    };
    expect(await kop(vormen)).toContain('Vandaag: 1 december 2026 · Uiterste beslisdatum: 26 januari 2027');
    // Without the key the heading is as before.
    const zonder = await kop({ ...vormen, uiterste_datum: null });
    expect(zonder.some((t) => t.startsWith('Vandaag'))).toBe(false);
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  describe('a finding the UI spec asks on a condition on the submission (ask_when)', () => {
    /** The forms, with a finding of the decision asked only while the application came in on paper. */
    const vormen = {
      indieningen: { 'wet#1': { soort: 'AANVRAAG', basis: 'wet#1', besluit: 'wet#1', cel: 'gemeente', velden: [] } },
      besluiten: {
        'wet#1': {
          soort: 'BESCHIKKING',
          basis: 'wet#1',
          cel: 'gemeente',
          ambtshalve: false,
          bevindingen: [{ naam: 'bereikbaar', type: 'boolean', mag_leeg: true, basis: 'wet#1' }],
          op_voorwaarde: [{ naam: 'pas_gezien', type: 'boolean', mag_leeg: false, basis: 'wet#2', als: { field: 'kanaal', equals: 'papier' } }],
          uitvoer: [],
        },
      },
      eigen: { cel: 'gemeente', handelingen: [] },
      andere_cellen: [],
      teksten: { pas_gezien: { label: 'Pas ingezien' }, bereikbaar: { label: 'Bereikbaar' } },
      vraag_als: { pas_gezien: { field: 'kanaal', equals: 'papier' } },
    } as unknown as Vormen;
    const langs = (kanaal: string) => ({ ...aanvraag, fields: { kanaal } });
    const vragen = (w: ReturnType<typeof toon>) => w.findAllComponents({ name: 'OordeelKeuze' }).map((o) => o.props('label'));
    const zet = (w: ReturnType<typeof toon>, naam: string, waarde: unknown) => w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', naam, waarde);
    const laatste = () => voorvertoning.mock.calls.at(-1)?.[0].bevindingen;

    it('asks it while the condition holds, though the preview does not ask for it, and sends it with the preview and the decision', async () => {
      beslissen.mockClear();
      voorvertoning.mockClear().mockResolvedValue(afgewezen);
      const r = router();
      const papier = langs('papier');
      const w = toon(wacht, [papier], [{ stuk: papier }], r, vormen);
      await rond();
      await knop(w)?.trigger('click');
      await rond();
      // Under the deciding article's own finding, named as the UI spec names it.
      expect(vragen(w)).toEqual(['Bereikbaar', 'Pas ingezien']);
      zet(w, 'pas_gezien', true);
      await new Promise((x) => setTimeout(x, 350));
      await rond();
      expect(laatste()).toEqual({ pas_gezien: true });
      // The page that says where the findings come from names its article.
      await r.push({ path: r.currentRoute.value.path, hash: '#besluiten-herkomst' });
      await rond();
      expect(w.find('nldd-sheet').text()).toContain('Pas ingezien');
      await r.push({ path: r.currentRoute.value.path, hash: '#besluiten-samenvatting' });
      await rond();
      await inSheet(w).trigger('click');
      await rond();
      expect(beslissen).toHaveBeenCalledWith(expect.objectContaining({ bevindingen: { pas_gezien: true } }));
      voorvertoning.mockReset().mockResolvedValue({ stil: [] });
    });

    it('neither asks nor sends it while the condition does not hold', async () => {
      voorvertoning.mockClear().mockResolvedValue(afgewezen);
      const scherm = langs('scherm');
      const w = toon(wacht, [scherm], [{ stuk: scherm }], router(), vormen);
      await rond();
      await knop(w)?.trigger('click');
      await rond();
      expect(vragen(w)).toEqual(['Bereikbaar']);
      // Whatever the sheet came to hold of it, the preview does not get it.
      zet(w, 'pas_gezien', true);
      zet(w, 'bereikbaar', true);
      await new Promise((x) => setTimeout(x, 350));
      await rond();
      expect(laatste()).toEqual({ bereikbaar: true });
      // A submission without the field counts as one that does not hold the value.
      const zonder = toon(wacht, [aanvraag], [{ stuk: aanvraag }], router(), vormen);
      await rond();
      await knop(zonder)?.trigger('click');
      await rond();
      expect(vragen(zonder)).toEqual(['Bereikbaar']);
      voorvertoning.mockReset().mockResolvedValue({ stil: [] });
    });

    it('asks it of a handler who prepares the decision as well', async () => {
      const behandelaar: Ik = {
        ...beslisser,
        niveau: 'behandelaar',
        cellen: [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: false }],
      };
      beslissen.mockClear();
      voorvertoning.mockClear().mockResolvedValue(afgewezen);
      const papier = langs('papier');
      const w = toon(wacht, [papier], [{ stuk: papier }], router(), vormen, behandelaar);
      await rond();
      await w.findAll('nldd-button').find((b) => b.attributes('text') === 'Besluit voorbereiden')!.trigger('click');
      await rond();
      expect(vragen(w)).toEqual(['Bereikbaar', 'Pas ingezien']);
      zet(w, 'pas_gezien', false);
      await new Promise((x) => setTimeout(x, 350));
      await rond();
      expect(laatste()).toEqual({ pas_gezien: false });
      expect(beslissen).not.toHaveBeenCalled();
      voorvertoning.mockReset().mockResolvedValue({ stil: [] });
    });

    it('asks it once when the preview asks for it too', async () => {
      const stil = { naam: 'pas_gezien', type: 'boolean', basis: 'wet#2', beleid: true };
      voorvertoning.mockClear().mockResolvedValue({ stil: [stil], geweigerd: 'missing' });
      const papier = langs('papier');
      const w = toon(wacht, [papier], [{ stuk: papier }], router(), vormen);
      await rond();
      await knop(w)?.trigger('click');
      await rond();
      expect(vragen(w)).toEqual(['Bereikbaar', 'Pas ingezien']);
      voorvertoning.mockReset().mockResolvedValue({ stil: [] });
    });
  });

  it('puts the standard motivation of the UI spec before what the decider adds, and requires an addition on a refusal', async () => {
    beslissen.mockClear();
    voorvertoning.mockClear().mockResolvedValue(afgewezen);
    const vormen = {
      indieningen: { 'wet#1': { soort: 'AANVRAAG', basis: 'wet#1', besluit: 'wet#1', cel: 'gemeente', velden: [] } },
      besluiten: {
        'wet#1': {
          soort: 'BESCHIKKING',
          basis: 'wet#1',
          cel: 'gemeente',
          ambtshalve: false,
          bevindingen: [{ naam: 'motivering', type: 'string', mag_leeg: true, basis: 'wet#1' }],
          uitvoer: [],
        },
      },
      eigen: { cel: 'gemeente', handelingen: [] },
      andere_cellen: [],
      motivering: { field: 'motivering', templates: { afwijzen: 'De aanvraag voldoet niet aan artikel 1.' }, required_on: ['afwijzen'] },
    } as unknown as Vormen;
    const r = router();
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], r, vormen);
    await rond();
    await knop(w)?.trigger('click');
    await rond();
    // The standard text follows the outcome; it asks no second preview, which would give that outcome again.
    await new Promise((x) => setTimeout(x, 350));
    await rond();
    expect(voorvertoning).toHaveBeenCalledOnce();
    // A text the decider types: the shared input, named and explained for what it now holds.
    const veld = w.findComponent({ name: 'VeldInvoer' });
    expect(veld.props('label')).toBe('Aanvullende motivering');
    expect(veld.props('help')).toContain('De aanvraag voldoet niet aan artikel 1.');
    expect(veld.props('verplicht')).toBe(true);
    // Without an addition the decider does not go on.
    const verder = () => w.findAll('nldd-sheet nldd-button').find((b) => b.attributes('text') === 'Verder naar samenvatting')!;
    await verder().trigger('click');
    await rond();
    expect(r.currentRoute.value.hash).toBe('#besluiten');
    expect(w.findAll('nldd-sheet nldd-banner').map((b) => b.attributes('text'))).toContain('Vul de motivering aan');
    // Filling the motivation asks the preview once more, since whether it is
    // given may count; typing on in it does not.
    const typ = (tekst: string) => w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', 'motivering', tekst);
    typ('De rekening');
    await new Promise((x) => setTimeout(x, 350));
    await rond();
    expect(voorvertoning).toHaveBeenCalledTimes(2);
    typ('De rekening staat op een andere naam.');
    await new Promise((x) => setTimeout(x, 350));
    await rond();
    expect(voorvertoning).toHaveBeenCalledTimes(2);
    await verder().trigger('click');
    await rond();
    expect(r.currentRoute.value.hash).toBe('#besluiten-samenvatting');
    await inSheet(w).trigger('click');
    await rond();
    expect(beslissen).toHaveBeenCalledWith(
      expect.objectContaining({ bevindingen: { motivering: 'De aanvraag voldoet niet aan artikel 1.\n\nDe rekening staat op een andere naam.' } }),
    );
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('keeps the sheet open with the reason when deciding fails', async () => {
    voorvertoning.mockResolvedValueOnce(afgewezen);
    beslissen.mockRejectedValueOnce(new Error('De kroniek is intussen veranderd'));
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }]);
    await rond();
    await knop(w)?.trigger('click');
    await rond();
    await inSheet(w).trigger('click');
    await rond();
    expect(w.find('nldd-sheet').attributes('open')).toBeDefined();
    const fout = w.findAll('nldd-sheet nldd-banner').find((d) => d.attributes('text') === 'Dat lukt niet');
    expect(fout?.attributes('variant')).toBe('critical');
    expect(fout?.attributes('supporting-text')).toContain('De kroniek is intussen veranderd');
  });

  it('does not ask while the preview is being updated, and says so until it is', async () => {
    voorvertoning.mockResolvedValue(afgewezen);
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }]);
    await rond();
    await knop(w)?.trigger('click');
    await rond();
    // The chronicle changes: the preview runs again after a moment.
    const advies = { ...gram('a', 'EXECUTOGRAM', 'beleid#5'), fact: 'advies_ontvangen' };
    await w.setProps({ kronieken: [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', kop: 2, grammen: [aanvraag, advies], stand: wacht }] });
    beslissen.mockClear();
    await inSheet(w).trigger('click');
    expect(beslissen).not.toHaveBeenCalled();
    const nogNiet = () => w.findAll('nldd-sheet nldd-banner').find((d) => d.attributes('text') === 'Nog niet');
    expect(nogNiet()?.attributes('supporting-text')).toContain('wordt nog bijgewerkt');
    await new Promise((r) => setTimeout(r, 350));
    await rond();
    expect(nogNiet()).toBeUndefined();
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('asks the preview without why, and why only when the decider asks for it', async () => {
    const kaal = { stil: [], voorlopig: { besluit: { ...gram('p', 'BESCHIKKING', 'awb#7:11', 'c'), outputs: { verleend: true } } } };
    voorvertoning.mockReset().mockResolvedValueOnce(kaal);
    const w = toon(wacht, [bezwaar], [{ stuk: bezwaar }]);
    await rond();
    expect(voorvertoning).toHaveBeenLastCalledWith(expect.objectContaining({ op: 'c' }), expect.objectContaining({ waarom: false }));
    expect(w.find('nldd-link a[href="#volledige-keten"]').exists()).toBe(false);
    voorvertoning.mockResolvedValueOnce({ ...kaal, voorlopig: { ...kaal.voorlopig, waarom: { ingevuld: [], antwoorden: [], bevindingen: [], keten } } });
    await w.find('nldd-link a[href="#waarop-het-besluit-rust"]').trigger('click');
    await rond();
    expect(voorvertoning).toHaveBeenLastCalledWith(expect.objectContaining({ op: 'c' }), expect.objectContaining({ waarom: true }));
    expect(w.find('nldd-link a[href="#volledige-keten"]').exists()).toBe(true);
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('breaks off a preview once a newer one replaces it', async () => {
    let eerste: AbortSignal | undefined;
    voorvertoning.mockReset().mockImplementationOnce(async (_b, o) => {
      eerste = o?.signaal;
      return new Promise<Voorvertoning>(() => {});
    });
    voorvertoning.mockResolvedValue(afgewezen);
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }]);
    await rond();
    expect(eerste?.aborted).toBe(false);
    const advies = { ...gram('a', 'EXECUTOGRAM', 'beleid#5'), fact: 'advies_ontvangen' };
    await w.setProps({ kronieken: [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', kop: 2, grammen: [aanvraag, advies], stand: wacht }] });
    await new Promise((r) => setTimeout(r, 10));
    await rond();
    expect(eerste?.aborted).toBe(true);
    expect(w.findAll('nldd-banner').some((b) => b.attributes('text') === 'De voorvertoning lukt niet')).toBe(false);
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('offers no decision when the preview failed, and says so in a banner', async () => {
    voorvertoning.mockResolvedValueOnce(afgewezen).mockRejectedValueOnce(new Error('Geen verbinding'));
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }]);
    await rond();
    await knop(w)?.trigger('click');
    await rond();
    expect(inSheet(w).attributes('text')).toBe('Wijs aanvraag af');
    const advies = { ...gram('a', 'EXECUTOGRAM', 'beleid#5'), fact: 'advies_ontvangen' };
    await w.setProps({ kronieken: [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', kop: 2, grammen: [aanvraag, advies], stand: wacht }] });
    await new Promise((r) => setTimeout(r, 350));
    await rond();
    // Without a preview there is no outcome to name, so no button that would take it.
    expect(inSheet(w).exists()).toBe(false);
    const banner = w.findAll('nldd-sheet nldd-banner').find((b) => b.attributes('text') === 'De voorvertoning lukt niet');
    expect([banner?.attributes('variant'), banner?.attributes('supporting-text')]).toEqual(['critical', 'Geen verbinding']);
    expect(w.findAll('nldd-sheet nldd-inline-dialog')).toHaveLength(0);
  });

  it('offers no decision while none can be computed yet', async () => {
    voorvertoning.mockClear().mockResolvedValueOnce({ stil: [], geweigerd: 'missing' });
    const w = toon(wacht, [bezwaar], [{ stuk: bezwaar }]);
    await rond();
    expect(inSheet(w).exists()).toBe(false);
    expect(w.findAll('nldd-sheet nldd-text').map((t) => t.text()).filter((t) => t.startsWith('Als u verdergaat'))).toEqual([]);
    const banner = w.findAll('nldd-sheet nldd-banner').find((b) => b.attributes('text') === 'Er is nog geen besluit te berekenen');
    expect(banner?.attributes('variant')).toBe('warning');
  });

  it('says what the system would then record itself, such as ordering the card', async () => {
    voorvertoning.mockClear().mockResolvedValueOnce({
      stil: [],
      voorlopig: {
        besluit: { ...gram('p', 'BESCHIKKING', 'awb#7:11', 'c'), outputs: { verleend: true } },
        waarom: { ingevuld: [], antwoorden: [], bevindingen: [] },
      },
      automatisch: [{ feit: 'beleid#7#kaart_besteld_bij_drukker', artikel: 'beleid#7', verwijst_naar: null }],
    });
    const w = toon(wacht, [bezwaar], [{ stuk: bezwaar }]);
    await rond();
    expect(w.findAll('nldd-title').map((t) => t.attributes('text'))).toContain('Daarna doet het systeem zelf');
    // Under the page's title (h2), the preview, what it rests on and what
    // follows it are each h3.
    const niveaus = Object.fromEntries(w.findAll('nldd-sheet nldd-title').map((t) => [t.attributes('text'), t.attributes('heading-level')]));
    expect(niveaus).toMatchObject({
      'Voorvertoning van het besluit': '3',
      'Waarop het besluit rust': '3',
      'Daarna doet het systeem zelf': '3',
    });
    const rij = w.find('nldd-list[accessible-label="Wat het systeem daarna zelf vastlegt"] nldd-text-cell');
    expect(rij.attributes('text')).toBe('Kaart besteld bij drukker');
    expect(rij.attributes('supporting-text')).toBe(`Volgens ${artikelNaam('beleid#7')}`);
    // A refusal says what is missing; what would follow a decision does not show.
    voorvertoning.mockClear().mockResolvedValueOnce({
      stil: [],
      geweigerd: 'missing',
      automatisch: [{ feit: 'beleid#7#kaart_besteld_bij_drukker', artikel: 'beleid#7', verwijst_naar: null }],
    });
    const geweigerd = toon(wacht, [bezwaar], [{ stuk: bezwaar }]);
    await rond();
    expect(geweigerd.findAll('nldd-title').map((t) => t.attributes('text'))).not.toContain('Daarna doet het systeem zelf');
    // Nothing to tell: no heading.
    voorvertoning.mockClear().mockResolvedValueOnce({ stil: [], voorlopig: { besluit: { ...gram('p', 'BESCHIKKING', 'awb#7:11', 'c'), outputs: {} } } });
    const leeg = toon(wacht, [bezwaar], [{ stuk: bezwaar }]);
    await rond();
    expect(leeg.findAll('nldd-title').map((t) => t.attributes('text'))).not.toContain('Daarna doet het systeem zelf');
  });

  it('says what is missing instead of an outcome when no decision can be computed yet', async () => {
    // As kern::voorvertoning gives it: a policy leaves the finding to the authority, structured beside the message.
    voorvertoning.mockClear().mockResolvedValueOnce({
      stil: [],
      geweigerd:
        "the policy leaves 'langdurige_loopbeperking_volgens_college' to the authority for this case: Required open term " +
        "'langdurige_loopbeperking_volgens_college' on regeling#3 is decided per case by the authority, but no judgement was given",
      weigering: { soort: 'beleid_laat_over', veld: 'langdurige_loopbeperking_volgens_college', artikel: 'regeling#3', bericht: 'missing' },
    });
    const w = toon(wacht, [bezwaar], [{ stuk: bezwaar }]);
    await rond();
    const dialoog = w.findAll('nldd-banner').find((d) => d.attributes('text') === 'Er is nog geen besluit te berekenen');
    expect(dialoog?.attributes('supporting-text')?.toLowerCase()).toContain('"langdurige loopbeperking volgens college"');
    expect(dialoog?.attributes('supporting-text')).toContain('Geef die bevinding.');
    expect(w.findAll('nldd-title').map((t) => t.attributes('text'))).not.toContain('Voorvertoning van het besluit');
  });

  it('asks the findings first, and shows the decision and its button on the summary after them', async () => {
    const vraag = { naam: 'loopbeperking', type: 'boolean', basis: 'wet#1', beleid: true };
    voorvertoning.mockClear().mockResolvedValue({ ...afgewezen, stil: [vraag] });
    const r = router();
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], r);
    await rond();
    await knop(w)?.trigger('click');
    await rond();
    const balk = () => w.find('nldd-sheet nldd-top-title-bar');
    const knoppen = () => w.findAll('nldd-sheet nldd-button').map((b) => b.attributes('text'));
    // The findings, without the decision: the page leads on to the summary.
    expect(w.find('nldd-sheet nldd-title#bevindingen-titel').attributes('text')).toBe('Besluiten');
    expect(w.findAll('nldd-sheet nldd-title').map((t) => t.attributes('text'))).not.toContain('Voorvertoning van het besluit');
    expect(knoppen()).toEqual(['Verder naar samenvatting']);
    // Above it, what these findings come to.
    expect(w.findAll('nldd-sheet nldd-text').map((t) => t.text())).toContain('Op basis van deze bevindingen wordt de aanvraag afgewezen.');
    await w.findAll('nldd-sheet nldd-button').find((b) => b.attributes('text') === 'Verder naar samenvatting')!.trigger('click');
    await rond();
    expect(r.currentRoute.value.hash).toBe('#besluiten-samenvatting');
    expect(w.find('nldd-sheet nldd-title#samenvatting-titel').attributes('text')).toBe('Samenvatting');
    expect(w.findAll('nldd-sheet nldd-title').map((t) => t.attributes('text'))).toContain('Voorvertoning van het besluit');
    expect(knoppen()).toEqual(['Wijs aanvraag af']);
    // The bar leads back to the findings.
    expect([balk().attributes('back-text'), balk().attributes('back-href')]).toEqual(['Besluiten', '#besluiten']);
    // The findings page has no heading of its own for them: the page is about nothing else.
    await r.push({ path: r.currentRoute.value.path, hash: '#besluiten' });
    await rond();
    expect(w.findAll('nldd-sheet[accessible-label="Besluiten"] nldd-title').map((t) => t.attributes('text'))).toEqual(['Besluiten']);
    // While no decision can be computed, the findings page says what is missing and leads nowhere.
    voorvertoning.mockResolvedValue({ stil: [vraag], geweigerd: 'missing' });
    await r.push({ path: r.currentRoute.value.path, hash: '#besluiten' });
    await w.setProps({ kronieken: [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', kop: 2, grammen: [aanvraag, { ...gram('a', 'EXECUTOGRAM', 'beleid#5'), fact: 'advies_ontvangen' }], stand: wacht }] });
    await new Promise((x) => setTimeout(x, 350));
    await rond();
    expect(w.findAll('nldd-sheet nldd-banner').map((b) => b.attributes('text'))).toContain('Er is nog geen besluit te berekenen');
    expect(knoppen()).toEqual([]);
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('lists on a page of its own which article leaves each finding to the executor, not under each question', async () => {
    voorvertoning.mockClear().mockResolvedValueOnce({
      stil: [
        { naam: 'eerder_verstrekt', type: 'boolean', basis: 'beleid#5', beleid: true },
        { naam: 'loopbeperking', type: 'boolean', basis: 'wet#1', beleid: true },
        { naam: 'rolstoel', type: 'boolean', basis: 'wet#1', beleid: true },
      ],
      // One already asked, one more of an article on the form, one of an article not on it yet.
      mogelijk: [
        { naam: 'loopbeperking', type: 'boolean', basis: 'wet#1', beleid: true },
        { naam: 'hulp', type: 'boolean', basis: 'wet#1', beleid: true },
        { naam: 'blind', type: 'boolean', basis: 'beleid#9', beleid: true },
      ],
      geweigerd: 'missing',
    });
    const r = router();
    const w = toon(wacht, [bezwaar], [{ stuk: bezwaar }], r);
    await rond();
    expect(w.findAll('nldd-sheet nldd-form-field').map((f) => f.attributes('supporting-label') ?? '')).toEqual(['', '', '']);
    const link = w.find('nldd-sheet nldd-text nldd-link');
    expect([link.attributes('href'), link.attributes('text')]).toEqual(['#besluiten-herkomst', 'punten die de wet aan gemeente Voorbeeld overlaat']);
    await r.push({ path: r.currentRoute.value.path, hash: '#besluiten-herkomst' });
    await rond();
    expect(w.find('nldd-sheet nldd-title#herkomst-titel').attributes('text')).toBe('Waar deze punten vandaan komen');
    const balk = w.find('nldd-sheet nldd-top-title-bar');
    expect([balk.attributes('back-text'), balk.attributes('back-href')]).toEqual(['Besluiten', '#besluiten']);
    // A title per article, with the findings it leaves under it.
    const pagina = w.find('nldd-sheet nldd-title#herkomst-titel').element.parentElement!;
    const koppen = [...pagina.querySelectorAll('nldd-title[heading-level="3"]')].map((t) => t.getAttribute('text'));
    expect(koppen).toEqual([artikelNaam('beleid#5'), artikelNaam('wet#1'), artikelNaam('beleid#9')]);
    const lijsten = [...pagina.querySelectorAll('nldd-rich-text')].map((l) => [...l.querySelectorAll('li')].map((li) => li.textContent));
    expect(lijsten).toEqual([['Eerder verstrekt'], ['Loopbeperking', 'Rolstoel'], ['Hulp'], ['Blind']]);
    // What may still be asked stands apart, after what is asked.
    const apart = [...pagina.querySelectorAll('nldd-text')].filter((t) => t.textContent?.startsWith('Kan nog gevraagd worden'));
    expect(apart).toHaveLength(2);
  });

  it('adds a finding the preview asks for later under the others, whatever the UI spec order', async () => {
    const eerst = { naam: 'eerst', type: 'boolean', basis: 'wet#1', beleid: true };
    const later = { naam: 'later', type: 'boolean', basis: 'wet#1', beleid: true };
    voorvertoning.mockClear().mockResolvedValue({ stil: [eerst], geweigerd: 'missing' });
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }]);
    // The UI spec puts the later finding first.
    await w.setProps({ vormen: { teksten: {}, volgorde: ['later', 'eerst'], indieningen: {}, besluiten: {} } as never });
    await rond();
    voorvertoning.mockResolvedValue({ stil: [later], geweigerd: 'missing' });
    await w.setProps({ kronieken: [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', kop: 2, grammen: [aanvraag, { ...gram('a', 'EXECUTOGRAM', 'beleid#5'), fact: 'advies_ontvangen' }], stand: wacht }] });
    await new Promise((x) => setTimeout(x, 350));
    await rond();
    const vragen = w.findAll('nldd-sheet nldd-form-field').map((f) => f.attributes('label'));
    expect(vragen).toEqual(['Eerst', 'Later']);
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('marks the finding the decision still needs once the decider tries to go on without it', async () => {
    const vraag = { naam: 'loopbeperking', type: 'boolean', basis: 'wet#1', beleid: true };
    voorvertoning.mockClear().mockResolvedValue({
      stil: [vraag],
      geweigerd: "the policy leaves 'loopbeperking' to the authority for this case: no judgement was given",
      weigering: { soort: 'beleid_laat_over', veld: 'loopbeperking', artikel: 'wet#1', bericht: 'missing' },
    });
    const r = router();
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], r);
    await rond();
    await knop(w)?.trigger('click');
    await rond();
    // No banner over the whole form, but the button to go on.
    expect(w.findAll('nldd-sheet nldd-banner').map((b) => b.attributes('text'))).not.toContain('Er is nog geen besluit te berekenen');
    const groep = () => w.find('nldd-sheet nldd-radio-button-group');
    expect(groep().attributes('invalid')).toBeUndefined();
    await w.findAll('nldd-sheet nldd-button').find((b) => b.attributes('text') === 'Verder naar samenvatting')!.trigger('click');
    await rond();
    // It stays on the findings, and the question says what it lacks.
    expect(r.currentRoute.value.hash).toBe('#besluiten');
    expect(groep().attributes('invalid')).toBeDefined();
    const item = w.find('nldd-sheet nldd-validation-item');
    expect(groep().attributes('unmet')).toBe(item.attributes('id'));
    expect(item.text()).toBe('Een oordeel: het besluit kan niet zonder deze bevinding.');
    voorvertoning.mockReset().mockResolvedValue({ stil: [] });
  });

  it('asks again when the chronicle changes, such as when an advice comes in', async () => {
    voorvertoning.mockClear();
    const w = toon(wacht, [bezwaar], [{ stuk: bezwaar }]);
    await rond();
    expect(voorvertoning).toHaveBeenCalledTimes(1);
    const advies = { ...gram('a', 'EXECUTOGRAM', 'beleid#5', undefined), fact: 'advies_ontvangen' };
    const kroniek: Kroniek = { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', kop: 2, grammen: [bezwaar, advies], stand: wacht };
    await w.setProps({ kronieken: [kroniek] });
    await new Promise((r) => setTimeout(r, 350));
    await rond();
    expect(voorvertoning).toHaveBeenCalledTimes(2);
  });
});

describe('the decision on one screen (decision_flow: direct)', () => {
  const wacht: Stand = { rollen, herroepen: {}, antwoorden: { c: { soort: 'open' } } };
  const aanvraag = gram('c', 'AANVRAAG', 'wet#1');
  const toegewezen = (waarom?: unknown) =>
    ({
      stil: [],
      voorlopig: { besluit: { ...gram('p', 'BESCHIKKING', 'wet#1', 'c'), outputs: { verleend: true, bedrag: 250 } }, ...(waarom ? { waarom } : {}) },
    }) as Voorvertoning;
  const afgewezen = { stil: [], voorlopig: { besluit: { ...gram('p', 'BESCHIKKING', 'wet#1', 'c'), outputs: { verleend: false } } } };
  /** The forms of a case that decides on one screen, with `bevindingen` asked of the authority and `meer` beside it. */
  const vormen = (bevindingen: unknown[] = [], meer: Record<string, unknown> = {}) =>
    ({
      indieningen: { 'wet#1': { soort: 'AANVRAAG', basis: 'wet#1', besluit: 'wet#1', cel: 'gemeente', velden: [] } },
      besluiten: { 'wet#1': { soort: 'BESCHIKKING', basis: 'wet#1', cel: 'gemeente', ambtshalve: false, bevindingen, uitvoer: [], systeem: { besluitdatum: { soort: 'datum', waarde: '2026-12-01' } } } },
      eigen: { cel: 'gemeente', handelingen: [] },
      andere_cellen: [],
      besluit_direct: true,
      ...meer,
    }) as unknown as Vormen;
  const behandelaar: Ik = {
    ...beslisser,
    niveau: 'behandelaar',
    cellen: [{ cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', lezen: true, behandelen: true, beslissen: false }],
  };
  type W = ReturnType<typeof toon>;
  const scherm = (w: W) => w.find('[data-besluit-direct]');
  const knoppen = (w: W) => scherm(w).findAll('[data-deel="knop"] nldd-button');
  async function open(w: W, tekst = 'Besluiten') {
    await w.findAll('nldd-button').find((b) => b.attributes('text') === tekst)!.trigger('click');
    await rond();
  }
  afterEach(() => voorvertoning.mockReset().mockResolvedValue({ stil: [] }));

  it('shows outcome, findings, what the system fills and one button, top to bottom, and decides in one click', async () => {
    beslissen.mockClear();
    voorvertoning.mockClear().mockResolvedValue(toegewezen());
    const r = router();
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], r, vormen([], { bevestiging: { title: 'Zeker?', text: 'Dit besluit kent {bedrag} euro toe en is niet terug te draaien.' } }));
    await rond();
    await open(w);
    expect(r.currentRoute.value.hash).toBe('#besluiten');
    // One screen: its parts in order, and none of the pages.
    expect(scherm(w).findAll('[data-deel]').map((d) => d.attributes('data-deel'))).toEqual(['uitkomst', 'systeem', 'knop']);
    expect(w.findAll('nldd-sheet nldd-button').map((b) => b.attributes('text'))).not.toContain('Verder naar samenvatting');
    // The outcome on top: granted, with what the decision gives.
    const uitkomst = scherm(w).find('[data-deel="uitkomst"]');
    expect(uitkomst.find('nldd-title nldd-tag').attributes('text')).toBe('Toegewezen');
    expect(uitkomst.html()).toContain('250');
    // What the system fills is there, folded shut.
    const systeem = scherm(w).find('details[data-systeem]');
    expect(systeem.attributes('open')).toBeUndefined();
    expect(systeem.find('nldd-list[accessible-label="Vult het systeem in"]').exists()).toBe(true);
    // The words of `confirm` are a line above the button; no dialog exists, and none opens.
    expect(scherm(w).find('[data-bevestigregel]').text()).toBe('Dit besluit kent 250 euro toe en is niet terug te draaien.');
    expect(w.find('nldd-modal-dialog').exists()).toBe(false);
    expect(knoppen(w).map((b) => b.attributes('text'))).toEqual(['Neem besluit']);
    expect(knoppen(w)[0]!.attributes('disabled')).toBeUndefined();
    // One click records the decision and closes the screen.
    await knoppen(w)[0]!.trigger('click');
    await rond();
    expect(beslissen).toHaveBeenCalledTimes(1);
    expect(beslissen).toHaveBeenCalledWith({ op: 'c', na: undefined, bevindingen: {} });
    expect(r.currentRoute.value.hash).toBe('');
    expect(w.emitted('besloten')).toHaveLength(1);
  });

  it('folds why and the points the law leaves open in place, without a second sheet', async () => {
    const vraag = { naam: 'loopbeperking', type: 'boolean', basis: 'wet#1' };
    voorvertoning.mockClear().mockResolvedValue(toegewezen());
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], router(), vormen([vraag]));
    await rond();
    await open(w);
    // Which article leaves each finding to the executor: a section of this screen.
    const herkomst = scherm(w).find('details[data-herkomst]');
    expect(herkomst.find('summary').text()).toBe('Punten die de wet aan gemeente Voorbeeld overlaat');
    expect(herkomst.find('li').text()).toBe('Loopbeperking');
    expect(scherm(w).find('nldd-link[href="#besluiten-herkomst"]').exists()).toBe(false);
    // Why: opening it computes it, and it shows in place.
    const waarom = () => scherm(w).find('details[data-waarom]');
    expect(waarom().find('summary').text()).toBe('Waarom');
    voorvertoning.mockClear().mockResolvedValue(toegewezen({ ingevuld: [], antwoorden: [], bevindingen: [], keten: [{ soort: 'artikel', wet: 'wet', artikel: '1', stappen: [{ soort: 'uitkomst', naam: 'verleend', waarde: true, ontbreekt: [], stappen: [] }] }] }));
    (waarom().element as HTMLDetailsElement).open = true;
    await waarom().trigger('toggle');
    await rond();
    expect(voorvertoning).toHaveBeenCalledWith(expect.anything(), expect.objectContaining({ waarom: true }));
    expect(waarom().find('details[data-keten] nldd-list[type="tree"]').exists()).toBe(true);
    // Only the sheet of the screen itself: none for why, none for the chain.
    const lagen = w.findAll('nldd-sheet').map((x) => x.attributes('accessible-label'));
    expect(lagen).not.toContain('Onderbouwing');
    expect(lagen).not.toContain('Volledige keten');
  });

  it('says at the field what is missing, and on the button, which works once it is given', async () => {
    const vraag = { naam: 'loopbeperking', type: 'boolean', basis: 'wet#1', beleid: true };
    beslissen.mockClear();
    voorvertoning.mockClear().mockResolvedValue({
      stil: [],
      geweigerd: 'missing',
      weigering: { soort: 'beleid_laat_over', veld: 'loopbeperking', artikel: 'wet#1', bericht: 'missing' },
    });
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], router(), vormen([vraag]));
    await rond();
    await open(w);
    // The finding stands between the outcome and the button, with what it lacks, without a try first.
    expect(scherm(w).findAll('[data-deel]').map((d) => d.attributes('data-deel'))).toEqual(['uitkomst', 'bevindingen', 'systeem', 'knop']);
    expect(scherm(w).find('[data-deel="bevindingen"] nldd-title').attributes('text')).toBe('Nog te beantwoorden');
    expect(scherm(w).find('nldd-radio-button-group').attributes('invalid')).toBeDefined();
    expect(scherm(w).find('nldd-validation-item').text()).toBe('Een oordeel: het besluit kan niet zonder deze bevinding.');
    expect(scherm(w).findAll('nldd-banner').map((b) => b.attributes('text'))).not.toContain('Er is nog geen besluit te berekenen');
    // The button names what is missing, and does nothing.
    expect(knoppen(w)[0]!.attributes('text')).toBe('Nog nodig: loopbeperking');
    expect(knoppen(w)[0]!.attributes('disabled')).toBeDefined();
    await knoppen(w)[0]!.trigger('click');
    await rond();
    expect(beslissen).not.toHaveBeenCalled();
    // Answered: the outcome follows, and the button works.
    voorvertoning.mockResolvedValue(toegewezen());
    w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', 'loopbeperking', true);
    await new Promise((x) => setTimeout(x, 350));
    await rond();
    expect(scherm(w).find('nldd-radio-button-group').attributes('invalid')).toBeUndefined();
    expect(knoppen(w)[0]!.attributes('text')).toBe('Neem besluit');
    expect(knoppen(w)[0]!.attributes('disabled')).toBeUndefined();
    await knoppen(w)[0]!.trigger('click');
    await rond();
    expect(beslissen).toHaveBeenCalledWith({ op: 'c', na: undefined, bevindingen: { loopbeperking: true } });
  });

  it('holds a refusal to the motivation the UI spec requires, at its field and on the button', async () => {
    beslissen.mockClear();
    voorvertoning.mockClear().mockResolvedValue(afgewezen);
    const w = toon(
      wacht,
      [aanvraag],
      [{ stuk: aanvraag }],
      router(),
      vormen([{ naam: 'motivering', type: 'string', mag_leeg: true, basis: 'wet#1' }], {
        motivering: { field: 'motivering', templates: { afwijzen: 'De aanvraag voldoet niet aan artikel 1.' }, required_on: ['afwijzen'] },
      }),
    );
    await rond();
    await open(w);
    expect(scherm(w).find('[data-deel="uitkomst"] nldd-title nldd-tag').attributes('text')).toBe('Afgewezen');
    expect(scherm(w).find('nldd-validation-item').text()).toBe('Bij dit besluit is een motivering van u verplicht.');
    expect(knoppen(w)[0]!.attributes('text')).toMatch(/^Nog nodig: /);
    expect(knoppen(w)[0]!.attributes('disabled')).toBeDefined();
    w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', 'motivering', 'De aanvrager woont elders.');
    await new Promise((x) => setTimeout(x, 350));
    await rond();
    expect(knoppen(w)[0]!.attributes('text')).toBe('Neem besluit');
    expect(knoppen(w)[0]!.attributes('appearance')).toBe('destructive');
    await knoppen(w)[0]!.trigger('click');
    await rond();
    expect(beslissen).toHaveBeenCalledTimes(1);
  });

  it('gives a handler the same screen with one button that puts the submission before the decider', async () => {
    beslissen.mockClear();
    notitieSchrijven.mockClear();
    voorvertoning.mockClear().mockResolvedValue(toegewezen());
    const r = router();
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], r, vormen([], { beslislijst: {} }), behandelaar);
    await rond();
    await open(w, 'Besluit voorbereiden');
    expect(scherm(w).find('[data-deel="uitkomst"] nldd-title nldd-tag').attributes('text')).toBe('Toegewezen');
    expect(knoppen(w).map((b) => b.attributes('text'))).toEqual(['Leg voor']);
    await knoppen(w)[0]!.trigger('click');
    await rond();
    expect(notitieSchrijven).toHaveBeenCalledWith('c', '', 'voorgelegd');
    expect(beslissen).not.toHaveBeenCalled();
    expect(w.emitted('voorgelegd')).toHaveLength(1);
    expect(r.currentRoute.value.hash).toBe('');
    // Once it is before the decider, the screen says so and offers no second time.
    await open(w, 'Besluit voorbereiden');
    expect(knoppen(w)).toHaveLength(0);
    expect(scherm(w).findAll('nldd-inline-dialog').map((d) => d.attributes('text'))).toContain('Voorgelegd aan de beslisser');
    // Without a list Te beslissen there is nothing to put before anyone.
    const zonder = toon(wacht, [aanvraag], [{ stuk: aanvraag }], router(), vormen(), behandelaar);
    await rond();
    await open(zonder, 'Besluit voorbereiden');
    expect(knoppen(zonder)).toHaveLength(0);
    expect(scherm(zonder).findAll('nldd-inline-dialog').map((d) => d.attributes('text'))).toContain('Een beslisser van deze cel neemt het besluit');
  });

  it('keeps the pages and the dialog without the key', async () => {
    voorvertoning.mockClear().mockResolvedValue(toegewezen());
    const zonder = vormen([], { besluit_direct: false, bevestiging: {} });
    const w = toon(wacht, [aanvraag], [{ stuk: aanvraag }], router(), zonder);
    await rond();
    await open(w);
    expect(scherm(w).exists()).toBe(false);
    expect(w.find('nldd-modal-dialog').exists()).toBe(true);
  });
});

describe('the tables beside a submission', () => {
  const stand: Stand = { rollen, herroepen: {}, antwoorden: { c: { soort: 'open' } } };
  const overzicht = { naam: 'OVERZICHT', feit: 'regeling_x#4#telling_ontvangen', kolommen: [{ name: 'wijk' }] };
  const register = { naam: 'REGISTER', rol: 'gegevensbeheerder', feit: 'regeling_x#3#lid_ingeschreven', kolommen: [{ name: 'lid' }] };
  const rij = (waarden: Record<string, unknown>) => ({ waarden, herkomst: [] });
  const vormen = (tabellen: Vormen['tabellen'], beheertabellen: string[]) =>
    ({ indieningen: {}, besluiten: {}, eigen: { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', handelingen: [] }, andere_cellen: [], tabellen, beheertabellen }) as Vormen;

  it('never shows a table of the executor\'s data, which the panel Gegevens keeps, and asks for none when there is no other', async () => {
    // Also when a server sends it along: the pane leaves it out.
    tabellen.mockClear().mockResolvedValue({
      tabellen: [
        { tabel: overzicht, rijen: [rij({ wijk: 'Oost' })] },
        { tabel: register, rijen: [rij({ lid: 'L-1' })] },
      ],
      cel_namen: {},
    });
    const admin: Ik = { ...beslisser, niveau: 'admin' };
    const w = toon(stand, [bezwaar], [{ stuk: bezwaar }], router(), vormen([overzicht, register], ['REGISTER']), admin);
    await rond();
    expect(tabellen).toHaveBeenCalledTimes(1);
    expect(w.findAllComponents({ name: 'TabelUitKroniek' }).map((t) => t.props('tabel').naam)).toEqual(['OVERZICHT']);
    // Only kept tables in the UI spec: the pane does not ask at all.
    tabellen.mockClear();
    const zonder = toon(stand, [bezwaar], [{ stuk: bezwaar }], router(), vormen([register], ['REGISTER']), admin);
    await rond();
    expect(tabellen).not.toHaveBeenCalled();
    expect(zonder.findComponent({ name: 'TabelUitKroniek' }).exists()).toBe(false);
  });
});

describe('what was asked of another party', () => {
  const aanvraag = { ...gram('c', 'AANVRAAG', 'wet#1'), fields: { bsn: '999990000' } };
  const stand: Stand = { rollen: { c: 'indiening' }, herroepen: {}, antwoorden: {} };
  const verzoek = (id: string, fields: Record<string, unknown>): EigenVerzoek => ({
    verzoek: { ...gram(id, 'EXECUTOGRAM', 'beleid#9'), fact: 'onderzoek_gevraagd', fields },
    aan: 'ggd',
    aan_naam: 'GGD Voorbeeld',
    open: true,
    antwoord_ontvangen: null,
  });
  const lijst = (w: ReturnType<typeof toon>) => w.find('nldd-list[accessible-label="Gevraagd bij een eerdere aanvraag"]');

  it('leaves a request made for this submission to the timeline', async () => {
    verzoeken.mockResolvedValueOnce({ verzoeken: [verzoek('v', { aanvraag: 'c' })] });
    const w = toon(stand, [aanvraag]);
    await rond();
    expect(lijst(w).exists()).toBe(false);
    expect(w.findAll('nldd-text-cell').map((c) => c.attributes('text'))).not.toContain('Onderzoek gevraagd');
  });

  it('shows an open request made for an earlier submission of the same person, which the timeline lacks', async () => {
    verzoeken.mockResolvedValueOnce({ verzoeken: [verzoek('v', { aanvraag: 'eerder', bsn: '999990000' })] });
    const w = toon(stand, [aanvraag]);
    await rond();
    expect(lijst(w).find('nldd-text-cell').attributes('text')).toBe('Onderzoek gevraagd');
    expect(lijst(w).find('nldd-text-cell').attributes('supporting-text')).toBe('Aan GGD Voorbeeld, op 15 november 2026. Het antwoord is nog niet binnen.');
  });

  it('says under the title and its buttons whom the submission waits on and why', async () => {
    verzoeken.mockResolvedValueOnce({ verzoeken: [verzoek('v', { aanvraag: 'c' }), { ...verzoek('w', { aanvraag: 'c' }), open: false }] });
    const w = toon(stand, [aanvraag]);
    await rond();
    const banner = w.find('nldd-banner[icon="time"]');
    expect(banner.attributes('text')).toBe('Wacht op GGD Voorbeeld');
    expect(w.html().indexOf('icon="time"')).toBeGreaterThan(w.html().indexOf('id="indiening-titel"'));
    expect(w.html().indexOf('icon="time"')).toBeGreaterThan(w.html().indexOf('text="Besluiten"'));
    expect(banner.attributes('supporting-text')).toBe(`Onderzoek gevraagd op 15 november 2026, volgens ${artikelNaam('beleid#9')}.`);
  });

  it('says an open request of an earlier submission was asked there', async () => {
    verzoeken.mockResolvedValueOnce({ verzoeken: [verzoek('v', { aanvraag: 'eerder', bsn: '999990000' })] });
    const w = toon(stand, [aanvraag]);
    await rond();
    expect(w.find('nldd-banner[icon="time"]').attributes('supporting-text')).toBe(
      `Onderzoek gevraagd op 15 november 2026, bij een eerdere aanvraag, volgens ${artikelNaam('beleid#9')}.`,
    );
  });

  it('shows no waiting banner without an open request', async () => {
    verzoeken.mockResolvedValueOnce({ verzoeken: [{ ...verzoek('v', { aanvraag: 'c' }), open: false }] });
    const w = toon(stand, [aanvraag]);
    await rond();
    expect(w.find('nldd-banner[icon="time"]').exists()).toBe(false);
  });

  it('names the article the submission rests on under what was submitted, not under its title', async () => {
    const w = toon(stand, [aanvraag]);
    await rond();
    const titel = w.find('#indiening-titel');
    expect(titel.attributes('supporting-text')).not.toContain(artikelNaam('wet#1'));
    const rij = w.findAll('nldd-list-item').find((r) => r.find('nldd-text-cell').attributes('text') === 'Op grond van');
    expect(rij?.findAll('nldd-text-cell').at(-1)?.attributes('text')).toBe(artikelNaam('wet#1'));
  });
});

describe('the timeline under the pane', () => {
  const stand: Stand = { rollen, herroepen: {}, antwoorden: { c: { soort: 'besloten', besluit: 'd' } } };

  it('opens a record of the executor in a sheet over the pane, without leaving it', async () => {
    tijdlijn.mockResolvedValueOnce({ stuk: 'c', grammen: [bezwaar, opBezwaar], stand, door_het_systeem: {}, volgende: [] });
    const w = toon(stand, [bezwaar, opBezwaar]);
    await rond();
    const sheet = () => w.findAll('nldd-sheet').find((s) => s.find('nldd-top-title-bar[dismiss-text="Sluit"]').exists())!;
    expect(sheet().attributes('open')).toBeUndefined();
    const details = w.findAll('nldd-list[accessible-label="Tijdlijn van de aanvraag"] nldd-icon-button[text="Details"]');
    // The submission on screen has no button; its decision does.
    expect(details).toHaveLength(1);
    await details[0]!.trigger('click');
    await flushPromises();
    expect(sheet().attributes('open')).toBe('true');
    expect(sheet().find('nldd-top-title-bar').attributes('text')).toContain('15 november 2026');
    // The decision answers the submission on screen: the sheet does not lead to it again.
    expect(sheet().findAll('nldd-button').map((b) => b.attributes('text'))).not.toContain('Open in Aanvragen');
    sheet().trigger('close');
    await flushPromises();
    expect(sheet().attributes('open')).toBeUndefined();
  });

  it('opens the letter about the submission from its row in a bottom sheet, at an address of its own', async () => {
    tijdlijn.mockResolvedValueOnce({ stuk: 'c', grammen: [bezwaar, opBezwaar], stand, door_het_systeem: {}, volgende: [] });
    const r = router();
    const w = toon(stand, [bezwaar, opBezwaar], [], r);
    const ontvangst = { id: 'ontvangst', indiening: 'awb#7:11', volgt_uit: 'ontvangst_bevestigen', titel: 'Ontvangen', delen: [] };
    await w.setProps({ vormen: { teksten: {}, indieningen: {}, besluiten: {}, berichten: { templates: [ontvangst] } } as never });
    await rond();
    const rij = w.findAll('nldd-list[accessible-label="Tijdlijn van de aanvraag"] nldd-list-item')[0]!;
    await rij.find('nldd-icon-button[text="Bericht"]').trigger('click');
    await flushPromises();
    expect(r.currentRoute.value.hash).toBe('#bericht/c');
    const sheet = w.find('nldd-sheet[accessible-label="Bericht"]');
    expect([sheet.attributes('placement'), sheet.attributes('open')]).toEqual(['bottom', 'true']);
  });

  it('leads from a decision on another submission to that pane, and gives a record of another cell no button', async () => {
    const eerder = gram('b', 'AANVRAAG', 'wet#1');
    const opEerder = { ...gram('e', 'BESCHIKKING', 'wet#1', 'b'), outputs: { verleend: true } };
    const vanGgd = { ...gram('g', 'EXECUTOGRAM', 'beleid#9', 'c'), recording_actor: 'ggd' };
    const metEerder: Stand = { ...stand, rollen: { ...rollen, b: 'indiening', e: 'besluit', g: 'vastlegging' } };
    tijdlijn.mockResolvedValueOnce({ stuk: 'c', grammen: [eerder, opEerder, bezwaar, vanGgd], stand: metEerder, door_het_systeem: {}, volgende: [] });
    const r = router();
    const w = toon(metEerder, [eerder, opEerder, bezwaar], [], r);
    await rond();
    const rijen = w.findAll('nldd-list[accessible-label="Tijdlijn van de aanvraag"] nldd-list-item');
    expect(rijen.map((x) => x.find('nldd-icon-button[text="Details"]').exists())).toEqual([true, true, false, false]);
    await rijen[1]!.find('nldd-icon-button').trigger('click');
    await flushPromises();
    const sheet = w.findAll('nldd-sheet').find((x) => x.attributes('open') === 'true')!;
    await sheet.findAll('nldd-button').find((b) => b.attributes('text') === 'Open in Aanvragen')!.trigger('click');
    await flushPromises();
    expect(r.currentRoute.value.fullPath).toBe('/behandelen/gemeente/b');
  });

  it('keeps notes beside the submission only where the UI spec asks for them', async () => {
    const stand: Stand = { rollen, herroepen: {}, antwoorden: { c: { soort: 'open' } } };
    const vormen: Vormen = { indieningen: {}, besluiten: {}, eigen: { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', handelingen: [] }, andere_cellen: [] };
    const zonder = toon(stand, [bezwaar], [], router(), vormen);
    await rond();
    expect(zonder.findComponent({ name: 'Notities' }).exists()).toBe(false);
    const met = toon(stand, [bezwaar], [], router(), { ...vormen, notities: true });
    await rond();
    expect(met.findComponent({ name: 'Notities' }).props('over')).toBe('c');
  });

  it('says where a waiting submission stands with the decider only where the UI spec has a list Te beslissen', async () => {
    const stand: Stand = { rollen, herroepen: {}, antwoorden: { c: { soort: 'open' } } };
    const vormen: Vormen = { indieningen: {}, besluiten: {}, eigen: { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', handelingen: [] }, andere_cellen: [] };
    const wachtend = [{ stuk: bezwaar }];
    const zonder = toon(stand, [bezwaar], wachtend, router(), vormen);
    await rond();
    expect(zonder.findComponent({ name: 'Voorleggen' }).exists()).toBe(false);
    const met = toon(stand, [bezwaar], wachtend, router(), { ...vormen, beslislijst: { steekproef: 10 } });
    await rond();
    expect(met.findComponent({ name: 'Voorleggen' }).props()).toMatchObject({ over: 'c', beslist: true });
    // Once nothing waits, there is nothing to put before the decider.
    const besloten = toon(stand, [bezwaar], [], router(), { ...vormen, beslislijst: {} });
    await rond();
    expect(besloten.findComponent({ name: 'Voorleggen' }).exists()).toBe(false);
  });
});
