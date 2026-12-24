import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { articleLabel, articleReference, articleShortLabel, isAnnexNumber } from './articleLabel';

// The harvester tests its own version of the rule on the same file.
const numbers = JSON.parse(
  readFileSync(
    path.resolve(import.meta.dirname, '../../../packages/harvester/tests/fixtures/entry-numbers.json'),
    'utf8',
  ),
) as { annexes: string[]; articles: string[] };

describe('articleLabel', () => {
  it.each([...numbers.articles, 7])('calls "%s" an article', (number) => {
    expect(isAnnexNumber(number)).toBe(false);
    expect(articleLabel(number)).toBe(`Artikel ${number}`);
    expect(articleReference(number)).toBe(`artikel ${number}`);
    expect(articleShortLabel(number)).toBe(`Art. ${number}`);
  });

  it.each(numbers.annexes)('uses the name of "%s" as it is', (number) => {
    expect(isAnnexNumber(number)).toBe(true);
    expect(articleLabel(number)).toBe(number);
    expect(articleReference(number)).toBe(`b${number.slice(1)}`);
    expect(articleShortLabel(number)).toBe(number);
  });

  it('leaves the number out when there is none', () => {
    expect(articleReference(undefined)).toBe('artikel ');
  });
});
