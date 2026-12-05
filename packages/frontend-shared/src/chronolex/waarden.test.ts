import { describe, expect, it } from 'vitest';
import { basisNaam, hoofdletter, kleineLetter } from './waarden';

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
