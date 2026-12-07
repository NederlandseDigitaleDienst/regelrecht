// Compare the relations derived from the model with the relations read in the text, and turn
// the differences into findings of the relational layer (see verkenning/drie-lagen.md).
//
// The comparison knows only the eight positions and their two tables. Role ids and acts are
// opaque: what a role is called, and which act sets which position, lives in a profile.
//
// Rules:
//   correlatief-ontbreekt       (vraag) the text asserts a relation that the derived set carries
//                               on neither side
//   handeling-zonder-bevoegde   (gat)   a derived bevoegdheid on an act for which no one at all
//                               holds a gebondenheid; derived input is closed under correlatives,
//                               so this mainly guards against malformed input
//   tegenstrijdig               (fout)  opposite positions for the same holder, counterparty and
//                               act, in the union of derived and annotated relations
// An annotated relation that the derived set carries, on either side, goes into `matched`.
//
// Output is sorted and free of duplicates, so the same input gives the same list whatever order
// the relations came in.
import { jcs } from '../lib/attestation/jcs.js';
import { sha256Hex } from '../lib/attestation/bytes.js';
import { LABELS, OPPOSITE, correlativeOf, pairKey, relationKey } from './hohfeld.js';

const byKey = (a, b) => (a < b ? -1 : a > b ? 1 : 0);
const WEIGHT_ORDER = { fout: 0, gat: 1, vraag: 2 };

const groundText = (g) => (g ? `${g.element}:${g.path}` : 'onbekend');

/** Group relations by key, keeping every ground that asserts the same relation. */
function index(relations) {
  const map = new Map();
  for (const r of relations) {
    const key = relationKey(r);
    const entry = map.get(key) ?? { relation: r, grounds: new Set() };
    entry.grounds.add(groundText(r.ground));
    map.set(key, entry);
  }
  return map;
}

const evidenceOf = (...entries) => [...new Set(entries.flatMap((e) => [...e.grounds]))].sort(byKey).join('; ');

function defaultRoleLabel(role) {
  return `'${role}'`;
}

function actLabel(act) {
  const [law, article, term] = String(act).split('#');
  if (article === undefined) return law;
  return `artikel ${article} van ${law}${term ? ` (${term})` : ''}`;
}

const positionWord = (p) => LABELS[p].label.toLowerCase();

/**
 * Compare derived relations (from the model) with annotated relations (from the text).
 * options.roleLabel maps a role id to the words the UI shows for it; by default the id itself.
 */
export function compareRelations(derived, annotated, options = {}) {
  const role = options.roleLabel ?? defaultRoleLabel;
  const derivedIndex = index(derived);
  const annotatedIndex = index(annotated);
  const findings = [];
  const matched = [];

  // 1. Text against model: matched, or a question when the model carries neither side.
  const reportedPairs = new Set();
  for (const key of [...annotatedIndex.keys()].sort(byKey)) {
    const entry = annotatedIndex.get(key);
    const r = entry.relation;
    const same = derivedIndex.get(key);
    const corr = derivedIndex.get(relationKey(correlativeOf(r)));
    if (same || corr) {
      const hit = same ?? corr;
      matched.push({
        key,
        via: same ? 'gelijk' : 'correlatief',
        annotated: r,
        derived: hit.relation,
        evidence: evidenceOf(entry, hit),
      });
      continue;
    }
    // Both sides of one relation written down in the text are one question, not two.
    const pk = pairKey(r);
    if (reportedPairs.has(pk)) continue;
    reportedPairs.add(pk);
    const c = correlativeOf(r);
    findings.push({
      layer: 'relationeel',
      weight: 'vraag',
      kind: 'correlatief-ontbreekt',
      anchor: key,
      evidence: evidenceOf(entry),
      text:
        `De tekst geeft ${role(r.holder)} een ${positionWord(r.position)} tegenover ${role(r.counterparty)} ` +
        `bij ${actLabel(r.act)}; het model draagt die niet, en ook het correlatief niet ` +
        `(${positionWord(c.position)} van ${role(c.holder)}).`,
    });
  }

  // 2. A power on an act that binds no one.
  const boundActs = new Set([...derivedIndex.values()].filter((e) => e.relation.position === 'gebondenheid').map((e) => e.relation.act));
  for (const key of [...derivedIndex.keys()].sort(byKey)) {
    const entry = derivedIndex.get(key);
    const r = entry.relation;
    if (r.position !== 'bevoegdheid' || boundActs.has(r.act)) continue;
    findings.push({
      layer: 'relationeel',
      weight: 'gat',
      kind: 'handeling-zonder-bevoegde',
      anchor: key,
      evidence: evidenceOf(entry),
      text:
        `Het model geeft ${role(r.holder)} een bevoegdheid bij ${actLabel(r.act)}, ` +
        `maar niemand heeft daar de gebondenheid die erbij hoort.`,
    });
  }

  // 3. Opposites for the same holder, counterparty and act, over derived and annotated together.
  const union = new Map();
  for (const [key, e] of [...derivedIndex, ...annotatedIndex]) {
    const entry = union.get(key) ?? { relation: e.relation, grounds: new Set() };
    e.grounds.forEach((g) => entry.grounds.add(g));
    union.set(key, entry);
  }
  const reportedConflicts = new Set();
  for (const key of [...union.keys()].sort(byKey)) {
    const a = union.get(key);
    const r = a.relation;
    const oppositeKey = relationKey({ ...r, position: OPPOSITE[r.position] });
    const b = union.get(oppositeKey);
    if (!b) continue;
    // One conflict shows up four times in a closed set: as A–B, as B–A and on the correlative
    // side. Report it once, under the smallest of those names.
    const forward = [key, oppositeKey].sort(byKey).join(' / ');
    const backward = [relationKey(correlativeOf(r)), relationKey(correlativeOf(b.relation))].sort(byKey).join(' / ');
    const conflict = forward < backward ? forward : backward;
    if (reportedConflicts.has(conflict)) continue;
    reportedConflicts.add(conflict);
    const [first, second] = [r, b.relation].sort((x, y) => byKey(x.position, y.position));
    findings.push({
      layer: 'relationeel',
      weight: 'fout',
      kind: 'tegenstrijdig',
      anchor: conflict,
      evidence: evidenceOf(a, b),
      text:
        `Bij ${actLabel(r.act)} heeft ${role(r.holder)} tegenover ${role(r.counterparty)} ` +
        `zowel een ${positionWord(first.position)} als een ${positionWord(second.position)}.`,
    });
  }

  // A relation that conflicts is reported as the conflict, not also as a question: the
  // conflict is the stronger finding, and saying it twice is noise.
  const inConflict = new Set();
  for (const f of findings) {
    if (f.weight !== 'fout') continue;
    for (const key of f.anchor.split(' / ')) inConflict.add(key);
  }
  const conflicting = (f) => {
    if (f.weight !== 'vraag') return false;
    const r = annotatedIndex.get(f.anchor)?.relation;
    return inConflict.has(f.anchor) || (r && inConflict.has(relationKey(correlativeOf(r))));
  };
  for (let i = findings.length - 1; i >= 0; i--) if (conflicting(findings[i])) findings.splice(i, 1);

  findings.sort((x, y) => WEIGHT_ORDER[x.weight] - WEIGHT_ORDER[y.weight] || byKey(x.kind, y.kind) || byKey(x.anchor, y.anchor) || byKey(x.evidence, y.evidence));
  matched.sort((x, y) => byKey(x.key, y.key));
  return { findings, matched };
}

/** Fingerprint of a list of findings: SHA-256 (hex) over the JCS of the list, sorted. */
export async function findingsDigest(findings) {
  const sorted = findings.map((f) => [jcs(f), f]).sort((a, b) => byKey(a[0], b[0])).map(([, f]) => f);
  return sha256Hex(jcs(sorted));
}
