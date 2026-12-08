// English for the demo corpus, for display only: names of laws and
// organisations, identifiers and prose in the law tree. The engine, the
// scenarios and every lookup keep the Dutch originals; this only changes what
// a visitor reads in the English demo. Model-translated, not reviewed.
import table from './corpus.en.json';
import { currentLocale } from './index.js';

const names: Record<string, string> = table.names;
const strings: Record<string, string> = table.strings;
const laws: Record<string, string> = table.laws;
const values: Record<string, string> = table.values;
const prose: Record<string, string> = table.prose;
// Longest first, so "Algemene wet bestuursrecht" wins over a shorter match.
const PROSE = new RegExp(
  `(?<![\\p{L}-])(${Object.keys(prose).sort((a, b) => b.length - a.length).map((k) => k.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})(?![\\p{L}])(?! \\()`,
  'gu',
);
const IDENTIFIER = /^(\$?)([a-z][a-z0-9_]*)$/;
// Values that identify something outside the document; a translation would
// break a link or say something false.
const KEEP = new Set(['$id', '$schema', 'url', 'uuid', 'bwb_id', 'regulation', 'valid_from', 'publication_date']);

export const englishCorpus = () => currentLocale() === 'en';

/** A name or prose string in English, or unchanged where there is none. */
export function corpusText(s: string): string {
  if (!englishCorpus()) return s;
  if (laws[s]) return laws[s];
  if (values[s]) return values[s];
  const id = IDENTIFIER.exec(s);
  if (id) return (id[1] ?? '') + (names[id[2] ?? ''] ?? id[2] ?? '');
  return strings[s] ?? s;
}

/** A deep copy of a law document with names and prose in English. */
export function corpusDoc<T>(doc: T): T {
  if (!englishCorpus()) return doc;
  const walk = (v: unknown, key: string): unknown => {
    if (Array.isArray(v)) return v.map((x) => walk(x, key));
    if (v && typeof v === 'object')
      return Object.fromEntries(Object.entries(v).map(([k, x]) => [names[k] ?? k, walk(x, k)]));
    if (typeof v === 'string' && !KEEP.has(key)) return corpusText(v);
    return v;
  };
  return walk(doc, '') as T;
}

/** The English identifier for a Dutch one, if there is one. */
/**
 * The corpus texts this table shows in English, as [Dutch, English] pairs, for
 * the walkthrough: its recordings name elements by their Dutch text (a law's
 * title, an enum value, a field or law id), and the replay finds them again
 * through these pairs.
 */
export function corpusTextPairs(code: string): [string, string][] {
  return code === 'en' ? [...Object.entries(strings), ...Object.entries(values), ...Object.entries(laws), ...Object.entries(names)] : [];
}

export function englishName(id: string): string | undefined {
  return englishCorpus() ? names[id] : undefined;
}

/**
 * Identifiers, law ids and enum values inside a sentence (a Gherkin step) in
 * English. Short plain words are left alone: "is" or "voor" can be English.
 */
export function corpusWords(text: string): string {
  if (!englishCorpus()) return text;
  return text.replace(/[A-Za-z][A-Za-z0-9_/]*/g, (w) => {
    if (laws[w]) return laws[w];
    if (values[w]) return values[w];
    const long = w.includes('_') || w.length >= 7;
    if (names[w] && long) return names[w];
    // The engine trace writes a variable in capitals ($GEBOORTEDATUM).
    const lower = w.toLowerCase();
    if (w === w.toUpperCase() && names[lower] && long) return names[lower].toUpperCase();
    return w;
  });
}

/** Leftover Dutch words in a title ("entitled to zorgtoeslag"), as English words. */
export function corpusProse(text: string): string {
  if (!englishCorpus()) return text;
  return text
    .replace(PROSE, (w) => prose[w] ?? w)
    // A word already glossed in parentheses, "zorgtoeslag (healthcare allowance)", stays.
    .replace(/[a-z][a-z0-9_]{6,}(?! \()/g, (w) => (names[w] ? names[w].replaceAll('_', ' ') : w));
}
