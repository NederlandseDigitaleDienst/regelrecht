// The text shapes of a field's value follow the server's rule for rule, so
// the same texts pass and fail here as in ui_spec/vorm.rs. An amount in euros
// is the exception: only an invulhulp converts it, and the server never sees it.
import { describe, expect, it } from 'vitest';
import { inVorm, VORMEN, vormfouten, inWoorden, opIndiening, metWetswaarden, vormenMetWetswaarden } from './vorm';

describe('vorm', () => {
  it('takes an IBAN with a country, its length and check digits that fit, with or without spaces', () => {
    for (const goed of ['NL91ABNA0417164300', 'nl91 abna 0417 1643 00', ' NL91 ABNA 0417 1643 00 ', 'DE89370400440532013000', 'BE68 5390 0754 7034', 'GB82WEST12345698765432', 'NO9386011117947']) {
      expect(VORMEN.iban(goed), goed).toHaveProperty('waarde');
    }
    expect(VORMEN.iban('nl91 abna 0417 1643 00')).toEqual({ waarde: 'NL91ABNA0417164300' });
    for (const fout of ['NL91ABNA0417164301', 'NL19ABNA0417164300', 'NL91ABNA041716430', 'NL91ABNA04171643000', 'ZZ91ABNA0417164300', '9191ABNA0417164300', 'NLXXABNA0417164300', 'NL91-ABNA-0417164300', 'NL91ABNÄ0417164300', 'N', 'constructor']) {
      expect(VORMEN.iban(fout), fout).toHaveProperty('fout');
    }
    expect(VORMEN.iban('NL91ABNA041716430')).toEqual({ fout: 'Een IBAN uit NL heeft 18 tekens, dit zijn er 17' });
  });

  it('takes an e-mail address of a name, an at and a domain with a top level', () => {
    for (const goed of ['a@voorbeeld.nl', '  voor.naam+label@sub.voorbeeld-domein.example ', "o'neil_1@x1.io"]) {
      expect(VORMEN.email(goed), goed).toEqual({ waarde: goed.trim() });
    }
    for (const fout of ['voorbeeld.nl', 'a@', '@voorbeeld.nl', 'a@voorbeeld', 'a@voorbeeld.', 'a@.nl', 'a@voorbeeld..nl', 'a@-voorbeeld.nl', 'a@voorbeeld-.nl', 'a@voorbeeld.n', 'a@voorbeeld.n1', 'a b@voorbeeld.nl', 'a@voor beeld.nl', 'a@b@voorbeeld.nl', '.a@voorbeeld.nl', 'a.@voorbeeld.nl', 'a..b@voorbeeld.nl', 'a@voorbeeld.nl,b@voorbeeld.nl', 'é@voorbeeld.nl']) {
      expect(VORMEN.email(fout), fout).toHaveProperty('fout');
    }
  });

  it('names what is wrong per field with a shape, and leaves an empty field and an unknown shape alone', () => {
    const veldvorm = { rekening: 'iban', contact: 'email', woonplaats: 'postcode', leeg: 'iban' };
    const velden = { rekening: 'NL00', contact: 'a@voorbeeld.nl', woonplaats: 'ergens', leeg: '  ', vrij: 'x' };
    expect(Object.keys(vormfouten(veldvorm, velden))).toEqual(['rekening']);
    expect(vormfouten(undefined, velden)).toEqual({});
  });

  it('sends a value of a shape as a record holds it', () => {
    expect(inVorm({ rekening: 'iban', contact: 'email' }, { rekening: 'nl91 abna 0417 1643 00', contact: ' a@voorbeeld.nl ', vrij: ' x ' })).toEqual({
      rekening: 'NL91ABNA0417164300',
      contact: 'a@voorbeeld.nl',
      vrij: ' x ',
    });
    // What has another shape stays as typed: the form says so and does not send it.
    expect(inVorm({ rekening: 'iban' }, { rekening: 'NL00' })).toEqual({ rekening: 'NL00' });
  });

  it('reads an amount in euros as the whole number of eurocent, and writes one in euros', () => {
    expect(VORMEN.euro('12,50')).toEqual({ waarde: 1250 });
    expect(VORMEN.euro(' 30000 ')).toEqual({ waarde: 3000000 });
    expect(VORMEN.euro('0.7')).toEqual({ waarde: 70 });
    for (const fout of ['12,345', '1.234,56', 'twaalf', '']) expect(VORMEN.euro(fout), fout).toHaveProperty('fout');
    expect(inVorm({ bedrag: 'euro' }, { bedrag: 1330.84 })).toEqual({ bedrag: 133084 });
    expect(inWoorden('euro', 133084)?.replace(/\s/g, ' ')).toBe('€ 1.330,84');
    expect(inWoorden('euro', { __decimal: '1250' })?.replace(/\s/g, ' ')).toBe('€ 12,50');
    expect(inWoorden('iban', 133084)).toBeUndefined();
  });
});

describe('opIndiening', () => {
  it('holds a submission form to every shape but an amount in euros, which it keeps in eurocent', () => {
    expect(opIndiening({ rekening: 'iban', inkomen: 'euro', adres: 'email' })).toEqual({ rekening: 'iban', adres: 'email' });
    // A prefill of 120000 eurocent goes up as it came, not multiplied once more.
    expect(inVorm(opIndiening({ inkomen: 'euro' }), { inkomen: 120000 })).toEqual({ inkomen: 120000 });
    expect(opIndiening(undefined)).toEqual({});
  });
});

describe('metWetswaarden', () => {
  const wetswaarden = {
    'wet#3#grens': { waarde: 14189600, eenheid: 'eurocent' },
    'wet#4#termijnen': { waarde: 12, eenheid: null },
  };

  it('writes a value of the law a text names, an amount in eurocent in euros', () => {
    const teksten = { vermogen: { on_form: { 'wet#2': { label: 'Lager dan {wet#3#grens}, in {wet#4#termijnen} termijnen?' } } } };
    const uit = metWetswaarden(teksten, wetswaarden);
    expect(uit.vermogen.on_form['wet#2'].label.replace(/\s/g, ' ')).toBe('Lager dan € 141.896,00, in 12 termijnen?');
  });

  it('leaves a placeholder of the form and an unresolved reference as they are', () => {
    expect(metWetswaarden({ t: 'Rekening {iban}, {wet#9#onbekend}' }, wetswaarden)).toEqual({ t: 'Rekening {iban}, {wet#9#onbekend}' });
    expect(metWetswaarden({ t: '{wet#3#grens}' }, undefined)).toEqual({ t: '{wet#3#grens}' });
  });
});

describe('vormenMetWetswaarden', () => {
  it('fills in the texts of the fields and the invulhulpen, the sections the server checks, and no other', () => {
    const wetswaarden = { 'wet#3#grens': { waarde: 500, eenheid: 'eurocent' } };
    const uit = vormenMetWetswaarden({ teksten: { a: { label: '{wet#3#grens}' } }, invulhulpen: [{ aanhef: '{wet#3#grens}' }], aanhef: '{wet#3#grens}', wetswaarden });
    expect(uit.teksten?.a?.label?.replace(/\s/g, ' ')).toBe('€ 5,00');
    expect(JSON.stringify(uit.invulhulpen)).not.toContain('{wet#3#grens}');
    expect(uit.aanhef).toBe('{wet#3#grens}');
  });
});
