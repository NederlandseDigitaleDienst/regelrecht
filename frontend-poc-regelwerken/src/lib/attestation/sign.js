// The signing handshake, step by step, so the UI can show each layer as it comes about.

import { fromBase64, sha256Hex } from './bytes.js';
import { signDsse } from './dsse.js';
import { jcs } from './jcs.js';
import { generateKeyPair } from './keys.js';
import { buildManifest, digestFiles, regelwerkName } from './manifest.js';
import { createDemoCa } from './pki.js';
import { buildStatement } from './statement.js';
import { createTimestampAuthority, timestamp } from './timestamp.js';
import { TransparencyLog } from './transparency-log.js';

export const BUNDLE_TYPE = 'https://regelrecht.example/attestatie-bundel/v0.1';

/**
 * The post-quantum half of a hybrid signature is absent, deliberately: WebCrypto offers no
 * ML-DSA, and a placeholder value would look like a signature that is not there.
 */
export const HYBRID_ABSENT = Object.freeze({
  algorithm: 'ML-DSA-65',
  standard: 'FIPS 204',
  present: false,
  reason:
    'De post-quantumhandtekening (ML-DSA-65, FIPS 204) ontbreekt in deze demo: WebCrypto ondersteunt ML-DSA niet, ' +
    'en een nagebootste waarde zou een handtekening suggereren die er niet is. In productie staat hij naast Ed25519, ' +
    'zodat de vaststelling ook na de komst van een quantumcomputer controleerbaar blijft.',
});

/** sha256 of the JCS form of a JSON value, as hex. */
export async function jsonSha256(value) {
  return sha256Hex(jcs(value));
}

/**
 * Sign a vaststelling, yielding { step, title, question, result } per layer and returning
 * the bundle { vaststelling:{slug}, manifest, envelope, certificate, timestamp, logEntry, hybrid }.
 *
 * args = { vaststelling:{ slug, titel }, files:[{ path, content, id, valid_from, schema?, scope? }],
 *          besluit (see buildPredicate), key, certificate, tsa, log, timeIso?, round? }
 *
 * `round` is a closed round from the test track ({ manifest, digest }). When given, its
 * digest is signed in the statement and its manifest travels in the bundle.
 *
 * `timeIso` sets the time of the timestamp and the tree head, so the demo can prepare
 * regelwerken published in the past. A real TSA or log never accepts a time from outside.
 */
export async function* signStepwise({ vaststelling, files, besluit, key, certificate, tsa, log, timeIso, round = null }) {
  const time = timeIso ?? new Date().toISOString();

  if (round) {
    const scenarios = round.manifest.scenarios ?? [];
    yield {
      step: 'round',
      title: 'Gesloten ronde',
      question: 'Waarop rust deze vaststelling?',
      result: {
        ronde: round.manifest.ronde,
        digest: round.digest,
        scenarios: scenarios.length,
        groen: scenarios.filter((s) => s.uitkomst === 'groen').length,
        blindeVlekken: (round.manifest.dekking?.blinde_vlekken ?? []).length,
      },
    };
  }

  const digests = await digestFiles(files);
  yield {
    step: 'digests',
    title: 'Vingerafdruk per regelwerk',
    question: 'Welke bytes worden precies vastgesteld?',
    result: {
      files: digests.map((d) => ({ name: regelwerkName(d), pad: d.pad, regulation_hash: d.regulation_hash, bytes: d.bytes })),
    },
  };

  const { manifest, canonical, digest: manifestDigest } = await buildManifest(files);
  yield {
    step: 'manifest',
    title: 'Manifest',
    question: 'Welke set regelwerken hoort bij elkaar, in één hash?',
    result: { manifest, canonical, digest: manifestDigest },
  };

  const statement = buildStatement({ vaststelling, manifest, manifestDigest, besluit, round });
  yield {
    step: 'statement',
    title: 'Verklaring',
    question: 'Wie verklaart wat over deze regelwerken?',
    result: { statement },
  };

  const envelope = await signDsse(statement, key);
  const hybrid = { ...HYBRID_ABSENT };
  yield {
    step: 'signature',
    title: 'Handtekening',
    question: 'Heeft de houder van deze sleutel precies deze verklaring ondertekend?',
    result: { envelope, keyid: key.keyid, hybrid },
  };

  yield {
    step: 'certificate',
    title: 'Certificaat',
    question: 'Van welk bestuursorgaan is deze sleutel?',
    result: { certificate },
  };

  const signatureBytes = fromBase64(envelope.signatures[0].sig);
  const token = await timestamp(tsa, signatureBytes, time);
  yield {
    step: 'timestamp',
    title: 'Tijdstempel',
    question: 'Bestond deze handtekening al op dat moment?',
    result: { timestamp: token },
  };

  const entry = {
    soort: 'vaststelling',
    subject: statement.subject,
    envelopeSha256: await jsonSha256(envelope),
    certificaatSha256: await jsonSha256(certificate),
    tijdstempelSha256: await jsonSha256(token),
  };
  const { index, leafHash } = await log.append(entry);
  const signedTreeHead = await log.signedTreeHead(log.size, time);
  const proof = await log.inclusionProof(index, signedTreeHead.grootte);
  const logEntry = { log: log.name, index, leafHash, entry, signedTreeHead, proof };
  yield {
    step: 'log',
    title: 'Transparantielog',
    question: 'Staat de vaststelling openbaar vastgelegd?',
    result: { logEntry },
  };

  return {
    _type: BUNDLE_TYPE,
    vaststelling: { slug: vaststelling.slug },
    manifest,
    envelope,
    certificate,
    timestamp: token,
    logEntry,
    hybrid,
    // The round manifest travels with the bundle; its digest is in the signed statement.
    ...(round ? { ronde: round.manifest } : {}),
  };
}

/** Same as signStepwise, without the steps. */
export async function sign(args) {
  const steps = signStepwise(args);
  let next = await steps.next();
  while (!next.done) next = await steps.next();
  return next.value;
}

/** CA, TSA and log for the demo, plus what a verifier trusts. All fictitious. */
export async function createDemoInfrastructure() {
  const ca = await createDemoCa('Demo-CA Openbaar Bestuur (fictief)');
  const tsa = await createTimestampAuthority('Demo-tijdstempeldienst (fictief)');
  const log = new TransparencyLog('Demo-transparantielog regelwerken (fictief)', await generateKeyPair());
  return {
    ca,
    tsa,
    log,
    trust: {
      caCertificate: ca.certificate,
      tsaPublicKeyHex: tsa.publicKeyHex,
      logPublicKeyHex: log.publicKeyHex,
    },
  };
}
