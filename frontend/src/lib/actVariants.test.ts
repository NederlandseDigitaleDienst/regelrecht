import { describe, it, expect } from 'vitest';
import { readFileSync } from 'node:fs';
import path from 'node:path';
import * as yaml from 'js-yaml';
import { AWB_VARIANTS, declaredIn, variantOptions } from './actVariants';
import type { LawDocument } from './lawFormat';

// AWB_VARIANTS is a copy of what the Awb declares under BESLUIT. This test
// reads the Awb from the corpus, so the copy cannot drift from it.
const AWB_SOURCE = path.resolve(
  import.meta.dirname,
  '../../../corpus/regulation/nl/wet/algemene_wet_bestuursrecht/2026-01-01.yaml',
);

describe('AWB_VARIANTS', () => {
  it('equals the variants the Awb in the corpus declares under BESLUIT', () => {
    const awb = yaml.load(readFileSync(AWB_SOURCE, 'utf8')) as LawDocument;
    const declared = (awb.articles ?? []).flatMap((a) => declaredIn(a, 'BESLUIT'));
    expect([...declared].sort()).toEqual([...AWB_VARIANTS].sort());
  });
});

describe('variantOptions', () => {
  it('offers no variant for an act without a kind', () => {
    expect(variantOptions({ articles: [] }, undefined)).toEqual([]);
  });
});
