// @vitest-environment node
import { describe, expect, it } from 'vitest';
import { inDeWeg, lopendMelding } from './eenLopend';
import type { Gram, Stand } from './types';

// A made-up case: applications under `regeling#2`, with a period in `tijdvak`.
const casus = { artikel: 'regeling#2' };
const gram = (id: string, fields: Record<string, unknown>, basis = 'regeling#2'): Gram => ({ id, kind: 'AANVRAAG', basis, recorded_on: '2026-10-13', recording_actor: 'uitvoerder', fields });
const a = gram('a', { tijdvak: 2027 });
const b = gram('b', { tijdvak: '2028' });
const bezwaar = gram('z', { tijdvak: 2029 }, 'algemene_wet#6:4');
const stand = (antwoorden: Stand['antwoorden']): Stand => ({ rollen: { a: 'indiening', b: 'indiening', z: 'indiening', d: 'besluit' }, herroepen: {}, antwoorden });
const open = stand({ a: { soort: 'open' }, b: { soort: 'open' }, z: { soort: 'open' } });

describe('inDeWeg', () => {
  it('finds nothing without the rule, and any application that waits with it', () => {
    expect(inDeWeg(undefined, casus, [a], open)).toBeUndefined();
    expect(inDeWeg(null, casus, [a], open)).toBeUndefined();
    expect(inDeWeg({ na_besluit: 'allow' }, casus, [a, b], open)).toBe(a);
    expect(inDeWeg({ na_besluit: 'allow' }, casus, [], open)).toBeUndefined();
    // Another submission than the case's own application, such as an objection, is in nobody's way.
    expect(inDeWeg({ na_besluit: 'allow' }, casus, [bezwaar], open)).toBeUndefined();
    // Nor is a record under the article that is no submission.
    expect(inDeWeg({ na_besluit: 'allow' }, casus, [gram('d', {})], stand({}))).toBeUndefined();
  });

  it('holds only the same period against a new application, a number and its text alike', () => {
    const regel = { per: ['tijdvak'], na_besluit: 'allow' as const };
    expect(inDeWeg(regel, casus, [a, b], open, { tijdvak: 2027 })).toBe(a);
    expect(inDeWeg(regel, casus, [a, b], open, { tijdvak: ' 2027 ' })).toBe(a);
    expect(inDeWeg(regel, casus, [a, b], open, { tijdvak: 2028 })).toBe(b);
    expect(inDeWeg(regel, casus, [a, b], open, { tijdvak: 2029 })).toBeUndefined();
    // While the period is not known, nothing stands in the way yet.
    expect(inDeWeg(regel, casus, [a, b], open, {})).toBeUndefined();
    expect(inDeWeg(regel, casus, [a, b], open, { tijdvak: ' ' })).toBeUndefined();
    // Every field of `per` has to be the same.
    const twee = { per: ['tijdvak', 'soort'], na_besluit: 'allow' as const };
    const c = gram('a', { tijdvak: 2027, soort: 'x' });
    expect(inDeWeg(twee, casus, [c], open, { tijdvak: 2027, soort: 'x' })).toBe(c);
    expect(inDeWeg(twee, casus, [c], open, { tijdvak: 2027, soort: 'y' })).toBeUndefined();
  });

  it('lets a decided application pass, unless the UI spec refuses then too', () => {
    const besloten = stand({ a: { soort: 'besloten', besluit: 'd' } });
    expect(inDeWeg({ na_besluit: 'allow' }, casus, [a], besloten)).toBeUndefined();
    expect(inDeWeg({ na_besluit: 'refuse' }, casus, [a], besloten)).toBe(a);
    // Revoked with a new decision to follow: it waits again.
    const opnieuw = stand({ a: { soort: 'vervallen', besluit: 'd', door: 'u', na: 'u' } });
    expect(inDeWeg({ na_besluit: 'allow' }, casus, [a], opnieuw)).toBe(a);
    // Revoked for good, such as withdrawn by the authority: decided on.
    const vervallen = stand({ a: { soort: 'vervallen', besluit: 'd', door: 'i' } });
    expect(inDeWeg({ na_besluit: 'allow' }, casus, [a], vervallen)).toBeUndefined();
  });
});

describe('lopendMelding', () => {
  it('takes the text of the UI spec with the values of the application, or the words of the screen', () => {
    expect(lopendMelding({ na_besluit: 'allow', melding: 'Al aangevraagd voor {tijdvak}.' }, a, open)).toBe('Al aangevraagd voor 2027.');
    // A field the application does not hold leaves a hole: the screen's own words then.
    expect(lopendMelding({ na_besluit: 'allow', melding: 'Al aangevraagd voor {jaar}.' }, a, open)).toMatch(/^U hebt al een aanvraag lopen/);
    expect(lopendMelding({ na_besluit: 'refuse' }, a, stand({ a: { soort: 'besloten', besluit: 'd' } }))).toMatch(/^U hebt deze aanvraag al eerder gedaan/);
  });
});
