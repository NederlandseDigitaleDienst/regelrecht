import { readFileSync } from 'fs';
import { load } from 'js-yaml';
import { describe, expect, it } from 'vitest';
import { awbStap, indieningenUitWet } from './awbStap.js';

// The Awb of the corpus, as the choice screen reads it before a case loads.
const awb = load(
  readFileSync(new URL('../../../../corpus/regulation/nl/wet/algemene_wet_bestuursrecht/2026-01-01.yaml', import.meta.url), 'utf8'),
);

describe('awbStap', () => {
  it('takes the kind of a submission from the law, not from the chain of the page', () => {
    const indieningen = indieningenUitWet([awb]);
    expect(indieningen.map((i) => [i.artikel, i.soort])).toEqual([
      ['algemene_wet_bestuursrecht#7:11', 'BEZWAAR'],
      ['algemene_wet_bestuursrecht#8:70', 'BEROEP'],
    ]);
    const casus = { artikel: 'wet#1', indieningen };
    expect(awbStap({ stap: 'indienen', artikel: 'wet#1' }, {}, casus)).toBe('aanvraag');
    expect(awbStap({ stap: 'indienen', artikel: 'algemene_wet_bestuursrecht#7:11', verwijst_naar: 'b' }, { b: 'besluit' }, casus)).toBe('bezwaar');
    // Without the law there is no kind to read, and the page plays no form.
    expect(awbStap({ stap: 'indienen', artikel: 'algemene_wet_bestuursrecht#7:11', verwijst_naar: 'b' }, { b: 'besluit' }, { artikel: 'wet#1' })).toBeNull();
  });
});
