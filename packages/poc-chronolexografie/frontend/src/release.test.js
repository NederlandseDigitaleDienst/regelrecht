import { describe, expect, it, vi } from 'vitest';

vi.mock('./api.js', () => ({ bronLijst: async () => [], haalEenBron: vi.fn() }));
const { releases } = await import('./release.js');
const { opslagSleutel } = await import('./opslag.js');

describe('releases', () => {
  it('groups the sources by the release they run on, and leaves out the others', () => {
    const lijst = [
      { naam: 'a', engine: 'engine-v1.2.3' },
      { naam: 'b' },
      { naam: 'c', engine: 'engine-v1.2.3' },
      { naam: 'd', engine: 'engine-v2.0.0' },
    ];
    expect(releases(lijst)).toEqual([
      { engine: 'engine-v1.2.3', namen: ['a', 'c'] },
      { engine: 'engine-v2.0.0', namen: ['d'] },
    ]);
  });
});

describe('opslagSleutel', () => {
  it('differs per path an app is built for', () => {
    expect(opslagSleutel('poc-spel', '/poc/')).not.toBe(opslagSleutel('poc-spel', '/poc/engine-v1.2.3/'));
    expect(opslagSleutel('poc-spel', '/poc/')).not.toBe('poc-spel');
  });
});
