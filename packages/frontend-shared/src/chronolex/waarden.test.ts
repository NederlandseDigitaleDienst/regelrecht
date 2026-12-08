import { describe, expect, it } from 'vitest';
import { basisNaam, decimaalGetal, hoofdletter, kleineLetter, leesbaar } from './waarden';

describe('leesbaar', () => {
  it('reads a name from the law as words', () => {
    expect(leesbaar('laatste_verlofdag')).toBe('laatste verlofdag');
  });

  it('reads an article number in a name as one', () => {
    expect(leesbaar('besluit_gemotiveerd_volgens_artikel_3_46')).toBe('besluit gemotiveerd volgens artikel 3:46');
    expect(leesbaar('termijn_volgens_artikel_10_10')).toBe('termijn volgens artikel 10:10');
    expect(leesbaar('bedrag_art107')).toBe('bedrag art. 107');
    expect(leesbaar('melding_art5a')).toBe('melding art. 5a');
    // A word that only starts with "art" stays as it is.
    expect(leesbaar('artikel_nummer')).toBe('artikel nummer');
    expect(leesbaar('aantal_artikelen_3')).toBe('aantal artikelen 3');
  });
});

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
