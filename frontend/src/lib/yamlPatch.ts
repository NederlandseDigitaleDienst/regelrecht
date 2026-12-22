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

/** Characters written unescaped that the backend's YAML parser refuses or reads as something else. */
const NOT_PORTABLE = /[\u007f-\u009f\u2028\u2029\uFEFF]|^ *\t/m;

/** Print `value` the way js-yaml does: single quotes, also around `'2025-01-01'`. */
function print(value: unknown, style: Style, scalarType?: Scalar.Type): string {
  const options = { compat: 'yaml-1.1', singleQuote: true } as const;
  const doc = new Document(value, options);
  const first = isMap(doc.contents) ? (doc.contents.items[0] as Pair)?.value : null;
  if (scalarType && isScalar(first)) first.type = scalarType;
  const text = doc.toString({ ...options, ...style, lineWidth: 0, minContentWidth: 0 });
  if (NOT_PORTABLE.test(text)) throw REWRITE;
  // Only the last newline: the ones before it belong to a value that ends in blank lines.
  return text.replace(/\n$/, '');
}

/** Indent every line but the first, which lands at a position already indented. */
function hang(text: string, column: number): string {
  return text.replace(/\n(?=[^\n])/g, `\n${' '.repeat(column)}`);
}

interface Item {
  json: string;
  /** What the item is about, when it says so; comments belong to that, not to a position. */
  id: string | null;
  /** The item without its identity. */
  rest: string;
}

function describeItem(value: unknown): Item {
  const json = canonical(value);
  if (isPlainObject(value)) {
    const key = ['name', 'output', 'id'].find((k) => typeof value[k] === 'string');
    if (key) return { json, id: value[key] as string, rest: canonical({ ...value, [key]: null }) };
  }
  return { json, id: null, rest: json };
}

/**
 * Which old item each new item continues, in the order of both lists; -1 for
 * none. As many equal items as possible stay, then items with the same
 * identity. An item left over continues another only when that is clear: as
 * many old as new ones between two matches, and no sign that they differ.
 */
function align(old: Item[], next: Item[]): number[] {
  const from = new Array<number>(next.length).fill(-1);
  const shortest = Math.min(old.length, next.length);
  let head = 0;
  while (head < shortest && old[head]!.json === next[head]!.json) from[head] = head++; // within both
  let tail = 0;
  while (tail < shortest - head && old.at(-1 - tail)!.json === next.at(-1 - tail)!.json) {
    tail += 1;
    from[next.length - tail] = old.length - tail;
  }
  const a = old.slice(head, old.length - tail);
  const b = next.slice(head, next.length - tail);

  const weight = (x: Item, y: Item) =>
    x.json === y.json ? shortest + 1 : x.id !== null && x.id === y.id ? 1 : 0;
  const best = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  const at = (i: number, j: number) => best[i]![j]!; // i and j stay within the table
  for (let i = a.length - 1; i >= 0; i -= 1) {
    for (let j = b.length - 1; j >= 0; j -= 1) {
      const w = weight(a[i]!, b[j]!);
      best[i]![j] = Math.max(w && w + at(i + 1, j + 1), at(i + 1, j), at(i, j + 1));
    }
  }

  const keysOf = (items: Item[]) => new Set(items.flatMap((x) => (x.id === null ? [x.json] : [x.json, `id:${x.id}`])));
  const oldKeys = keysOf(old);
  const nextKeys = keysOf(next);
  const isIn = (x: Item, keys: Set<string>) => keys.has(x.json) || (x.id !== null && keys.has(`id:${x.id}`));
  // Two identities that differ are a rename only when the rest is the same.
  const continues = (x: Item, y: Item) => (x.id === null ? y.id === null : y.id !== null && x.rest === y.rest);
  const pairGap = (i: number, iEnd: number, j: number, jEnd: number) => {
    const olds = a.slice(i, iEnd);
    const nexts = b.slice(j, jEnd);
    if (olds.length !== nexts.length) return;
    if (olds.some((x) => isIn(x, nextKeys)) || nexts.some((y) => isIn(y, oldKeys))) return;
    olds.forEach((x, k) => {
      if (continues(x, nexts[k]!)) from[head + j + k] = head + i + k; // same length, checked above
    });
  };
  let i = 0;
  let j = 0;
  let gapI = 0;
  let gapJ = 0;
  while (i < a.length && j < b.length) {
    const w = weight(a[i]!, b[j]!);
    if (w && at(i, j) === w + at(i + 1, j + 1)) {
      pairGap(gapI, i, gapJ, j);
      from[head + j] = head + i;
      i += 1;
      j += 1;
      gapI = i;
      gapJ = j;
    } else if (at(i + 1, j) >= at(i, j + 1)) i += 1;
    else j += 1;
  }
  pairGap(gapI, a.length, gapJ, b.length);
  return from;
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
   * `above` is the length of the lines above to cut as well.
   */
  private cutLines(start: number, end: number, before: RegExp, above = 0): void {
    const from = this.lineStart(start);
    if (!before.test(this.src.slice(from, start))) throw REWRITE;
    this.edits.push({ start: this.lineEnd(from - above - 1), end: this.lineEnd(end), insert: '' });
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
    const isBlock = previous === Scalar.BLOCK_LITERAL || previous === Scalar.BLOCK_FOLDED;
    // Text that gets several lines becomes a block, not a quoted string with line breaks.
    const keepsStyle = typeof value === 'string' && (isBlock || !value.includes('\n'));
    const type = keepsStyle ? (previous ?? undefined) : undefined;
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
   * Give a block list the items of `next`. An item that stays in order is
   * changed in place. One that moves takes the comment above it along.
   */
  private seq(node: YAMLSeq, next: unknown[]): void {
    const items = node.items;
    if (node.flow || !items.length || !next.length) throw REWRITE;
    const old = items.map((item) => describeItem(this.js(item)));
    const wanted = next.map(describeItem);
    const from = align(old, wanted);
    const kept = new Set(from);
    // Without an item left there is no line to add below or above.
    if (!old.some((_, i) => kept.has(i))) throw REWRITE;
    const dash = this.dashColumn(items[0]);
    const moved = new Map<number, number>();
    wanted.forEach((value, j) => {
      if (from[j] !== -1) return;
      const candidates = old.flatMap((_, i) => (kept.has(i) || moved.has(i) ? [] : [i]));
      const i =
        candidates.find((k) => old[k]!.json === value.json) ?? // an index of old
        candidates.find((k) => value.id !== null && old[k]!.id === value.id);
      if (i !== undefined) moved.set(i, j);
    });
    const source = new Map([...moved].map(([i, j]) => [j, i]));

    const first = this.lineStart(startOf(items[0])) - this.commentAbove(items[0], dash).length;
    let at = this.lineEnd(first - 1);
    next.forEach((value, j) => {
      const i = from[j]!; // one entry per new item
      if (i >= 0) {
        at = this.lineEnd(this.endOf(items[i]));
        if (old[i]!.json !== wanted[j]!.json) this.item(items[i], value);
        return;
      }
      const origin = source.get(j);
      const comment = origin === undefined ? '' : this.commentAbove(items[origin], dash);
      const text =
        origin !== undefined && old[origin]!.json === wanted[j]!.json
          ? this.lines(items[origin])
          : `${' '.repeat(dash)}${hang(print([value], { ...this.style, indentSeq: false }), dash)}`;
      this.edits.push({ start: at, end: at, insert: `\n${comment}${text}` });
    });
    items.forEach((item, i) => {
      if (kept.has(i)) return;
      const above = moved.has(i) ? this.commentAbove(item, dash).length : 0;
      this.cutLines(startOf(item), this.endOf(item), /^ *- +$/, above);
    });
  }

  /** The whole lines an item is on. */
  private lines(item: unknown): string {
    return this.src.slice(this.lineStart(startOf(item)), this.lineEnd(this.endOf(item)));
  }

  /** The comment lines right above an item, at its own indentation. */
  private commentAbove(item: unknown, dash: number): string {
    const end = this.lineStart(startOf(item));
    let start = end;
    while (start > 0) {
      const previous = this.lineStart(start - 1);
      if (!new RegExp(`^ {${dash}}#`).test(this.src.slice(previous, start))) break;
      start = previous;
    }
    return this.src.slice(start, end);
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
      out += this.src.slice(at, edit.start) + edit.insert.replaceAll('\r\n', '\n').replaceAll('\n', eol);
      at = edit.end;
    }
    out += this.src.slice(at);
    // YAML readers disagree about a block of text that ends without a newline.
    return out.endsWith('\n') ? out : out + eol;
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
