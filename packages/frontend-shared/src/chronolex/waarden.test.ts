import { describe, expect, it } from 'vitest';
import { hoofdletter, kleineLetter } from './waarden';

describe('kleineLetter', () => {
  it('lowers the first letter of a word, to go on within a sentence', () => {
    expect(kleineLetter('Verlof verleend')).toBe('verlof verleend');
    expect(kleineLetter(hoofdletter('verlof verleend'))).toBe('verlof verleend');
  });

  it('leaves an abbreviation and an empty text as they are', () => {
    expect(kleineLetter('BSN van de aanvrager')).toBe('BSN van de aanvrager');
    expect(kleineLetter('')).toBe('');
  });
});
