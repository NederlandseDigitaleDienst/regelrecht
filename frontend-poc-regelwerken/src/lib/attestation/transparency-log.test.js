import { describe, expect, it } from 'vitest';
import { fromHex, toHex } from './bytes.js';
import { generateKeyPair } from './keys.js';
import {
  leafHashOf,
  merklePath,
  merkleRoot,
  TransparencyLog,
  verifyInclusion,
  verifySignedTreeHead,
} from './transparency-log.js';

// The eight leaves and tree heads used throughout the certificate-transparency test suites.
const CT_LEAVES = [
  '',
  '00',
  '10',
  '2021',
  '3031',
  '40414243',
  '5051525354555657',
  '606162636465666768696a6b6c6d6e6f',
];
const CT_ROOTS = [
  '6e340b9cffb37a989ca544e6bb780a2c78901d3fb33738768511a30617afa01d',
  'fac54203e7cc696cf0dfcb42c92a1d9dbaf70ad9e621f4bd8d98662f00e3c125',
  'aeb6bcfe274b70a14fb067a5e5578264db0fa9b51af5e0ba159158f329e06e77',
  'd37ee418976dd95753c1c73862b9398fa2a2cf9b4ff0fdfe8b30cd95209614b7',
  '4e3bbb1f7b478dcfe71fb631631519a3bca12c9aefca1612bfce4c13a86264d4',
  '76e67dadbcdf1e10e1b74ddc608abd2f98dfb16fbce75277b5232a127f2087ef',
  'ddb89be403809e325750d3d263cd78929c2942b7942a34b77e122c9594a74c8c',
  '5dc9da79a70659a9ad559cb701ded9a2ab9d823aad2f4960cfe370eff4604328',
];

async function ctLeafHashes() {
  return Promise.all(CT_LEAVES.map((h) => leafHashOf(fromHex(h))));
}

describe('Merkle tree (RFC 6962)', () => {
  it('reproduces the certificate-transparency tree heads for sizes 1..8', async () => {
    const leaves = await ctLeafHashes();
    for (let n = 1; n <= 8; n++) expect(toHex(await merkleRoot(leaves.slice(0, n)))).toBe(CT_ROOTS[n - 1]);
  });

  it('hashes the empty tree as SHA-256 of nothing', async () => {
    expect(toHex(await merkleRoot([]))).toBe('e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855');
  });

  it('verifies every inclusion proof over the CT leaves', async () => {
    const leaves = await ctLeafHashes();
    for (let n = 1; n <= 8; n++) {
      for (let m = 0; m < n; m++) {
        const proof = (await merklePath(m, leaves.slice(0, n))).map(toHex);
        expect(
          await verifyInclusion({ leafHash: toHex(leaves[m]), index: m, treeSize: n, proof, rootHash: CT_ROOTS[n - 1] }),
        ).toBe(true);
      }
    }
  });
});

describe('TransparencyLog', () => {
  it('proves inclusion of every index for every tree size 1..33', async () => {
    const log = new TransparencyLog('Test-log (fictief)', await generateKeyPair());
    for (let i = 0; i < 33; i++) await log.append({ soort: 'test', nummer: i });
    expect(log.size).toBe(33);
    for (let n = 1; n <= 33; n++) {
      const sth = await log.signedTreeHead(n, '2026-01-01T00:00:00Z');
      expect(sth.grootte).toBe(n);
      for (let m = 0; m < n; m++) {
        const proof = await log.inclusionProof(m, n);
        const ok = await verifyInclusion({
          leafHash: log.entries[m].leafHash,
          index: m,
          treeSize: n,
          proof,
          rootHash: sth.wortel,
        });
        if (!ok) throw new Error(`inclusion failed for index ${m} in tree ${n}`);
      }
    }
  });

  it('rejects a changed leaf, a changed proof, a wrong index or a wrong size', async () => {
    const log = new TransparencyLog('Test-log (fictief)', await generateKeyPair());
    for (let i = 0; i < 13; i++) await log.append({ nummer: i });
    const sth = await log.signedTreeHead();
    const base = { leafHash: log.entries[5].leafHash, index: 5, treeSize: 13, proof: await log.inclusionProof(5), rootHash: sth.wortel };
    expect(await verifyInclusion(base)).toBe(true);
    expect(await verifyInclusion({ ...base, leafHash: log.entries[6].leafHash })).toBe(false);
    for (let i = 0; i < base.proof.length; i++) {
      const proof = [...base.proof];
      proof[i] = proof[i].replace(/^./, (c) => (c === '0' ? '1' : '0'));
      expect(await verifyInclusion({ ...base, proof })).toBe(false);
    }
    expect(await verifyInclusion({ ...base, proof: base.proof.slice(1) })).toBe(false);
    expect(await verifyInclusion({ ...base, proof: [...base.proof, base.proof[0]] })).toBe(false);
    expect(await verifyInclusion({ ...base, index: 4 })).toBe(false);
    // A size that changes the shape of the path fails. A size with the same shape (13 or 14
    // for leaf 5) passes here by design (RFC 9162 §2.1.3.2): the size is bound by the
    // signed tree head, which verifyBundle checks before it checks inclusion.
    expect(await verifyInclusion({ ...base, treeSize: 6 })).toBe(false);
    expect(await verifyInclusion({ ...base, index: 13 })).toBe(false);
  });

  it('signs tree heads with the log key', async () => {
    const key = await generateKeyPair();
    const log = new TransparencyLog('Test-log (fictief)', key);
    await log.append({ nummer: 0 });
    const sth = await log.signedTreeHead();
    expect(await verifySignedTreeHead(sth, key.publicKeyHex)).toBe(true);
    expect(await verifySignedTreeHead({ ...sth, grootte: 2 }, key.publicKeyHex)).toBe(false);
    expect(await verifySignedTreeHead(sth, (await generateKeyPair()).publicKeyHex)).toBe(false);
  });
});
