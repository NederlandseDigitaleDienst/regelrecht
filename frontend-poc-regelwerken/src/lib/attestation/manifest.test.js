import { describe, expect, it } from 'vitest';
import { sha256Hex } from './bytes.js';
import { jcs } from './jcs.js';
import { buildManifest, MANIFEST_TYPE, readSchema } from './manifest.js';
import { buildStatement, PREDICATE_TYPE } from './statement.js';
import { exampleBesluit, exampleFiles, SCHEMA, VASTSTELLING } from './fixtures.js';

describe('buildManifest', () => {
  it('hashes the raw bytes per regelwerk version and sorts by id, valid_from', async () => {
    const files = exampleFiles();
    const { manifest, canonical, digest } = await buildManifest([...files].reverse());
    expect(manifest._type).toBe(MANIFEST_TYPE);
    expect(manifest.bestanden.map((b) => `${b.id}@${b.valid_from}`)).toEqual([
      'test_beleidsregel_voorbeeld@2025-07-01',
      'test_verordening_voorbeeld@2025-01-01',
      'test_verordening_voorbeeld@2026-01-01',
    ]);
    const first = manifest.bestanden[1];
    expect(first.regulation_hash).toBe('sha256:' + (await sha256Hex(files[0].content)));
    expect(first.schema).toBe(SCHEMA);
    expect(first.bytes).toBe(new TextEncoder().encode(files[0].content).length);
    expect(canonical).toBe(jcs(manifest));
    expect(digest).toBe(await sha256Hex(canonical));
  });

  it('rejects a regelwerk version that occurs twice', async () => {
    const files = exampleFiles();
    await expect(buildManifest([...files, { ...files[0], path: 'elders.yaml' }])).rejects.toThrow();
  });

  it('reads $schema from the first $schema line', () => {
    expect(readSchema(`# kop\n$schema: "${SCHEMA}"\n$id: x\n`)).toBe(SCHEMA);
    expect(readSchema('$id: x\n')).toBe(null);
  });
});

describe('buildStatement', () => {
  it('has one subject per regelwerk version and the manifest in the predicate', async () => {
    const { manifest, digest } = await buildManifest(exampleFiles());
    const statement = buildStatement({ vaststelling: VASTSTELLING, manifest, manifestDigest: digest, besluit: exampleBesluit() });
    expect(statement._type).toBe('https://in-toto.io/Statement/v1');
    expect(statement.predicateType).toBe(PREDICATE_TYPE);
    expect(statement.subject).toHaveLength(3);
    expect(statement.subject[1]).toEqual({
      name: 'regelwerk:test_verordening_voorbeeld@2025-01-01',
      digest: { sha256: manifest.bestanden[1].regulation_hash.slice('sha256:'.length) },
    });
    const p = statement.predicate;
    expect(p.manifest).toEqual({ sha256: digest, aantal: 3 });
    expect(p.ondertekenaar).toEqual({ functie: 'burgemeester' });
    expect(p.besluit).toEqual({ datum: '2025-12-15', kenmerk: 'TEST-2025-0001' });
    expect(p.regelwerken[1].bron_vastgesteld_door).toBe('gemeenteraad van Testgemeente');
    expect(p.regelwerken[1].regulation_hash).toBe(manifest.bestanden[1].regulation_hash);
    expect(p.regelwerken[0].legal_basis).toEqual([]);
    expect(p.aanvaarde_markeringen).toHaveLength(1);
  });

  it('refuses metadata for a regelwerk outside the manifest', async () => {
    const { manifest, digest } = await buildManifest(exampleFiles());
    const besluit = exampleBesluit();
    besluit.regelwerken.push({ id: 'test_onbekend', valid_from: '2025-01-01' });
    expect(() => buildStatement({ vaststelling: VASTSTELLING, manifest, manifestDigest: digest, besluit })).toThrow();
  });
});
