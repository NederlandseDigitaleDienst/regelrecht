import { describe, expect, it } from 'vitest';
import { ADDED, LAW_WITHOUT_LEAD, OPEN, REGULATIONS, STAGES, STATUTE, comparisonSlides, enrichment, growth } from './slides';
import { LAYER_ORDER } from '../../../docs/src/comparison/layer-sources';
import { DEFAULT_LOCALE, adoptLocale, t } from '../i18n/index.js';

// The slides hold no sentences of their own: every text is a dictionary key.
// A key that is missing renders as its own name, on a screen in front of an
// audience, so these tests ask for every key the slides build from a name or
// a number. Dutch is enough: i18n.test.ts holds the other dictionaries to the
// same keys.

const LANGS = ['regelrecht', 'catala', 'openfisca'];

function keysTheSlidesAsk(): string[] {
  const keys = ['vgl.start', 'vgl.run.button', 'vgl.run.agree', 'vgl.run.live', 'vgl.run.computing', 'vgl.outside.none', 'vgl.outside.edit', 'vgl.outside.caller'];
  for (const step of LAYER_ORDER) {
    keys.push(`vgl.law.${step}.title`);
    if (!LAW_WITHOUT_LEAD.includes(step)) keys.push(`vgl.law.${step}.lead`);
    keys.push(`vgl.code.${step}.title`);
    for (const lang of LANGS) keys.push(`vgl.code.${step}.${lang}`);
    STATUTE[step].forEach((_, n) => keys.push(`vgl.law.${step}.${n}.gloss`));
  }
  for (const a of ADDED) keys.push(`vgl.features.added.${a.key}`);
  for (const o of OPEN) keys.push(`vgl.features.open.${o.key}`);
  REGULATIONS.forEach((_, n) => keys.push(`vgl.case.${n + 1}.does`));
  for (const lang of LANGS) keys.push(`vgl.tally.gives.${lang}`);
  for (const step of LAYER_ORDER) keys.push(`vgl.tally.adds.${step}`);
  for (const n of [1, 2]) keys.push(`vgl.invite.line.${n}`);
  for (const part of ['harvested', 'harvested.note', 'enriched', 'enriched.note']) keys.push(`vgl.enrich.${part}`);
  for (const stage of STAGES) for (const part of ['name', 'does', 'gate']) keys.push(`vgl.method.${stage}.${part}`);
  return keys;
}

describe('the comparison slides', () => {
  it('have every text they ask for', () => {
    adoptLocale(DEFAULT_LOCALE);
    const missing = keysTheSlidesAsk().filter((key) => t(key, { n: 1, total: 3 }) === key);
    expect(missing).toEqual([]);
    for (const slide of comparisonSlides(t)) {
      for (const text of [slide.overline, slide.title, slide.lead, ...(slide.lines ?? []), ...(slide.bullets ?? [])]) {
        if (text !== undefined) expect(text).not.toMatch(/^vgl\./);
      }
    }
  });

  it('walk each step as the law first and the code after it', () => {
    const kinds = comparisonSlides((key: string) => key).map((s) => (s.comparison ? `${s.comparison.type}${'step' in s.comparison ? `:${s.comparison.step}` : ''}` : s.kind));
    expect(kinds).toEqual(['section', 'statement', 'statement', 'statement', 'enrich', 'method', 'growth', 'features', 'case', 'law:open', 'code:open', 'code:open', 'code:open', 'code:open', 'law:awb', 'code:awb', 'law:vw', 'code:vw', 'tally', 'film', 'statement', 'invite', 'statement']);
  });

  it('quote the statute in Dutch: the Dutch gloss is the statute itself', () => {
    adoptLocale(DEFAULT_LOCALE);
    for (const step of LAYER_ORDER) {
      STATUTE[step].forEach((quote, n) => {
        expect(t(`vgl.law.${step}.${n}.gloss`)).toBe(quote.text);
      });
    }
  });
});

describe('growth', () => {
  it('puts the translated names into the yaml and keeps the operations', () => {
    const t = (key: string) => `<${key}>`;
    const { before, after } = growth(t);
    expect(before).toContain('construct: <vgl.growth.construct>');
    expect(after).toContain('collection: $<vgl.growth.id.collection>');
    expect(after).toContain('- $<vgl.growth.id.item>.<vgl.growth.id.income>');
    expect(after).toMatch(/combine: ADD$/);
  });
});

describe('enrichment', () => {
  it('shows one article twice: the enriched version adds only its machine-readable part', () => {
    const { harvested, enriched } = enrichment();
    expect(harvested).toMatch(/^- number: '4'\n/);
    expect(harvested).toContain('Onze Minister stelt');
    expect(harvested).not.toContain('machine_readable');
    expect(enriched.startsWith(harvested + '\n  machine_readable:')).toBe(true);
    expect(enriched).toContain('delegated_to: minister');
    expect(enriched).toMatch(/execution: …$/);
  });
});
