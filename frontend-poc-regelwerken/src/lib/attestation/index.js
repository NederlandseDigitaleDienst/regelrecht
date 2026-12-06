// Attestation of regelwerken: authenticity is not inside the YAML but a separate statement
// about it, in three layers.
//   1. what     - SHA-256 per file, a JCS manifest and its digest          (manifest.js)
//   2. who/what - an in-toto Statement in a DSSE envelope, Ed25519-signed  (statement.js, dsse.js)
//   3. why trust- certificate, timestamp and transparency log             (pki.js, timestamp.js, transparency-log.js)
// Real: SHA-256, JCS, DSSE PAE + Ed25519 via WebCrypto, the Merkle log and its proofs.
// Simulated: the CA, the timestamp format, and the post-quantum half of a hybrid signature,
// which is absent (see HYBRID_ABSENT).

export { utf8, fromUtf8, toHex, fromHex, toBase64, fromBase64, sha256, sha256Hex } from './bytes.js';
export { jcs } from './jcs.js';
export {
  MANIFEST_TYPE,
  buildManifest,
  digestFiles,
  regelwerkName,
  readSchema,
  toRegulationHash,
  hexFromRegulationHash,
} from './manifest.js';
export {
  STATEMENT_TYPE,
  PREDICATE_TYPE,
  DECLARATION_TEXT,
  buildStatement,
  buildPredicate,
  normalizeScope,
} from './statement.js';
export { generateKeyPair, keyIdOf } from './keys.js';
export { PAYLOAD_TYPE, pae, signDsse, verifyDsse, readStatement } from './dsse.js';
export { CA_USAGE, createDemoCa, issueCertificate, verifyCertificate } from './pki.js';
export { TOKEN_FORMAT, createTimestampAuthority, timestamp, verifyTimestamp } from './timestamp.js';
export {
  TransparencyLog,
  verifyInclusion,
  verifySignedTreeHead,
  leafHashOf,
  merkleRoot,
  merklePath,
} from './transparency-log.js';
export { BUNDLE_TYPE, HYBRID_ABSENT, signStepwise, sign, createDemoInfrastructure, jsonSha256 } from './sign.js';
export { verifyBundle } from './verify.js';
