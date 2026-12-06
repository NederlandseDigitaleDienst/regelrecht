// DSSE envelope (Dead Simple Signing Envelope, v1) around the in-toto statement.
// Answers: did the holder of this key sign exactly this statement?
// https://github.com/secure-systems-lab/dsse/blob/master/protocol.md

import { concat, fromBase64, fromUtf8, toBase64, utf8 } from './bytes.js';
import { jcs } from './jcs.js';
import { signBytes, verifyBytes } from './keys.js';

export const PAYLOAD_TYPE = 'application/vnd.in-toto+json';

/**
 * Pre-Authentication Encoding: "DSSEv1" SP LEN(type) SP type SP LEN(body) SP body, with LEN
 * the byte length in ASCII decimal. The signature covers these bytes, so the payload type
 * cannot be swapped without breaking it.
 */
export function pae(payloadType, payloadBytes) {
  const type = utf8(payloadType);
  return concat(utf8(`DSSEv1 ${type.length} `), type, utf8(` ${payloadBytes.length} `), payloadBytes);
}

/** Sign a statement. The payload is its JCS form, so it is the same bytes everywhere. */
export async function signDsse(statement, key) {
  const payload = utf8(jcs(statement));
  const sig = await signBytes(key, pae(PAYLOAD_TYPE, payload));
  return {
    payloadType: PAYLOAD_TYPE,
    payload: toBase64(payload),
    signatures: [{ keyid: key.keyid, sig: toBase64(sig) }],
  };
}

/** Decode the statement from an envelope without checking anything; null if unreadable. */
export function readStatement(envelope) {
  try {
    return JSON.parse(fromUtf8(fromBase64(envelope.payload)));
  } catch {
    return null;
  }
}

/**
 * { valid, statement }: valid when the envelope carries exactly one signature and it verifies
 * with the given key. One, because the timestamp covers signatures[0]: with a second
 * signature, an old timestamped one could vouch for the time of a new one. The keyid is
 * a hint and is not trusted. The statement is returned even when the signature fails, so a
 * caller can show what was claimed; it is null when the payload is unreadable.
 */
export async function verifyDsse(envelope, publicKeyHex) {
  const statement = readStatement(envelope);
  let valid = false;
  try {
    const signatures = envelope.signatures ?? [];
    if (signatures.length === 1) {
      const bytes = pae(envelope.payloadType, fromBase64(envelope.payload));
      valid = await verifyBytes(publicKeyHex, fromBase64(signatures[0].sig), bytes);
    }
  } catch {
    valid = false;
  }
  return { valid, statement };
}
