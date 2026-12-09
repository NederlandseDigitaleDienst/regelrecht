import { describe, expect, it } from 'vitest';
import { formsOf } from './scenarioInvoer.js';

describe('formsOf', () => {
  it('shows open work first and a fact that is open work only once', () => {
    const c = {
      open_work: [{ feit: 'beleid#5#advies', record: 'a1' }],
      handelingen: [{ feit: 'beleid#5#advies' }, { feit: 'beleid#6#betaling' }],
    };
    expect(formsOf(c)).toEqual([
      { feit: 'beleid#5#advies', record: 'a1' },
      { feit: 'beleid#6#betaling' },
    ]);
  });

  it('reads a cell without open work or without forms', () => {
    expect(formsOf({ handelingen: [{ feit: 'beleid#6#betaling' }] })).toEqual([
      { feit: 'beleid#6#betaling' },
    ]);
    expect(formsOf(undefined)).toEqual([]);
  });
});
