// @vitest-environment happy-dom
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { createApp, h, nextTick } from 'vue';

// What the form submits; the cell is not loaded here.
const vastgelegd = [];
vi.mock('../api.js', () => ({
  api: {
    record: async (reference, fields, date, opties) => {
      vastgelegd.push({ reference, fields, date, opties });
      return { id: '0000feit0', kind: 'UITREIKING', basis: reference };
    },
    kroniek: async () => ({ grammen: [], andere: [] }),
    vormen: async () => ({}),
    bewaren: async () => ({}),
  },
}));

const { state } = await import('../state.js');
const { default: FeitVastleggen } = await import('./FeitVastleggen.vue');

// FICTIEF: a cell that grants a card and records its issue as an act of a kind.
const casus = {
  id: 'voorbeeld',
  cel: 'voorbeeld_autoriteit',
  cel_naam: 'Voorbeeldautoriteit',
  besluit: 'voorbeeldwet#2',
  beslissing_op_bezwaar: 'algemene_wet_bestuursrecht#7:11',
  andere_cellen: [],
  scenarios: [],
};
const aanvraag = { id: '019a0000-0000-7000-8000-00000000aaaa', kind: 'AANVRAAG', basis: 'voorbeeldwet#1', recorded_on: '2026-01-05', fields: {} };
const besluit = {
  id: '019a0000-0000-7000-8000-00000000bbbb',
  kind: 'BESCHIKKING',
  basis: 'voorbeeldwet#2',
  refers_to: aanvraag.id,
  recorded_on: '2026-01-06',
  fields: {},
};
const uitreiking = { feit: 'voorbeeldwet#3#UITREIKING', velden: [] };

let app = null;
let el = null;
async function mount(handelingen) {
  el = document.createElement('div');
  document.body.append(el);
  app = createApp({ render: () => h(FeitVastleggen, { cel: casus.cel, handelingen }) });
  app.mount(el);
  for (let i = 0; i < 3; i++) await nextTick();
}
const keuze = () => el.querySelector('nldd-form-field[label="Bij besluit"] select');
async function verstuur() {
  el.querySelector('form').dispatchEvent(new Event('submit', { cancelable: true }));
  for (let i = 0; i < 5; i++) await nextTick();
}

beforeEach(() => {
  Object.assign(state, {
    casus,
    datum: '2026-01-10',
    grammen: [aanvraag, besluit],
    andere: [],
    vormen: { eigen: { cel: casus.cel, handelingen: [uitreiking], open_work: [] }, andere_cellen: [] },
    scenario: null,
    fout: '',
  });
  vastgelegd.length = 0;
});

afterEach(() => {
  app?.unmount();
  document.body.innerHTML = '';
});

describe('the decision an act refers to', () => {
  it('is asked in free play, with the decisions of the recording cell to choose from', async () => {
    await mount([uitreiking]);
    const opties = [...keuze().querySelectorAll('option')].map((o) => o.value);
    expect(opties).toEqual(['', besluit.id]);
    expect(keuze().value).toBe('');
  });

  it('goes along as refers_to once chosen', async () => {
    await mount([uitreiking]);
    keuze().value = besluit.id;
    keuze().dispatchEvent(new Event('change'));
    await nextTick();
    await verstuur();
    expect(vastgelegd).toHaveLength(1);
    expect(vastgelegd[0].opties.refersTo).toBe(besluit.id);
  });

  it('may stay empty: the cell records the act without refers_to', async () => {
    await mount([uitreiking]);
    await verstuur();
    expect(vastgelegd[0].opties.refersTo).toBeNull();
  });

  it('is not asked for open work, which is for its own record', async () => {
    await mount([{ ...uitreiking, record: besluit.id, given: {} }]);
    expect(keuze()).toBeNull();
    await verstuur();
    expect(vastgelegd[0].opties.refersTo).toBe(besluit.id);
  });

  it('is not asked when the cell has no decision to refer to', async () => {
    state.grammen = [aanvraag];
    await mount([uitreiking]);
    expect(keuze()).toBeNull();
  });
});
