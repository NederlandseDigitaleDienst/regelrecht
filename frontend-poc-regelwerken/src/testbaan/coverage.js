// What a round's scenarios do and do not reach. All scenarios can be green while parts of
// the regelwerken are never touched; this module lays the traces over the regelwerken and
// names those parts.
//
// Kinds of blind spot, as in the Routekaart:
//   nooit-geraakt     an article with logic that no scenario reaches
//   niet-getoetst     an output that is computed but never checked in a Then step
//   half-gedekt       a choice (IF) of which some branch was never taken
//   zonder-logica     an article with text but no logic, no marking and no accepted reason
//
// Only the regelwerk files themselves decide what counts: names come from the YAML.
import * as yaml from 'js-yaml';

/** Articles whose text by nature carries no rule: recognised by title, not guessed per case. */
const DESCRIPTIVE_TITLES = [/^\*\*Begripsbepalingen\*\*/, /^\*\*Citeertitel\*\*/, /^\*\*Inwerkingtreding( en citeertitel)?\*\*/];

function hasLogic(mr) {
  if (!mr) return false;
  return Boolean(mr.execution || mr.definitions || mr.open_terms || mr.implements);
}

function markingsOf(mr) {
  return [...(mr?.markings ?? []), ...(mr?.untranslatables ?? [])];
}

/** The units of one regelwerk version that a scenario can reach. */
export function unitsOf(content) {
  const doc = yaml.load(content);
  const law = doc.$id;
  const articles = [];
  const outputs = [];
  for (const a of doc.articles ?? []) {
    const number = String(a.number);
    const mr = a.machine_readable;
    const title = /^\*\*([^*]+)\*\*/.exec(a.text ?? '')?.[1] ?? '';
    articles.push({
      law,
      article: number,
      title,
      logic: hasLogic(mr),
      markings: markingsOf(mr).map((m) => m.about ?? m.reason ?? ''),
      descriptive: DESCRIPTIVE_TITLES.some((re) => re.test(a.text ?? '')),
    });
    for (const o of mr?.execution?.output ?? []) outputs.push({ law, article: number, output: o.name });
  }
  return { law, name: doc.name ?? law, articles, outputs };
}

/**
 * Walk a trace and collect what it touched: articles (from anchors), outputs (action
 * nodes, attributed to the law they ran in) and the branch every IF took.
 */
export function touched(evaluation) {
  const articles = new Set();
  const outputs = new Set();
  const choices = []; // { law, output, index, branches, taken }

  function walk(node, law, output, ifCount) {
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
    if (node.node_type === 'action') {
      currentOutput = node.name;
      outputs.add(`${here}#${node.name}`);
      ifCount = { n: 0 };
    }
    if (node.node_type === 'operation' && node.name === 'IF') {
      const kids = node.children ?? [];
      const branches = kids.filter((k) => /^CASE_\d+$|^DEFAULT$/.test(k.name)).map((k) => k.name);
      if (!branches.includes('DEFAULT')) branches.push('DEFAULT');
      const firstTrue = kids.find((k) => /^CASE_\d+$/.test(k.name) && k.result === true);
      choices.push({ law: here, output: currentOutput, index: ifCount.n++, branches, taken: firstTrue ? firstTrue.name : 'DEFAULT' });
    }
    for (const c of node.children ?? []) walk(c, here, currentOutput, ifCount);
  }

  walk(evaluation.trace?.root, evaluation.law, evaluation.output, { n: 0 });
  // The output asked for is computed even when the trace names it only in the root.
  outputs.add(`${evaluation.law}#${evaluation.output}`);
  return { articles, outputs, choices };
}

/**
 * Coverage of a round: files are { id, content }, results are scenario results from
 * runner.js. `accepted` lists articles without logic that the analysis accepted, as
 * [{ regelwerk, artikel, reden }].
 */
export function coverage(files, results, accepted = []) {
  const units = files.map((f) => unitsOf(f.content));
  const reachedArticles = new Set();
  const reachedOutputs = new Set();
  const checkedOutputs = new Set();
  const choiceMap = new Map(); // key -> { law, output, index, branches:Set, taken:Set }

  for (const r of results) {
    for (const ev of r.evaluations) {
      const t = touched(ev);
      t.articles.forEach((a) => reachedArticles.add(a));
      t.outputs.forEach((o) => reachedOutputs.add(o));
      for (const c of t.choices) {
        const key = `${c.law}#${c.output}#${c.index}`;
        const entry = choiceMap.get(key) ?? { law: c.law, output: c.output, index: c.index, branches: new Set(), taken: new Set() };
        c.branches.forEach((b) => entry.branches.add(b));
        entry.taken.add(c.taken);
        choiceMap.set(key, entry);
      }
    }
    // A Then step checks an output of the execution before it. The engine returns the
    // outputs it computed along the way, so the check is attributed to the law that was
    // evaluated, and to any law whose output of that name it reached.
    for (const a of r.asserted) {
      if (a.law) checkedOutputs.add(`${a.law}#${a.output}`);
    }
  }

  const acceptedKey = new Set(accepted.map((x) => `${x.regelwerk}#${String(x.artikel)}`));
  const blindSpots = [];
  for (const u of units) {
    for (const a of u.articles) {
      const key = `${a.law}#${a.article}`;
      if (a.logic && !reachedArticles.has(key)) {
        blindSpots.push({ kind: 'nooit-geraakt', law: a.law, article: a.article, what: a.title || `artikel ${a.article}` });
      }
      if (!a.logic && !a.markings.length && !a.descriptive && !acceptedKey.has(key)) {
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
  const lawsInRound = new Set(units.map((u) => u.law));
  for (const c of choiceMap.values()) {
    if (!lawsInRound.has(c.law)) continue;
    const missing = [...c.branches].filter((b) => !c.taken.has(b));
    if (missing.length) {
      blindSpots.push({
        kind: 'half-gedekt',
        law: c.law,
        article: null,
        what: `${c.output}: ${missing.map(branchName).join(', ')} nooit genomen`,
      });
    }
  }

  const articleCount = units.reduce((n, u) => n + u.articles.filter((a) => a.logic).length, 0);
  const outputCount = units.reduce((n, u) => n + u.outputs.length, 0);
  const reachedWithLogic = units.reduce(
    (n, u) => n + u.articles.filter((a) => a.logic && reachedArticles.has(`${a.law}#${a.article}`)).length,
    0,
  );
  const checked = units.reduce((n, u) => n + u.outputs.filter((o) => checkedOutputs.has(`${o.law}#${o.output}`)).length, 0);
  return {
    totals: {
      artikelenMetLogica: articleCount,
      artikelenGeraakt: reachedWithLogic,
      uitkomsten: outputCount,
      uitkomstenGetoetst: checked,
    },
    blindSpots,
    accepted,
  };
}

function branchName(b) {
  if (b === 'DEFAULT') return 'de standaardtak';
  const n = Number(b.replace('CASE_', ''));
  return `geval ${n + 1}`;
}
