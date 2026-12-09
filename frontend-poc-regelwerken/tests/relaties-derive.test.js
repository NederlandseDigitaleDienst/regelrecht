// Derives Hohfeld relations from the regelwerken of the fictional test corpus through the Awb
// profile, and from small synthetic regelwerken. The derive code itself knows no branch of law;
// the last tests run it with a second profile and check that its source names no Awb term.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import * as yaml from 'js-yaml';
import { deriveRelations, loadProfile, missingCorrelatives, relationsDigest } from '../src/relaties/derive.js';

const here = import.meta.dirname;
const corpus = resolve(here, '../../corpus-poc/regelwerken');
const derivePath = resolve(here, '../src/relaties/derive.js');
const awb = loadProfile(readFileSync(resolve(here, '../src/relaties/profiel-awb.yaml'), 'utf8'));

const PACKAGES = [
  'lage-weiden-kwijtschelding',
  'ommerkerk-kwijtschelding',
  'rivierland-bijzondere-bijstand',
  'vlietdorp-hondenbelasting',
  'vlietdorp-kwijtschelding',
];

/** The regelwerk versions a package names in pakket.yaml, as { path, content }. */
function packageFiles(slug) {
  const dir = resolve(corpus, slug);
  const pakket = yaml.load(readFileSync(resolve(dir, 'pakket.yaml'), 'utf8'));
  return pakket.regelwerken.map((r) => ({ path: r.pad, content: readFileSync(resolve(dir, r.pad), 'utf8') }));
}

const COLLEGE = 'bestuursorgaan:college van burgemeester en wethouders';

function has(relations, expected) {
  return relations.some((r) => Object.entries(expected).every(([k, v]) => (k === 'ground' ? Object.entries(v).every(([gk, gv]) => r.ground[gk] === gv) : r[k] === v)));
}

describe('deriveRelations on the test corpus', () => {
  for (const slug of PACKAGES) {
    it(`is independent of file order (${slug})`, async () => {
      const files = packageFiles(slug);
      const forward = deriveRelations(files, awb);
      const backward = deriveRelations([...files].reverse(), awb);
      expect(forward.relations.length).toBeGreaterThan(0);
      expect(backward).toEqual(forward);
      expect(await relationsDigest(backward.relations)).toBe(await relationsDigest(forward.relations));
    });

    it(`is closed under correlatives (${slug})`, () => {
      expect(missingCorrelatives(deriveRelations(packageFiles(slug), awb).relations)).toEqual([]);
    });
  }

  it('gives a stable digest that changes when a relation changes', async () => {
    const { relations } = deriveRelations(packageFiles('vlietdorp-hondenbelasting'), awb);
    const digest = await relationsDigest(relations);
    expect(digest).toMatch(/^[0-9a-f]{64}$/);
    expect(await relationsDigest(relations.slice(1))).not.toBe(digest);
  });

  it('derives the competence to decide, the claim and the power to object (vlietdorp-hondenbelasting)', () => {
    const { relations } = deriveRelations(packageFiles('vlietdorp-hondenbelasting'), awb);
    const aanslag = 'demo_verordening_hondenbelasting_vlietdorp#5';
    const ontheffing = 'demo_beleidsregel_hondenbelasting_vlietdorp#1';
    // AANSLAG: the college imposes, the person concerned is bound (once, not per rule).
    const imposing = { holder: COLLEGE, position: 'bevoegdheid', counterparty: 'belanghebbende', act: aanslag };
    expect(relations.filter((r) => has([r], imposing))).toHaveLength(1);
    expect(has(relations, { holder: 'belanghebbende', position: 'gebondenheid', counterparty: COLLEGE, act: aanslag })).toBe(true);
    // Any BESCHIKKING: objection, grounded in the profile.
    expect(has(relations, {
      holder: 'belanghebbende', position: 'bevoegdheid', counterparty: COLLEGE, act: aanslag,
      ground: { element: 'profiel', path: 'awb/bezwaar-tegen-beschikking' },
    })).toBe(true);
    // TOEKENNING, with the authority from the root of the beleidsregel.
    expect(has(relations, {
      holder: 'belanghebbende', position: 'aanspraak', counterparty: COLLEGE, act: ontheffing,
      ground: { element: 'regelwerk', path: `${ontheffing}/machine_readable/execution/produces` },
    })).toBe(true);
    expect(has(relations, { holder: COLLEGE, position: 'plicht', counterparty: 'belanghebbende', act: ontheffing })).toBe(true);
    // A WAARDEBEPALING (art. 3) is no decision: nothing about it.
    expect(relations.some((r) => r.act === 'demo_verordening_hondenbelasting_vlietdorp#3')).toBe(false);
  });

  it('derives freedom for open terms and lets the filling meet the term (vlietdorp-kwijtschelding)', () => {
    const { relations, unresolved } = deriveRelations(packageFiles('vlietdorp-kwijtschelding'), awb);
    const law = 'demo_verordening_kwijtschelding_vlietdorp';
    expect(has(relations, { holder: COLLEGE, position: 'bevoegdheid', counterparty: 'belanghebbende', act: `${law}#4` })).toBe(true);
    expect(has(relations, { holder: 'belanghebbende', position: 'bevoegdheid', counterparty: COLLEGE, act: `${law}#4` })).toBe(true);
    expect(has(relations, { holder: 'belanghebbende', position: 'aanspraak', counterparty: COLLEGE, act: `${law}#4` })).toBe(true);

    const term = `${law}#4#aanwendingspercentage`;
    // The open term itself names no authority: a lower one, not yet named.
    expect(has(relations, {
      holder: 'lager-orgaan', position: 'vrijheid', counterparty: 'belanghebbende', act: term,
      ground: { element: 'regelwerk', path: `${law}#4/machine_readable/open_terms/0` },
    })).toBe(true);
    expect(has(relations, { holder: 'belanghebbende', position: 'geen-aanspraak', counterparty: 'lager-orgaan', act: term })).toBe(true);
    // The beleidsregel that implements it names the college, under the same act key.
    expect(has(relations, {
      holder: COLLEGE, position: 'vrijheid', counterparty: 'belanghebbende', act: term,
      ground: { element: 'regelwerk', path: 'demo_beleidsregel_kwijtschelding_vlietdorp#1/machine_readable/implements/0' },
    })).toBe(true);
    // decided_per_case_by: the authority that carries out the article judges.
    expect(has(relations, { holder: COLLEGE, position: 'vrijheid', act: `${law}#4#bijzondere_omstandigheden` })).toBe(true);
    // A beleidsregel is no decision one can object to.
    expect(has(relations, { holder: COLLEGE, position: 'immuniteit', act: 'demo_beleidsregel_kwijtschelding_vlietdorp#1' })).toBe(true);
    // Art. 3 fills a term of the Gemeentewet, but the verordening names no authority of its own.
    expect(unresolved).toEqual([{ rule: 'invulling-van-open-term', path: `${law}#3/machine_readable/implements/0`, reason: 'role' }]);
  });
});

const MINI = `
$id: test_mini_verlof
competent_authority:
  name: hoofd van de school
  type: CATEGORY
articles:
  - number: '1'
    text: Verlof wordt op verzoek verleend.
    machine_readable:
      execution:
        produces:
          - type: AANVRAAG
            requests: test_mini_verlof#2
            parameters: [bsn]
  - number: '2'
    text: Het hoofd beslist op het verzoek.
    machine_readable:
      competent_authority:
        name: directeur
        type: CATEGORY
      execution:
        produces:
          - type: BESCHIKKING
            outputs: [verlof_verleend]
`;

describe('deriveRelations on a synthetic regelwerk', () => {
  it('turns a list-form AANVRAAG into a power of the applicant and a duty to decide', () => {
    const { relations } = deriveRelations([{ path: 'mini.yaml', content: MINI }], awb);
    const act = 'test_mini_verlof#2';
    // The authority comes from the requested article (directeur), not from the root.
    expect(has(relations, {
      holder: 'aanvrager', position: 'bevoegdheid', counterparty: 'bestuursorgaan:directeur', act,
      ground: { element: 'regelwerk', path: 'test_mini_verlof#1/machine_readable/execution/produces/0' },
    })).toBe(true);
    expect(has(relations, { holder: 'bestuursorgaan:directeur', position: 'gebondenheid', counterparty: 'aanvrager', act })).toBe(true);
    // The list-form BESCHIKKING item yields the competence to decide.
    expect(has(relations, { holder: 'bestuursorgaan:directeur', position: 'bevoegdheid', counterparty: 'belanghebbende', act })).toBe(true);
    expect(missingCorrelatives(relations)).toEqual([]);
  });

  it('reports a request whose target is not loaded instead of guessing', () => {
    const lone = MINI.replace('test_mini_verlof#2', 'elders#9');
    const { relations, unresolved } = deriveRelations([{ path: 'mini.yaml', content: lone }], awb);
    expect(relations.some((r) => r.act === 'elders#9')).toBe(false);
    expect(unresolved).toContainEqual({ rule: 'beslisplicht-op-aanvraag', path: 'test_mini_verlof#1/machine_readable/execution/produces/0', reason: 'role' });
  });

  it('rejects a profile with an unknown position or role', () => {
    const bad = (rule) => ({ id: 'x', roles: { a: 'a', t: 't:{name}' }, rules: [{ id: 'r', on: 'execution.produces', act: '{law}', ground: 'profiel', ...rule }] });
    expect(() => deriveRelations([], bad({ emit: [{ holder: 'a', position: 'recht', counterparty: 'a' }] }))).toThrow(/unknown position/);
    expect(() => deriveRelations([], bad({ emit: [{ holder: 'b', position: 'plicht', counterparty: 'a' }] }))).toThrow(/unknown role/);
    expect(() => deriveRelations([], bad({ emit: [{ holder: 't', position: 'plicht', counterparty: 'a' }] }))).toThrow(/needs 'from'/);
  });
});

describe('the derive code is agnostic of the branch of law', () => {
  it('runs a contract-law profile with the same code', () => {
    const contract = loadProfile(`
id: verbintenissenrecht
roles:
  partij: 'partij:{name}'
  schuldeiser: schuldeiser
rules:
  - id: aanbod-geeft-aanvaardingsmacht
    on: execution.produces
    match: { legal_character: AANBOD }
    act: '{law}#{article}'
    ground: profiel
    emit:
      - holder: schuldeiser
        position: bevoegdheid
        counterparty: { role: partij, from: [article] }
  - id: verbintenis
    on: execution.produces
    match: { legal_character: VERBINTENIS }
    act: '{law}#{article}'
    ground: regelwerk
    emit:
      - holder: schuldeiser
        position: aanspraak
        counterparty: { role: partij, from: [article] }
`);
    const content = `
$id: test_mini_koop
competent_authority: { name: verkoper, type: INSTANCE }
articles:
  - number: '1'
    text: Aanbod.
    machine_readable: { execution: { produces: { legal_character: AANBOD } } }
  - number: '2'
    text: Levering.
    machine_readable: { execution: { produces: { legal_character: VERBINTENIS } } }
`;
    const { relations } = deriveRelations([{ path: 'koop.yaml', content }], contract);
    expect(relations).toEqual([
      { holder: 'partij:verkoper', position: 'gebondenheid', counterparty: 'schuldeiser', act: 'test_mini_koop#1', ground: { element: 'profiel', path: 'verbintenissenrecht/aanbod-geeft-aanvaardingsmacht' } },
      { holder: 'partij:verkoper', position: 'plicht', counterparty: 'schuldeiser', act: 'test_mini_koop#2', ground: { element: 'regelwerk', path: 'test_mini_koop#2/machine_readable/execution/produces' } },
      { holder: 'schuldeiser', position: 'aanspraak', counterparty: 'partij:verkoper', act: 'test_mini_koop#2', ground: { element: 'regelwerk', path: 'test_mini_koop#2/machine_readable/execution/produces' } },
      { holder: 'schuldeiser', position: 'bevoegdheid', counterparty: 'partij:verkoper', act: 'test_mini_koop#1', ground: { element: 'profiel', path: 'verbintenissenrecht/aanbod-geeft-aanvaardingsmacht' } },
    ]);
  });

  it('names no term of administrative law in derive.js', () => {
    const source = readFileSync(derivePath, 'utf8').toLowerCase();
    const terms = ['aanvraag', 'aanvrager', 'beschikking', 'belanghebbende', 'bezwaar', 'awb', 'orgaan', 'toekenning', 'aanslag'];
    expect(terms.filter((t) => source.includes(t))).toEqual([]);
  });
});
