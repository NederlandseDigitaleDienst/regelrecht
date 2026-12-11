/**
 * The data behind /reference/operation-signatures.
 *
 * Everything here reads src/data/operation-signatures.json, a snapshot of the
 * engine's signature table (RFC-055). The engine writes it
 * (`just signature-reference`) and its test suite fails when the snapshot and
 * the table differ (packages/engine/tests/signature_reference.rs), so the page
 * cannot list a signature or a kind rule the engine does not have. Never edit
 * the snapshot by hand.
 *
 * The snapshot names the shape of a row (`each`, `member_of`) and the rule an
 * operation has for the kinds of its numbers (`alike`, `product`). This module
 * holds the sentence for each name. A name it has no sentence for throws, so
 * a shape added to the table breaks the docs build until someone writes one.
 */

import snapshot from '~/data/operation-signatures.json';

interface Operands {
  form: string;
  kinds: string[];
}

interface Signature {
  operands: Operands;
  gives: string;
}

interface MeasureRule {
  rule: string;
  measure?: string;
}

interface Entry {
  name: string;
  compat?: boolean;
  signatures: Signature[];
  measures: MeasureRule | null;
}

interface KindTable {
  rule: string;
  rows: { first: string; results: (string | null)[] }[];
  zero: (string | null)[] | null;
}

const data = snapshot as {
  operations: Entry[];
  combines: Entry[];
  measures: string[];
  durations: string[];
  date_diff_units: string[];
  date_add_counts: { count: string; takes: string[] }[];
  tables: KindTable[];
};

const PLAIN = 'plain number';

/** Text with `backticks` as HTML. The text is this module's own, never input. */
export function code(text: string): string {
  return text
    .replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`)
    .replace(/`([^`]+)`/g, (_m, inner) => `<code>${inner}</code>`);
}

function list(items: string[]): string {
  if (items.length < 2) return items.join('');
  return `${items.slice(0, -1).join(', ')} or ${items[items.length - 1]}`;
}

function ticked(names: string[]): string[] {
  return names.map((name) => `\`${name}\``);
}

/** A type with its article: "a `number`", "an `array`". */
function a(kind: string): string {
  return `${/^[aeiou]/.test(kind) ? 'an' : 'a'} \`${kind}\``;
}

/** The operands of one row, as the sentence the table shows. */
function operandsText({ form, kinds }: Operands): string {
  const [first, second] = kinds;
  switch (form) {
    case 'each':
      return `one or more, each ${a(first)}`;
    case 'any':
      return `any number, each ${a(first)}`;
    case 'one':
      return `one \`${first}\``;
    case 'two':
      return `${a(first)} and ${a(second)}`;
    case 'three':
      return `three, each ${a(first)}`;
    case 'alike':
      return 'two of one type `T`';
    case 'member_of':
      return 'a `T` and an `array` of `T`';
    case 'subject':
      return 'one value of any type, or an absent one';
    case 'cases':
      return '`boolean` conditions and outcomes of one type `T`';
    case 'values':
      return 'values of any type';
    case 'elements':
      return 'results of one type `T`';
    case 'collection':
      return 'an `array`';
    case 'date_and_counts':
      return `a \`date\` and a whole number of ${list(data.durations)}`;
    case 'date_and_part':
      return 'a `date` and a part named in the rulework';
    case 'dates_and_unit':
      return 'two `date` values and a unit named in the rulework';
    default:
      throw new Error(
        `operation-signatures: no sentence for the operand form "${form}". ` +
          'Add one in src/lib/operation-signatures.ts.',
      );
  }
}

function givesText(gives: string): string {
  return gives === 'operand' ? '`T`' : `\`${gives}\``;
}

export interface SignatureRow {
  name: string;
  operands: string;
  gives: string;
}

function rowsOf(entries: Entry[]): SignatureRow[] {
  return entries.flatMap((entry) =>
    entry.signatures.map((signature) => ({
      name: entry.name,
      operands: code(operandsText(signature.operands)),
      gives: code(givesText(signature.gives)),
    })),
  );
}

/** One row per signature of every operation of the schema, in schema order. */
export function operationRows(): SignatureRow[] {
  return rowsOf(data.operations.filter((op) => !op.compat));
}

/** The operations only older schema versions wrote. */
export function compatRows(): SignatureRow[] {
  return rowsOf(data.operations.filter((op) => op.compat));
}

/** One row per `combine` of a `FOREACH`. */
export function combineRows(): SignatureRow[] {
  return rowsOf(data.combines);
}

/** How a kind reads in a cell: `amount`, a unit, or the word plain. */
function kindLabel(measure: string): string {
  return measure === PLAIN ? 'plain' : `\`${measure}\``;
}

/**
 * The counts of `DATE_ADD`: each takes a plain number or a number in the unit
 * of its name. The sentence says that of all of them at once, so it has to
 * hold for each.
 */
function countsText(): string {
  for (const { count, takes } of data.date_add_counts) {
    const expected = [count, PLAIN];
    if (takes.length !== 2 || !expected.every((kind) => takes.includes(kind))) {
      throw new Error(
        `operation-signatures: the count "${count}" of DATE_ADD takes ` +
          `${takes.join(', ')}, which the sentence on the page does not say.`,
      );
    }
  }
  return 'Each count is a plain number or a number in the unit of its name.';
}

function ruleText(rule: MeasureRule): string {
  switch (rule.rule) {
    case 'alike':
      return 'Operands of one kind, which the result has. See [adding](#adding-and-subtracting).';
    case 'compared':
      return 'Operands of one kind, where a plain number beside an `amount` is read as eurocents. See [comparing](#comparing-and-choosing).';
    case 'product':
      return 'The table for [multiplying](#multiplying).';
    case 'quotient':
      return 'The table for [dividing](#dividing): the first operand by the rest.';
    case 'kept':
      return 'The kind of the one operand.';
    case 'percentage_of':
      return 'Its `percentage` is in the unit `percentage` or plain. The result has the kind of `of`.';
    case 'gives':
      if (!rule.measure) break;
      return rule.measure === PLAIN
        ? 'Always a plain number.'
        : `Always a number in \`${rule.measure}\`.`;
    case 'named_unit':
      return `A number in the unit its \`in\` names: ${list(ticked(data.date_diff_units))}.`;
    case 'plain_parts':
      return 'Plain numbers only.';
    case 'counts':
      return countsText();
  }
  throw new Error(
    `operation-signatures: no sentence for the kind rule "${rule.rule}". ` +
      'Add one in src/lib/operation-signatures.ts.',
  );
}

/** A sentence with `code` and one optional [label](#anchor) link, as HTML. */
function sentence(text: string): string {
  return code(text).replace(
    /\[([^\]]+)\]\((#[a-z-]+)\)/g,
    (_m, label, href) => `<a href="${href}">${label}</a>`,
  );
}

export interface RuleRow {
  names: string[];
  rule: string;
}

/**
 * The rule each operation has for the kinds of its numbers. Operations with
 * the same rule share a row; one that takes and gives no numbers has none.
 */
export function kindRules(): RuleRow[] {
  const rows = new Map<string, RuleRow>();
  const add = (label: string, rule: MeasureRule | null) => {
    if (!rule) return;
    const text = sentence(ruleText(rule));
    const row = rows.get(text) ?? { names: [], rule: text };
    row.names.push(label);
    rows.set(text, row);
  };
  for (const op of data.operations) if (!op.compat) add(op.name, op.measures);
  for (const combine of data.combines) add(`combine: ${combine.name}`, combine.measures);
  return [...rows.values()];
}

export interface KindGrid {
  /** The kinds of the second operand, one per column. */
  columns: string[];
  rows: { first: string; cells: (string | null)[] }[];
}

/** One kind table: what the rule gives for each pair of kinds, or null for an error. */
export function kindTable(rule: string): KindGrid {
  const table = data.tables.find((candidate) => candidate.rule === rule);
  if (!table) {
    throw new Error(`operation-signatures: the snapshot has no kind table "${rule}".`);
  }
  const cells = (results: (string | null)[]) =>
    results.map((result) => (result === null ? null : code(kindLabel(result))));
  const rows = table.rows.map((row) => ({
    first: code(kindLabel(row.first)),
    cells: cells(row.results),
  }));
  if (table.zero) {
    rows.push({ first: code('the literal `0`'), cells: cells(table.zero) });
  }
  return { columns: data.measures.map((measure) => code(kindLabel(measure))), rows };
}
