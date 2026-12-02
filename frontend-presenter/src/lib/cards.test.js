import { describe, expect, it } from 'vitest';
import { bodyBlocks } from './slideDoc.js';
import { cardSet, groupCards } from './cards.js';

const src = `---
kind: kaarten
---

# Titel

Inleiding

## Een
tekst een

### Label
## Twee

---

## Drie
`;

describe('groupCards', () => {
  it('makes a card per ## heading, a label from ###, and rows at ---', () => {
    const { intro, rows } = groupCards(bodyBlocks(src).slice(1));
    expect(intro.map((b) => b.token.type)).toEqual(['paragraph']);
    expect(rows.map((r) => r.map((c) => c.heading.token.text))).toEqual([['Een', 'Twee'], ['Drie']]);
    expect(rows[0][0].body.map((b) => b.token.text)).toEqual(['tekst een']);
    expect(rows[0][1].label.token.text).toBe('Label');
    expect(rows[0][0].label).toBeNull();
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
