import { describe, it, expect } from 'vitest';
import { kindOwner, variantOptions } from './actVariants';
import type { LawDocument } from './lawFormat';

// A fictional general rulework that declares BESLUIT with two variants, in
// two articles, the second adding one with `extends`.
const ALGEMENE_WET: LawDocument = {
  $id: 'fictieve_algemene_wet',
  articles: [
    { number: '1', machine_readable: { act_kinds: [{ kind: 'BESLUIT', variants: ['AFWIJZING'] }, { kind: 'AANVRAAG' }] } },
    { number: '2', machine_readable: { act_kinds: [{ extends: 'BESLUIT', variants: ['GOEDKEURING'] }] } },
  ],
};

describe('variantOptions', () => {
  it('offers the variants a loaded rulework declares for the kind, in full', () => {
    const law: LawDocument = {
      $id: 'fictieve_regeling',
      articles: [{ number: '1', machine_readable: { act_kinds: [{ extends: 'fictieve_algemene_wet#BESLUIT', variants: ['VERLENGING'] }] } }],
    };
    expect(variantOptions(law, 'fictieve_algemene_wet#BESLUIT', null, [ALGEMENE_WET])).toEqual([
      'VERLENGING',
      'fictieve_algemene_wet#AFWIJZING',
      'fictieve_algemene_wet#GOEDKEURING',
    ]);
  });

  it('offers the variants short in the rulework that declares them', () => {
    expect(variantOptions(ALGEMENE_WET, 'BESLUIT', null, [ALGEMENE_WET])).toEqual(['AFWIJZING', 'GOEDKEURING']);
  });

  it('offers no variant of another kind', () => {
    const law: LawDocument = { $id: 'fictieve_regeling', articles: [] };
    expect(variantOptions(law, 'fictieve_algemene_wet#AANVRAAG', null, [ALGEMENE_WET])).toEqual([]);
    // The rulework's own BESLUIT is not the general one's.
    expect(variantOptions(law, 'BESLUIT', null, [ALGEMENE_WET])).toEqual([]);
  });

  it('offers only its own variants when the rulework that declares the kind is not loaded', () => {
    const law: LawDocument = {
      $id: 'fictieve_regeling',
      articles: [{ number: '1', machine_readable: { act_kinds: [{ extends: 'fictieve_wet#BESLUIT', variants: ['VERLENGING'] }] } }],
    };
    expect(variantOptions(law, 'fictieve_wet#BESLUIT')).toEqual(['VERLENGING']);
  });

  it('offers no variant for an act without a kind', () => {
    expect(variantOptions({ articles: [] }, undefined)).toEqual([]);
  });
});

describe('kindOwner', () => {
  it('is the rulework a full name names', () => {
    expect(kindOwner('fictieve_algemene_wet#BESLUIT')).toBe('fictieve_algemene_wet');
  });
});
