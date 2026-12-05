import { describe, expect, it } from 'vitest';
import { leesbaar } from './waarden';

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
