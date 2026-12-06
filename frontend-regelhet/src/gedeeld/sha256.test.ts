// The hash of a frozen message: known answers, so a change to the hand-written
// SHA-256 cannot silently change the hash a sent message is checked against.
import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { sha256 } from './sha256';

describe('sha256', () => {
  it('gives the published answers for the empty text and "abc"', () => {
    expect(sha256('')).toBe('e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855');
    expect(sha256('abc')).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
  });

  it('agrees with node:crypto across the padding edges and on multibyte text', () => {
    for (const tekst of ['a'.repeat(55), 'a'.repeat(56), 'a'.repeat(63), 'a'.repeat(64), 'a'.repeat(65), 'Bezwaar tegen besluit – €12,50 ✓']) {
      expect(sha256(tekst), tekst).toBe(createHash('sha256').update(tekst, 'utf8').digest('hex'));
    }
  });
});
