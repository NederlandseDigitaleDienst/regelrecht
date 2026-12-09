// Layer 2, "who declares what": an in-toto Statement v1 about the regelwerk versions.
// Answers: which body declared what about exactly these bytes?
// https://github.com/in-toto/attestation/blob/main/spec/v1/statement.md
//
// What is signed is the establishment (vaststelling) of the regelwerken: the
// machine-executable reading the body applies in its execution, not the regulation itself
// (RFC-002/042). Authority follows from the law (legal_basis), not from the signature; who
// established the source regulation (e.g. the raad for a verordening) is recorded per
// regelwerk as bron_vastgesteld_door. The predicate is data and keeps its Dutch field names.

import { compareRegelwerkVersions, hexFromRegulationHash, regelwerkName } from './manifest.js';

export const STATEMENT_TYPE = 'https://in-toto.io/Statement/v1';
export const PREDICATE_TYPE = 'https://regelrecht.example/attestation/regelwerk-vaststelling/v0.1';
export const DECLARATION_TEXT =
  'Het bestuursorgaan stelt deze regelwerken vast als de machine-uitvoerbare uitleg die het bij de uitvoering hanteert.';

/** Scope with only the known codes that are set, so absent and empty compare equal. */
export function normalizeScope(scope) {
  const out = {};
  for (const k of ['gemeente_code', 'waterschap_code']) {
    if (scope?.[k] != null && scope[k] !== '') out[k] = String(scope[k]);
  }
  return out;
}

/**
 * What a closed round on the test track adds to the predicate: which round, the digest of its
 * manifest, and its outcome in numbers. The manifest itself travels in the bundle; this pins it.
 * round = { manifest, digest } as testbaan/round.js returns it, or null.
 */
export function validationOf(round) {
  if (!round) return null;
  const m = round.manifest;
  const scenarios = m.scenarios ?? [];
  return {
    ronde: m.ronde,
    rondemanifest_sha256: round.digest,
    scenarios: { totaal: scenarios.length, groen: scenarios.filter((s) => s.uitkomst === 'groen').length },
    blinde_vlekken: (m.dekking?.blinde_vlekken ?? []).length,
    open_rechtsvragen: (m.relaties?.bevindingen ?? []).filter((f) => f.gewicht === 'vraag').length,
    vastgelegde_keuzes: (m.dekking?.aanvaard_zonder_logica ?? []).length,
    aanvaarde_markeringen: (m.dekking?.aanvaarde_markeringen ?? []).length,
  };
}

/**
 * The predicate: what the bestuursorgaan declares. Every predicate field is shaped here,
 * so it can follow the authority RFCs without touching the rest of the library.
 *
 * besluit = {
 *   bestuursorgaan: { naam, oin, scope?: { gemeente_code?, waterschap_code? } },
 *   ondertekenaar: { functie },                       // a function, never a person
 *   datum, kenmerk,
 *   regelwerken?: [{ id, valid_from, bron_vastgesteld_door,
 *                    legal_basis: [{ law_id, article }],
 *                    implements: [{ law, article, open_term }] }],
 *   aanvaarde_markeringen?: [{ regelwerk, artikel, omschrijving }],  // accepted gaps (RFC-031)
 * }
 * The regulation_hash per regelwerk comes from the manifest, never from the caller.
 */
export function buildPredicate({ vaststelling, manifest, manifestDigest, besluit, round = null }) {
  const metadata = new Map((besluit.regelwerken ?? []).map((r) => [regelwerkName(r), r]));
  const regelwerken = [...manifest.bestanden].sort(compareRegelwerkVersions).map((entry) => {
    const name = regelwerkName(entry);
    const m = metadata.get(name) ?? {};
    metadata.delete(name);
    return {
      id: entry.id,
      valid_from: entry.valid_from,
      regulation_hash: entry.regulation_hash,
      bron_vastgesteld_door: m.bron_vastgesteld_door ?? null,
      legal_basis: m.legal_basis ?? [],
      implements: m.implements ?? [],
    };
  });
  if (metadata.size > 0) {
    throw new Error(`metadata for regelwerken not in the manifest: ${[...metadata.keys()].join(', ')}`);
  }
  const { naam, oin, scope } = besluit.bestuursorgaan;
  return {
    vaststelling: { slug: vaststelling.slug, titel: vaststelling.titel },
    verklaring: DECLARATION_TEXT,
    bestuursorgaan: { naam, oin, scope: normalizeScope(scope) },
    ondertekenaar: { functie: besluit.ondertekenaar.functie },
    besluit: { datum: besluit.datum, kenmerk: besluit.kenmerk },
    regelwerken,
    aanvaarde_markeringen: (besluit.aanvaarde_markeringen ?? []).map(({ regelwerk, artikel, omschrijving }) => ({
      regelwerk,
      artikel,
      omschrijving,
    })),
    // The whole set in one hash: a version added or removed changes it.
    manifest: { sha256: manifestDigest, aantal: regelwerken.length },
    ...(round ? { validatie: validationOf(round) } : {}),
  };
}

/**
 * in-toto Statement v1 with one subject per regelwerk version. in-toto wants the digest
 * as bare hex, so the 'sha256:' prefix of regulation_hash is stripped.
 */
export function buildStatement({ vaststelling, manifest, manifestDigest, besluit, round = null }) {
  const subject = [...manifest.bestanden].sort(compareRegelwerkVersions).map((entry) => ({
    name: regelwerkName(entry),
    digest: { sha256: hexFromRegulationHash(entry.regulation_hash) },
  }));
  return {
    _type: STATEMENT_TYPE,
    subject,
    predicateType: PREDICATE_TYPE,
    predicate: buildPredicate({ vaststelling, manifest, manifestDigest, besluit, round }),
  };
}
