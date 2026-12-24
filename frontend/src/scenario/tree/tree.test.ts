import { describe, expect, it } from 'vitest';
import { parseFeature } from '../../gherkin/parser';
import { mapFeatureToForm } from '../../gherkin/formMapper';
import type { TraceNode } from '../../lib/traceEdges';
import { engineInputs, initialValues } from '../inputs';
import type { RunEngine } from '../run';
import { formatAnnotations, markCrucial, parseAnnotations } from './annotations';
import { factsOf, identifies, placeFacts, statedBy, withFact, type Fact } from './facts';
import { FEATURE, LAWS } from './fixture';
import { fieldLabel, partyName, showValue } from './labels';
import type { LawDocument } from '../../lib/lawFormat';
import { authorityOf, partiesOf } from './parties';
import { buildProvisions, flatten, versionOn, type ProvisionNode } from './provisions';
import { readsOf, wasNeeded, wasRead } from './reads';
import { rulesOf } from './rules';
import { candidates, measure } from './sensitivity';

const state = mapFeatureToForm(parseFeature(FEATURE));
const facts = factsOf(initialValues(state)[0]!);
const fact = (path: string): Fact => facts.find((f) => f.path === path)!;
const build = (given: string[]) => buildProvisions(LAWS, { lawId: 'wet_boomtoelage', output: 'heeft_recht', date: '2025-06-01', given: new Set(given) });
const names = (n: ProvisionNode | undefined) => n?.fields.map((f) => f.name);

describe('provisions', () => {
  it('follows references and open terms, and asks each value where the law does', () => {
    const nodes = flatten(build(['bsn', 'lengte']));
    expect(nodes.map((n) => n.id)).toEqual(['wet_boomtoelage#1', 'wet_vermogen#7', 'regeling_boomtoelage#2']);
    expect(names(nodes[0])).toEqual(['bsn', 'heeft_boom']);
    // Its own parameter bsn is filled in by the caller; not asked again.
    expect(names(nodes[1])).toEqual(['spaargeld']);
    // The implementation gets the scenario's parameters, as in the engine.
    expect(names(nodes[2])).toEqual(['lengte']);
    expect(nodes[1]!.fields[0]!.unit).toBe('eurocent');
  });

  it('lets a passed value win over the regelwerk that would provide it', () => {
    const nodes = flatten(build(['bsn', 'vermogen', 'lengte']));
    expect(nodes.map((n) => n.lawId)).not.toContain('wet_vermogen');
    expect(names(nodes[0])).toContain('vermogen');
  });

  it('lets a table win over the regelwerk that would provide it', () => {
    const cell = { ...fact('register.spaargeld'), field: 'vermogen', path: 'register.vermogen', id: 'v' };
    const root = (raw: string, lawId: string | null) => buildProvisions(LAWS, {
      lawId: 'wet_boomtoelage', output: 'heeft_recht', date: '2025-06-01', ...statedBy([...facts, { ...cell, raw, lawId }]),
    });
    expect(flatten(root('5000', null)).map((n) => n.lawId)).not.toContain('wet_vermogen');
    expect(names(root('5000', null)!)).toContain('vermogen');
    // Not a blank cell, and not a table for another regelwerk.
    expect(names(root('', null)!)).not.toContain('vermogen');
    expect(names(root('5000', 'wet_anders')!)).not.toContain('vermogen');
  });

  it('keeps a cleared parameter in the tree, beside the source the engine then uses', () => {
    const nodes = flatten(buildProvisions(LAWS, {
      lawId: 'wet_boomtoelage', output: 'heeft_recht', date: '2025-06-01', given: new Set(['bsn']), blank: new Set(['vermogen']),
    }));
    expect(names(nodes[0])).toContain('vermogen');
    expect(nodes.map((n) => n.lawId)).toContain('wet_vermogen');
  });

  it('shows a value that arrives only by the second route, whatever the order', () => {
    const viaB = { name: 'b', source: { regulation: 'wet_b', output: 'b', parameters: { bsn: '$bsn' } } };
    const direct = { name: 'c', source: { output: 'c' } };
    for (const input of [[viaB, direct], [direct, viaB]]) {
      const laws = new Map<string, LawDocument[]>([
        ['wet_a', [{ $id: 'wet_a', articles: [
          { number: '1', machine_readable: { execution: { parameters: [{ name: 'bsn' }], input, output: [{ name: 'a' }] } } },
          { number: '2', machine_readable: { execution: { parameters: [{ name: 'bsn' }, { name: 'extra' }], output: [{ name: 'c' }] } } },
        ] }]],
        ['wet_b', [{ $id: 'wet_b', articles: [{ number: '1', machine_readable: { execution: {
          parameters: [{ name: 'bsn' }], output: [{ name: 'b' }],
          input: [{ name: 'c', source: { regulation: 'wet_a', output: 'c', parameters: { bsn: '$bsn' } } }],
        } } }] }]],
      ]);
      const nodes = flatten(buildProvisions(laws, { lawId: 'wet_a', output: 'a', date: '2025-01-01', given: new Set(['bsn', 'extra']) }));
      expect(names(nodes.find((n) => n.id === 'wet_a#2'))).toEqual(['extra']);
    }
  });

  it('points to no implementation when several fill in one term', () => {
    const regulation = LAWS.get('regeling_boomtoelage')![0]!;
    const laws = new Map([...LAWS, ['regeling_twee', [{ ...regulation, $id: 'regeling_twee' }]] as [string, LawDocument[]]]);
    const root = buildProvisions(laws, { lawId: 'wet_boomtoelage', output: 'heeft_recht', date: '2025-06-01', given: new Set() })!;
    expect(root.children.map((c) => c.lawId)).toEqual(['wet_vermogen', 'regeling_boomtoelage', 'regeling_twee']);
    expect(root.links.has('hoogte')).toBe(false);
  });

  it('names a regelwerk that is not there', () => {
    const laws = new Map([...LAWS].filter(([id]) => id !== 'wet_vermogen'));
    const root = buildProvisions(laws, { lawId: 'wet_boomtoelage', output: 'heeft_recht', date: '2025-06-01', given: new Set() });
    expect(root?.missing).toEqual(['wet_vermogen']);
  });

  it('picks the version in force on the date', () => {
    const versions = new Map([['x', [{ $id: 'x', valid_from: '2024-01-01' }, { $id: 'x', valid_from: '2025-01-01' }]]]);
    expect(versionOn(versions, 'x', '2024-06-01')?.valid_from).toBe('2024-01-01');
    expect(versionOn(versions, 'x', '2023-06-01')).toBeNull();
  });
});

describe('facts', () => {
  it('finds what no provision asks', () => {
    const { byNode, unasked } = placeFacts(flatten(build(['bsn', 'lengte'])), facts);
    expect(unasked.map((f) => f.path)).toEqual(['register.schoenmaat']);
    expect(byNode.get('wet_vermogen#7')?.[0]?.facts.map((f) => f.raw)).toEqual(['500']);
  });

  it('knows a key and changes one value in a copy', () => {
    expect(identifies(facts, fact('bsn'))).toBe(true);
    expect(identifies(facts, { ...fact('lengte'), raw: '100000009' })).toBe(false);
    const values = initialValues(state)[0]!;
    const next = withFact(values, fact('register.spaargeld'), '900');
    expect(next.dataSources[0]!.rows[0]!.spaargeld).toBe('900');
    expect(String(values.dataSources[0]!.rows[0]!.spaargeld)).toBe('500');
  });
});

describe('parties', () => {
  const two = new Map([...LAWS, ['wet_twee', [{ $id: 'wet_twee', competent_authority: '#gezag', articles: [
    { number: '1', machine_readable: { execution: {
      parameters: [{ name: 'bsn' }], output: [{ name: 'uit' }],
      input: [{ name: 'vermogen', source: { regulation: 'wet_vermogen', output: 'vermogen', parameters: { bsn: '$bsn_partner' } } }],
    } } },
    { number: '2', machine_readable: { execution: { output: [{ name: 'gezag' }], actions: [{ output: 'gezag', value: 'Boomdienst' }] } } },
  ] }]] as [string, LawDocument[]]]);
  const root = buildProvisions(two, { lawId: 'wet_twee', output: 'uit', date: '2025-06-01', given: new Set(['bsn']) })!;
  const cell = (keyValue: string, field: string, raw: string): Fact => ({ ...fact('register.spaargeld'), id: `${keyValue}${field}`, path: `r.${field}`, field, raw, keyValue });
  const people = [{ ...fact('bsn'), raw: '1' }, cell('2', 'spaargeld', '5'), cell('1', 'partner_bsn', '2'), cell('1', 'aantal', '2')];
  const trace: TraceNode = { node_type: 'article', name: 'a', children: [{ node_type: 'cross_law_reference', name: 'x', children: [
    { node_type: 'resolve', resolve_type: 'RESOLVED_INPUT', name: 'bsn_partner', result: '2', anchor: { law_id: 'wet_twee', article: '1' } },
  ] }] };

  it('puts the subject first and takes a role from the provision that hands the key on', () => {
    const [subject, partner] = partiesOf(flatten(root), people, trace);
    expect(subject).toMatchObject({ keyValue: '1', subject: true, role: null });
    expect(partner).toMatchObject({ keyValue: '2', subject: false, role: { name: 'bsn_partner', basis: { kind: 'law', provision: 'wet_twee#1' } } });
    expect(partyName(partner!)).toBe('Partner');
    expect(partyName(subject!)).toBe('BSN');
  });

  it('says so when only the scenario names a role, and reads none into an equal number', () => {
    expect(partiesOf(flatten(root), people, null)[1]!.role).toEqual({ name: 'partner_bsn', basis: { kind: 'scenario', path: 'r.partner_bsn' } });
    expect(partiesOf(flatten(root), people.filter((f) => f.field !== 'partner_bsn'), null)[1]!.role).toBeNull();
  });

  it('never calls the subject by what it is to someone else', () => {
    const back = [...people, cell('2', 'partner_bsn', '1')];
    expect(partiesOf(flatten(root), back, null).map((p) => [p.keyValue, p.subject, p.role?.name])).toEqual([['1', true, undefined], ['2', false, 'partner_bsn']]);
  });

  it('reads a key of several words', () => {
    const firm = (keyValue: string, field: string, raw: string): Fact => ({ ...cell(keyValue, field, raw), keyField: 'kvk_nummer' });
    const [, mother] = partiesOf([], [firm('10', 'moeder_kvk_nummer', '20'), firm('20', 'omzet', '10')], null);
    expect(partyName(mother!)).toBe('Moeder');
  });

  it('names the subject as the rulework describes its key', () => {
    const described = { ...root, fields: [{ name: 'bsn', type: null, unit: null, description: 'BSN van de boomeigenaar', given: true }] };
    expect(partyName(partiesOf([described], people, null)[0]!)).toBe('BSN van de boomeigenaar');
  });

  it('takes a half-written rulework', () => {
    const half = { ...root, article: { number: '1', machine_readable: { execution: { input: { name: 'x' } } } } } as unknown as ProvisionNode;
    expect(partiesOf([half], people, null)).toHaveLength(2);
  });

  it('does not make up a name for an authority that takes a calculation', () => {
    expect(authorityOf({ ...root, law: { $id: 'x', competent_authority: '#gezag', articles: [] } })).toEqual({ name: null, output: 'gezag' });
  });

  it('names the authority the rulework writes out, and none where it is silent', () => {
    expect(authorityOf(root)).toEqual({ name: 'Boomdienst', output: 'gezag' });
    expect(authorityOf(build(['bsn']))).toBeNull();
  });
});

describe('annotations', () => {
  const lines = [
    '# vrije opmerking',
    '# entiteit partner [bsn 1]: a.x, a.y',
    '# cruciaal [bsn 1] a.x: net onder de grens',
    '# voorstel [wet_x#5.2] ontbreekt: de peildatum; vindplaats: art. 5.2, lid 1',
  ];
  it('reads and writes the same lines, and keeps what it does not know', () => {
    expect(formatAnnotations(parseAnnotations(lines))).toEqual(lines);
  });

  it('leaves the order someone chose, and a note that comes and goes leaves no trace', () => {
    const own = [...lines].reverse();
    const key = { keyField: null, keyValue: null, path: 'lengte' };
    const marked = formatAnnotations(markCrucial(parseAnnotations(own), key, ''), own);
    expect(marked).toEqual([...own, '# cruciaal lengte']);
    expect(formatAnnotations(markCrucial(parseAnnotations(marked), key, null), marked)).toEqual(own);
  });

  it('keeps a reason on one line', () => {
    const notes = markCrucial(parseAnnotations([]), { keyField: null, keyValue: null, path: 'lengte' }, 'eerste\ntweede');
    expect(formatAnnotations(notes)).toEqual(['# cruciaal lengte: eerste tweede']);
  });
});

describe('reads', () => {
  it('calls a parameter unneeded only when trying others changed nothing', () => {
    const none = new Set<string>();
    expect(wasNeeded(none, fact('lengte'), null)).toBe(true);
    expect(wasNeeded(none, fact('lengte'), 'changes')).toBe(true);
    expect(wasNeeded(none, fact('lengte'), 'none')).toBe(false);
    expect(wasNeeded(none, fact('register.spaargeld'), null)).toBe(false);
    expect(wasNeeded(none, fact('register.spaargeld'), 'flips')).toBe(true);
  });

  const read = (name: string): TraceNode => ({ node_type: 'resolve', resolve_type: 'DATA_SOURCE', name, result: 1 });
  it('tells people apart by the key a call passes on', () => {
    const call: TraceNode = {
      node_type: 'cross_law_reference', name: 'x', children: [{ node_type: 'resolve', resolve_type: 'PARAMETER', name: 'partner_bsn', result: '2' }, read('spaargeld')],
    };
    const reads = readsOf({ node_type: 'article', name: 'a', children: [read('heeft_boom'), call] }, new Set(['1', '2']), '1');
    const of = (field: string, keyValue: string) => ({ ...fact('register.spaargeld'), field, keyValue });
    expect(wasRead(reads, of('spaargeld', '2'))).toBe(true);
    expect(wasRead(reads, of('spaargeld', '1'))).toBe(false);
    expect(wasRead(reads, of('heeft_boom', '1'))).toBe(true);
  });
});

describe('sensitivity', () => {
  it('tries the opposite, zero, double and what others state', () => {
    expect(candidates('boolean', true, [])).toEqual([false]);
    expect(candidates('amount', 500, [500, 900])).toEqual([0, 1000, 900]);
    expect(candidates('string', '', [])).toEqual([]);
  });

  it('sees a decision flip and says so when nothing changed', async () => {
    let record: Record<string, unknown> = {};
    // Stands in for the engine: recht below 800 savings.
    const engine = {
      hasLaw: () => true, clearDataSources: () => {},
      registerDataSource: (_n: string, _k: string, rows: Record<string, unknown>[]) => { record = rows[0]!; },
      executeWithTrace: () => ({ outputs: { heeft_recht: Number(record.spaargeld) < 800 } }),
      execute: () => ({ outputs: {} }),
    } as unknown as RunEngine;
    const inputs = engineInputs(state, 0, null, 'wet_boomtoelage')!;
    const subject = (path: string) => ({ fact: fact(path), type: 'amount', elsewhere: [] });
    const result = await measure(engine, inputs, [subject('register.spaargeld'), subject('register.schoenmaat')], () => false);
    expect(result?.get(fact('register.spaargeld').id)?.effect).toBe('flips');
    expect(result?.get(fact('register.schoenmaat').id)?.effect).toBe('none');
    expect(await measure(engine, inputs, [subject('register.spaargeld')], () => true)).toBeNull();
  });
});

describe('rules and labels', () => {
  it('shows only the rules the decision needs', () => {
    const [root] = flatten(build(['bsn', 'lengte']));
    const rules = rulesOf(root!, (id) => id);
    expect(rules.map((r) => r.output)).toEqual(['heeft_recht']);
    expect(rules[0]!.hints.get('$vermogen')).toBe('Komt uit wet_vermogen#7');
  });

  it('shows money only where the law says money', () => {
    expect(showValue('50000', { type: 'amount', unit: 'eurocent' }).replace(/\s/g, ' ')).toBe('€ 500,00');
    expect(showValue('50000', { type: 'number', unit: null })).toBe('50.000');
    expect(showValue('null', { type: 'amount', unit: 'eurocent' })).toBe('geen');
    expect(fieldLabel('partner_bsn')).toBe('Partner BSN');
  });
});
