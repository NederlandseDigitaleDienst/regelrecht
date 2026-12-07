import { describe, expect, it } from 'vitest';
import { readerAction, readersOfArticle, type LawReader } from './lawReaders';

const model = {
  open_terms: [{ id: 'opslag' }],
  execution: { output: [{ name: 'premie', type: 'amount' }] },
};

function reader(over: Partial<LawReader>): LawReader {
  return { law_id: 'andere_wet', article: '7', target: '', kind: 'source_output', ...over };
}

describe('readersOfArticle', () => {
  it('keeps a reader of an output the article declares', () => {
    const readers = [reader({ target: 'premie' }), reader({ target: 'iets_anders' })];
    expect(readersOfArticle(readers, '2', model)).toEqual([readers[0]]);
  });

  it('keeps a reader that names the article, also from an entry under it', () => {
    const readers = [
      reader({ kind: 'source_article', target_article: '2' }),
      reader({ kind: 'source_article', target_article: '20' }),
    ];
    expect(readersOfArticle(readers, '2', null)).toEqual([readers[0]]);
    expect(readersOfArticle(readers, '2.1', null)).toEqual([readers[0]]);
  });

  it('matches an open term against the open terms and not the outputs', () => {
    const readers = [
      reader({ kind: 'implements', target: 'opslag' }),
      reader({ kind: 'implements', target: 'premie' }),
    ];
    expect(readersOfArticle(readers, '2', model)).toEqual([readers[0]]);
  });

  it('finds nothing for an article without a model that nobody names', () => {
    expect(readersOfArticle([reader({ target: 'premie' })], '3', undefined)).toEqual([]);
  });
});

describe('readerAction', () => {
  it('says what each kind of reader does', () => {
    expect(readerAction(reader({ target: 'premie' }))).toBe('Leest de uitkomst premie');
    expect(readerAction(reader({ kind: 'source_article', target_article: '2' }))).toBe(
      'Gebruikt het besluit van artikel 2',
    );
    expect(readerAction(reader({ kind: 'source_projection', target_article: '2' }))).toBe(
      'Leest de projectie van artikel 2',
    );
    expect(readerAction(reader({ kind: 'implements', target: 'opslag' }))).toBe('Vult de open term opslag in');
    expect(readerAction(reader({ kind: 'overrides', target: 'premie', target_article: '2' }))).toBe(
      'Vervangt de uitkomst premie van artikel 2',
    );
    expect(readerAction(reader({ kind: 'nieuw_soort' }))).toBe('Verwijst naar dit regelwerk');
  });
});
