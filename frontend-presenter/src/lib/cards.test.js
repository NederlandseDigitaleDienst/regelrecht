import { describe, expect, it } from 'vitest';
import { bodyBlocks } from './slideDoc.js';
import { cardSet, groupCards } from './cards.js';

const group = (body) => groupCards(bodyBlocks(`---\nkind: kaarten\n---\n\n${body}`));
const texts = (blocks) => blocks.map((b) => b.token.text);

describe('groupCards', () => {
  it('makes a card per ## heading, a label from ###, and rows at ---', () => {
    const rows = group('Inleiding\n\n## Een\n\ntekst een\n\n### Label\n## Twee\n\n---\n\n## Drie\n');
    expect(texts(rows[0].lead)).toEqual(['Inleiding']);
    expect(rows.map((r) => r.cards.map((c) => c.heading.token.text))).toEqual([['Een', 'Twee'], ['Drie']]);
    expect(texts(rows[0].cards[0].body)).toEqual(['tekst een']);
    expect(rows[0].cards[1].label.token.text).toBe('Label');
    expect(rows[0].cards[0].label).toBeNull();
  });

  it('keeps a ### that no ## follows', () => {
    const rows = group('## Een\n\n### Los\n\ntekst\n\n### Eind\n');
    expect(texts(rows[0].cards[0].body)).toEqual(['Los', 'tekst', 'Eind']);
  });

  it('keeps a ### right before --- and text between rows', () => {
    const rows = group('## Een\n\n### Weg?\n\n---\n\nTussen\n\n## Twee\n');
    expect(texts(rows[0].cards[0].body)).toEqual(['Weg?']);
    expect(texts(rows[1].lead)).toEqual(['Tussen']);
    expect(rows[1].cards[0].heading.token.text).toBe('Twee');
  });

  it('keeps the first of two labels in a row', () => {
    const rows = group('### L1\n### L2\n## Kaart\n');
    expect(texts(rows[0].lead)).toEqual(['L1']);
    expect(rows[0].cards[0].label.token.text).toBe('L2');
  });
});

describe('cardSet', () => {
  it('accepts a number, a list or nothing', () => {
    expect([...cardSet(2)]).toEqual([2]);
    expect([...cardSet([1, '3'])]).toEqual([1, 3]);
    expect([...cardSet(undefined)]).toEqual([]);
    expect([...cardSet('x')]).toEqual([]);
  });
});
