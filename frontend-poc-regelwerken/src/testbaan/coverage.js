// What a round's scenarios do and do not reach. All scenarios can be green while parts of
// the regelwerken are never touched; this module lays the traces over the regelwerken and
// names those parts.
//
// Kinds of blind spot, as in the Routekaart:
//   nooit-geraakt     an article that computes something (execution or definitions) that no
//                     scenario reaches
//   niet-getoetst     an output that is computed but that no Then step checks itself
//   half-gedekt       an IF of which some branch was never taken. Only IF counts as a choice
//                     here; the operands of AND/OR and MIN/MAX are not tracked.
//   zonder-logica     an article with text but no logic, no marking and no recorded reason
//
// Only the regelwerk files decide what counts: names come from the YAML. The result is
// sorted, so the same round gives the same list whatever order the files came in.
import * as yaml from 'js-yaml';

/** Articles whose text by nature carries no rule: recognised by title, not guessed per case. */
const DESCRIPTIVE_TITLES = [/^\*\*Begripsbepalingen\*\*/, /^\*\*Citeertitel\*\*/, /^\*\*Inwerkingtreding( en citeertitel)?\*\*/];

const byKey = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

/** The units of one regelwerk version that a scenario can reach. */
export function unitsOf(content) {
  const doc = yaml.load(content);
  const law = doc.$id;
  const articles = [];
  const outputs = [];
  for (const a of doc.articles ?? []) {
    const number = String(a.number);
    const mr = a.machine_readable;
    articles.push({
      law,
      article: number,
      title: /^\*\*([^*]+)\*\*/.exec(a.text ?? '')?.[1] ?? '',
      // Something a trace can land on: a computation, or a definition it resolves.
      reachable: Boolean(mr?.execution || mr?.definitions),
      // Any logic at all, including an open term declared or filled in.
      logic: Boolean(mr?.execution || mr?.definitions || mr?.open_terms || mr?.implements),
      marked: (mr?.markings ?? mr?.untranslatables ?? []).length > 0,
      descriptive: DESCRIPTIVE_TITLES.some((re) => re.test(a.text ?? '')),
    });
    for (const o of mr?.execution?.output ?? []) outputs.push({ law, article: number, output: o.name });
  }
  return { law, articles, outputs };
}

/**
 * Walk a trace and collect what it touched: articles (from anchors), outputs (action nodes,
 * attributed to the law they ran in) and the branch every IF took. An IF is identified by its
 * place in the expression of its output, so a nested IF that some scenarios skip does not
 * shift the identity of the others.
 */
export function touched(evaluation) {
  const articles = new Set();
  const outputs = new Set();
  const choices = []; // { key, law, output, taken, seen }

  function walk(node, law, output, path) {
    if (!node) return;
    let here = law;
    if (node.anchor?.law_id) {
      here = node.anchor.law_id;
      articles.add(`${here}#${node.anchor.article}`);
    }
    if (node.node_type === 'cross_law_reference' && typeof node.name === 'string' && node.name.includes('#')) {
      here = node.name.split('#')[0];
    }
    let currentOutput = output;
    let currentPath = path;
    if (node.node_type === 'action') {
      currentOutput = node.name;
      currentPath = '';
      outputs.add(`${here}#${node.name}`);
    }
    if (node.node_type === 'operation' && node.name === 'IF') {
      const kids = node.children ?? [];
      // The engine stops at the first CASE that holds, so later CASEs are absent from the trace.
      const firstTrue = kids.find((k) => /^CASE_\d+$/.test(k.name) && k.result === true);
      choices.push({
        key: `${here}#${currentOutput}#${currentPath}`,
        law: here,
        output: currentOutput,
        taken: firstTrue ? firstTrue.name : 'DEFAULT',
        seen: kids.filter((k) => /^CASE_\d+$|^DEFAULT$/.test(k.name)).map((k) => k.name),
      });
    }
    (node.children ?? []).forEach((c, i) => {
      // A CASE carries its own index in its name; other children are told apart by position.
      const step = /^CASE_\d+$|^DEFAULT$/.test(c.name) ? c.name : `${c.name}[${i}]`;
      walk(c, here, currentOutput, node.node_type === 'action' ? step : `${currentPath}/${step}`);
    });
  }

  walk(evaluation.trace?.root, evaluation.law, evaluation.output, '');
  // The output asked for is computed even when the trace names it only in the root.
  outputs.add(`${evaluation.law}#${evaluation.output}`);
  return { articles, outputs, choices };
}

function branchName(b) {
  if (b === 'DEFAULT') return 'de standaardtak';
  return `geval ${Number(b.replace('CASE_', '')) + 1}`;
}

/**
 * Coverage of a round. files are { content }, results are scenario results from runner.js,
 * and accepted is { withoutLogic, markings } from accepted.js.
 */
export function coverage(files, results, accepted = { withoutLogic: [], markings: [] }) {
  const units = files.map((f) => unitsOf(f.content)).sort((a, b) => byKey(a.law, b.law));
  const reachedArticles = new Set();
  const reachedOutputs = new Set();
  const checkedOutputs = new Set();
  const choiceMap = new Map();

  for (const r of results) {
    for (const ev of r.evaluations) {
      const t = touched(ev);
      t.articles.forEach((a) => reachedArticles.add(a));
      t.outputs.forEach((o) => reachedOutputs.add(o));
      for (const c of t.choices) {
        const entry = choiceMap.get(c.key) ?? { law: c.law, output: c.output, branches: new Set(['DEFAULT']), taken: new Set() };
        c.seen.forEach((b) => entry.branches.add(b));
        entry.taken.add(c.taken);
        choiceMap.set(c.key, entry);
      }
    }
    // A Then step checks an output of the evaluation before it, in the law evaluated.
    for (const a of r.asserted) {
      if (a.law) checkedOutputs.add(`${a.law}#${a.output}`);
    }
  }

  const recorded = new Set([
    ...accepted.withoutLogic.map((x) => `${x.regelwerk}#${x.artikel}`),
    ...accepted.markings.map((x) => `${x.regelwerk}#${x.artikel}`),
  ]);
  const blindSpots = [];
  for (const u of units) {
    for (const a of u.articles) {
      const key = `${a.law}#${a.article}`;
      if (a.reachable && !reachedArticles.has(key)) {
        blindSpots.push({ kind: 'nooit-geraakt', law: a.law, article: a.article, what: a.title || `artikel ${a.article}` });
      }
      if (!a.logic && !a.marked && !a.descriptive && !recorded.has(key)) {
        blindSpots.push({ kind: 'zonder-logica', law: a.law, article: a.article, what: a.title || `artikel ${a.article}` });
      }
    }
    for (const o of u.outputs) {
      const key = `${o.law}#${o.output}`;
      if (reachedOutputs.has(key) && !checkedOutputs.has(key)) {
        blindSpots.push({ kind: 'niet-getoetst', law: o.law, article: o.article, what: o.output });
      }
    }
  }
  const laws = new Set(units.map((u) => u.law));
  for (const c of choiceMap.values()) {
    if (!laws.has(c.law)) continue;
    const missing = [...c.branches].filter((b) => !c.taken.has(b));
    if (missing.length) {
      const taken = [...c.taken].sort().map(branchName).join(' en ');
      blindSpots.push({ kind: 'half-gedekt', law: c.law, article: null, what: `${c.output}: alleen ${taken} ooit genomen` });
    }
  }
  const order = (b) => `${b.kind}|${b.law}|${(b.article ?? '').padStart(4, '0')}|${b.what}`;
  blindSpots.sort((a, b) => byKey(order(a), order(b)));

  const count = (pick) => units.reduce((n, u) => n + pick(u), 0);
  return {
    totals: {
      articlesReachable: count((u) => u.articles.filter((a) => a.reachable).length),
      articlesReached: count((u) => u.articles.filter((a) => a.reachable && reachedArticles.has(`${a.law}#${a.article}`)).length),
      outputs: count((u) => u.outputs.length),
      outputsChecked: count((u) => u.outputs.filter((o) => checkedOutputs.has(`${o.law}#${o.output}`)).length),
    },
    blindSpots,
    accepted,
  };
}
