// The state of the store, and the two things that happen in it: a bestuursorgaan
// establishes (vaststellen) a set of regelwerken by signing it, and anyone verifies that
// what is published is authentic.
//
// Everything runs in the browser. On start the store creates the demo trust infrastructure
// (a certificate authority, a timestamp authority, a transparency log) and signs the
// vaststellingen that are already published, in the order of their date, so the log holds
// them as they would have arrived.
import { reactive, markRaw } from 'vue';
import {
  createDemoInfrastructure,
  generateKeyPair,
  issueCertificate,
  sign,
  signStepwise,
  verifyBundle,
} from '../lib/attestation/index.js';
import { loadCorpus, roundFiles } from './corpus.js';
import { createEngine, loadEngineModule } from '../testbaan/engine.js';
import { driveAgain, driveRound, pinsFiles } from '../testbaan/round.js';
import { acceptedOf } from '../testbaan/accepted.js';
import profileText from '../relaties/profiel-awb.yaml?raw';
import grammarText from '../relaties/patronen-nl.yaml?raw';

/** What the relational layer compares for a package: the profile and its pinned annotations. */
const relationsOf = (v) => ({ profileText, annotationsText: v.relaties, grammarText });

// The person using the demo: the bestuurder of Gemeente Vlietdorp. Mandaat is named by
// function, never by person (RFC-042).
export const ACTING_FOR = 'gm-vlietdorp';

export const store = reactive({
  vaststellingen: [],
  rounds: {}, // slug -> the driven rounds, oldest first
  bundles: {}, // slug -> signed bundle
  logSize: 0,
});

let infra = null;
const keys = {}; // uitvoerder id -> { keyPair, certificate }

const CERT_VALID_FROM = '2026-01-01T00:00:00Z';
// Two years ahead of today, so the demo does not start failing on a fixed date.
const CERT_VALID_TO = `${new Date().getUTCFullYear() + 2}-12-31T23:59:59Z`;

async function credentialsFor(v) {
  const id = v.uitvoerder.id;
  if (!keys[id]) {
    const keyPair = await generateKeyPair();
    const certificate = await issueCertificate(infra.ca, {
      subject: {
        organisatie: v.bevoegd_gezag.naam,
        oin: v.bevoegd_gezag.oin,
        functie: v.ondertekenaar.functie,
        scope: v.bevoegd_gezag.scope ?? {},
      },
      publicKeyHex: keyPair.publicKeyHex,
      validFrom: CERT_VALID_FROM,
      validUntil: CERT_VALID_TO,
      usage: ['vaststellen'],
    });
    keys[id] = { keyPair: markRaw(keyPair), certificate: markRaw(certificate) };
  }
  return keys[id];
}

// What the bestuursorgaan declares, apart from the bytes: who, which decision, and per
// regelwerk where its authority comes from. The signature shows who declares; authority
// itself follows from the legal basis, not from the signature (RFC-002).
export function decisionFor(v, { datum, kenmerk }) {
  return {
    bestuursorgaan: {
      naam: v.bevoegd_gezag.naam,
      oin: v.bevoegd_gezag.oin,
      scope: v.bevoegd_gezag.scope ?? {},
    },
    ondertekenaar: { functie: v.ondertekenaar.functie },
    datum,
    kenmerk,
    regelwerken: v.files.map((f) => ({
      id: f.id,
      valid_from: f.valid_from,
      bron_vastgesteld_door: f.establishedBy,
      legal_basis: f.legalBasis,
      implements: f.implements,
    })),
    aanvaarde_markeringen: (v.analyse?.markeringen ?? [])
      .filter((m) => m.aanvaard)
      .map((m) => ({ regelwerk: m.regelwerk, artikel: String(m.artikel), omschrijving: m.omschrijving })),
  };
}

export function filesFor(v) {
  return v.files.map((f) => ({
    path: f.path,
    content: f.content,
    id: f.id,
    valid_from: f.valid_from,
    schema: f.schema,
    scope: f.scope,
  }));
}

/** Drive one round of a package on a fresh engine. */
export async function driveRoundOf(v, nummer) {
  const round = v.rondes.find((r) => r.nummer === nummer) ?? { nummer };
  return markRaw(
    await driveRound({
      round,
      files: roundFiles(v, nummer),
      features: v.features,
      accepted: acceptedOf(v),
      createEngine,
      relations: relationsOf(v),
    }),
  );
}

/** The last round a package drove: the one the keurmeester judges. */
export function lastRound(v) {
  return store.rounds[v.slug]?.at(-1) ?? null;
}

function signArgs(v, decision, time) {
  const last = lastRound(v);
  return {
    round: last ? { manifest: last.manifest, digest: last.digest } : null,
    vaststelling: { slug: v.slug, titel: v.titel },
    files: filesFor(v),
    besluit: decision,
    key: keys[v.uitvoerder.id].keyPair,
    certificate: keys[v.uitvoerder.id].certificate,
    tsa: infra.tsa,
    log: infra.log,
    timeIso: time,
  };
}

export async function setUpStore() {
  infra = markRaw(await createDemoInfrastructure());
  await loadEngineModule();
  const vaststellingen = loadCorpus();
  // Every package drives its rounds once at start, on the real engine in this browser.
  for (const v of vaststellingen) {
    const driven = [];
    for (const r of v.rondes) driven.push(await driveRoundOf(v, r.nummer));
    // Whether the last round drove exactly the versions that would be signed: a round that
    // pinned an older bouwstand cannot carry a keuring of the current one.
    const last = driven.at(-1);
    if (last) last.pinsCurrent = await pinsFiles(last, filesFor(v));
    store.rounds[v.slug] = driven;
  }
  const published = vaststellingen
    .filter((v) => v.status === 'gepubliceerd')
    .sort((a, b) => a.vaststelling.datum.localeCompare(b.vaststelling.datum));
  for (const v of vaststellingen) await credentialsFor(v);
  for (const v of published) {
    const decision = decisionFor(v, { datum: v.vaststelling.datum, kenmerk: v.vaststelling.kenmerk });
    // A real timestamp authority sets the time itself. The demo back-dates the
    // vaststellingen that were already published before the demo starts.
    const bundle = await sign(signArgs(v, decision, `${v.vaststelling.datum}T10:00:00Z`));
    store.bundles[v.slug] = markRaw(bundle);
  }
  store.vaststellingen = vaststellingen;
  store.logSize = infra.log.size;
}

export function bySlug(slug) {
  return store.vaststellingen.find((v) => v.slug === slug) ?? null;
}

export function logEntries() {
  return infra.log.entries;
}

export async function signedTreeHead() {
  return infra.log.signedTreeHead();
}

// The handshake. Yields each layer as it comes into being, so the screen can show what
// every step adds; at the end the vaststelling is published.
export async function* establish(v, input) {
  const decision = decisionFor(v, input);
  const steps = signStepwise(signArgs(v, decision, new Date().toISOString()));
  let next = await steps.next();
  while (!next.done) {
    yield next.value;
    next = await steps.next();
  }
  const bundle = next.value;
  store.bundles[v.slug] = markRaw(bundle);
  v.status = 'gepubliceerd';
  v.vaststelling = { datum: input.datum, kenmerk: input.kenmerk };
  store.logSize = infra.log.size;
}

export async function verify(v, files = filesFor(v)) {
  const bundle = store.bundles[v.slug];
  if (!bundle) return null;
  return verifyBundle({
    files,
    bundle,
    trust: infra.trust,
    log: infra.log,
    features: v.features,
    rerun: (args) => driveAgain({ ...args, createEngine, relations: relationsOf(v) }),
  });
}

// For the demonstration "change one character": a copy of the files in which one digit in
// the first regelwerk is different. Returns the copy and where the change is, so the screen
// can show it as a diff. The published regelwerk itself is not touched.
export function tamperedCopy(v) {
  const files = filesFor(v);
  const first = files[0];
  const lines = first.content.split('\n');
  let at = lines.findIndex((l) => /^\s*value:\s*\d/.test(l));
  if (at < 0) at = lines.findIndex((l) => /\d/.test(l));
  const before = lines[at];
  const after = before.replace(/(\d)(?!.*\d)/, (d) => String((Number(d) + 1) % 10));
  lines[at] = after;
  files[0] = { ...first, content: lines.join('\n') };
  const diff = [
    `--- ${first.path} (gepubliceerd)`,
    `+++ ${first.path} (gewijzigde kopie)`,
    `@@ -${at + 1},1 +${at + 1},1 @@`,
    `-${before}`,
    `+${after}`,
  ].join('\n');
  return { files, regelwerk: `${first.id}@${first.valid_from}`, line: at + 1, diff };
}
