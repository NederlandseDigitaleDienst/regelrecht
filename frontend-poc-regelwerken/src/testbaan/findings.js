// Every finding of a round in one list, in one shape: a layer (what looked), a weight (what
// it asks of whom), a kind, an anchor and a sentence. The weight decides the handling:
//   fout   the round is wrong: it holds the keuring back;
//   gat    something is not covered: cover it, or record it as a deliberate choice;
//   vraag  a question of law: a jurist answers it, and the question goes along, open or
//          answered, into what is signed. It does not hold the keuring back.
// The blind spots keep their name: it says where the test track did not look. As findings
// they are gaps.

export const WEIGHT_ORDER = { fout: 0, gat: 1, vraag: 2 };
export const LAYER_ORDER = { dynamisch: 0, structureel: 1, relationeel: 2 };

/** The layer a blind spot belongs to: what the trace saw, or what the YAML says. */
const SPOT_LAYER = {
  'nooit-geraakt': 'dynamisch',
  'niet-getoetst': 'dynamisch',
  'half-gedekt': 'dynamisch',
  'zonder-logica': 'structureel',
};

const byKey = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

/** The findings of a driven round: red scenarios, blind spots and relational findings. */
export function findingsOf(round) {
  const out = [];
  for (const s of round.scenarios ?? []) {
    if (s.ok) continue;
    out.push({
      layer: 'dynamisch',
      weight: 'fout',
      kind: 'rood',
      anchor: s.name,
      text: `Scenario "${s.name}" is rood${s.failedStep ? ` bij "${s.failedStep}"` : ''}.`,
    });
  }
  for (const b of round.coverage?.blindSpots ?? []) {
    out.push({
      layer: SPOT_LAYER[b.kind] ?? 'structureel',
      weight: 'gat',
      kind: b.kind,
      anchor: `${b.law}${b.article ? `#${b.article}` : ''}`,
      law: b.law,
      article: b.article,
      text: b.what,
    });
  }
  for (const f of round.relations?.findings ?? []) {
    out.push({ layer: f.layer, weight: f.weight, kind: f.kind, anchor: f.anchor, text: f.text });
  }
  return out.sort(
    (x, y) =>
      WEIGHT_ORDER[x.weight] - WEIGHT_ORDER[y.weight] ||
      LAYER_ORDER[x.layer] - LAYER_ORDER[y.layer] ||
      byKey(x.kind, y.kind) ||
      byKey(x.anchor, y.anchor),
  );
}

/** How many findings of each weight: { fout, gat, vraag }. */
export function countsOf(findings) {
  const c = { fout: 0, gat: 0, vraag: 0 };
  for (const f of findings) c[f.weight] += 1;
  return c;
}
