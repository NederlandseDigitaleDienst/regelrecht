// The app's store end to end, without a browser: the corpus loader (Vite's glob), every round
// on the real engine, the published packages signed at start, the keuring of Vlietdorp, and
// the store checking what it publishes. Skipped without `just wasm-build`, and says so.
import { existsSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import { useEngineModule } from '../src/testbaan/engine.js';
import { roundBlockers, trackStatus } from '../src/testbaan/words.js';
import { pinsFiles } from '../src/testbaan/round.js';

const pkg = resolve(import.meta.dirname, '../../frontend/public/wasm/pkg');
const haveEngine = existsSync(resolve(pkg, 'regelrecht_engine_bg.wasm'));

// In CI the engine is downloaded before these tests run; missing there, it is a failure,
// not a skip. Locally, without `just wasm-build`, the tests skip and say why.
it.runIf(process.env.CI === 'true' && !haveEngine)('has the engine in CI', () => {
  throw new Error(`De engine ontbreekt in ${pkg}: CI hoort het wasm-artefact eerst te downloaden.`);
});

describe.skipIf(!haveEngine)('the store on the real engine', () => {
  let s;
  beforeAll(async () => {
    const wasm = await import(resolve(pkg, 'regelrecht_engine.js'));
    wasm.initSync({ module: readFileSync(resolve(pkg, 'regelrecht_engine_bg.wasm')) });
    useEngineModule(wasm);
    s = await import('../src/winkel/store.js');
    await s.setUpStore();
  });

  it('drives every round of every package at start', () => {
    const counts = Object.fromEntries(s.store.vaststellingen.map((v) => [v.slug, s.store.rounds[v.slug].length]));
    expect(counts).toEqual({
      'lage-weiden-kwijtschelding': 1,
      'ommerkerk-kwijtschelding': 1,
      'rivierland-bijzondere-bijstand': 1,
      'vlietdorp-hondenbelasting': 2,
      'vlietdorp-kwijtschelding': 2,
    });
  });

  it('lets the keurmeester attest Vlietdorp, and blocks the dog tax', () => {
    expect(roundBlockers(s.lastRound(s.bySlug('vlietdorp-kwijtschelding')))).toEqual([]);
    const blocked = roundBlockers(s.lastRound(s.bySlug('vlietdorp-hondenbelasting')));
    expect(blocked.join(' ')).toMatch(/rood/);
  });

  it('publishes packages that are authentic and grounded, open blind spots as a warning', async () => {
    for (const slug of ['ommerkerk-kwijtschelding', 'lage-weiden-kwijtschelding', 'rivierland-bijzondere-bijstand']) {
      const result = await s.verify(s.bySlug(slug));
      expect(result.authentic, slug).toBe(true);
      expect(result.grounded, slug).toBe(true);
      expect(result.questions).toHaveLength(6);
    }
    const ommerkerk = await s.verify(s.bySlug('ommerkerk-kwijtschelding'));
    expect(ommerkerk.questions.find((q) => q.id === 'grounds').warning).toBe(true);
  });

  it('establishes Vlietdorp: the round comes first, and the published bundle verifies by driving it again', async () => {
    const v = s.bySlug('vlietdorp-kwijtschelding');
    const steps = [];
    for await (const event of s.establish(v, { datum: '2026-12-06', kenmerk: 'B&W-TEST' })) steps.push(event.step);
    expect(steps).toEqual(['round', 'digests', 'manifest', 'statement', 'signature', 'certificate', 'timestamp', 'log']);
    expect(v.status).toBe('gepubliceerd');
    const result = await s.verify(v);
    expect(result.authentic).toBe(true);
    expect(result.grounded).toBe(true);
    const grounds = result.questions.find((q) => q.id === 'grounds');
    // Driven again on these bytes, and the open question of law is said, as a warning.
    expect(grounds.warning).toBe(true);
    expect(grounds.answer).toMatch(/opnieuw gereden/);
    expect(grounds.answer).toMatch(/1 open rechtsvraag/);
  });

  it('blocks the keuring when the last round drove an older bouwstand than would be signed', async () => {
    const v = s.bySlug('vlietdorp-kwijtschelding');
    // Round 1 drove the bouwstand with 95%; the files that would be signed now have 100%.
    const older = await s.driveRoundOf(v, 1);
    older.pinsCurrent = await pinsFiles(older, s.filesFor(v));
    expect(older.pinsCurrent).toBe(false);
    expect(roundBlockers(older).join(' ')).toMatch(/andere bouwstand/);
    // And the real last round does pin what is signed.
    expect(s.lastRound(s.bySlug('vlietdorp-hondenbelasting')).pinsCurrent).toBe(true);
  });

  it('shows the blind spots a slide of the presentation points at', async () => {
    const yaml = await import('js-yaml');
    const dias = yaml.load(readFileSync(resolve(import.meta.dirname, '../src/presentation/dias.yaml'), 'utf8'));
    const pointing = dias.filter((d) => /bevindingen-\d+/.test(d.highlight ?? ''));
    expect(pointing.length).toBeGreaterThan(0);
    for (const d of pointing) {
      const slug = d.route.split('/')[2];
      const n = Number(d.highlight.match(/bevindingen-(\d+)/)[1]);
      const round = s.store.rounds[slug].find((r) => r.round.nummer === n);
      expect(round.coverage.blindSpots.length, `${slug} ronde ${n}`).toBeGreaterThan(0);
    }
  });

  it('lets a round with only questions of law through to the keuring, and says so', () => {
    const v = s.bySlug('vlietdorp-kwijtschelding');
    const last = s.lastRound(v);
    expect(last.findings.map((f) => f.weight)).toEqual(['vraag']);
    expect(roundBlockers(last)).toEqual([]);
    expect(trackStatus(v, last).text).toMatch(/open rechtsvragen/);
  });

  it('carries the relational layer in the round manifest, with the question the text raises', () => {
    const last = s.lastRound(s.bySlug('vlietdorp-kwijtschelding'));
    expect(last.manifest.relaties.kaart_sha256).toMatch(/^[0-9a-f]{64}$/);
    expect(last.manifest.relaties.profiel_sha256).toMatch(/^[0-9a-f]{64}$/);
    const questions = last.relations.findings.filter((f) => f.weight === 'vraag');
    expect(questions).toHaveLength(1);
    expect(questions[0].anchor).toContain('demo_verordening_kwijtschelding_vlietdorp#4');
    // A package without annotations still derives what its model says.
    const other = s.lastRound(s.bySlug('lage-weiden-kwijtschelding'));
    expect(other.manifest.relaties.annotaties_sha256).toBeNull();
    expect(other.relations.derived.length).toBeGreaterThan(0);
  });

  it('turns content and grounds red for a copy with one character changed', async () => {
    const v = s.bySlug('vlietdorp-kwijtschelding');
    const { files } = s.tamperedCopy(v);
    const result = await s.verify(v, files);
    const by = Object.fromEntries(result.questions.map((q) => [q.id, q.ok]));
    expect(by.content).toBe(false);
    expect(by.grounds).toBe(false);
  });
});
