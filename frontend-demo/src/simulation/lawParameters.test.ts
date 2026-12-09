import { describe, expect, it } from 'vitest';
import * as yaml from 'js-yaml';
import { applyOverrides, definitionKind, effectiveOverrides, overridableDefinitions } from './lawParameters';

const DOC = {
  $id: 'test',
  articles: [
    { number: '1', machine_readable: { definitions: { drempelinkomen: 3700000, percentage_alleenstaand: 0.01896, naam: 'x', lijst: [1, 2] } } },
    { number: '2', machine_readable: { definitions: { drempelinkomen: 3700000, maximum_vermogen: 14000000 } } },
    { number: '3', text: 'geen machine_readable' },
  ],
};

describe('overridableDefinitions', () => {
  it('lists numeric definitions once, with their article', () => {
    const defs = overridableDefinitions(DOC);
    expect(defs.map((d) => d.key)).toEqual(['drempelinkomen', 'percentage_alleenstaand', 'maximum_vermogen']);
    expect(defs[0]).toEqual({ key: 'drempelinkomen', value: 3700000, article: '1', kind: 'eurocent' });
  });

  it('copes with a document without articles', () => {
    expect(overridableDefinitions({})).toEqual([]);
    expect(overridableDefinitions(null)).toEqual([]);
  });
});

describe('a structured definition', () => {
  const STRUCTURED = {
    $id: 'test',
    articles: [
      {
        number: '1',
        machine_readable: {
          definitions: { maximum: { value: 29067, type: 'amount' }, tekst: { value: 'x', type: 'string' }, factor: 0.5 },
        },
      },
    ],
  };

  it('is listed with the number it holds', () => {
    expect(overridableDefinitions(STRUCTURED)).toEqual([
      { key: 'maximum', value: 29067, article: '1', kind: 'eurocent' },
      { key: 'factor', value: 0.5, article: '1', kind: 'percentage' },
    ]);
  });

  it('keeps its type when its value is overridden', () => {
    const out = yaml.load(applyOverrides(STRUCTURED, { maximum: 30000, tekst: 5, factor: 0.25 })) as typeof STRUCTURED;
    expect(out.articles[0]?.machine_readable.definitions).toEqual({
      maximum: { value: 30000, type: 'amount' },
      tekst: { value: 'x', type: 'string' },
      factor: 0.25,
    });
    expect(STRUCTURED.articles[0]?.machine_readable.definitions.maximum.value).toBe(29067);
    expect(effectiveOverrides(STRUCTURED, { maximum: 29067, factor: 0.25 })).toEqual({ factor: 0.25 });
  });
});

describe('applyOverrides', () => {
  it('rewrites the definition in every article that has it and leaves the original alone', () => {
    const text = applyOverrides(DOC, { drempelinkomen: 4000000, onbekend: 1, naam: 5, percentage_alleenstaand: 'x' });
    // The dumped copy of DOC: its first two articles carry definitions.
    const out = yaml.load(text) as { articles: Array<{ machine_readable: { definitions: Record<string, unknown> } }> };
    const defsAt = (i: number): Record<string, unknown> => {
      const article = out.articles[i];
      if (!article) throw new Error(`no article ${i}`);
      return article.machine_readable.definitions;
    };
    expect(defsAt(0).drempelinkomen).toBe(4000000);
    expect(defsAt(1).drempelinkomen).toBe(4000000);
    expect(defsAt(0).naam).toBe('x');
    expect(defsAt(0).percentage_alleenstaand).toBe(0.01896);
    expect(defsAt(0).onbekend).toBeUndefined();
    expect(DOC.articles[0]?.machine_readable?.definitions.drempelinkomen).toBe(3700000);
  });
});

describe('effectiveOverrides', () => {
  it('keeps only known keys whose value differs from the law', () => {
    expect(effectiveOverrides(DOC, { drempelinkomen: 3700000, maximum_vermogen: 1, onbekend: 2, naam: 3 })).toEqual({ maximum_vermogen: 1 });
    expect(effectiveOverrides(DOC, undefined)).toEqual({});
  });
});

describe('definitionKind', () => {
  it('decides a declared definition by its declaration, not its name', () => {
    // A name the guess reads as a plain number, declared money.
    expect(definitionKind('basisbeurs_uit', 28800, { value: 28800, type: 'amount' })).toBe('eurocent');
    // An older schema's eurocent on an amount, and on a number, is money too.
    expect(definitionKind('kortingsdeler', 50, { value: 50, type: 'amount', type_spec: { unit: 'eurocent' } })).toBe('eurocent');
    expect(definitionKind('grens', 50, { value: 50, type: 'number', type_spec: { unit: 'eurocent' } })).toBe('eurocent');
    // A name the guess reads as money, declared a share or a count.
    expect(definitionKind('tarief', 21, { value: 21, type: 'number', type_spec: { unit: 'percentage' } })).toBe('percentage');
    expect(definitionKind('drempel', 0.05, { value: 0.05, type: 'number', type_spec: { unit: 'ratio' } })).toBe('percentage');
    expect(definitionKind('maximum_aantal', 1000, { value: 1000, type: 'number' })).toBe('number');
    expect(definitionKind('drempel_dagen', 365, { value: 365, type: 'number', type_spec: { unit: 'days' } })).toBe('number');
    // `euro` is refused by the engine and is no amount in eurocents.
    expect(definitionKind('drempel', 25000, { value: 25000, type: 'number', type_spec: { unit: 'euro' } })).toBe('number');
  });

  it('guesses only for a definition without a declaration', () => {
    expect(definitionKind('drempelinkomen', 3700000, 3700000)).toBe('eurocent');
    expect(definitionKind('drempelinkomen', 3700000, { value: 3700000 })).toBe('eurocent');
    expect(definitionKind('drempelinkomen', 3700000, { value: 3700000, description: 'x' })).toBe('eurocent');
  });

  it('guesses percentages, amounts and plain numbers', () => {
    expect(definitionKind('percentage_alleenstaand', 0.018)).toBe('percentage');
    expect(definitionKind('drempelinkomen', 3700000)).toBe('eurocent');
    expect(definitionKind('vrijstellingsdrempel_m2', 50)).toBe('number');
    expect(definitionKind('minimale_leeftijd', 18)).toBe('number');
  });
});
