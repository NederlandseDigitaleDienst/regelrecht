// Layer 3c, "public record": an append-only Merkle log (RFC 6962 / RFC 9162).
// Answers: is this signature recorded publicly, so it cannot be quietly withdrawn or shown
// to one party and hidden from another?
//
// Real: the Merkle tree hash, inclusion proofs and their verification follow RFC 6962 §2.1
// and RFC 9162 §2.1.3.2. Simplified: the log lives in memory, there is no consistency proof
// between tree heads and no witnesses. The signed tree head is signed data and keeps the
// Dutch field names agreed for it: { log, grootte, wortel, tijd, handtekening }.

import { bytesEqual, concat, fromBase64, fromHex, sha256, toBase64, toHex, utf8 } from './bytes.js';
import { jcs } from './jcs.js';
import { signBytes, verifyBytes } from './keys.js';

const LEAF_PREFIX = new Uint8Array([0x00]);
const NODE_PREFIX = new Uint8Array([0x01]);

/** RFC 6962 leaf hash: SHA-256(0x00 || data). */
export async function leafHashOf(data) {
  return sha256(concat(LEAF_PREFIX, data));
}

/** RFC 6962 interior node hash: SHA-256(0x01 || left || right). */
export async function nodeHash(left, right) {
  return sha256(concat(NODE_PREFIX, left, right));
}

/** Largest power of two strictly smaller than n (n >= 2). */
function splitPoint(n) {
  let k = 1;
  while (k * 2 < n) k *= 2;
  return k;
}

/** MTH over leaf hashes [start, end), memoized in `cache`. */
async function subtreeHash(leaves, start, end, cache) {
  const n = end - start;
  if (n === 0) return sha256(new Uint8Array(0));
  if (n === 1) return leaves[start];
  const key = `${start}:${end}`;
  if (!cache.has(key)) {
    const k = splitPoint(n);
    cache.set(
      key,
      nodeHash(await subtreeHash(leaves, start, start + k, cache), await subtreeHash(leaves, start + k, end, cache)),
    );
  }
  return cache.get(key);
}

/** Merkle tree hash (RFC 6962 §2.1) over a list of leaf hashes (bytes). */
export async function merkleRoot(leafHashes) {
  return subtreeHash(leafHashes, 0, leafHashes.length, new Map());
}

/** Audit path PATH(m, D[n]) (RFC 6962 §2.1.1) over leaf hashes, as bytes, leaf to root. */
export async function merklePath(m, leafHashes, cache = new Map()) {
  async function path(m, start, end) {
    const n = end - start;
    if (n <= 1) return [];
    const k = splitPoint(n);
    if (m < k) return [...(await path(m, start, start + k)), await subtreeHash(leafHashes, start + k, end, cache)];
    return [...(await path(m - k, start + k, end)), await subtreeHash(leafHashes, start, start + k, cache)];
  }
  if (!(m >= 0 && m < leafHashes.length)) throw new RangeError(`index ${m} outside tree of ${leafHashes.length}`);
  return path(m, 0, leafHashes.length);
}

function sthBody({ log, grootte, wortel, tijd }) {
  return utf8(jcs({ log, grootte, wortel, tijd }));
}

export class TransparencyLog {
  /** @param name log name; @param key key pair from generateKeyPair */
  constructor(name, key) {
    this.name = name;
    this.key = key;
    this.publicKeyHex = key.publicKeyHex;
    /** [{ index, entry, leafHash }] */
    this.entries = [];
    this._leaves = [];
    this._cache = new Map();
  }

  get size() {
    return this.entries.length;
  }

  /**
   * Append any JSON entry; the leaf data is utf8(jcs(entry)). Kept generic so that other
   * events (a withdrawal, say) can be logged next to `soort: 'vaststelling'`.
   */
  async append(entry) {
    const leaf = await leafHashOf(utf8(jcs(entry)));
    const index = this.entries.length;
    const leafHash = toHex(leaf);
    this._leaves.push(leaf);
    this.entries.push({ index, entry, leafHash });
    return { index, leafHash };
  }

  _checkSize(size) {
    if (!Number.isInteger(size) || size < 0 || size > this.size) {
      throw new RangeError(`tree size ${size} outside 0..${this.size}`);
    }
  }

  /** Signed tree head over the first `size` entries, at `timeIso` (default: now). */
  async signedTreeHead(size = this.size, timeIso = new Date().toISOString()) {
    this._checkSize(size);
    const head = {
      log: this.name,
      grootte: size,
      wortel: toHex(await subtreeHash(this._leaves, 0, size, this._cache)),
      tijd: timeIso,
    };
    return { ...head, handtekening: toBase64(await signBytes(this.key, sthBody(head))) };
  }

  /** Inclusion proof of entry `index` in the tree of the first `size` entries, as hex. */
  async inclusionProof(index, size = this.size) {
    this._checkSize(size);
    if (!(Number.isInteger(index) && index >= 0 && index < size)) {
      throw new RangeError(`index ${index} outside tree of ${size}`);
    }
    const path = await merklePath(index, this._leaves.slice(0, size), this._cache);
    return path.map(toHex);
  }
}

/** Verify an inclusion proof with the algorithm of RFC 9162 §2.1.3.2. */
export async function verifyInclusion({ leafHash, index, treeSize, proof, rootHash }) {
  try {
    if (!(Number.isInteger(index) && Number.isInteger(treeSize) && index >= 0 && index < treeSize)) return false;
    let fn = index;
    let sn = treeSize - 1;
    let r = fromHex(leafHash);
    for (const p of proof) {
      if (sn === 0) return false;
      const ph = fromHex(p);
      if (fn % 2 === 1 || fn === sn) {
        r = await nodeHash(ph, r);
        if (fn % 2 === 0) {
          while (fn % 2 === 0 && fn !== 0) {
            fn = Math.floor(fn / 2);
            sn = Math.floor(sn / 2);
          }
        }
      } else {
        r = await nodeHash(r, ph);
      }
      fn = Math.floor(fn / 2);
      sn = Math.floor(sn / 2);
    }
    return sn === 0 && bytesEqual(r, fromHex(rootHash));
  } catch {
    return false;
  }
}

/** Does the signature on a signed tree head hold under the log's public key? */
export async function verifySignedTreeHead(sth, logPublicKeyHex) {
  try {
    return await verifyBytes(logPublicKeyHex, fromBase64(sth.handtekening), sthBody(sth));
  } catch {
    return false;
  }
}
