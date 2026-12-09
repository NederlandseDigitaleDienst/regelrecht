// One list of findings per round: the weight decides the handling, whatever layer found it.
import { describe, expect, it } from 'vitest';
import { countsOf, findingsOf } from '../src/testbaan/findings.js';
import { roundBlockers } from '../src/testbaan/words.js';

const round = (over = {}) => ({
  round: { nummer: 1 },
  scenarios: [{ name: 'Groen', ok: true }],
  coverage: { blindSpots: [] },
  relations: { findings: [] },
  ...over,
});

describe('findings of a round', () => {
  it('weighs a red scenario as a fout, a blind spot as a gat, and keeps a question a question', () => {
    const r = round({
      scenarios: [{ name: 'Rood', ok: false, failedStep: 'Then output "x" equals 1' }],
      coverage: { blindSpots: [{ kind: 'nooit-geraakt', law: 'w', article: '3', what: 'Artikel 3' }, { kind: 'zonder-logica', law: 'w', article: '2', what: 'Artikel 2' }] },
      relations: { findings: [{ layer: 'relationeel', weight: 'vraag', kind: 'correlatief-ontbreekt', anchor: 'w#4|a|bevoegdheid|b', text: 'Een vraag.' }] },
    });
    const f = findingsOf(r);
    expect(f.map((x) => `${x.weight}:${x.layer}:${x.kind}`)).toEqual([
      'fout:dynamisch:rood',
      'gat:dynamisch:nooit-geraakt',
      'gat:structureel:zonder-logica',
      'vraag:relationeel:correlatief-ontbreekt',
    ]);
    expect(countsOf(f)).toEqual({ fout: 1, gat: 2, vraag: 1 });
  });

  it('does not hold the keuring back for a question of law, and does for a relational fout', () => {
    const question = { layer: 'relationeel', weight: 'vraag', kind: 'correlatief-ontbreekt', anchor: 'a', text: 'Een vraag.' };
    const conflict = { layer: 'relationeel', weight: 'fout', kind: 'tegenstrijdig', anchor: 'b', text: 'Tegenstrijdig.' };
    expect(roundBlockers(round({ relations: { findings: [question] } }))).toEqual([]);
    expect(roundBlockers(round({ relations: { findings: [question, conflict] } }))).toEqual(['Tegenstrijdig.']);
  });

  it('is the same list whatever order the parts come in', () => {
    const spots = [{ kind: 'niet-getoetst', law: 'b', article: '1', what: 'x' }, { kind: 'niet-getoetst', law: 'a', article: '1', what: 'y' }];
    const one = findingsOf(round({ coverage: { blindSpots: spots } }));
    const two = findingsOf(round({ coverage: { blindSpots: [...spots].reverse() } }));
    expect(two).toEqual(one);
  });
});
