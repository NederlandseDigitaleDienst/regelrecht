/**
 * The values of a scenario as separate facts: who each is about, where it is
 * in the edit buffer, and where in the law it is asked for.
 */
import type { ScenarioValues } from '../inputs';
import type { Subject } from './annotations';
import type { ProvisionField, ProvisionNode, Stated } from './provisions';

export interface Fact extends Subject {
  id: string;
  /** `box3.spaargeld`, or the bare name of a parameter. */
  path: string;
  field: string;
  /** The value as text; blank when none is stated. */
  raw: string;
  /** The table it is in; null for a parameter. */
  source: string | null;
  /** The regelwerk the table is registered for, when it is for one only. */
  lawId: string | null;
  /** Its place in the table; -1 for a parameter. */
  row: number;
  /** A list, which the form edits as a table of its own. */
  collection: boolean;
}

const text = (v: unknown) => (v === undefined ? '' : String(v));

export function factsOf(values: ScenarioValues): Fact[] {
  const base = { keyField: null, keyValue: null, source: null, lawId: null, row: -1 };
  const facts: Fact[] = [
    ...Object.entries(values.parameterValues).map(([name, v]) => (
      { ...base, id: name, path: name, field: name, raw: text(v), collection: false })),
    ...values.collections.map((c) => (
      { ...base, id: c.name, path: c.name, field: c.name, raw: `${c.rows.length} rijen`, collection: true })),
  ];
  const seen = new Set<string>();
  for (const ds of values.dataSources) {
    ds.rows.forEach((row, i) => {
      const keyValue = text(row[ds.keyField]);
      for (const { name } of ds.fields) {
        const path = `${ds.sourceName}.${name}`;
        const id = `${keyValue}|${path}`;
        facts.push({
          // Two rows for one key are two facts.
          id: seen.has(id) ? `${id}|${i}` : id,
          path, field: name, raw: text(row[name]), source: ds.sourceName, lawId: ds.lawId ?? null, row: i,
          keyField: ds.keyField, keyValue, collection: false,
        });
        seen.add(id);
      }
    });
  }
  return facts;
}

/** What the facts state, for building the tree. */
export function statedBy(facts: readonly Fact[]): Stated {
  const names = (blank: boolean) => new Set(facts.filter((f) => f.source === null && (f.raw === '') === blank).map((f) => f.field));
  const cells = facts.filter((f) => f.source !== null && f.raw !== '');
  return {
    given: names(false),
    blank: names(true),
    tabled: (field, lawId) => cells.some((f) => f.field === field && (f.lawId === null || f.lawId === lawId)),
  };
}

/** The scenario's values with one fact changed; a copy. */
export function withFact(values: ScenarioValues, fact: Fact, raw: string): ScenarioValues {
  if (fact.source === null) {
    return { ...values, parameterValues: { ...values.parameterValues, [fact.field]: raw } };
  }
  return {
    ...values,
    dataSources: values.dataSources.map((ds) => (ds.sourceName !== fact.source ? ds : {
      ...ds, rows: ds.rows.map((row, i) => (i === fact.row ? { ...row, [fact.field]: raw } : row)),
    })),
  };
}

/** Whether a name speaks of a key, as `partner_bsn` does of `bsn`. */
export const speaksOf = (name: string, keyField: string): boolean => `_${name}_`.includes(`_${keyField}_`);

/** Whether a fact points at a party: it holds the key of a table row, and its name says so. An equal number alone does not. */
export const identifies = (facts: readonly Fact[], fact: Fact): boolean =>
  fact.raw !== '' && facts.some((f) => f.keyValue === fact.raw && f.keyField !== null && speaksOf(fact.field, f.keyField));

/** A field a provision asks for, with the scenario's values for it: one per person. */
export interface AskedField {
  field: ProvisionField;
  facts: Fact[];
}

/** Lay the facts on the fields the law asks for, by name, as the engine looks them up. */
export function placeFacts(nodes: readonly ProvisionNode[], facts: readonly Fact[]) {
  const asked = new Set<Fact>();
  const byNode = new Map<string, AskedField[]>();
  for (const node of nodes) {
    byNode.set(node.id, node.fields.map((field) => {
      const hits = facts.filter((f) => f.field === field.name
        && (field.given ? f.source === null : f.source !== null)
        && (f.lawId === null || f.lawId === node.lawId));
      hits.forEach((f) => asked.add(f));
      return { field, facts: hits };
    }));
  }
  return { byNode, unasked: facts.filter((f) => !asked.has(f)) };
}
