// Layer 3b, "when": a timestamp token over the signature bytes, in the spirit of RFC 3161.
// Answers: did this signature already exist at that moment, according to an independent clock?
//
// SIMULATED: a simplified JCS-signed token, not an ASN.1 RFC 3161 TimeStampToken.
// A real TSA never accepts a time from outside: it stamps with its own clock. `timeIso`
// exists only so the demo can prepare regelwerken that were published in the past.
// The token is signed data and keeps the Dutch field names agreed for it.

import { fromBase64, randomHex, sha256Hex, toBase64, utf8 } from './bytes.js';
import { jcs } from './jcs.js';
import { generateKeyPair, signBytes, verifyBytes } from './keys.js';
import { instant } from './time.js';

export const TOKEN_FORMAT = 'vereenvoudigd tijdstempeltoken (geen ASN.1 RFC 3161), fictief';

/** A timestamp authority with its own key: { name, key, publicKeyHex }. */
export async function createTimestampAuthority(name = 'Demo-tijdstempeldienst (fictief)') {
  const key = await generateKeyPair();
  return { name, key, publicKeyHex: key.publicKeyHex };
}

function unsignedPart(token) {
  const { handtekening, ...tbs } = token;
  return tbs;
}

/**
 * Stamp bytes at `timeIso` (default: now).
 * Token: { tsa, genTime, messageImprint:{ algoritme:'SHA-256', hash }, serienummer, formaat, handtekening }.
 */
export async function timestamp(tsa, bytes, timeIso = new Date().toISOString()) {
  const tbs = {
    tsa: tsa.name,
    genTime: timeIso,
    messageImprint: { algoritme: 'SHA-256', hash: await sha256Hex(bytes) },
    serienummer: randomHex(),
    formaat: TOKEN_FORMAT,
  };
  return { ...tbs, handtekening: toBase64(await signBytes(tsa.key, utf8(jcs(tbs)))) };
}

/** { valid, genTime, reasons }: the TSA signature holds and the token covers exactly these bytes. */
export async function verifyTimestamp(token, bytes, tsaPublicKeyHex) {
  const reasons = [];
  if (!token || typeof token !== 'object') {
    return { valid: false, genTime: null, reasons: ['Er is geen tijdstempel.'] };
  }
  let signatureOk = false;
  try {
    signatureOk = await verifyBytes(tsaPublicKeyHex, fromBase64(token.handtekening), utf8(jcs(unsignedPart(token))));
  } catch {
    signatureOk = false;
  }
  if (!signatureOk) reasons.push('De handtekening van de tijdstempeldienst klopt niet.');
  if (token.messageImprint?.algoritme !== 'SHA-256') {
    reasons.push(`Onbekend hash-algoritme ${token.messageImprint?.algoritme}.`);
  } else if (token.messageImprint.hash !== (await sha256Hex(bytes))) {
    reasons.push('Het tijdstempel hoort bij andere bytes dan deze handtekening.');
  }
  if (Number.isNaN(instant(token.genTime))) reasons.push('Het tijdstempel heeft geen leesbare tijd.');
  return { valid: reasons.length === 0, genTime: token.genTime ?? null, reasons };
}
