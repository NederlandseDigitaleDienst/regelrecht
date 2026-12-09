import { describe, expect, it } from 'vitest';
import { artikelVelden, gebonden, indieningsformulier, indieningsvorm, invoer, uitkomstrijen } from './invulhulp';
import type { Uitkomsten } from './invulhulp';
import { HULP, VORMEN } from './fixture.test-data';

const [vragen, aanvraag] = HULP.schermen;
const UIT: Uitkomsten = {
  'voorbeeldregeling#1': { komt_in_aanmerking: { waarde: true }, reden: { waarde: null, fout: 'missing parameter' } },
};

describe('a screen that executes an article', () => {
  it('asks the parameters in the words the UI spec gives on that form', () => {
    const velden = artikelVelden(vragen!, VORMEN.teksten);
    expect(velden.map((v) => [v.veld.naam, v.label, !!v.systeem])).toEqual([['kan_lopen', 'Kunt u lopen?', false]]);
  });

  it('names each output, a yes or no in the UI spec words, and why one has no value', () => {
    expect(uitkomstrijen(vragen!, VORMEN.teksten, UIT)).toEqual([
      { naam: 'komt_in_aanmerking', label: 'Kaart', tekst: 'U komt in aanmerking' },
      { naam: 'reden', label: 'Reden', tekst: 'Geen uitkomst', fout: 'missing parameter' },
    ]);
  });

  it('shows an amount in eurocent in euros, a stored decimal too', () => {
    const scherm = { ...vragen!, uitvoer: [{ naam: 'bedrag', type: 'amount', eenheid: 'eurocent' }, { naam: 'uren', type: 'number' }] };
    const uit: Uitkomsten = { 'voorbeeldregeling#1': { bedrag: { waarde: { __decimal: '1404000' } }, uren: { waarde: 1000 } } };
    const [bedrag, uren] = uitkomstrijen(scherm, {}, uit);
    expect(bedrag?.tekst.replace(/\s/g, ' ')).toBe('€ 14.040,00');
    expect(uren?.tekst).toBe('1000');
  });

  it('sends what the form holds and every bound value', () => {
    const velden = artikelVelden({ ...aanvraag!, indiening: undefined, artikel: 'x#1' }, {}, UIT);
    expect(invoer(velden, { adres: 'Dorpsstraat 1' })).toEqual({ adres: 'Dorpsstraat 1', vraagt_kaart: true });
  });
});

describe('a binding to an earlier screen (`fill: {from}`)', () => {
  it('takes the value the earlier screen gave', () => {
    expect(gebonden(aanvraag!, UIT)).toEqual({ vraagt_kaart: { waarde: true, bron: 'voorbeeldregeling#1#komt_in_aanmerking' } });
  });

  it('binds nothing while the earlier screen has not given it', () => {
    expect(gebonden(aanvraag!, {})).toEqual({});
  });

  it('shows on a bound field of an article screen where its value comes from', () => {
    const [veld] = artikelVelden({ ...aanvraag!, indiening: undefined, artikel: 'x#1' }, {}, UIT);
    expect(veld?.systeem?.waarde).toBe(true);
    expect(veld?.systeem?.herkomst).toMatch(/^Uit een vorige stap, volgens /);
  });

  it('prefills the form of a submission, which the user may change', () => {
    const vorm = indieningsvorm(aanvraag!, VORMEN, UIT);
    expect(vorm?.voorgevuld?.vraagt_kaart?.waarde).toBe(true);
    const { formulier, begin } = indieningsformulier(vorm!, VORMEN, new Set());
    const kaart = formulier.groepen.flatMap((g) => g.velden).find((v) => v.veld.naam === 'vraagt_kaart');
    expect(kaart?.systeem?.aanpasbaar).toBe(true);
    expect(begin.vraagt_kaart).toBe(true);
  });
});
