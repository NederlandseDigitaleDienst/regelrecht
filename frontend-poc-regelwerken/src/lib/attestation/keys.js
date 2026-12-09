// Ed25519 keys and signatures through WebCrypto.

import { fromHex, sha256Hex, toHex } from './bytes.js';

const ED25519 = { name: 'Ed25519' };

/** keyid: 'sha256:' + the first 16 hex characters of sha256(raw public key). */
export async function keyIdOf(publicKeyHex) {
  return 'sha256:' + (await sha256Hex(fromHex(publicKeyHex))).slice(0, 16);
}

/** New Ed25519 key pair { privateKey, publicKey, publicKeyHex, keyid }; the private key is not extractable. */
export async function generateKeyPair() {
  const { privateKey, publicKey } = await crypto.subtle.generateKey(ED25519, false, ['sign', 'verify']);
  const publicKeyHex = toHex(new Uint8Array(await crypto.subtle.exportKey('raw', publicKey)));
  return { privateKey, publicKey, publicKeyHex, keyid: await keyIdOf(publicKeyHex) };
}

/** Sign bytes with a key pair from generateKeyPair. */
export async function signBytes(key, bytes) {
  return new Uint8Array(await crypto.subtle.sign(ED25519, key.privateKey, bytes));
}

/** Verify an Ed25519 signature against a raw public key in hex; false on any malformed input. */
export async function verifyBytes(publicKeyHex, signature, bytes) {
  try {
    const key = await crypto.subtle.importKey('raw', fromHex(publicKeyHex), ED25519, false, ['verify']);
    return await crypto.subtle.verify(ED25519, key, signature, bytes);
  } catch {
    return false;
  }
}
