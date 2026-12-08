import { describe, expect, it } from 'vitest';
import type { Notitie } from '../gedeeld/types';
import { inSteekproef, stapVan, voorgelegd } from './beslislijst';

const n = (nummer: number, over: string, soort: string): Notitie => ({
  nummer,
  over,
  soort,
  tekst: '',
  auteur: null,
  eigen: false,
  geschreven: '2026-10-13T09:00:00Z',
  dag: '2026-10-13',
});

describe('the list Te beslissen', () => {
  it('takes the last note that put a submission before the decider or sent it back', () => {
    const notities = [n(1, 'a', 'voorgelegd'), n(2, 'a', 'notitie'), n(3, 'b', 'voorgelegd'), n(4, 'a', 'teruggestuurd')];
    expect(stapVan(notities, 'a')?.nummer).toBe(4);
    expect(voorgelegd(notities, 'a')).toBe(false);
    expect(voorgelegd(notities, 'b')).toBe(true);
    expect(stapVan(notities, 'c')).toBeUndefined();
    // Put before the decider again after it was sent back.
    expect(voorgelegd([...notities, n(5, 'a', 'voorgelegd')], 'a')).toBe(true);
  });

  it('draws the sample from the id: the same every time, about the share asked, none without one', () => {
    const ids = Array.from({ length: 2000 }, (_, i) => `0193a2b4-0000-7000-8000-${String(i).padStart(12, '0')}`);
    const getrokken = ids.filter((id) => inSteekproef(id, 10)).length;
    expect(getrokken).toBeGreaterThan(140);
    expect(getrokken).toBeLessThan(260);
    expect(ids.map((id) => inSteekproef(id, 10))).toEqual(ids.map((id) => inSteekproef(id, 10)));
    expect(ids.some((id) => inSteekproef(id, 0) || inSteekproef(id, null))).toBe(false);
    expect(ids.every((id) => inSteekproef(id, 100))).toBe(true);
  });
});
