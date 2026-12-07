// Drives the rounds of the fictional test corpus on the real engine. The engine comes from
// `just wasm-build` (frontend/public/wasm/pkg); without it these tests are skipped, and say so.
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { beforeAll, describe, expect, it } from 'vitest';
import * as yaml from 'js-yaml';
import { driveAgain, driveRound } from '../src/testbaan/round.js';
import { createEngine, useEngineModule } from '../src/testbaan/engine.js';
import { acceptedOf } from '../src/testbaan/accepted.js';
import { createDemoInfrastructure, generateKeyPair, issueCertificate, sign, verifyBundle } from '../src/lib/attestation/index.js';

const repo = resolve(import.meta.dirname, '../..');
const pkg = resolve(repo, 'frontend/public/wasm/pkg');
const corpus = resolve(repo, 'corpus-poc/regelwerken');
const haveEngine = existsSync(resolve(pkg, 'regelrecht_engine_bg.wasm'));

// In CI the engine is downloaded before these tests run; missing there, it is a failure,
// not a skip. Locally, without `just wasm-build`, the tests skip and say why.
it.runIf(process.env.CI === 'true' && !haveEngine)('has the engine in CI', () => {
  throw new Error(`De engine ontbreekt in ${pkg}: CI hoort het wasm-artefact eerst te downloaden.`);
});

async function initEngine() {
  const wasm = await import(resolve(pkg, 'regelrecht_engine.js'));
  wasm.initSync({ module: readFileSync(resolve(pkg, 'regelrecht_engine_bg.wasm')) });
  useEngineModule(wasm);
}

/** The files and features of a package for one round, as the app assembles them. */
function roundInput(slug, nummer) {
  const dir = resolve(corpus, slug);
  const pakket = yaml.load(readFileSync(resolve(dir, 'pakket.yaml'), 'utf8'));
  const round = (pakket.rondes ?? []).find((r) => r.nummer === nummer) ?? { nummer };
  const files = pakket.regelwerken.map((r) => {
    const pad = round.regels?.[r.id] ?? r.pad;
    return { path: pad, id: r.id, valid_from: String(r.versie), content: readFileSync(resolve(dir, pad), 'utf8') };
  });
  const features = readdirSync(resolve(dir, 'scenarios'))
    .filter((f) => f.endsWith('.feature'))
    .map((f) => ({ path: `scenarios/${f}`, content: readFileSync(resolve(dir, 'scenarios', f), 'utf8') }));
  return { round, files, features, accepted: acceptedOf(pakket) };
}

const drive = (slug, nummer) => driveRound({ ...roundInput(slug, nummer), createEngine });
const failing = (r) => r.scenarios.filter((s) => !s.ok).map((s) => `${s.name}: ${s.failedStep} → ${s.error}`);

describe.skipIf(!haveEngine)('the test track on the real engine', () => {
  beforeAll(initEngine);

  it('loads the engine', () => {
    expect(createEngine().version()).toMatch(/\d/);
  });

  for (const slug of ['ommerkerk-kwijtschelding', 'lage-weiden-kwijtschelding', 'rivierland-bijzondere-bijstand']) {
    it(`drives ${slug} green`, async () => {
      const r = await drive(slug, 1);
      expect(failing(r)).toEqual([]);
      expect(r.green).toBe(true);
    });
  }

  it('turns Vlietdorp round 1 red on the 95% left over from Ommerkerk, round 2 green, and round 3 covered', async () => {
    const r1 = await drive('vlietdorp-kwijtschelding', 1);
    expect(r1.green).toBe(false);
    expect(r1.scenarios.find((s) => /net boven de bijstandsnorm/.test(s.name)).ok).toBe(false);
    const r2 = await drive('vlietdorp-kwijtschelding', 2);
    expect(failing(r2)).toEqual([]);
    expect(r2.green).toBe(true);
    // Round 2 still lacks the application that sets the decision of article 4 going.
    expect(r2.coverage.blindSpots.map((b) => `${b.kind} ${b.article}`)).toEqual(['aanvraag-ontbreekt 4']);
    // Round 3 establishes it in article 5, and leaves no blind spot that is not a recorded choice.
    const r3 = await drive('vlietdorp-kwijtschelding', 3);
    expect(r3.green).toBe(true);
    expect(r3.coverage.blindSpots).toEqual([]);
    // Two rounds on different bytes give different manifests.
    expect(r1.digest).not.toBe(r2.digest);
    expect(r2.digest).not.toBe(r3.digest);
  });

  it('drives the dog tax green in round 1 with a blind spot, and red in round 2', async () => {
    const r1 = await drive('vlietdorp-hondenbelasting', 1);
    expect(failing(r1)).toEqual([]);
    expect(r1.green).toBe(true);
    expect(r1.coverage.blindSpots.length).toBeGreaterThan(0);
    // The exemption policy rule is never reached in round 1.
    expect(r1.coverage.blindSpots.some((b) => b.law === 'demo_beleidsregel_hondenbelasting_vlietdorp' && b.kind === 'nooit-geraakt')).toBe(true);

    const r2 = await drive('vlietdorp-hondenbelasting', 2);
    expect(r2.green).toBe(false);
    const red = r2.scenarios.filter((s) => !s.ok);
    expect(red.map((s) => s.name)).toEqual(['Een hulphond telt niet mee voor de rangorde van een andere hond']);
    expect(red[0].error).toMatch(/12600/);
  });

  it('computes on the bytes whose digest the manifest names (the engine and the manifest agree)', async () => {
    const r = await drive('vlietdorp-kwijtschelding', 2);
    const hashes = new Set(r.manifest.regelwerken.map((x) => x.regulation_hash));
    const used = r.scenarios.flatMap((s) => s.evaluations.map((e) => e.regulationHash)).filter(Boolean);
    expect(used.length).toBeGreaterThan(0);
    for (const h of used) expect(hashes.has(h)).toBe(true);
  });

  it('is deterministic: the same round gives the same manifest digest', async () => {
    const a = await drive('ommerkerk-kwijtschelding', 1);
    const b = await drive('ommerkerk-kwijtschelding', 1);
    expect(a.digest).toBe(b.digest);
  });

  async function keurmeester(slug, nummer) {
    const input = roundInput(slug, nummer);
    const round = await driveRound({ ...input, createEngine });
    const infra = await createDemoInfrastructure();
    const key = await generateKeyPair();
    const scope = { gemeente_code: 'GM9901' };
    const subject = { organisatie: 'College van Vlietdorp (fictief)', oin: '00000001000000000101', functie: 'Wethouder Financiën', scope };
    const certificate = await issueCertificate(infra.ca, { subject, publicKeyHex: key.publicKeyHex, validFrom: '2026-01-01', validUntil: '2030-12-31' });
    const files = input.files.map((f) => ({ ...f, scope }));
    const besluit = {
      bestuursorgaan: { naam: subject.organisatie, oin: subject.oin, scope },
      ondertekenaar: { functie: subject.functie },
      datum: '2026-12-06',
      kenmerk: 'TEST-1',
      regelwerken: files.map((f) => ({ id: f.id, valid_from: f.valid_from })),
    };
    const bundle = await sign({ vaststelling: { slug, titel: slug }, files, besluit, key, certificate, tsa: infra.tsa, log: infra.log, round });
    const rerun = (args) => driveAgain({ ...args, createEngine });
    return { input, round, bundle, files, infra, rerun };
  }

  it('signs a green round and verifies it by driving it again', async () => {
    const { input, bundle, files, infra, rerun } = await keurmeester('vlietdorp-kwijtschelding', 2);
    const result = await verifyBundle({ files, bundle, trust: infra.trust, log: infra.log, features: input.features, rerun });
    const grounds = result.questions.find((q) => q.id === 'grounds');
    expect(grounds?.ok).toBe(true);
    expect(grounds.answer).toMatch(/opnieuw gereden/);
    expect(result.authentic).toBe(true);
  });

  it('turns the grounds red when one character changes, because the round drove other bytes', async () => {
    const { input, bundle, files, infra, rerun } = await keurmeester('vlietdorp-kwijtschelding', 2);
    const tampered = files.map((f, i) => (i === 0 ? { ...f, content: f.content.replace('KOSTEN_VAN_BESTAAN_PERCENTAGE: 100', 'KOSTEN_VAN_BESTAAN_PERCENTAGE: 99') } : f));
    const result = await verifyBundle({ files: tampered, bundle, trust: infra.trust, features: input.features, rerun });
    const by = Object.fromEntries(result.questions.map((q) => [q.id, q.ok]));
    expect(by.content).toBe(false);
    // Driven again on the changed bytes, the round gives another manifest.
    expect(by.grounds).toBe(false);
    expect(result.authentic).toBe(false);
    expect(result.grounded).toBe(false);
  });

  it('turns the grounds red for a changed scenario file', async () => {
    const { input, bundle, files, infra, rerun } = await keurmeester('vlietdorp-kwijtschelding', 2);
    const features = input.features.map((f) => ({ ...f, content: f.content.replace('equals 18800', 'equals 18801') }));
    const result = await verifyBundle({ files, bundle, trust: infra.trust, features, rerun });
    expect(result.questions.find((q) => q.id === 'grounds').ok).toBe(false);
  });

  it('says so when a red round is signed', async () => {
    const { input, bundle, files, infra } = await keurmeester('vlietdorp-kwijtschelding', 1);
    const result = await verifyBundle({ files, bundle, trust: infra.trust, features: input.features });
    const grounds = result.questions.find((q) => q.id === 'grounds');
    expect(grounds.ok).toBe(false);
    expect(grounds.answer).toMatch(/rood/);
    // Authentic still: it is exactly what was established. Grounded it is not.
    expect(result.authentic).toBe(true);
    expect(result.grounded).toBe(false);
  });

  it('calls a round with open blind spots grounded, with a warning', async () => {
    const { input, bundle, files, infra, rerun } = await keurmeester('vlietdorp-hondenbelasting', 1);
    const result = await verifyBundle({ files, bundle, trust: infra.trust, features: input.features, rerun });
    const grounds = result.questions.find((q) => q.id === 'grounds');
    expect(grounds.ok).toBe(true);
    expect(grounds.warning).toBe(true);
    expect(grounds.answer).toMatch(/blinde vlek/);
  });

  it('gives the same manifest whatever order the files and scenario files come in', async () => {
    const input = roundInput('ommerkerk-kwijtschelding', 1);
    const a = await driveRound({ ...input, createEngine });
    const b = await driveRound({ ...input, files: [...input.files].reverse(), features: [...input.features].reverse(), createEngine });
    expect(b.digest).toBe(a.digest);
  });

  it('signs accepted markings apart from articles accepted without logic', async () => {
    const r = await drive('vlietdorp-kwijtschelding', 2);
    expect(r.manifest.dekking.aanvaard_zonder_logica.map((a) => a.artikel)).toEqual(['5']);
    expect(r.manifest.dekking.aanvaarde_markeringen.map((m) => m.artikel)).toEqual(['4']);
  });

  it('still verifies a round after a scenario for a later round was added to the file', async () => {
    const { input, bundle, files, infra, rerun } = await keurmeester('vlietdorp-kwijtschelding', 3);
    const grown = input.features.map((f) => ({
      ...f,
      content: `${f.content}\n  @voorbeeld @ronde:4\n  Scenario: Later toegevoegd\n    When I evaluate "kosten_van_bestaan_percentage" of "demo_verordening_kwijtschelding_vlietdorp"\n    Then output "kosten_van_bestaan_percentage" equals 100\n`,
    }));
    const result = await verifyBundle({ files, bundle, trust: infra.trust, features: grown, rerun });
    const grounds = result.questions.find((q) => q.id === 'grounds');
    expect(grounds.ok).toBe(true);
    expect(grounds.warning).toBe(false);
  });

  it('does not reject a round when this engine is another version: it says it could not drive it again', async () => {
    const { input, bundle, files, infra } = await keurmeester('vlietdorp-kwijtschelding', 2);
    const otherEngine = () => {
      const e = createEngine();
      return new Proxy(e, { get: (t, k) => (k === 'version' ? () => '9.9.9' : typeof t[k] === 'function' ? t[k].bind(t) : t[k]) });
    };
    const rerun = (args) => driveAgain({ ...args, createEngine: otherEngine });
    const result = await verifyBundle({ files, bundle, trust: infra.trust, features: input.features, rerun });
    const grounds = result.questions.find((q) => q.id === 'grounds');
    expect(grounds.ok).toBe(true);
    expect(grounds.warning).toBe(true);
    expect(grounds.answer).toMatch(/9\.9\.9/);
    expect(grounds.answer).not.toMatch(/precies deze bytes/);
  });

  it.runIf(process.env.PRINT_COVERAGE)('prints the coverage of every round', async () => {
    for (const [slug, rounds] of [['ommerkerk-kwijtschelding', [1]], ['lage-weiden-kwijtschelding', [1]], ['rivierland-bijzondere-bijstand', [1]], ['vlietdorp-kwijtschelding', [1, 2, 3]], ['vlietdorp-hondenbelasting', [1, 2]]]) {
      for (const n of rounds) {
        const r = await drive(slug, n);
        console.log(`\n### ${slug} ronde ${n}: ${r.green ? 'groen' : 'rood'} ${JSON.stringify(r.coverage.totals)}`);
        for (const b of r.coverage.blindSpots) console.log(`   ${b.kind.padEnd(14)} ${b.law} ${b.article ?? ''} ${b.what}`);
      }
    }
  });
});
