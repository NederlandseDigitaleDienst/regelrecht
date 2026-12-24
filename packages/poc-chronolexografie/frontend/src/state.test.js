import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { api } from './api.js';
import { melding } from './melding.js';
import { alsJson, factTitle, hervatten, hoofdvelden, lopendeAanvragen, samenvatting, state, stap, verversen } from './state.js';

// The cell is not loaded here: the API hands back a fixed case and an empty
// chronicle, and the saved game is an opaque value.
const casus = { id: 'vakantieverlof', speeldatum: '2026-10-14', scenarios: [] };
vi.mock('./api.js', () => ({
  api: {
    kroniek: async () => ({ grammen: [], andere: [] }),
    vormen: async () => ({}),
    bewaren: async () => ({ spel: 'bewaard' }),
    herstellen: async () => casus,
  },
}));

// sessionStorage as the browser has it, for one tab.
const storage = new Map();
vi.stubGlobal('sessionStorage', {
  getItem: (k) => storage.get(k) ?? null,
  setItem: (k, v) => storage.set(k, String(v)),
  removeItem: (k) => storage.delete(k),
});

beforeEach(() => {
  storage.clear();
  Object.assign(state, { casus: null, scenario: null, refusals: [], grammen: [], andere: [], rechter: [], datum: '', fout: '' });
});

describe('saving the game of this tab', () => {
  it('restores the scenario and the refusals after a reload', async () => {
    Object.assign(state, { casus, datum: '2026-11-16', scenario: 'Tweede bezwaar', refusals: ['already replaces'] });
    await verversen();
    Object.assign(state, { casus: null, scenario: null, refusals: [], datum: '' });
    expect(await hervatten('vakantieverlof')).toBe('resumed');
    expect(state).toMatchObject({
      casus,
      datum: '2026-11-16',
      scenario: 'Tweede bezwaar',
      refusals: ['already replaces'],
    });
  });

  it('opens a save from before the guide in free play', async () => {
    storage.set('poc-spel:/', JSON.stringify({ casus: 'vakantieverlof', spel: {}, datum: '2026-10-20' }));
    Object.assign(state, { scenario: 'over', refusals: ['over'] });
    await hervatten('vakantieverlof');
    expect(state).toMatchObject({ casus, datum: '2026-10-20', scenario: null, refusals: [] });
  });

  it('goes on only at the address of the case it saved, not at the start screen', async () => {
    // After a demo scenario began from the choice screen, the start address
    // showed that case again instead of the start screen.
    Object.assign(state, { casus, datum: '2026-10-20', scenario: 'A' });
    await verversen();
    Object.assign(state, { casus: null, scenario: null, datum: '' });
    expect(await hervatten(null)).toBe('none');
    expect(state.casus).toBeNull();
    expect(await hervatten('gehandicaptenparkeerkaart')).toBe('none');
    expect(state.casus).toBeNull();
    expect(await hervatten('vakantieverlof')).toBe('resumed');
    expect(state).toMatchObject({ casus, scenario: 'A' });
  });

  it('says whether a game came back, stays saved for the next reload, or is gone', async () => {
    expect(await hervatten()).toBe('none');
    storage.set('poc-spel:/', '{not json');
    expect(await hervatten('vakantieverlof')).toBe('none');
    expect(storage.has('poc-spel:/')).toBe(false);
  });

  it('drops a game saved in an older form and says to start again', async () => {
    // A game saved before the decision on an objection held the new decision
    // itself: the cell refuses its chronicle and does not convert it.
    storage.set('poc-spel:/', JSON.stringify({ casus: 'vakantieverlof', spel: {}, datum: '2026-11-20' }));
    const herstellen = api.herstellen;
    api.herstellen = async () => {
      throw new Error("setup: the chronicle of 'obs_de_klimop' is in an older form: chronolexogram 'x' holds 'y'");
    };
    try {
      expect(await hervatten('vakantieverlof')).toBe('none');
    } finally {
      api.herstellen = herstellen;
    }
    expect(storage.has('poc-spel:/')).toBe(false);
    expect(state.casus).toBeNull();
    expect(melding(state.fout)).toBe('Dit spel is opgeslagen in een oudere vorm en kan niet verder. Begin opnieuw met een casus.');
  });
});

describe('stap', () => {
  it('keeps a refusal of the cell, not a cell that did not load or stopped', async () => {
    Object.assign(state, { casus, scenario: 'A', refusals: [] });
    for (const message of ['the cell did not load: 404', 'the cell stopped: unreachable', 'already replaces']) {
      await stap(async () => {
        throw new Error(message);
      });
    }
    expect(state.refusals).toEqual(['already replaces']);
  });

  it('keeps no refusal in free play', async () => {
    Object.assign(state, { casus, scenario: null, refusals: [] });
    await stap(async () => {
      throw new Error('already replaces');
    });
    expect(state.refusals).toEqual([]);
  });
});

describe('hoofdvelden', () => {
  const met = (eigen_velden) => {
    state.casus = { uitkomst: 'verstrekt' };
    state.vormen = { eigen_velden };
  };
  afterEach(() => {
    state.casus = null;
    state.vormen = null;
  });

  it('gives only the outcome of the case for a decision', () => {
    met({ b: ['verstrekt', 'vermeldt', 'nog_een'] });
    const besluit = { id: 'b', fields: { bsn: '1' }, outputs: { verstrekt: true, vermeldt: true, nog_een: 1 } };
    expect(hoofdvelden(besluit)).toEqual(['verstrekt: true']);
  });

  it('gives at most two own fields, and none when there are more', () => {
    met({ twee: ['kenteken', 'kvk'], drie: ['a', 'b', 'c'] });
    expect(hoofdvelden({ id: 'twee', fields: { kenteken: 'AB', kvk: '1', hook: 'x' } })).toEqual(['kenteken: AB', 'kvk: 1']);
    expect(hoofdvelden({ id: 'drie', fields: { a: 1, b: 2, c: 3 } })).toEqual([]);
  });

  it('counts no metadata: empty values, references and copies of a decision', () => {
    const kopie = { basis: 'awb#1', fields: {}, findings: {}, outputs: {} };
    const id = '01a18d9a-0916-72f7-b24a-f062a8205051';
    met({ g: ['leeg', 'ander', 'besluit', 'zaak'] });
    expect(hoofdvelden({ id: 'g', fields: { leeg: null, ander: id, besluit: kopie, zaak: 'x' } })).toEqual(['zaak: x']);
  });

  it('gives nothing for a gram the law gives no fields', () => {
    met({});
    expect(hoofdvelden({ id: 'g', fields: { a: 1 } })).toEqual([]);
  });
});

describe('samenvatting', () => {
  it('names a table the application holds by its number of rows', () => {
    state.casus = { ...casus, besluit: 'r#1' };
    state.vormen = {
      aanvraag: {
        velden: [
          { naam: 'bestuur', type: 'array', basis: 'r#1', kolommen: [{ naam: 'naam', type: 'string' }] },
          { naam: 'actief', type: 'boolean', basis: 'r#1' },
        ],
      },
    };
    const aanvraag = { fields: { bestuur: [{ naam: 'A' }, { naam: 'B' }], actief: true }, recorded_on: '2026-10-14' };
    expect(samenvatting(aanvraag)).toBe('bestuur: 2 rijen · actief: ja · ontvangen 2026-10-14');
    state.vormen = null;
  });
});

describe('lopendeAanvragen', () => {
  const aanvraag = (id, kvk) => ({ id, kind: 'AANVRAAG', fields: { kvk_nummer: kvk } });
  const besluit = (id, op) => ({ id, kind: 'BESLUIT', basis: 'r#2', refers_to: op });
  const bezwaar = (id, op) => ({ id, kind: 'BEZWAAR', basis: 'awb#7:1', refers_to: op });
  beforeEach(() => {
    state.casus = { ...casus, besluit: 'r#2', beslissing_op_bezwaar: 'awb#7:11' };
    state.grammen = [
      aanvraag('a1', '99970011'),
      besluit('b1', 'a1'),
      // An objection leaves the decision in force: still decided.
      bezwaar('z1', 'b1'),
      aanvraag('a2', 99970011),
      aanvraag('a3', '11111111'),
    ];
  });

  it('gives the applications of the applicant that no decision holds for yet', () => {
    // The key compares as text: the form may hold it as a number.
    expect(lopendeAanvragen('kvk_nummer', '99970011').map((a) => a.id)).toEqual(['a2']);
    expect(lopendeAanvragen('kvk_nummer', '11111111').map((a) => a.id)).toEqual(['a3']);
  });

  it('gives none of anybody to whom nobody is logged in', () => {
    expect(lopendeAanvragen('kvk_nummer', undefined)).toEqual([]);
    expect(lopendeAanvragen('kvk_nummer', '')).toEqual([]);
  });

  it('counts every application in a case without a login field', () => {
    expect(lopendeAanvragen(undefined, undefined).map((a) => a.id)).toEqual(['a2', 'a3']);
  });
});

describe('alsJson', () => {
  it('writes a decimal as its number and keeps a fraction as stored, so the text stays JSON', () => {
    const tekst = alsJson({ bedrag: { __decimal: '12.5' }, aandeel: { __fraction: '1/3' } });
    expect(JSON.parse(tekst)).toEqual({ bedrag: 12.5, aandeel: { __fraction: '1/3' } });
  });
});

describe('factTitle', () => {
  it('names a fact by its last part, readable and capitalised', () => {
    expect(factTitle('beleid_x#5#geneeskundig_advies_uitgebracht')).toBe('Geneeskundig advies uitgebracht');
  });

  it('names the fact of an act of a kind by that kind, readable', () => {
    expect(factTitle('beleid_x#5#AFGIFTE')).toBe('Afgifte');
    expect(factTitle('regeling_x#3#GENEESKUNDIG_ONDERZOEK')).toBe('Geneeskundig onderzoek');
  });
});
