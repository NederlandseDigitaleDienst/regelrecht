// The relational layer of a round: derive relations from the round's regelwerken through a
// profile, compare them with the pinned annotations of the package, and describe the outcome
// for the round manifest. Deterministic given the files, the profile and the annotations; the
// manifest carries the digest of each, so a signature covers exactly what was compared.
import { jcs } from '../lib/attestation/jcs.js';
import { sha256Hex, utf8 } from '../lib/attestation/bytes.js';
import { deriveRelations, loadProfile, relationsDigest } from './derive.js';
import { annotationsDigest, loadAnnotations } from './annotations.js';
import { compareRelations, findingsDigest } from './compare.js';
import { grammarDigest, loadGrammar, readTexts } from './patterns.js';

/**
 * relations = { profileText, annotationsText?, grammarText? } → { derived, unresolved,
 * annotations, readings, findings, matched, manifest }. Without annotations the text side is empty: the layer then
 * only reports what the model itself says.
 */
export async function relationsOfRound(files, { profileText, annotationsText = null, grammarText = null }) {
  const profile = loadProfile(profileText);
  const { relations: derived, unresolved = [] } = deriveRelations(files, profile);
  const annotations = annotationsText ? loadAnnotations(annotationsText) : { entries: [], relations: [], anchors: [] };
  const { findings, matched } = compareRelations(derived, annotations.relations);
  // What the fixed formulations of the text say, by the pattern grammar: readings, not yet
  // compared, since a reading names its holder in the words of the text.
  const grammar = grammarText ? loadGrammar(grammarText) : null;
  const readings = grammar ? readTexts(files, grammar) : [];
  const manifest = {
    profiel_sha256: await sha256Hex(utf8(profileText)),
    kaart_sha256: await relationsDigest(derived),
    afgeleid: derived.length,
    onopgelost: unresolved.map((u) => ({ regel: u.rule, pad: u.path, reden: u.reason })),
    annotaties_sha256: annotationsText ? await annotationsDigest(annotations) : null,
    geannoteerd_door: [...new Set(annotations.entries.map((e) => e.door))].sort(),
    overeenkomsten: matched.length,
    bevindingen: findings.map((f) => ({ gewicht: f.weight, soort: f.kind, anker: f.anchor, tekst: f.text })),
    bevindingen_sha256: await findingsDigest(findings),
    ...(grammar
      ? {
          patronen: {
            bron: grammar.bron,
            grammatica_sha256: await grammarDigest(grammar),
            lezingen: readings.map((r) => ({
              regelwerk: r.regelwerk,
              artikel: r.artikel,
              patroon: r.patroon,
              aanwijzing: r.bron,
              positie: r.positie,
              zekerheid: r.zekerheid,
              houder: r.houder,
            })),
          },
        }
      : {}),
  };
  return { derived, unresolved, annotations, readings, findings, matched, manifest };
}

/** The digest of the relational part of a manifest, for tests and the UI. */
export async function relationsManifestDigest(manifest) {
  return sha256Hex(utf8(jcs(manifest)));
}
