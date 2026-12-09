// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createApp, nextTick } from 'vue';

// The cell is not loaded here. A submitted application goes into a chronicle
// of this file (`kroniek`), which the page fetches again after the step.
// Nothing is prefilled, so the form asks no source.
const kroniek = [];
// What the cell adds to its forms after a step, such as what a record waits for.
let vormenErbij = {};
vi.mock('../api.js', () => ({
  api: {
    voorinvullen: async () => ({}),
    record: async (reference, fields, date) => {
      const g = { id: `0000aanvr${kroniek.length}`, kind: 'AANVRAAG', basis: reference, recorded_on: date, recording_actor: 'voorbeeld_autoriteit', fields };
      kroniek.push(g);
      return g;
    },
    watVolgt: async () => ({ laatste_dag: '2026-03-07' }),
    kroniek: async () => ({ grammen: [...kroniek], andere: [] }),
    vormen: async () => ({ indieningen: { 'voorbeeldwet#1': vormen(KEUZE).aanvraag }, besluiten: {}, ...vormenErbij }),
    bewaren: async () => ({}),
  },
}));

const { state } = await import('../state.js');
const { zetKeuze, zetSessie, wisSessie } = await import('../sessie.js');
const { default: AanvragerTab } = await import('./AanvragerTab.vue');

// FICTIEF: a case with a login step, as the test source tests/bron-inlogstap has one.
const INLOGGEN = {
  veld: 'kvk_nummer',
  sleutel: 'kvk_nummer',
  feit: 'wet_digitale_overheid#15#authenticatie_verricht',
  inlogstap: { cel: 'voorbeeld_erkende_dienst', cel_naam: 'Voorbeelddienst', wachtwoord: 'welkom' },
};
// FICTIEF: a case without a login step, where the applicant picks a record.
const KEUZE = {
  veld: 'kvk_nummer',
  sleutel: 'kvk_nummer',
  feit: 'wet_digitale_overheid#15#authenticatie_verricht',
  keuzes: [{ waarde: '99970011', cel: 'voorbeeld_erkende_dienst', vastgelegd_op: '2026-01-01', velden: {} }],
};
const casus = {
  id: 'voorbeeld',
  artikel: 'voorbeeldwet#1',
  titel: 'Voorbeeld',
  cel: 'voorbeeld_autoriteit',
  cel_naam: 'Voorbeeldautoriteit',
  besluit: 'voorbeeldwet#2',
  beslissing_op_bezwaar: 'algemene_wet_bestuursrecht#7:11',
  uitkomst: 'verleend',
  indieningen: [{ artikel: 'voorbeeldwet#1', besluit: 'voorbeeldwet#2', cel: 'voorbeeld_autoriteit', cel_naam: 'Voorbeeldautoriteit', soort: 'AANVRAAG' }],
  // A scenario of lines only has no guide, so every form starts from the
  // example values (scenarioInvoer.js): it is at an application step all along.
  scenarios: [{ naam: 'Alleen tekst', stappen: ['De aanvrager vraagt nog eens aan.'] }],
};
const vormen = (inloggen, systeem = undefined) => ({
  aanvraag: {
    velden: [
      { naam: 'kvk_nummer', type: 'string', basis: 'voorbeeldwet#2' },
      { naam: 'kenteken', type: 'string', basis: 'voorbeeldwet#2' },
      ...(systeem ? [{ naam: 'dagtekening', type: 'date', basis: 'algemene_wet_bestuursrecht#4:2' }] : []),
    ],
    inloggen,
    systeem,
  },
  bezwaar: { velden: [] },
});
const aanvraag = (id, kvk) => ({
  id,
  kind: 'AANVRAAG',
  basis: 'voorbeeldwet#1',
  recorded_on: '2026-01-05',
  fields: { kvk_nummer: kvk },
});
const besluit = (id, op) => ({
  id,
  kind: 'BESLUIT',
  basis: 'voorbeeldwet#2',
  refers_to: op,
  recorded_on: '2026-01-06',
  outputs: { verleend: true },
});

let app = null;
let el = null;
async function mount() {
  el = document.createElement('div');
  document.body.append(el);
  app = createApp(AanvragerTab);
  app.mount(el);
  for (let i = 0; i < 5; i++) await nextTick();
}
const knoppen = () => [...el.querySelectorAll('nldd-button')].map((b) => b.getAttribute('text'));

beforeEach(() => {
  Object.assign(state, {
    casus,
    datum: '2026-01-10',
    grammen: [],
    andere: [],
    rechter: [],
    vormen: vormen(INLOGGEN),
    scenario: null,
    fout: '',
  });
  kroniek.length = 0;
  vormenErbij = {};
  wisSessie(casus.id);
});

afterEach(() => {
  app?.unmount();
  document.body.innerHTML = '';
});

describe('the login block', () => {
  it('stands above the form and Mijn aanvragen, in a section of its own', async () => {
    await mount();
    const [eerste, tweede] = el.children;
    expect(eerste.tagName.toLowerCase()).toBe('nldd-simple-section');
    expect(eerste.querySelector('nldd-title').getAttribute('text')).toBe('Niet ingelogd');
    expect(eerste.querySelector('nldd-title').getAttribute('supporting-text')).toContain(
      'voor een nieuwe aanvraag en voor de aanvragen die je al indiende',
    );
    expect(tweede.tagName.toLowerCase()).toBe('nldd-one-half-one-half-section');
    expect(tweede.querySelector('nldd-button[text="Inloggen"]')).toBeNull();
  });

  it('is absent in a case without a login', async () => {
    state.vormen = vormen(undefined);
    await mount();
    expect(el.querySelector('nldd-simple-section')).toBeNull();
    expect(knoppen()).toContain('Aanvraag indienen');
  });
});

const BAKKER = { gebruikersnaam: 'bakker', claims: { kvk_nummer: '99970011' } };
const opFormulierplek = () => el.querySelector('nldd-one-half-one-half-section [slot="left"] nldd-inline-dialog');

describe('the form in a case with a login step', () => {
  it('waits for a login, with a notice in its place', async () => {
    await mount();
    expect(knoppen()).not.toContain('Aanvraag indienen');
    expect(knoppen()).not.toContain('Nieuwe aanvraag');
    expect(el.querySelector('nldd-one-half-one-half-section nldd-text-field')).toBeNull();
    expect(opFormulierplek().getAttribute('text')).toBe('Log eerst in om een aanvraag te doen');
    expect(opFormulierplek().getAttribute('supporting-text')).toContain('ingelogd bij Voorbeelddienst');
  });

  it('opens once someone is logged in', async () => {
    zetSessie(casus.id, BAKKER);
    await mount();
    expect(knoppen()).toContain('Aanvraag indienen');
    expect(opFormulierplek()).toBeNull();
  });

  it('opens when the session starts while the tab is open', async () => {
    await mount();
    zetSessie(casus.id, BAKKER);
    for (let i = 0; i < 3; i++) await nextTick();
    expect(knoppen()).toContain('Aanvraag indienen');
  });

  it('gives way to the notice again on logging out', async () => {
    zetSessie(casus.id, BAKKER);
    await mount();
    wisSessie(casus.id);
    for (let i = 0; i < 3; i++) await nextTick();
    expect(knoppen()).not.toContain('Aanvraag indienen');
    expect(opFormulierplek().getAttribute('text')).toBe('Log eerst in om een aanvraag te doen');
  });

  it('stays open in a case without a login step', async () => {
    state.vormen = vormen(KEUZE);
    await mount();
    expect(knoppen()).toContain('Aanvraag indienen');
    expect(opFormulierplek()).toBeNull();
  });
});

describe('a field the system fills', () => {
  it('shows its value, with nothing under it but the article it rests on', async () => {
    state.vormen = vormen(INLOGGEN, { dagtekening: { waarde: '2026-01-05' } });
    zetSessie(casus.id, BAKKER);
    await mount();
    const veld = el.querySelector('nldd-date-field');
    expect(veld.getAttribute('value')).toBe('2026-01-05');
    expect(veld.hasAttribute('readonly')).toBe(true);
    // The article stands in the line under every field (VeldInvoer); nothing says where the value came from.
    const onder = veld.closest('nldd-form-field').querySelector('nldd-form-field-help-text');
    expect(onder?.textContent.trim()).toBe('Volgens Awb artikel 4:2.');
  });
});

describe('the form for a new application', () => {
  it('is open while the applicant has no application in behandeling', async () => {
    zetSessie(casus.id, BAKKER);
    state.grammen = [aanvraag('a1', '99970011'), besluit('b1', 'a1'), aanvraag('a2', '11111111')];
    await mount();
    expect(knoppen()).toContain('Aanvraag indienen');
    expect(knoppen()).not.toContain('Nieuwe aanvraag');
  });

  it('stays closed behind a button while one of theirs is in behandeling', async () => {
    zetSessie(casus.id, BAKKER);
    state.grammen = [aanvraag('aaaa0001', '99970011')];
    await mount();
    expect(knoppen()).not.toContain('Aanvraag indienen');
    const melding = el.querySelector('nldd-inline-dialog');
    expect(melding.getAttribute('text')).toBe('Je aanvraag is in behandeling');
    expect(melding.getAttribute('supporting-text')).toContain('Aanvraag aaaa0001 wacht');

    el.querySelector('nldd-button[text="Nieuwe aanvraag"]').click();
    await nextTick();
    expect(knoppen()).toContain('Aanvraag indienen');
  });

  it('counts every application in behandeling in a case without a login', async () => {
    state.vormen = vormen(undefined);
    state.grammen = [aanvraag('a1', undefined)];
    await mount();
    expect(knoppen()).not.toContain('Aanvraag indienen');
    expect(knoppen()).toContain('Nieuwe aanvraag');
  });
});

describe('the choice under Ingelogd als, in a case without a login step', () => {
  const kies = async (waarde) => {
    const select = el.querySelector('nldd-simple-section select');
    select.value = waarde;
    select.dispatchEvent(new Event('change'));
    for (let i = 0; i < 3; i++) await nextTick();
  };
  const indienen = async () => {
    // The button submits the form it stands in (FormShell.vue).
    el.querySelector('nldd-button[text="Aanvraag indienen"]').closest('form').dispatchEvent(new Event('submit', { cancelable: true }));
    for (let i = 0; i < 10; i++) await nextTick();
    await new Promise((r) => setTimeout(r));
    await nextTick();
  };
  /** From the confirmation after a submission back to the form and Mijn aanvragen. */
  const naarAanvragen = async () => {
    el.querySelector('nldd-button[text="Naar mijn aanvragen"]').click();
    for (let i = 0; i < 3; i++) await nextTick();
  };

  it('stays after a submit, so the form closes on the application of whoever chose', async () => {
    state.vormen = vormen(KEUZE);
    await mount();
    await kies('99970011');
    await indienen();
    await naarAanvragen();
    expect(kroniek.map((a) => a.fields.kvk_nummer)).toEqual(['99970011']);
    expect(el.querySelector('nldd-simple-section select').value).toBe('99970011');
    expect(knoppen()).not.toContain('Aanvraag indienen');
    expect(knoppen()).toContain('Nieuwe aanvraag');
  });

  it('gives way to what the applicant types in the login field of the form', async () => {
    state.vormen = vormen(KEUZE);
    state.grammen = [aanvraag('a1', '99970011'), aanvraag('a2', '22222222')];
    zetKeuze(casus.id, '99970011');
    await mount();
    el.querySelector('nldd-button[text="Nieuwe aanvraag"]').click();
    for (let i = 0; i < 3; i++) await nextTick();
    // The other number has an application in behandeling too; typing it
    // keeps the form open, and the form holds what was typed.
    const veld = el.querySelector('nldd-one-half-one-half-section nldd-text-field');
    veld.value = '22222222';
    veld.dispatchEvent(new Event('input'));
    for (let i = 0; i < 3; i++) await nextTick();
    expect(knoppen()).toContain('Aanvraag indienen');
    expect(el.querySelector('nldd-simple-section select').value).toBe('');

    // Submitted, a number that is no choice does not become the login.
    await indienen();
    await naarAanvragen();
    expect(kroniek.map((a) => a.fields.kvk_nummer)).toEqual(['22222222']);
    expect(el.querySelector('nldd-simple-section select').value).toBe('99970011');
  });

  it('closes the form again when someone else logs in', async () => {
    state.vormen = vormen({ ...KEUZE, keuzes: [...KEUZE.keuzes, { ...KEUZE.keuzes[0], waarde: '22222222' }] });
    state.grammen = [aanvraag('a1', '99970011'), aanvraag('a2', '22222222')];
    zetKeuze(casus.id, '99970011');
    await mount();
    el.querySelector('nldd-button[text="Nieuwe aanvraag"]').click();
    for (let i = 0; i < 3; i++) await nextTick();
    expect(knoppen()).toContain('Aanvraag indienen');
    await kies('22222222');
    expect(knoppen()).not.toContain('Aanvraag indienen');
    expect(knoppen()).toContain('Nieuwe aanvraag');
  });

  it('stays when the tab opens again', async () => {
    state.vormen = vormen(KEUZE);
    await mount();
    await kies('99970011');
    app.unmount();
    document.body.innerHTML = '';
    state.grammen = [aanvraag('a1', '99970011')];
    await mount();
    expect(el.querySelector('nldd-simple-section select').value).toBe('99970011');
    expect(knoppen()).toContain('Nieuwe aanvraag');
  });
});

describe('a scenario at an application step', () => {
  it('opens the form without a login, for a submission on paper', async () => {
    state.scenario = 'Alleen tekst';
    await mount();
    expect(knoppen()).toContain('Aanvraag indienen');
    expect(opFormulierplek()).toBeNull();
  });

  it('opens the form, also while an application is in behandeling', async () => {
    state.vormen = vormen(undefined);
    state.grammen = [aanvraag('a1', undefined)];
    state.scenario = 'Alleen tekst';
    await mount();
    expect(knoppen()).toContain('Aanvraag indienen');
    expect(knoppen()).not.toContain('Nieuwe aanvraag');
  });
});

describe('the confirmation after a submission', () => {
  const indienen = async () => {
    // The button submits the form it stands in (FormShell.vue).
    el.querySelector('nldd-button[text="Aanvraag indienen"]').closest('form').dispatchEvent(new Event('submit', { cancelable: true }));
    for (let i = 0; i < 10; i++) await nextTick();
    await new Promise((r) => setTimeout(r));
    await nextTick();
  };
  const stappen = () =>
    [...el.querySelectorAll('nldd-list[accessible-label="Wat er nu gebeurt"] nldd-list-item')].map((r) => [
      r.querySelector('nldd-step-cell').getAttribute('status'),
      r.querySelector('nldd-text-cell').getAttribute('text'),
      r.querySelector('nldd-text-cell').getAttribute('supporting-text'),
    ]);

  it('takes the place of the form: what happened as the focused h1, the reference, what happens now and one way on', async () => {
    state.vormen = vormen(KEUZE);
    vormenErbij = { eigen: { waiting_for: [{ fact: 'beleid#5#advies_uitgebracht', record: '0000aanvr0', authority: 'de adviesdienst', cell: null }] } };
    await mount();
    await indienen();
    const kop = el.querySelector('h1');
    expect(kop.textContent).toBe('Voorbeeldautoriteit heeft je aanvraag ontvangen');
    expect(document.activeElement).toBe(kop);
    expect(el.querySelector('nldd-text').getAttribute('text')).toBe(
      'Je kenmerk is 00aanvr0. Je diende je aanvraag in op 10 januari 2026; dat is de dagtekening.',
    );
    expect(stappen()).toEqual([
      ['past', 'Aanvraag ontvangen', '10 januari 2026 · Voorbeeldautoriteit'],
      ['current', 'Advies uitgebracht', 'Aan zet: de adviesdienst'],
      ['future', 'Besluit op je aanvraag', 'Aan zet: Voorbeeldautoriteit'],
    ]);
    expect(knoppen()).toEqual(['Naar mijn aanvragen']);
    expect(document.title).toMatch(/^Aanvraag ontvangen\b/);
    expect(el.querySelector('nldd-one-half-one-half-section')).toBeNull();
  });

  it('names the last day to decide where the UI spec names the outcome that holds it', async () => {
    state.vormen = vormen(KEUZE);
    vormenErbij = { uiterste_datum: 'laatste_dag' };
    await mount();
    await indienen();
    expect(stappen().at(-1)).toEqual(['current', 'Besluit op je aanvraag', 'Aan zet: Voorbeeldautoriteit · Uiterlijk op 7 maart 2026']);
  });

  it('goes back to the form and Mijn aanvragen, with the page title as it was', async () => {
    state.vormen = vormen(KEUZE);
    const titel = document.title;
    await mount();
    await indienen();
    el.querySelector('nldd-button[text="Naar mijn aanvragen"]').click();
    for (let i = 0; i < 3; i++) await nextTick();
    expect(el.querySelector('h1')).toBeNull();
    expect(el.querySelector('nldd-one-half-one-half-section')).not.toBeNull();
    expect(document.title).toBe(titel);
  });
});
