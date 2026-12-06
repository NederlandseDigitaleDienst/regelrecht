// One round on the test track: load a pinned set of regelwerk versions into a fresh engine,
// drive every scenario that belongs to the round, count what was and was not reached, and
// pin the outcome in a round manifest. The keurmeester signs that manifest's digest, so an
// attestation rests on a round that anyone can drive again.
import { digestFiles, regelwerkName } from '../lib/attestation/manifest.js';
import { jcs } from '../lib/attestation/jcs.js';
import { sha256Hex, utf8 } from '../lib/attestation/bytes.js';
import { runFeature } from './runner.js';
import { coverage } from './coverage.js';

export const ROUND_MANIFEST_TYPE = 'https://regelrecht.example/rondemanifest/v0.1';

/**
 * round = { nummer, datum?, aanleiding? }
 * files = [{ path, content, id, valid_from }] (the bouwstand of this round)
 * features = [{ path, content }]
 * accepted = articles without logic the analysis accepted, [{ regelwerk, artikel, reden }]
 * createEngine = () => engine with loadLaw/executeWithTrace/hasLaw/version
 */
export async function driveRound({ round, files, features, accepted = [], createEngine }) {
  const engine = createEngine();
  for (const f of files) engine.loadLaw(f.content);

  const scenarios = [];
  for (const feature of features) {
    const { results } = await runFeature(engine, feature.content, round.nummer);
    for (const r of results) scenarios.push({ ...r, feature: feature.path });
  }

  const digests = await digestFiles(files);
  const byName = new Map(digests.map((d) => [regelwerkName(d), d.regulation_hash]));
  const signedHashes = new Set(digests.map((d) => d.regulation_hash));
  // The engine reports the bytes it computed on; every one of those must be a file of
  // this round, or the scenarios tested something else than what will be signed.
  const foreign = new Set();
  for (const s of scenarios) {
    for (const ev of s.evaluations) {
      if (ev.regulationHash && !signedHashes.has(ev.regulationHash)) foreign.add(ev.regulationHash);
    }
  }

  const cov = coverage(files, scenarios, accepted);
  const featureDigests = await Promise.all(
    features.map(async (f) => ({ pad: f.path, sha256: await sha256Hex(utf8(f.content)) })),
  );
  const manifest = {
    _type: ROUND_MANIFEST_TYPE,
    ronde: round.nummer,
    ...(round.datum ? { datum: String(round.datum) } : {}),
    engine: engine.version?.() ?? null,
    regelwerken: [...byName.entries()].map(([name, hash]) => ({ name, regulation_hash: hash })),
    scenariobestanden: featureDigests,
    scenarios: scenarios.map((s) => ({
      bestand: s.feature,
      naam: s.name,
      soort: s.kind,
      uitkomst: s.ok ? 'groen' : 'rood',
    })),
    dekking: {
      ...cov.totals,
      blinde_vlekken: cov.blindSpots.map((b) => ({ soort: b.kind, regelwerk: b.law, artikel: b.article, wat: b.what })),
      aanvaard_zonder_logica: accepted.map((a) => ({ regelwerk: a.regelwerk, artikel: String(a.artikel), reden: a.reden })),
    },
  };
  const canonical = jcs(manifest);
  const digest = await sha256Hex(utf8(canonical));
  engine.free?.();
  return {
    round,
    scenarios,
    coverage: cov,
    foreignHashes: [...foreign],
    green: scenarios.length > 0 && scenarios.every((s) => s.ok) && foreign.size === 0,
    manifest,
    digest,
  };
}

/**
 * Drive a signed round again from its own manifest, and resolve to the digest of the new
 * manifest. What the round accepted travels in the manifest, so nothing outside the bundle,
 * the files and the scenarios is needed.
 */
export async function driveAgain({ files, features, round, createEngine }) {
  const again = await driveRound({
    round: { nummer: round.ronde, ...(round.datum ? { datum: round.datum } : {}) },
    files,
    features,
    accepted: (round.dekking?.aanvaard_zonder_logica ?? []).map((a) => ({ regelwerk: a.regelwerk, artikel: a.artikel, reden: a.reden })),
    createEngine,
  });
  return again.digest;
}
