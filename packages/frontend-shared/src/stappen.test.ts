import { describe, expect, it } from 'vitest';
import { opHetSpoor } from './stappen';

describe('opHetSpoor', () => {
  it('makes what is done past, the first open row current and the rest future', () => {
    const rijen = opHetSpoor([{ gedaan: true }, { gedaan: false }, { gedaan: false }]);
    expect(rijen.map((r) => r.status)).toEqual(['past', 'current', 'future']);
    expect(rijen.map((r) => r.positie)).toEqual(['first', 'between', 'last']);
  });

  it('has no current row when everything is done', () => {
    expect(opHetSpoor([{ gedaan: true }, { gedaan: true }]).map((r) => r.status)).toEqual(['past', 'past']);
  });

  it('draws no track for a single row', () => {
    expect(opHetSpoor([{ gedaan: false }])[0]).toMatchObject({ status: 'current', positie: 'only' });
  });

  it('keeps what each row holds', () => {
    expect(opHetSpoor([{ gedaan: true, tekst: 'Aanvraag' }])[0]?.tekst).toBe('Aanvraag');
  });
});
