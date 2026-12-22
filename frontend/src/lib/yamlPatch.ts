/**
 * Write the edits to one article into a regelwerk's YAML, leaving every byte
 * outside the change as it was: `#` comments, line folding, quoting, key order.
 *
 * Dumping the whole document would lose the comments and turn a one-word edit
 * into a diff of the whole file. Parsing and printing with a comment-aware
 * library keeps the comments but still reflows the rest. So this module only
 * uses the parser for positions, and replaces the text of what changed: the
 * smallest pair or list item that differs. A comment goes only when it sits
 * inside something that is removed or written anew.
 */
import * as jsyaml from 'js-yaml';
import { Document, isMap, isNode, isScalar, isSeq, parseDocument, Scalar, visit } from 'yaml';
import type { Pair, YAMLMap, YAMLSeq } from 'yaml';

/** The new values of the fields that changed; an absent field stays as it is. */
export interface ArticleChanges {
  text?: string;
  /** `null` removes the section. */
  machine_readable?: unknown;
}

interface Edit {
  start: number;
  end: number;
  insert: string;
}

interface Style {
  indent: number;
  indentSeq: boolean;
}

/** Thrown for a node that cannot be changed in place; its parent writes it anew. */
const REWRITE = Symbol('rewrite');

function isPlainObject(v: unknown): v is Record<string, unknown> {
  return v !== null && typeof v === 'object' && !Array.isArray(v);
}

/** JSON with sorted keys, so equal values compare equal whatever their key order. */
function canonical(v: unknown): string {
  return JSON.stringify(v ?? null, (_key, value: unknown) =>
    isPlainObject(value)
      ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))
      : value,
  );
}

function same(a: unknown, b: unknown): boolean {
  return canonical(a) === canonical(b);
}

function startOf(node: unknown): number {
  const range = isNode(node) ? node.range : null;
  if (!range) throw REWRITE;
  return range[0];
}

/** Print `value` the way js-yaml does: single quotes, also around `'2025-01-01'`. */
function print(value: unknown, style: Style, scalarType?: Scalar.Type): string {
  const options = { compat: 'yaml-1.1', singleQuote: true } as const;
  const doc = new Document(value, options);
  const first = isMap(doc.contents) ? (doc.contents.items[0] as Pair)?.value : null;
  if (scalarType && isScalar(first)) first.type = scalarType;
  return doc.toString({ ...options, ...style, lineWidth: 0, minContentWidth: 0 }).replace(/\n+$/, '');
}

/** Indent every line but the first, which lands at a position already indented. */
function hang(text: string, column: number): string {
  return text.replace(/\n(?=[^\n])/g, `\n${' '.repeat(column)}`);
}

/** Collects the text replacements that turn the parsed nodes into new values. */
class Patcher {
  private edits: Edit[] = [];

  constructor(
    private readonly src: string,
    private readonly doc: Document.Parsed,
    private readonly style: Style,
  ) {}

  private js(node: unknown): unknown {
    return isNode(node) ? node.toJS(this.doc) : (node ?? null);
  }

  private lineStart(offset: number): number {
    return this.src.lastIndexOf('\n', offset - 1) + 1;
  }

  private lineEnd(offset: number): number {
    const nl = this.src.indexOf('\n', offset);
    if (nl < 0) return this.src.length;
    return this.src[nl - 1] === '\r' ? nl - 1 : nl;
  }

  private column(offset: number): number {
    return offset - this.lineStart(offset);
  }

  /**
   * Where a node's own text ends. A block collection ends with its last
   * child: its own range can run on over the comments that follow it. A block
   * scalar's range includes its final newline, which stays in place.
   */
  private endOf(node: unknown): number {
    if (isMap(node) && !node.flow && node.items.length) return this.endOfPair(node.items.at(-1) as Pair);
    if (isSeq(node) && !node.flow && node.items.length) return this.endOf(node.items.at(-1));
    const range = isNode(node) ? node.range : null;
    if (!range) throw REWRITE;
    return range[0] + this.src.slice(range[0], range[1]).trimEnd().length;
  }

  private endOfPair(pair: Pair): number {
    // `key:` without a value has its colon after the key.
    if (pair.value === null) throw REWRITE;
    return Math.max(this.endOf(pair.value), this.endOf(pair.key));
  }

  /**
   * Cut whole lines, from the one `start` is on to the one `end` is on. With
   * the newline before them, not after: lines may be added at the latter. A
   * comment on the line above stays: it may be about more than these lines.
   */
  private cutLines(start: number, end: number, before: RegExp): void {
    const from = this.lineStart(start);
    if (!before.test(this.src.slice(from, start))) throw REWRITE;
    this.edits.push({ start: this.lineEnd(from - 1), end: this.lineEnd(end), insert: '' });
  }

  /** Add `text` as new lines below the line `offset` is on, after its trailing comment. */
  private addBelow(offset: number, column: number, text: string): void {
    const at = this.lineEnd(offset);
    const pad = ' '.repeat(column);
    this.edits.push({ start: at, end: at, insert: `\n${pad}${hang(text, column)}` });
  }

  /**
   * Put `text` in the place of `start` to `end`. A comment behind a value of
   * one line stays with it, on the first line of a longer value, since a
   * block of text would take it in at its end. Behind a value of several
   * lines the comment is about the last of them, and goes with it.
   */
  private replace(start: number, end: number, text: string): void {
    const behind = this.src.slice(end, this.lineEnd(end));
    let insert = hang(text, this.column(start));
    if (/^\s+#/.test(behind)) {
      const oneLine = !this.src.slice(start, end).includes('\n');
      if (oneLine) {
        const firstEnd = insert.includes('\n') ? insert.indexOf('\n') : insert.length;
        insert = insert.slice(0, firstEnd) + behind + insert.slice(firstEnd);
      }
      end += behind.length;
    }
    this.edits.push({ start, end, insert });
  }

  private writePair(pair: Pair, key: string, value: unknown): void {
    const start = startOf(pair.key);
    const previous = isScalar(pair.value) ? pair.value.type : undefined;
    const type = typeof value === 'string' ? (previous ?? undefined) : undefined;
    const text = print({ [key]: value }, this.style, type as Scalar.Type | undefined);
    this.replace(start, this.endOfPair(pair), text);
  }

  /** Give a block map the pairs of `next`. */
  map(node: YAMLMap, next: Record<string, unknown>): void {
    const pairs = node.items as Pair[];
    const keys = pairs.map((p) => (isScalar(p.key) ? String(p.key.value) : null));
    if (node.flow || keys.includes(null)) throw REWRITE;
    const kept = pairs.filter((_, i) => Object.hasOwn(next, keys[i]!)); // no null: checked above
    const anchor = kept.at(-1);
    // Without a pair left there is nothing to add below, and `key:` alone is null.
    if (!anchor) throw REWRITE;
    pairs.forEach((pair, i) => {
      const key = keys[i]!; // no null: checked above
      if (!Object.hasOwn(next, key)) {
        this.cutLines(startOf(pair.key), this.endOfPair(pair), /^ *$/);
      } else if (!same(this.js(pair.value), next[key])) {
        this.pair(pair, key, next[key]);
      }
    });
    const column = this.column(startOf(pairs[0]?.key));
    for (const key of Object.keys(next)) {
      if (keys.includes(key) || next[key] === undefined) continue;
      this.addBelow(this.endOfPair(anchor), column, print({ [key]: next[key] }, this.style));
    }
  }

  private pair(pair: Pair, key: string, value: unknown): void {
    this.orElse(
      () => this.value(pair.value, value),
      () => this.writePair(pair, key, value),
    );
  }

  /** Try `change`; when a node in it has to be written anew, undo it and do `rewrite`. */
  private orElse(change: () => void, rewrite: () => void): void {
    const before = this.edits.length;
    try {
      change();
    } catch (e) {
      if (e !== REWRITE) throw e;
      this.edits.length = before;
      rewrite();
    }
  }

  private value(node: unknown, next: unknown): void {
    if (isMap(node) && isPlainObject(next)) this.map(node, next);
    else if (isSeq(node) && Array.isArray(next)) this.seq(node, next);
    else throw REWRITE;
  }

  /**
   * Give a block list the items of `next`. Items that are equal at the start
   * and the end stay; what is between them is changed in place, and the
   * difference in length is added or cut there.
   */
  private seq(node: YAMLSeq, next: unknown[]): void {
    const items = node.items;
    if (node.flow || !items.length || !next.length) throw REWRITE;
    const old = items.map((item) => canonical(this.js(item)));
    const wanted = next.map(canonical);
    const shortest = Math.min(old.length, wanted.length);
    let head = 0;
    while (head < shortest && old[head] === wanted[head]) head += 1;
    let tail = 0;
    while (tail < shortest - head && old.at(-1 - tail) === wanted.at(-1 - tail)) tail += 1;

    const inPlace = shortest - tail;
    for (let i = head; i < inPlace; i += 1) this.item(items[i], next[i]);
    const dash = this.dashColumn(items[0]);
    if (old.length > wanted.length) {
      for (const item of items.slice(inPlace, old.length - tail)) {
        this.cutLines(startOf(item), this.endOf(item), /^ *- +$/);
      }
    } else if (wanted.length > old.length) {
      const added = next.slice(inPlace, wanted.length - tail);
      // Nothing to add below at the very start of the list.
      if (inPlace === 0) throw REWRITE;
      this.addBelow(this.endOf(items[inPlace - 1]), dash, print(added, this.style));
    }
  }

  private dashColumn(item: unknown): number {
    const start = startOf(item);
    const before = this.src.slice(this.lineStart(start), start);
    if (!/^ *- +$/.test(before)) throw REWRITE;
    return before.indexOf('-');
  }

  private item(node: unknown, next: unknown): void {
    this.orElse(
      () => this.value(node, next),
      () => this.replace(startOf(node), this.endOf(node), print(next, this.style)),
    );
  }

  /** The source with the edits applied, or null when they overlap. */
  result(): string | null {
    // Lines added below a line come before the cut that starts there. Lines
    // added at the same place stay in the order they were made (the sort is
    // stable): what goes into a block before what goes below it.
    const edits = [...this.edits].sort((a, b) => a.start - b.start || a.end - b.end);
    const eol = this.src.includes('\r\n') ? '\r\n' : '\n';
    let out = '';
    let at = 0;
    for (const edit of edits) {
      if (edit.start < at) return null;
      out += this.src.slice(at, edit.start) + edit.insert.replaceAll('\n', eol);
      at = edit.end;
    }
    return out + this.src.slice(at);
  }
}

// The editor patches the same saved text on every keystroke, and parsing it
// with positions is the expensive part. The patcher only reads the document.
let parsed: { src: string; doc: Document.Parsed | null } | null = null;

/**
 * The parsed document, or null when it cannot be patched: it does not parse,
 * or it refers to a value elsewhere in the file (`*anchor`), so that a change
 * in one article could change another.
 */
function parse(src: string): Document.Parsed | null {
  if (parsed?.src !== src) {
    const doc = parseDocument(src);
    let aliases = false;
    visit(doc, {
      Alias() {
        aliases = true;
        return visit.BREAK;
      },
    });
    parsed = { src, doc: doc.errors.length || aliases ? null : doc };
  }
  return parsed.doc;
}

function numberOf(article: unknown): string | null {
  const number = isMap(article) ? article.get('number') : null;
  return number === null || number === undefined ? null : String(number);
}

/** How the file indents: the list of articles shows it. */
function styleOf(src: string, root: YAMLMap, articles: YAMLSeq): Style {
  const column = (node: unknown) => {
    const start = startOf(node);
    return start - (src.lastIndexOf('\n', start - 1) + 1);
  };
  const key = (root.items as Pair[]).find((p) => p.value === articles)?.key;
  // An item starts after its "- ".
  const step = column(articles.items[0]) - 2 - column(key);
  return step > 0 ? { indent: Math.max(step, 2), indentSeq: true } : { indent: 2, indentSeq: false };
}

/** Whether `out` reads as `src` with `changes` made to the article at `index`, and nothing else. */
function reads(out: string, src: string, index: number, changes: ArticleChanges): boolean {
  const expected = jsyaml.load(src) as { articles: Record<string, unknown>[] };
  const article = { ...expected.articles[index], ...changes };
  if (changes.machine_readable === null) delete article.machine_readable;
  expected.articles[index] = article;
  return same(jsyaml.load(out), expected);
}

/**
 * `rawYaml` with `changes` made to the article numbered `articleNumber`, or
 * null when that cannot be done in place (see {@link parse}; or the article is
 * not there, or has an unusual shape). The result is read back first: it
 * holds the change asked for and no other.
 */
export function patchArticle(
  rawYaml: string,
  articleNumber: string | number,
  changes: ArticleChanges,
): string | null {
  const doc = parse(rawYaml);
  const root = doc?.contents;
  if (!doc || !isMap(root)) return null;
  const articles = root.get('articles', true);
  if (!isSeq(articles)) return null;
  const index = articles.items.findIndex((a) => numberOf(a) === String(articleNumber));
  const article = articles.items[index];
  if (!isMap(article)) return null;
  try {
    const current = article.toJS(doc) as Record<string, unknown>;
    const next = { ...current, ...changes };
    if (changes.machine_readable === null) delete next.machine_readable;
    const patcher = new Patcher(rawYaml, doc, styleOf(rawYaml, root as YAMLMap, articles));
    patcher.map(article as YAMLMap, next);
    const out = patcher.result();
    return out !== null && reads(out, rawYaml, index, changes) ? out : null;
  } catch (e) {
    // The check reads with js-yaml, which throws on YAML it cannot parse.
    if (e === REWRITE || e instanceof jsyaml.YAMLException) return null;
    throw e;
  }
}
