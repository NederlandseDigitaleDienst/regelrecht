import { describe, expect, it } from 'vitest';
import { basisNaam, decimaalGetal, hoofdletter, kleineLetter, leesGetal, soortNaam, toon, volleNaam, waarde } from './waarden';

describe('kleineLetter', () => {
  it('lowers the first letter of a word, to go on within a sentence', () => {
    expect(kleineLetter('Verlof verleend')).toBe('verlof verleend');
    expect(kleineLetter(hoofdletter('verlof verleend'))).toBe('verlof verleend');
    expect(kleineLetter('Één aanvraag')).toBe('één aanvraag');
  });

  it('leaves an abbreviation and an empty text as they are', () => {
    expect(kleineLetter('BSN van de aanvrager')).toBe('BSN van de aanvrager');
    expect(kleineLetter('Awb artikel 4:2')).toBe('Awb artikel 4:2');
    expect(kleineLetter('')).toBe('');
  });
});

describe('basisNaam', () => {
  it('names the article a field rests on in words', () => {
    expect(basisNaam('algemene_wet_bestuursrecht#4:2')).toBe('Awb artikel 4:2');
    expect(basisNaam('voorbeeldwet#2')).toBe('Voorbeeldwet artikel 2');
  });

  it('leaves a basis that is already words as it is', () => {
    expect(basisNaam('Awb artikel 4:2')).toBe('Awb artikel 4:2');
  });
});

describe('decimaalGetal', () => {
  it('gives a fraction as a double close to it, whatever the size of its parts', () => {
    expect(decimaalGetal({ __decimal: '2.5' })).toBe(2.5);
    expect(decimaalGetal({ __fraction: '1/3' })).toBeCloseTo(1 / 3, 15);
    expect(decimaalGetal({ __fraction: '-1/4' })).toBe(-0.25);
    expect(decimaalGetal({ __fraction: `${'9'.repeat(400)}/${'3'.repeat(400)}` })).toBe(3);
    // Beyond 2^824 and below 2^-200 the quotient used to become Infinity or 0.
    expect(decimaalGetal({ __fraction: `${10n ** 300n}/3` })).toBeCloseTo(1e300 / 3, -285);
    expect(decimaalGetal({ __fraction: `1/${2n ** 250n}` })).toBe(2 ** -250);
    // Truly below the range of a double it is still 0.
    expect(decimaalGetal({ __fraction: `1/${10n ** 400n}` })).toBe(0);
  });
});

describe('leesGetal', () => {
  it('reads a number the Dutch way: a comma before the fraction, a point between thousands', () => {
    expect(leesGetal('30.000')).toBe(30000);
    expect(leesGetal('1.234.567')).toBe(1234567);
    expect(leesGetal('1.234,56')).toBe(1234.56);
    expect(leesGetal('3,5')).toBe(3.5);
    expect(leesGetal(' -12 ')).toBe(-12);
  });

  it('reads a single point before other than three digits as the fraction', () => {
    expect(leesGetal('3.5')).toBe(3.5);
    expect(leesGetal('12.50')).toBe(12.5);
    expect(leesGetal('0.1234')).toBe(0.1234);
    expect(leesGetal('0.125')).toBe(0.125);
    expect(leesGetal('-0.500')).toBe(-0.5);
  });

  it('reads no number from an empty text or one in another shape', () => {
    for (const t of ['', '  ', '12a', '1.00,50', '1,000.50', '1.234.5']) expect(leesGetal(t)).toBeUndefined();
  });
});

describe('a kind or variant written in full', () => {
  it('reads as its short name with its regelwerk as a label', () => {
    expect(volleNaam('algemene_wet_bestuursrecht#AFWIJZING')).toEqual({ wet: 'algemene_wet_bestuursrecht', naam: 'AFWIJZING' });
    expect(soortNaam('algemene_wet_bestuursrecht#AFWIJZING')).toBe('AFWIJZING (Awb)');
    expect(soortNaam('voorbeeld_regeling#UITREIKING')).toBe('UITREIKING (Voorbeeld regeling)');
    expect(soortNaam('voorbeeld_regeling#UITREIKING', (w) => `[${w}]`)).toBe('UITREIKING ([voorbeeld_regeling])');
  });

  it('is shown so wherever a value is shown', () => {
    expect(toon('algemene_wet_bestuursrecht#AFWIJZING')).toBe('AFWIJZING (Awb)');
    expect(waarde('algemene_wet_bestuursrecht#AFWIJZING')).toBe('AFWIJZING (Awb)');
  });

  it('leaves a short name, an article and a fact as they are', () => {
    expect(soortNaam('TOEKENNING')).toBe('TOEKENNING');
    expect(volleNaam('voorbeeld_regeling#5')).toBeNull();
    expect(volleNaam('voorbeeld_regeling#5#AFGIFTE')).toBeNull();
    expect(volleNaam('voorbeeld_regeling#feit_naam')).toBeNull();
    // An article numbered with a letter and digits or in Roman numerals.
    expect(volleNaam('voorbeeld_regeling#B1')).toBeNull();
    expect(volleNaam('voorbeeld_regeling#II')).toBeNull();
    expect(volleNaam('voorbeeld_regeling#IV')).toBeNull();
    // A name of only Roman letters that is no numeral is a name.
    expect(volleNaam('voorbeeld_regeling#CIVIL')).toEqual({ wet: 'voorbeeld_regeling', naam: 'CIVIL' });
    expect(volleNaam('voorbeeld_regeling#A')).toEqual({ wet: 'voorbeeld_regeling', naam: 'A' });
    expect(toon('TOEKENNING')).toBe('TOEKENNING');
  });
});
