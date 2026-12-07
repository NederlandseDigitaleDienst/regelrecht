// One round on the test track: load a pinned set of regelwerk versions into a fresh engine,
// drive every scenario that belongs to the round, count what was and was not reached, and
// pin the outcome in a round manifest. The keurmeester signs that manifest's digest, so an
// attestation rests on a round that anyone can drive again.
//
// The manifest is canonical: files, scenarios and blind spots are sorted, and each scenario
// is pinned by a fingerprint of what it does. The same bouwstand, the same scenarios and the
// same engine version give the same manifest, whatever order they are handed in.
import { digestFiles, regelwerkName } from '../lib/attestation/manifest.js';
import { jcs } from '../lib/attestation/jcs.js';
import { sha256Hex, utf8 } from '../lib/attestation/bytes.js';
import { runScenario, scenariosOf } from './runner.js';
import { coverage } from './coverage.js';
import { acceptedFromManifest } from './accepted.js';
import { relationsOfRound } from '../relaties/service.js';
import { findingsOf } from './findings.js';

export const ROUND_MANIFEST_TYPE = 'https://regelrecht.example/rondemanifest/v0.1';

const byKey = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

/**
 * round = { nummer, datum?, aanleiding? }
 * files = [{ path, content, id, valid_from }] (the bouwstand of this round)
 * features = [{ path, content }]
 * accepted = { withoutLogic, markings } from accepted.js
 * createEngine = () => engine with loadLaw/executeWithTrace/hasLaw/clearDataSources/version
 * only = optional Set of scenario fingerprints: drive exactly these (to drive a signed round
 *        again). A fingerprint that no feature provides is an error, not a skip.
 */
export async function driveRound({ round, files, features, accepted = { withoutLogic: [], markings: [] }, createEngine, only = null, relations = null }) {
  const engine = createEngine();
  const sortedFiles = [...files].sort((a, b) => byKey(regelwerkName(a), regelwerkName(b)));
  for (const f of sortedFiles) engine.loadLaw(f.content);

  const scenarios = [];
  const found = new Set();
  for (const feature of [...features].sort((a, b) => byKey(a.path, b.path))) {
    for (const item of scenariosOf(feature.content, round.nummer)) {
      const fingerprint = await sha256Hex(utf8(jcs(item.canonical)));
      if (only && !only.has(fingerprint)) continue;
      found.add(fingerprint);
      const result = await runScenario(engine, item.background, item.scenario);
      scenarios.push({ ...result, feature: feature.path, fingerprint });
    }
  }
  if (only) {
    const missing = [...only].filter((f) => !found.has(f));
    if (missing.length) {
      engine.free?.();
      throw new Error(`${missing.length} scenario('s) van de ronde ontbreken in de scenariobestanden.`);
    }
  }
  scenarios.sort((a, b) => byKey(`${a.feature}|${a.fingerprint}`, `${b.feature}|${b.fingerprint}`));

  const digests = await digestFiles(sortedFiles);
  const cov = coverage(sortedFiles, scenarios, accepted);
  // The relational layer, when a profile is given: what the regelwerken say between whom.
  const rel = relations ? await relationsOfRound(sortedFiles, relations) : null;
  const manifest = {
    _type: ROUND_MANIFEST_TYPE,
    ronde: round.nummer,
    ...(round.datum ? { datum: String(round.datum) } : {}),
    engine: engine.version?.() ?? null,
    regelwerken: digests.map((d) => ({ name: regelwerkName(d), regulation_hash: d.regulation_hash })),
    scenarios: scenarios.map((s) => ({
      bestand: s.feature,
      naam: s.name,
      soort: s.kind,
      sha256: s.fingerprint,
      uitkomst: s.ok ? 'groen' : 'rood',
    })),
    dekking: {
      artikelen_bereikbaar: cov.totals.articlesReachable,
      artikelen_geraakt: cov.totals.articlesReached,
      uitkomsten: cov.totals.outputs,
      uitkomsten_getoetst: cov.totals.outputsChecked,
      blinde_vlekken: cov.blindSpots.map((b) => ({ soort: b.kind, regelwerk: b.law, artikel: b.article, wat: b.what })),
      aanvaard_zonder_logica: accepted.withoutLogic.map((a) => ({ regelwerk: a.regelwerk, artikel: String(a.artikel), reden: a.reden })),
      aanvaarde_markeringen: accepted.markings.map((m) => ({ regelwerk: m.regelwerk, artikel: String(m.artikel), behandeling: m.behandeling })),
    },
    ...(rel ? { relaties: rel.manifest } : {}),
  };
  const digest = await sha256Hex(utf8(jcs(manifest)));
  engine.free?.();
  return {
    round,
    scenarios,
    coverage: cov,
    relations: rel,
    findings: findingsOf({ scenarios, coverage: cov, relations: rel }),
    green: scenarios.length > 0 && scenarios.every((s) => s.ok),
    manifest,
    digest,
  };
}

/**
 * Drive a signed round again from its own manifest: the same round number and date, exactly
 * the scenarios it pinned, and what it accepted. Resolves to { digest } or, when this engine
 * is another version than the one the round drove on, to { skipped } with the reason: a
 * different engine may compute differently, and that is not the same as a changed round.
 */
export async function driveAgain({ files, features, round, createEngine, relations = null }) {
  const probe = createEngine();
  const version = probe.version?.() ?? null;
  probe.free?.();
  if (round.engine && version !== round.engine) {
    return { skipped: `de ronde reed op engine ${round.engine}, deze browser heeft ${version ?? 'een onbekende versie'}` };
  }
  const again = await driveRound({
    round: { nummer: round.ronde, ...(round.datum ? { datum: round.datum } : {}) },
    files,
    features,
    accepted: acceptedFromManifest(round),
    createEngine,
    only: new Set((round.scenarios ?? []).map((s) => s.sha256)),
    relations: round.relaties ? relations : null,
  });
  return { digest: again.digest };
}

/** Whether a round drove exactly the regelwerk versions that are about to be signed. */
export async function pinsFiles(roundResult, files) {
  const signed = new Set((await digestFiles(files)).map((d) => `${regelwerkName(d)}|${d.regulation_hash}`));
  const driven = new Set(roundResult.manifest.regelwerken.map((r) => `${r.name}|${r.regulation_hash}`));
  return signed.size === driven.size && [...signed].every((x) => driven.has(x));
}
