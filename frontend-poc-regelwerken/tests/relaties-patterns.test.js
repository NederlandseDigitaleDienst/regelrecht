// The pattern grammar engine: deterministic readings by fixed formulations, each resting on a
// convention whose text says so. A fixture grammar here; the real one rests on the
// Aanwijzingen voor de regelgeving.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import * as yaml from 'js-yaml';
import { describe, expect, it } from 'vitest';
import { compileForm, loadGrammar, readTexts, sentencesOf, unfoundedPatterns, grammarDigest } from '../src/relaties/patterns.js';

const GRAMMAR = `
taal: nl
bron: voorbeeldbron
patronen:
  - id: is-bevoegd-tot
    bron: '1.1'
    citaat: is bevoegd tot
    vorm: '{houder} is bevoegd tot {handeling}'
    positie: bevoegdheid
    zekerheid: hoog
  - id: losse-kan
    bron: '1.2'
    citaat: kan
    vorm: '{houder} kan {handeling}'
    positie: null
    zekerheid: onbeslist
`;

const SOURCE = {
  aanwijzingen: [
    { nummer: '1.1', tekst: 'Een bevoegdheid wordt toegekend met: [orgaan] is bevoegd tot [handeling].' },
    { nummer: '1.2', tekst: 'Het woord kan wordt gebruikt voor een bevoegdheid of een mogelijkheid.' },
  ],
};

const FILE = {
  content: `
$id: voorbeeld_regeling
articles:
  - number: '1'
    text: |-
      1. De voorzitter is bevoegd tot het sluiten van de vergadering.
      2. De secretaris kan een verslag maken.
  - number: '2'
    text: Dit artikel kent geen formule.
`,
};

describe('the pattern grammar', () => {
  const grammar = loadGrammar(GRAMMAR);

  it('reads a fixed formula as a position, and leaves a loose "kan" undecided', () => {
    const readings = readTexts([FILE], grammar);
    expect(readings.map((r) => `${r.artikel}:${r.patroon}:${r.positie}:${r.zekerheid}:${r.houder}`)).toEqual([
      '1:is-bevoegd-tot:bevoegdheid:hoog:De voorzitter',
      '1:losse-kan:null:onbeslist:De secretaris',
    ]);
    expect(readings[0].handeling).toBe('het sluiten van de vergadering');
    expect(readings[0].ground).toEqual({ element: 'patroon', path: 'voorbeeldbron#1.1/is-bevoegd-tot' });
  });

  it('splits an article into sentences and members', () => {
    expect(sentencesOf('1. Eerste lid. 2. Tweede lid; met een tweede zin.')).toEqual(['1. Eerste lid.', '2. Tweede lid;', 'met een tweede zin.']);
  });

  it('matches whole words only', () => {
    expect(compileForm('{houder} kan {handeling}').test('De Kantonrechter beslist')).toBe(false);
  });

  it('rests every pattern on what its convention says, and finds the one that does not', () => {
    expect(unfoundedPatterns(grammar, SOURCE)).toEqual([]);
    const wrong = loadGrammar(GRAMMAR.replace("citaat: is bevoegd tot", "citaat: is gerechtigd tot"));
    expect(unfoundedPatterns(wrong, SOURCE)).toEqual(['is-bevoegd-tot']);
  });

  it('refuses a pattern without a position that claims certainty', () => {
    expect(() => loadGrammar(GRAMMAR.replace('zekerheid: onbeslist', 'zekerheid: hoog'))).toThrow(/onbeslist/);
  });

  it('gives the same readings and digest whatever the file order', async () => {
    const other = { content: FILE.content.replace('voorbeeld_regeling', 'andere_regeling') };
    expect(readTexts([other, FILE], grammar)).toEqual(readTexts([FILE, other], grammar));
    expect(await grammarDigest(loadGrammar(GRAMMAR))).toBe(await grammarDigest(grammar));
  });

  it('names no language word and no term of a branch of law in its code', () => {
    const code = readFileSync(resolve(import.meta.dirname, '../src/relaties/patterns.js'), 'utf8')
      .split('\n')
      .filter((line) => !line.trim().startsWith('//'))
      .join('\n')
      .toLowerCase();
    for (const word of ['aanvraag', 'beschikking', 'belanghebbende', 'bezwaar', 'awb', 'orgaan', 'bevoegd tot', "'kan'"]) {
      expect(code, word).not.toContain(word);
    }
  });
});

describe('the grammar for Dutch regulation, on the Aanwijzingen voor de regelgeving', () => {
  const root = resolve(import.meta.dirname, '../..');
  const grammar = loadGrammar(readFileSync(resolve(import.meta.dirname, '../src/relaties/patronen-nl.yaml'), 'utf8'));
  const source = yaml.load(readFileSync(resolve(root, 'corpus-poc/bronnen/aanwijzingen-voor-de-regelgeving/2024-07-01.yaml'), 'utf8'));
  const one = (sentence) => ({ content: `$id: t\narticles:\n  - number: '1'\n    text: ${JSON.stringify(sentence)}\n` });

  it('rests every pattern on words its aanwijzing actually says', () => {
    expect(unfoundedPatterns(grammar, source)).toEqual([]);
  });

  it.each(grammar.patterns.map((p) => [p.id, p]))('pattern %s reads its example and not its counterexample', (_, p) => {
    const own = readTexts([one(p.voorbeeld)], grammar).filter((r) => r.patroon === p.id);
    expect(own, p.voorbeeld).toHaveLength(1);
    expect(readTexts([one(p.tegenvoorbeeld)], grammar).filter((r) => r.patroon === p.id), p.tegenvoorbeeld).toEqual([]);
  });

  it('lets a fixed formula supersede a loose "kan" in the same sentence', () => {
    const readings = readTexts([one('Het college kan nadere regels stellen over de wijze van indienen.')], grammar);
    expect(readings.map((r) => r.patroon)).toEqual(['nadere-regels-stellen']);
  });
});
