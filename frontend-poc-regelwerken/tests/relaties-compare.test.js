// The relational layer: Hohfeld's tables, stand-off annotations read in the text, and the
// comparison of those with relations derived from the model. The derived relations here are
// hand-made fixtures in the shared contract; the derive step is tested on its own.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import * as yaml from 'js-yaml';
import { CORRELATIVE, LABELS, OPPOSITE, POSITIONS, correlativeOf } from '../src/relaties/hohfeld.js';
import { annotationsDigest, checkAnchors, loadAnnotations } from '../src/relaties/annotations.js';
import { compareRelations, findingsDigest } from '../src/relaties/compare.js';

const src = resolve(import.meta.dirname, '../src/relaties');
const corpus = resolve(import.meta.dirname, '../../corpus-poc/regelwerken');

function packageFiles(slug) {
  const dir = resolve(corpus, slug);
  const pakket = yaml.load(readFileSync(resolve(dir, 'pakket.yaml'), 'utf8'));
  return {
    files: pakket.regelwerken.map((r) => ({ path: r.pad, content: readFileSync(resolve(dir, r.pad), 'utf8') })),
    annotations: loadAnnotations(readFileSync(resolve(dir, 'relaties.yaml'), 'utf8')),
  };
}

const AUTHORITY = 'bestuursorgaan:college van burgemeester en wethouders';
const rel = (holder, position, counterparty, act, element = 'regelwerk', path = act) => ({
  holder,
  position,
  counterparty,
  act,
  ground: { element, path },
});
/** A relation together with its correlative, as the derive step emits them. */
const closed = (...relations) => relations.flatMap((r) => [r, correlativeOf(r)]);

describe('hohfeld', () => {
  it('has eight positions, each with a label and an explanation', () => {
    expect(POSITIONS).toHaveLength(8);
    for (const p of POSITIONS) {
      expect(LABELS[p].label).toBeTruthy();
      expect(LABELS[p].uitleg).toBeTruthy();
    }
  });

  it('makes CORRELATIVE and OPPOSITE involutions without fixed points', () => {
    for (const table of [CORRELATIVE, OPPOSITE]) {
      expect(Object.keys(table).sort()).toEqual([...POSITIONS].sort());
      for (const p of POSITIONS) {
        expect(table[p]).not.toBe(p);
        expect(table[table[p]]).toBe(p);
      }
    }
  });

  it('keeps the correlative and the opposite of a position apart', () => {
    for (const p of POSITIONS) expect(CORRELATIVE[p]).not.toBe(OPPOSITE[p]);
  });

  it('returns the relation itself after taking the correlative twice', () => {
    for (const p of POSITIONS) {
      const r = rel('a', p, 'b', 'wet#1');
      expect(correlativeOf(r)).toEqual({ ...r, holder: 'b', counterparty: 'a', position: CORRELATIVE[p] });
      expect(correlativeOf(correlativeOf(r))).toEqual(r);
    }
  });
});

describe('annotations', () => {
  for (const slug of ['vlietdorp-kwijtschelding', 'vlietdorp-hondenbelasting']) {
    it(`finds every anchor of ${slug} in the article text`, () => {
      const { files, annotations } = packageFiles(slug);
      expect(annotations.relations.length).toBeGreaterThan(0);
      expect(checkAnchors(annotations, files)).toEqual([]);
    });

    it(`grounds the relations of ${slug} in the annotation`, () => {
      const { annotations } = packageFiles(slug);
      for (const [i, r] of annotations.relations.entries()) {
        const a = annotations.anchors[i];
        expect(r.ground).toEqual({ element: 'annotatie', path: `${a.regelwerk}#${a.artikel}` });
        expect(annotations.entries[i].door).toMatch(/voorbeeld/);
      }
    });
  }

  it('reports an anchor whose quote or article is not in the text', () => {
    const { files, annotations } = packageFiles('vlietdorp-kwijtschelding');
    const anchors = [
      { regelwerk: 'demo_verordening_kwijtschelding_vlietdorp', artikel: '5', citaat: 'binnen zes weken' },
      { regelwerk: 'demo_verordening_kwijtschelding_vlietdorp', artikel: '99', citaat: 'college' },
      { regelwerk: 'onbekend', artikel: '1', citaat: 'college' },
      { regelwerk: 'demo_verordening_kwijtschelding_vlietdorp', artikel: '4', citaat: 'kwijtschelding' },
    ];
    const reasons = checkAnchors({ anchors: [...annotations.anchors, ...anchors] }, files).map((p) => p.reden).sort();
    expect(reasons).toEqual(['artikel-ontbreekt', 'citaat-niet-gevonden', 'meerduidig', 'regelwerk-ontbreekt']);
  });

  it('rejects an unknown position', () => {
    const text = 'relaties:\n  - {holder: a, position: recht, counterparty: b, act: "w#1", door: x, anker: {regelwerk: w, artikel: "1", citaat: c}}\n';
    expect(() => loadAnnotations(text)).toThrow(/onbekende positie/);
  });

  it('gives the same digest whatever the order of the entries', async () => {
    const text = readFileSync(resolve(corpus, 'vlietdorp-kwijtschelding/relaties.yaml'), 'utf8');
    const doc = yaml.load(text);
    const reversed = yaml.dump({ relaties: [...doc.relaties].reverse() });
    const a = await annotationsDigest(loadAnnotations(text));
    expect(a).toMatch(/^[0-9a-f]{64}$/);
    expect(await annotationsDigest(loadAnnotations(reversed))).toBe(a);
    expect(await annotationsDigest(doc.relaties)).toBe(a);
    const changed = structuredClone(doc.relaties);
    changed[0].position = 'aanspraak';
    expect(await annotationsDigest(changed)).not.toBe(a);
  });
});

describe('compareRelations', () => {
  const ACT = 'demo_verordening_kwijtschelding_vlietdorp#4';
  // The model: the authority may decide on the act, and the competent_authority is all it carries.
  const derived = closed(rel(AUTHORITY, 'bevoegdheid', 'belanghebbende', ACT));

  it('asks one question for a power to apply that the model does not carry', () => {
    const annotated = [
      rel('aanvrager', 'bevoegdheid', AUTHORITY, ACT, 'annotatie', 'demo_verordening_kwijtschelding_vlietdorp#5'),
      rel(AUTHORITY, 'bevoegdheid', 'belanghebbende', ACT, 'annotatie', 'demo_verordening_kwijtschelding_vlietdorp#4'),
    ];
    const { findings, matched } = compareRelations(derived, annotated);
    expect(findings).toHaveLength(1);
    expect(findings[0]).toMatchObject({ layer: 'relationeel', weight: 'vraag', kind: 'correlatief-ontbreekt' });
    expect(findings[0].evidence).toBe('annotatie:demo_verordening_kwijtschelding_vlietdorp#5');
    expect(findings[0].text).toContain("'aanvrager' een bevoegdheid");
    expect(findings[0].text).toContain('gebondenheid');
    expect(matched).toHaveLength(1);
    expect(matched[0]).toMatchObject({ via: 'gelijk', annotated: annotated[1] });
  });

  it('asks the question once when the text names both sides', () => {
    const power = rel('aanvrager', 'bevoegdheid', AUTHORITY, ACT, 'annotatie', 'x#5');
    const { findings } = compareRelations(derived, [power, correlativeOf(power)]);
    expect(findings.filter((f) => f.weight === 'vraag')).toHaveLength(1);
  });

  it('matches through the correlative when the text names the other side', () => {
    const bound = rel('belanghebbende', 'gebondenheid', AUTHORITY, ACT, 'annotatie', 'x#4');
    const { findings, matched } = compareRelations(derived, [bound]);
    expect(findings).toEqual([]);
    expect(matched).toHaveLength(1);
  });

  it('reports a duty and a liberty on the same act as one fout', () => {
    const model = closed(rel('schuldenaar', 'plicht', 'schuldeiser', 'contract#2'));
    const text = [rel('schuldenaar', 'vrijheid', 'schuldeiser', 'contract#2', 'annotatie', 'contract#2')];
    const { findings } = compareRelations(model, text);
    const fouten = findings.filter((f) => f.weight === 'fout');
    expect(fouten).toHaveLength(1);
    expect(fouten[0].kind).toBe('tegenstrijdig');
    expect(fouten[0].text).toContain('plicht');
    expect(fouten[0].text).toContain('vrijheid');
    // The same conflict, entirely inside a closed derived set, is still one finding.
    const both = closed(rel('a', 'plicht', 'b', 'w#1'), rel('a', 'vrijheid', 'b', 'w#1'));
    expect(compareRelations(both, []).findings.filter((f) => f.kind === 'tegenstrijdig')).toHaveLength(1);
  });

  it('reports a power that binds no one as a gat', () => {
    const { findings } = compareRelations([rel('a', 'bevoegdheid', 'b', 'w#3')], []);
    expect(findings).toEqual([expect.objectContaining({ weight: 'gat', kind: 'handeling-zonder-bevoegde', anchor: 'w#3|a|bevoegdheid|b' })]);
    expect(compareRelations(derived, []).findings).toEqual([]);
  });

  it('is deterministic: sorted findings and the same digest whatever the input order', async () => {
    const annotated = [
      rel('aanvrager', 'bevoegdheid', AUTHORITY, ACT, 'annotatie', 'x#5'),
      rel('h', 'vrijheid', 'b', 'w#9', 'annotatie', 'w#9'),
    ];
    const model = [...derived, ...closed(rel('h', 'plicht', 'b', 'w#9')), rel('z', 'bevoegdheid', 'y', 'w#7')];
    const one = compareRelations(model, annotated);
    const two = compareRelations([...model].reverse(), [...annotated].reverse());
    expect(two).toEqual(one);
    // The liberty in the text conflicts with the model: it is reported as the conflict only,
    // not also as a relation the model lacks.
    expect(one.findings.map((f) => `${f.weight}:${f.kind}`)).toEqual([
      'fout:tegenstrijdig',
      'gat:handeling-zonder-bevoegde',
      'vraag:correlatief-ontbreekt',
    ]);
    expect(await findingsDigest([...one.findings].reverse())).toBe(await findingsDigest(one.findings));
  });
});

describe('agnostic of the branch of law', () => {
  // Role names and acts of a branch of law belong in a profile and in data. The code must work
  // unchanged for a second profile, e.g. contract law with schuldeiser and schuldenaar.
  const BANNED = ['aanvraag', 'aanvrager', 'beschikking', 'belanghebbende', 'bezwaar', 'awb', 'orgaan', 'toekenning', 'aanslag'];
  for (const file of ['hohfeld.js', 'annotations.js', 'compare.js']) {
    it(`names no term of a branch of law in ${file}`, () => {
      const text = readFileSync(resolve(src, file), 'utf8').toLowerCase();
      expect(BANNED.filter((w) => text.includes(w))).toEqual([]);
    });
  }
});
