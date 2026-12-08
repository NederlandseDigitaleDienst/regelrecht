// English for the demo corpus, for display only: names of laws and
// organisations, identifiers and prose in the law tree. The engine, the
// scenarios and every lookup keep the Dutch originals; this only changes what
// a visitor reads in the English demo. Model-translated, not reviewed.
import table from './corpus.en.json';
import { currentLocale } from './index.js';

const names: Record<string, string> = table.names;
const strings: Record<string, string> = table.strings;
const IDENTIFIER = /^(\$?)([a-z][a-z0-9_]*)$/;
// Values that identify something outside the document; a translation would
// break a link or say something false.
const KEEP = new Set(['$id', '$schema', 'url', 'uuid', 'bwb_id', 'regulation', 'valid_from', 'publication_date']);

export const englishCorpus = () => currentLocale() === 'en';

/** A name or prose string in English, or unchanged where there is none. */
export function corpusText(s: string): string {
  if (!englishCorpus()) return s;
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
