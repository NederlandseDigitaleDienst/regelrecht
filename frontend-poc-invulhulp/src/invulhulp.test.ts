import { leesGetal } from '@regelrecht/frontend-shared/chronolex/waarden';
import { describe, expect, it } from 'vitest';
import { artikelVelden, gebonden, indieningsformulier, indieningsvorm, invoer, invulfouten, uitkomstrijen } from './invulhulp';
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

  it('shows an amount in euros where the UI spec gives it so, a stored decimal too, and nothing else', () => {
    const uitvoer = [{ naam: 'bedrag', type: 'amount', eenheid: 'eurocent' }, { naam: 'kaal', type: 'amount', eenheid: 'eurocent' }, { naam: 'uren', type: 'number' }];
    const uit: Uitkomsten = { 'voorbeeldregeling#1': { bedrag: { waarde: { __decimal: '1404000' } }, kaal: { waarde: 1404000 }, uren: { waarde: 1000 } } };
    const [bedrag, kaal, uren] = uitkomstrijen({ ...vragen!, uitvoer }, {}, uit, { bedrag: 'euro' });
    expect(bedrag?.tekst.replace(/\s/g, ' ')).toBe('€ 14.040,00');
    // Without `format: euro` the screen does not convert: the UI spec decides.
    expect(kaal?.tekst).toBe('1404000');
    expect(uren?.tekst).toBe('1000');
  });

  it('sends an amount typed in euros in eurocent, and shows a bound one in euros', () => {
    const scherm = { ...vragen!, velden: [{ naam: 'inkomen', type: 'amount' }] };
    const velden = artikelVelden(scherm, {}, {}, { inkomen: 'euro' });
    expect(velden[0]?.vorm).toBe('euro');
    expect(invoer(velden, { inkomen: 30000.5 }, { inkomen: 'euro' })).toEqual({ inkomen: 3000050 });
    // What the field reads from "30.000" (VeldInvoer, leesGetal) is thirty thousand euros, not thirty.
    expect(invoer(velden, { inkomen: leesGetal('30.000') }, { inkomen: 'euro' })).toEqual({ inkomen: 3000000 });
    expect(invulfouten(velden, { inkomen: 12.345 }, { inkomen: 'euro' })).toHaveProperty('inkomen');
  });

  it('holds an unanswered question with yes and no against the form, and computes once it has an answer', () => {
    const scherm = { ...vragen!, velden: [{ naam: 'partner', type: 'boolean', mag_leeg: false }] };
    const velden = artikelVelden(scherm, { partner: { widget: 'choice' } });
    expect(velden[0]?.keuze).toBe(true);
    expect(invulfouten(velden, {})).toEqual({ partner: 'Kies ja of nee' });
    expect(invulfouten(velden, { partner: false })).toEqual({});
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
