// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { besluitNaam, HERROEPEN_ZONDER_WOORD, herroeping, herroepingTekst, isBesluit, ketens, onderVerzoeken, plat, rechtsmiddelenTegen, termijn, waardeTekst, waarover } from './keten';
import type { Casus, Gram, Stand } from './types';

const casus: Casus = {
  id: 'voorbeeld',
  cel: 'gemeente',
  cel_naam: 'gemeente Voorbeeld',
  artikel: 'wet#1',
  besluit: 'wet#1',
  uitkomst: 'verleend',
  andere_cellen: [{ cel: 'rechtbank', cel_naam: 'Rechtbank Voorbeeld' }],
  indieningen: [
    { artikel: 'wet#1', besluit: 'wet#1', cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', soort: 'AANVRAAG' },
    { artikel: 'awb#7:11', besluit: 'awb#7:11', cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', soort: 'BEZWAAR' },
    { artikel: 'awb#8:70', besluit: 'awb#8:70', cel: 'rechtbank', cel_naam: 'Rechtbank Voorbeeld', soort: 'BEROEP' },
  ],
  vandaag: '2026-10-13',
};

const gram = (id: string, kind: string, basis: string, refers_to?: string): Gram => ({
  id,
  kind,
  basis,
  refers_to,
  recorded_on: '2026-10-13',
  recording_actor: 'gemeente',
});

const aanvraag = gram('a', 'AANVRAAG', 'wet#1');
const besluit = { ...gram('b', 'BESCHIKKING', 'wet#1', 'a'), outputs: { verleend: false } };
const bezwaar = gram('c', 'BEZWAAR', 'awb#7:11', 'b');
const advies = gram('d', 'EXECUTOGRAM', 'beleid#5');

describe('the records of a chronicle', () => {
  // What each record is comes from the server; the screens only read it.
  const stand: Stand = {
    rollen: { a: 'indiening', b: 'besluit', c: 'indiening', d: 'vastlegging' },
    herroepen: { b: 'd' },
    herroepen_woord: { b: 'Vernietigd' },
    antwoorden: {},
  };

  it('tell a decision from a submission and a recorded fact by what the server says', () => {
    expect([aanvraag, besluit, bezwaar, advies].map((g) => isBesluit(g, stand))).toEqual([false, true, false, false]);
  });

  it('name a revoked decision by the word the server gives from the text layer', () => {
    const afschrift = { ...gram('d', 'EXECUTOGRAM', 'awb#8:79', 'b'), fact: 'afschrift_van_de_uitspraak', received: { from: 'rechtbank', id: 'u' } };
    const h = herroeping('b', stand, [aanvraag, besluit, bezwaar, afschrift]);
    expect(h?.gram?.id).toBe('d');
    expect(h?.woord).toBe('Vernietigd');
    expect(herroepingTekst(h!, casus, stand)).toBe('Vernietigd door Rechtbank Voorbeeld (afschrift van de uitspraak van 13 oktober 2026)');
    // Revoked whether or not the revoking record is in the list at hand.
    expect(herroeping('b', stand, [])).toEqual({ door: 'd', gram: undefined, woord: 'Vernietigd' });
    // Without a word for the condition it was revoked under, a neutral one.
    expect(herroeping('b', { ...stand, herroepen_woord: {} }, [])?.woord).toBe(HERROEPEN_ZONDER_WOORD);
    expect(herroeping('a', stand, [aanvraag])).toBeUndefined();
  });

  it('form chains of what answers to what, each record once', () => {
    const k = ketens([aanvraag, besluit, bezwaar, advies, aanvraag]);
    expect(k.map((x) => x.gram.id)).toEqual(['a', 'd']);
    expect(plat(k[0]!).map((r) => [r.gram.id, r.boven?.id])).toEqual([
      ['a', undefined],
      ['b', 'a'],
      ['c', 'b'],
    ]);
  });

  it('put a record that names another in a field under it, when nothing else places it', () => {
    // Record ids are UUIDs; a request to another party names the application it was made for.
    const id = (n: number) => `01a20000-0000-7000-8000-00000000000${n}`;
    const a = gram(id(1), 'AANVRAAG', 'wet#1');
    const verzoek = { ...gram(id(2), 'EXECUTOGRAM', 'beleid#9'), fields: { aanvraag: id(1), bsn: '999990032' } };
    const ontvangst = { ...gram(id(3), 'EXECUTOGRAM', 'beleid#9'), recording_actor: 'ggd', fields: { aanvraag: id(1) } };
    // A field naming a record outside the list, or a plain value, places nothing.
    const los = { ...gram(id(4), 'EXECUTOGRAM', 'beleid#5'), fields: { aanvraag: id(9), datum: '2026-10-13' } };
    // What a record refers to still comes first.
    const b = { ...gram(id(5), 'BESCHIKKING', 'wet#1', id(1)), fields: { gevolgd: id(4) } };
    const k = ketens([a, verzoek, b, ontvangst, los]);
    expect(k.map((x) => x.gram.id)).toEqual([id(1), id(4)]);
    expect(plat(k[0]!).map((r) => [r.gram.id, r.boven?.id])).toEqual([
      [id(1), undefined],
      [id(2), id(1)],
      [id(5), id(1)],
      [id(3), id(1)],
    ]);
    expect(waarover(verzoek, [a, verzoek])?.id).toBe(id(1));
    expect(waarover(los, [a, los])).toBeUndefined();
    // Only an earlier record: two that name each other stay in the chains, the first on top.
    const x = { ...gram(id(6), 'EXECUTOGRAM', 'beleid#9'), fields: { ander: id(7) } };
    const y = { ...gram(id(7), 'EXECUTOGRAM', 'beleid#9'), fields: { ander: id(6) } };
    expect(plat(ketens([x, y])[0]!).map((r) => r.gram.id)).toEqual([id(6), id(7)]);
    // What a record received comes first, but only when it is at hand; else what it refers to.
    const kopie = { ...gram(id(8), 'EXECUTOGRAM', 'awb#8:79', id(5)), received: { from: 'rechtbank', id: id(9) } };
    expect(waarover(kopie, [a, b, kopie])?.id).toBe(id(5));
  });

  it('put the answer to a request and its receipts under the request, as the server pairs them', () => {
    const id = (n: number) => `01a20000-0000-7000-8000-00000000001${n}`;
    const a = gram(id(1), 'AANVRAAG', 'wet#1');
    const verzoek = { ...gram(id(2), 'EXECUTOGRAM', 'beleid#9'), fields: { aanvraag: id(1) } };
    // The answer and its receipt name nothing: only the server knows they belong to the request.
    const antwoord = { ...gram(id(3), 'EXECUTOGRAM', 'beleid#5'), recording_actor: 'ggd', fields: { bsn: '999990032' } };
    const binnen = { ...gram(id(4), 'EXECUTOGRAM', 'beleid#5'), fields: { bsn: '999990032' } };
    const onder = onderVerzoeken([{ verzoek: id(2), ontvangen: null, antwoord: id(3), antwoord_ontvangen: id(4) }]);
    expect(onder).toEqual({ [id(3)]: id(2), [id(4)]: id(2) });
    const k = ketens([a, verzoek, binnen, antwoord], onder);
    expect(k.map((x) => x.gram.id)).toEqual([id(1)]);
    expect(plat(k[0]!).map((r) => [r.gram.id, r.boven?.id])).toEqual([
      [id(1), undefined],
      [id(2), id(1)],
      [id(4), id(2)],
      [id(3), id(2)],
    ]);
    // Without the pairing they stay chains of their own.
    expect(ketens([a, verzoek, binnen, antwoord]).map((x) => x.gram.id)).toEqual([id(1), id(4), id(3)]);
  });

  it('put an appeal to the court under the decision it contests, and the ruling under it', () => {
    const opBezwaar = gram('e', 'BESCHIKKING', 'awb#7:11', 'c');
    const beroep = { ...gram('f', 'BEROEP', 'awb#8:70'), recording_actor: 'rechtbank', received: { from: 'gemeente', id: 'e' } };
    const uitspraak = { ...gram('g', 'UITSPRAAK', 'awb#8:70', 'f'), recording_actor: 'rechtbank' };
    // The municipality's receipt of the ruling's copy refers to its own decision and received the ruling.
    const afschrift = { ...gram('h', 'EXECUTOGRAM', 'awb#8:79', 'e'), received: { from: 'rechtbank', id: 'g' } };
    // In the order of the chronicles, the municipality's first.
    const k = ketens([aanvraag, besluit, bezwaar, opBezwaar, afschrift, advies, beroep, uitspraak]);
    expect(k.map((x) => x.gram.id)).toEqual(['a', 'd']);
    expect(plat(k[0]!).map((r) => r.gram.id)).toEqual(['a', 'b', 'c', 'e', 'f', 'g', 'h']);
  });
});

describe('rechtsmiddelenTegen', () => {
  it('reads what the server derived from the law, and nothing for a decision it names nothing for', () => {
    const bezwaar = { artikel: 'awb#7:11', soort: 'BEZWAAR', cel: 'gemeente', termijneinde: '2026-11-24' };
    const stand = { rechtsmiddelen: { b: [bezwaar] } };
    expect(rechtsmiddelenTegen('b', stand)).toEqual([bezwaar]);
    expect(rechtsmiddelenTegen('g', stand)).toEqual([]);
    expect(rechtsmiddelenTegen('b', {})).toEqual([]);
  });
});

describe('waardeTekst', () => {
  it('names a decision a record holds by its article, never by its key', () => {
    expect(waardeTekst({ basis: 'algemene_wet_bestuursrecht#7:11', fields: {} })).toBe('een besluit onder Awb artikel 7:11');
  });

  it('names a record a field refers to, never by its id', () => {
    const id = '01a1fe00-0c63-707b-9459-f2cee1184407';
    expect(waardeTekst(id, (x) => (x === id ? 'besluit (beschikking) van 13 oktober 2026' : undefined))).toBe(
      'besluit (beschikking) van 13 oktober 2026',
    );
    expect(waardeTekst(id)).toBe('een eerder vastgelegd stuk');
  });

  it('writes a date as a screen does, and a yes or no in words', () => {
    expect(waardeTekst('2026-10-13')).toBe('13 oktober 2026');
    expect(waardeTekst(true)).toBe('ja');
  });
});

describe('besluitNaam', () => {
  it("calls the case cell's decision a Besluit and another cell's by its legal character", () => {
    expect(besluitNaam(besluit, casus)).toBe('Besluit');
    expect(besluitNaam({ ...gram('g', 'UITSPRAAK', 'awb#8:70', 'f'), recording_actor: 'rechtbank' }, casus)).toBe('Uitspraak');
  });
});

describe('termijn', () => {
  const middelen = [{ artikel: 'awb#7:11', soort: 'BEZWAAR', cel: 'gemeente', termijneinde: '2026-11-24' }];

  it('gives the last day the server read from the decision, and whether it has passed, by the clock', () => {
    expect(termijn(middelen, '2026-11-24')).toEqual({ einde: '2026-11-24', voorbij: false });
    expect(termijn(middelen, '2026-11-25')).toEqual({ einde: '2026-11-24', voorbij: true });
  });

  it('gives nothing when the decision names no deadline', () => {
    expect(termijn([{ artikel: 'awb#7:11', soort: 'BEZWAAR', cel: 'gemeente' }], '2026-11-25')).toBeNull();
    expect(termijn([], '2026-11-25')).toBeNull();
  });
});

describe('omschrijving of a decision of another cell', () => {
  it("names a court's ruling as on its own screen", async () => {
    const { omschrijving } = await import('./keten');
    expect(omschrijving({ ...gram('g', 'UITSPRAAK', 'awb#8:70', 'f'), recording_actor: 'rechtbank' }, casus, 'besluit')).toBe('Uitspraak');
    expect(omschrijving(besluit, casus, 'besluit')).toBe('Besluit (beschikking)');
    expect(omschrijving(bezwaar, casus, 'indiening')).toBe('Bezwaar');
  });

  it('hang a receipt under what it refers to when what it received is not in the list', () => {
    const afschrift = { ...gram('h', 'EXECUTOGRAM', 'awb#8:79', 'b'), received: { from: 'rechtbank', id: 'weg' } };
    expect(plat(ketens([aanvraag, besluit, afschrift])[0]!).map((r) => r.gram.id)).toEqual(['a', 'b', 'h']);
  });
});
