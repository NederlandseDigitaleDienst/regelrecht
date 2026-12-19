import { beforeEach, describe, expect, it, vi } from 'vitest';

const voorBeslissen = vi.fn(async () => ({ bevindingen: [] }));
const record = vi.fn(async () => ({ besluit: {}, in_de_plaats: {}, waarom: {} }));
const grammen = [];
vi.mock('./api.js', () => ({
  api: { voorBeslissen, record, kroniek: async () => ({ grammen }) },
}));

// state.js first, as the app loads it: awb.js and beroep.js import each
// other through it.
await import('./state.js');
const { eerdereOordelen, eigenOordelen, handelingWaarden } = await import('./oordelen.js');
const { awb } = await import('./awb.js');

// The judgements the article of the decision on objection asks itself, as
// the form of that decision lists them (`vormen`).
const VELDEN = [
  { naam: 'indiener_is_belanghebbende', type: 'boolean' },
  { naam: 'indiener_niet_in_verzuim', type: 'boolean' },
];
const id = (staart) => `019a0000-0000-7000-8000-0000${staart}`;
const bestreden = { id: id('0000bbbb'), kind: 'BESCHIKKING', basis: 'wet#1' };
const bezwaar = { id: id('0000cccc'), kind: 'BEZWAAR', basis: 'awb#7:11', refers_to: bestreden.id };
// The decision on the objection the court annulled: it judged the objector
// no interested party.
const vernietigd = {
  id: id('0000dddd'),
  kind: 'BESCHIKKING',
  basis: 'awb#7:11',
  refers_to: bezwaar.id,
  fields: { indiener_is_belanghebbende: false, indiener_niet_in_verzuim: true },
};
const ontvangst = { id: id('00001111'), kind: 'EXECUTOGRAM', refers_to: vernietigd.id, recorded_on: '2027-01-11' };

beforeEach(() => {
  grammen.splice(0, grammen.length, bestreden, bezwaar, vernietigd, ontvangst);
  voorBeslissen.mockClear();
  record.mockClear();
});

describe('the judgements the deciding article asks itself', () => {
  it('a switch left off says no', () => {
    expect(eigenOordelen(VELDEN, { indiener_is_belanghebbende: true })).toEqual({
      indiener_is_belanghebbende: true,
      indiener_niet_in_verzuim: false,
    });
  });

  it('an empty field that is no switch gives nothing', () => {
    const velden = [...VELDEN, { naam: 'grond_voor_afwijking', type: 'string' }];
    expect(eigenOordelen(velden, {})).toEqual({
      indiener_is_belanghebbende: false,
      indiener_niet_in_verzuim: false,
    });
    expect(eigenOordelen(velden, { grond_voor_afwijking: 'spoed' }).grond_voor_afwijking).toBe('spoed');
  });

  it('a decision taken again starts from what the annulled one recorded', () => {
    expect(eerdereOordelen(vernietigd, VELDEN)).toEqual({
      indiener_is_belanghebbende: false,
      indiener_niet_in_verzuim: true,
    });
    expect(eerdereOordelen(undefined, VELDEN)).toEqual({});
  });

  it('deciding again after a judgment passes the judgements as given', async () => {
    // The form starts from the annulled decision; the authority now judges
    // the objector an interested party.
    const oordeel = eigenOordelen(VELDEN, {
      ...eerdereOordelen(vernietigd, VELDEN),
      indiener_is_belanghebbende: true,
    });
    await awb.heroverwegingNaUitspraak(ontvangst.id, oordeel);
    expect(voorBeslissen).toHaveBeenCalledWith(bezwaar.id, oordeel, '2027-01-11', ontvangst.id);
    await awb.opnieuwBeslissenOpBezwaar(ontvangst.id, oordeel, '2027-01-18');
    expect(record).toHaveBeenCalledWith(null, oordeel, '2027-01-18', {
      refersTo: bezwaar.id,
      after: ontvangst.id,
    });
  });
});

describe('handelingWaarden', () => {
  it('gives the findings the hooks on an act ask beside its fields', () => {
    const uitreiking = {
      velden: [
        { naam: 'bsn_aanvrager', type: 'string', mag_leeg: false },
        { naam: 'dagtekening', type: 'date', mag_leeg: true },
      ],
      bevindingen: [{ naam: 'eerder_verstrekt_volgens_college', type: 'boolean', mag_leeg: false }],
    };
    expect(handelingWaarden(uitreiking, { bsn_aanvrager: '999990019' })).toEqual({
      bsn_aanvrager: '999990019',
      eerder_verstrekt_volgens_college: false,
    });
    expect(
      handelingWaarden(uitreiking, { bsn_aanvrager: '999990019', eerder_verstrekt_volgens_college: true }),
    ).toEqual({ bsn_aanvrager: '999990019', eerder_verstrekt_volgens_college: true });
    expect(handelingWaarden({ velden: uitreiking.velden }, {})).toEqual({});
  });
});
