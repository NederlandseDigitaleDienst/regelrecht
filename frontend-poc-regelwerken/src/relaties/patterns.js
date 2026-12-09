// The pattern grammar: deterministic readings of positions in the TEXT of a regelwerk, by
// fixed formulations that a drafting convention prescribes. It sits between what the model
// says (derive.js) and what a person or a language model reads (annotations.js): narrower
// than a person, but reproducible, and every reading names the convention it rests on.
//
// The grammar is data (patronen-*.yaml); this code knows no language and no branch of law.
// A grammar names its source (a document with numbered conventions, kept verbatim in the
// corpus) and per pattern:
//
//   id:          unique within the grammar
//   bron:        the number of the convention in the source this pattern rests on
//   citaat:      words from that convention's text that the formula comes from; a test
//                checks they occur there, so a pattern cannot claim a convention that does
//                not say so
//   vorm:        the formula, with {houder} for who holds the position and {handeling} for
//                what it concerns, e.g. "{houder} is bevoegd tot {handeling}"
//   positie:     one of the eight positions, or null when the formula does not decide it
//   zekerheid:   'hoog' (a fixed formula), 'laag' (a usual formulation) or 'onbeslist' (the
//                words are ambiguous: the reading is a question, never a guess)
//   voorbeeld, tegenvoorbeeld: sentences the pattern must and must not read
//
// A reading: { regelwerk, artikel, zin, patroon, bron, positie, zekerheid, houder, handeling,
// ground: { element: 'patroon', path: '<source>#<number>/<pattern id>' } }.
import * as yaml from 'js-yaml';
import { jcs } from '../lib/attestation/jcs.js';
import { sha256Hex, utf8 } from '../lib/attestation/bytes.js';
import { isPosition } from './hohfeld.js';

const CERTAINTIES = ['hoog', 'laag', 'onbeslist'];
const byKey = (a, b) => (a < b ? -1 : a > b ? 1 : 0);

const escape = (s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');

/** A formula as a regular expression: literal words, {houder} and {handeling} as groups. */
export function compileForm(vorm) {
  let source = '';
  for (const part of vorm.split(/(\{houder\}|\{handeling\})/)) {
    if (part === '{houder}') source += '(?<houder>[^.;:]+?)';
    else if (part === '{handeling}') source += '(?<handeling>[^.;:]+)';
    else source += escape(part).replace(/\s+/g, '\\s+');
  }
  // A formula matches whole words, inside a sentence; the sentence may end after it.
  return new RegExp(`(?:^|[\\s(])${source}(?=$|[\\s.;:,)])`, 'iu');
}

/** Read and check a grammar. Throws on a pattern that is not well formed. */
export function loadGrammar(yamlText) {
  const doc = yaml.load(yamlText) ?? {};
  if (!doc.bron) throw new Error('de grammatica noemt geen bron');
  const ids = new Set();
  const patterns = (doc.patronen ?? []).map((p) => {
    if (!p.id || ids.has(p.id)) throw new Error(`patroon zonder id of dubbel: ${p.id}`);
    ids.add(p.id);
    if (!p.bron || !p.citaat || !p.vorm) throw new Error(`patroon ${p.id}: bron, citaat en vorm zijn verplicht`);
    if (p.positie !== null && !isPosition(p.positie)) throw new Error(`patroon ${p.id}: onbekende positie ${p.positie}`);
    if (!CERTAINTIES.includes(p.zekerheid)) throw new Error(`patroon ${p.id}: zekerheid is hoog, laag of onbeslist`);
    if (p.positie === null && p.zekerheid !== 'onbeslist') throw new Error(`patroon ${p.id}: zonder positie is het onbeslist`);
    return { ...p, bron: String(p.bron), regex: compileForm(p.vorm) };
  });
  return { taal: doc.taal ?? null, bron: doc.bron, patterns };
}

/** The sentences of an article text: split on sentence ends and on new members (leden). */
export function sentencesOf(text) {
  const out = [];
  // Members first ("1. ", "2. "), then sentences inside a member, ending on . or ;.
  for (const member of String(text ?? '').replace(/\s+/g, ' ').split(/\s+(?=\d+\.\s)/u)) {
    const [, number = '', body = ''] = /^(\d+\.\s+)?(.*)$/su.exec(member.trim()) ?? [];
    body
      .split(/(?<=[.;])\s+/u)
      .map((s) => s.trim())
      .filter(Boolean)
      .forEach((s, i) => out.push(i === 0 ? `${number}${s}` : s));
  }
  return out;
}

/** One pattern on one sentence: the reading, or null. */
export function readSentence(pattern, sentence) {
  const m = pattern.regex.exec(sentence);
  if (!m) return null;
  return {
    houder: m.groups?.houder?.trim() ?? null,
    handeling: m.groups?.handeling?.trim() ?? null,
  };
}

/**
 * The readings of a grammar on regelwerk files ({ content }): every sentence of every article,
 * every pattern. Sorted and deduplicated, so the same files give the same readings.
 */
export function readTexts(files, grammar) {
  const out = new Map();
  for (const f of files) {
    const doc = yaml.load(f.content) ?? {};
    for (const article of doc.articles ?? []) {
      // The bold title some article texts open with is no part of a sentence.
      for (const zin of sentencesOf(String(article.text ?? '').replace(/^\s*\*\*[^*]+\*\*\s*/u, ''))) {
        for (const p of grammar.patterns) {
          const hit = readSentence(p, zin);
          if (!hit) continue;
          const reading = {
            regelwerk: doc.$id,
            artikel: String(article.number),
            zin,
            patroon: p.id,
            bron: p.bron,
            positie: p.positie,
            zekerheid: p.zekerheid,
            houder: hit.houder,
            handeling: hit.handeling,
            ground: { element: 'patroon', path: `${grammar.bron}#${p.bron}/${p.id}` },
          };
          out.set(jcs(reading), reading);
        }
      }
    }
  }
  // A decided reading of a sentence supersedes an undecided one of the same sentence: the
  // fixed formula is the better reading of its words.
  const decided = new Set([...out.values()].filter((r) => r.zekerheid !== 'onbeslist').map((r) => `${r.regelwerk}#${r.artikel}#${r.zin}`));
  for (const [key, r] of out) {
    if (r.zekerheid === 'onbeslist' && decided.has(`${r.regelwerk}#${r.artikel}#${r.zin}`)) out.delete(key);
  }
  return [...out.values()].sort(
    (a, b) => byKey(a.regelwerk, b.regelwerk) || byKey(a.artikel, b.artikel) || byKey(a.zin, b.zin) || byKey(a.patroon, b.patroon),
  );
}

/**
 * Patterns whose citation does not occur in the text of the convention they name, given the
 * source document ({ aanwijzingen: [{ nummer, tekst, toelichting }] }). Empty when every
 * pattern rests on what its convention actually says.
 */
export function unfoundedPatterns(grammar, sourceDoc) {
  const byNumber = new Map((sourceDoc.aanwijzingen ?? []).map((a) => [String(a.nummer), a]));
  const norm = (s) => String(s ?? '').replace(/\s+/g, ' ').toLowerCase();
  return grammar.patterns
    .filter((p) => {
      const a = byNumber.get(p.bron);
      return !a || !norm(`${a.tekst} ${a.toelichting ?? ''}`).includes(norm(p.citaat));
    })
    .map((p) => p.id);
}

/** Fingerprint of a grammar's patterns (without the compiled expressions). */
export function grammarDigest(grammar) {
  const plain = grammar.patterns.map(({ regex: _regex, ...p }) => p);
  return sha256Hex(utf8(jcs({ bron: grammar.bron, taal: grammar.taal, patronen: plain })));
}
