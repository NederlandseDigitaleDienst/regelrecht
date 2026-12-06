// Layer 3a, "why trust the key": a certificate binding a public key to a bestuursorgaan.
// Answers: does this key belong to this body, and may it be used to establish (vaststellen)?
//
// SIMULATED: the CA is a fictitious "Demo-CA Openbaar Bestuur (fictief)" and certificates
// are JCS-signed JSON, not X.509. In production this would be PKIoverheid or a qualified
// eIDAS certificate, validated along a real chain with revocation (CRL/OCSP).
// The certificate is signed data and keeps its Dutch field names; `reasons` are Dutch
// because the UI shows them.

import { fromBase64, randomHex, toBase64, utf8 } from './bytes.js';
import { jcs } from './jcs.js';
import { generateKeyPair, signBytes, verifyBytes } from './keys.js';
import { normalizeScope } from './statement.js';
import { instant, within } from './time.js';

export const CA_USAGE = 'certificaten-uitgeven';

const NOTE = 'Fictief demo-certificaat. In productie: PKIoverheid of een gekwalificeerd eIDAS-certificaat.';

async function signTbs(tbs, key) {
  return {
    tbs,
    handtekening: toBase64(await signBytes(key, utf8(jcs(tbs)))),
    fictief: true,
    opmerking: NOTE,
  };
}

/** A self-signed root: { name, key, certificate }. */
export async function createDemoCa(
  name = 'Demo-CA Openbaar Bestuur (fictief)',
  { validFrom = '2020-01-01T00:00:00Z', validUntil = '2040-12-31T23:59:59Z' } = {},
) {
  const key = await generateKeyPair();
  const certificate = await signTbs(
    {
      serienummer: randomHex(),
      uitgever: name,
      onderwerp: { organisatie: name },
      publicKeyHex: key.publicKeyHex,
      algoritme: 'Ed25519',
      geldigVan: validFrom,
      geldigTot: validUntil,
      gebruik: [CA_USAGE],
    },
    key,
  );
  return { name, key, certificate };
}

/**
 * Issue a certificate for a body's key.
 * subject = { organisatie, oin, functie, scope?: { gemeente_code?, waterschap_code? } }
 */
export async function issueCertificate(ca, { subject, publicKeyHex, validFrom, validUntil, usage = ['vaststellen'] }) {
  return signTbs(
    {
      serienummer: randomHex(),
      uitgever: ca.name,
      onderwerp: {
        organisatie: subject.organisatie,
        oin: subject.oin,
        functie: subject.functie,
        scope: normalizeScope(subject.scope),
      },
      publicKeyHex,
      algoritme: 'Ed25519',
      geldigVan: validFrom,
      geldigTot: validUntil,
      gebruik: [...usage],
    },
    ca.key,
  );
}

async function signatureHolds(certificate, publicKeyHex) {
  try {
    return await verifyBytes(publicKeyHex, fromBase64(certificate.handtekening), utf8(jcs(certificate.tbs)));
  } catch {
    return false;
  }
}

/**
 * Check a certificate against a trusted CA certificate at a moment: { valid, reasons },
 * `reasons` listing what fails (empty when valid). With `requiredUsage` the usage is
 * checked too.
 */
export async function verifyCertificate(certificate, caCertificate, momentIso, { requiredUsage } = {}) {
  const reasons = [];
  const tbs = certificate?.tbs;
  const ca = caCertificate?.tbs;
  if (!tbs || !ca) return { valid: false, reasons: ['Certificaat of CA-certificaat ontbreekt.'] };
  const caName = ca.onderwerp?.organisatie;

  if (!(await signatureHolds(caCertificate, ca.publicKeyHex))) {
    reasons.push('Het vertrouwde CA-certificaat is niet geldig ondertekend.');
  }
  if (!ca.gebruik?.includes(CA_USAGE)) {
    reasons.push(`${caName} mag geen certificaten uitgeven.`);
  }
  if (tbs.uitgever !== caName) {
    reasons.push(`Uitgegeven door ${tbs.uitgever}, niet door de vertrouwde ${caName}.`);
  }
  if (!(await signatureHolds(certificate, ca.publicKeyHex))) {
    reasons.push(`De handtekening op het certificaat is niet gezet door ${caName}.`);
  }
  if (tbs.algoritme !== 'Ed25519') {
    reasons.push(`Onbekend algoritme ${tbs.algoritme}.`);
  }
  if (Number.isNaN(instant(momentIso))) {
    reasons.push('Geen geldig moment om de geldigheid aan te toetsen.');
  } else {
    if (!within(momentIso, tbs.geldigVan, tbs.geldigTot)) {
      reasons.push(`Het certificaat was op ${momentIso} niet geldig (geldig van ${tbs.geldigVan} tot ${tbs.geldigTot}).`);
    }
    if (!within(momentIso, ca.geldigVan, ca.geldigTot)) {
      reasons.push(`Het CA-certificaat was op ${momentIso} niet geldig.`);
    }
  }
  if (requiredUsage && !tbs.gebruik?.includes(requiredUsage)) {
    reasons.push(`Het certificaat staat het gebruik '${requiredUsage}' niet toe.`);
  }
  return { valid: reasons.length === 0, reasons };
}
