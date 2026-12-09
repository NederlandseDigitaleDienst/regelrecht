// Layer 1, "what": the exact bytes of every regelwerk version, bundled in a manifest.
// Answers: is this precisely the set of regelwerk versions that was established?
// A regelwerk is one regulation ($id); each version is one YAML file named after its
// valid_from (RFC-044). The hash covers the raw file bytes, in the form the engine writes
// into its receipt (RFC-013: `regulation_hash: "sha256:<hex>"`), so a receipt can be
// matched against an established set without conversion.

import { jcs } from './jcs.js';
import { sha256Hex, utf8 } from './bytes.js';

export const MANIFEST_TYPE = 'https://regelrecht.example/regelwerk-manifest/v0.1';

/** Order of manifest entries and subjects: by id, then valid_from (UTF-16 code units). */
export function compareRegelwerkVersions(a, b) {
  if (a.id !== b.id) return a.id < b.id ? -1 : 1;
  if (a.valid_from !== b.valid_from) return a.valid_from < b.valid_from ? -1 : 1;
  return 0;
}

/** Name of one regelwerk version, used as in-toto subject name and in messages. */
export function regelwerkName({ id, valid_from }) {
  return `regelwerk:${id}@${valid_from}`;
}

/** 'sha256:<hex>', as the engine writes it (RFC-013). */
export function toRegulationHash(hexDigest) {
  return `sha256:${hexDigest}`;
}

/** Hex part of a regulation_hash; null when it is not a sha256 hash. */
export function hexFromRegulationHash(hash) {
  const m = /^sha256:([0-9a-f]{64})$/.exec(hash ?? '');
  return m ? m[1] : null;
}

const SCHEMA_LINE = /^\$schema:\s*["']?([^"'\s#]+)["']?/m;

/** The `$schema` URL from the first `$schema:` line of a YAML text; null if absent. */
export function readSchema(content) {
  return SCHEMA_LINE.exec(content)?.[1] ?? null;
}

/**
 * Manifest entries [{ id, valid_from, schema, regulation_hash, pad, bytes }], sorted by id
 * and valid_from. `schema` comes from the input, or else from the file's `$schema:` line.
 * Throws when a file lacks id/valid_from or when a regelwerk version occurs twice.
 */
export async function digestFiles(files) {
  const entries = await Promise.all(
    files.map(async ({ path, content, id, valid_from, schema }) => {
      if (typeof id !== 'string' || !id || typeof valid_from !== 'string' || !valid_from) {
        throw new TypeError(`file ${path}: id and valid_from are required`);
      }
      const bytes = utf8(content);
      return {
        id,
        valid_from,
        schema: schema ?? readSchema(content),
        regulation_hash: toRegulationHash(await sha256Hex(bytes)),
        pad: path,
        bytes: bytes.length,
      };
    }),
  );
  entries.sort(compareRegelwerkVersions);
  for (let i = 1; i < entries.length; i++) {
    if (compareRegelwerkVersions(entries[i - 1], entries[i]) === 0) {
      throw new Error(`${regelwerkName(entries[i])} occurs twice`);
    }
  }
  return entries;
}

/**
 * Manifest over files [{ path, content, id, valid_from, schema?, scope? }].
 * Returns { manifest, canonical, digest } with canonical = jcs(manifest) and
 * digest = sha256Hex(canonical).
 */
export async function buildManifest(files) {
  const manifest = { _type: MANIFEST_TYPE, bestanden: await digestFiles(files) };
  const canonical = jcs(manifest);
  return { manifest, canonical, digest: await sha256Hex(canonical) };
}
