// The shapes of a field's value follow the server's rule for rule, so the
// same texts pass and fail here as in ui_spec/vorm.rs.
import { describe, expect, it } from 'vitest';
import { inVorm, VORMEN, vormfouten } from './vorm';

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
});
