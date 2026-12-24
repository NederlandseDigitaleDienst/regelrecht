/**
 * From law to tree: which provisions carry a decision, and what each asks for
 * from outside.
 *
 * Nothing here is made up. A field is in the tree only when the law asks for
 * it: an input without a source in the corpus, or a parameter the scenario
 * itself passes in. That last one reaches further than the first provision: the
 * engine hands the caller's parameters on to a reference within the same law and
 * to a provision that fills in an open term. A parameter is drawn once, at the
 * first provision on the way down that declares it. What another law passes on
 * explicitly comes from that law, and is no value from outside.
 */
import { moneyUnit } from '@regelrecht/frontend-shared';
import type { ExecutionField, LawArticle, LawDocument } from '../../lib/lawFormat';

export interface ProvisionField {
  name: string;
  type: string | null;
  /** The unit to read it in; null when the law names none. */
  unit: string | null;
  description: string;
  /** Passed in with the question, instead of read from a register. */
  given: boolean;
}

export interface ProvisionNode {
  /** `law#article`. */
  id: string;
  lawId: string;
  law: LawDocument;
  article: LawArticle;
  /** The provision it is drawn under; null for the root. */
  parent: string | null;
  /** The other provisions that use it. */
  alsoFor: string[];
  /** The outputs it provides to this decision. */
  provides: string[];
  fields: ProvisionField[];
  children: ProvisionNode[];
  /** Per name in its rules: the provision that provides it. */
  links: Map<string, string>;
  /** Regelwerken it refers to that are not loaded, or do not have the output. */
  missing: string[];
}

/** Every version of each regelwerk. */
export type LawVersions = ReadonlyMap<string, readonly LawDocument[]>;

// Unquoted, YAML reads a date as a date.
function validFrom(law: LawDocument): string {
  const v = law.valid_from;
  return v instanceof Date ? v.toISOString().slice(0, 10) : typeof v === 'string' ? v : '';
}

/** The version in force on `date`. One without `valid_from` always is, as in the engine. */
export function versionOn(laws: LawVersions, lawId: string, date: string): LawDocument | null {
  return (laws.get(lawId) ?? [])
    .filter((law) => validFrom(law) <= date)
    .reduce<LawDocument | null>((best, law) => (best && validFrom(best) >= validFrom(law) ? best : law), null);
}

/** A list from the YAML; half-way through an edit it may be anything else. */
export const listOf = <T>(v: T[] | null | undefined): T[] => (Array.isArray(v) ? v : []);
const nodeId = (law: LawDocument, article: LawArticle) => `${law.$id}#${article.number}`;

function withOutput(law: LawDocument | null, output: string): LawArticle | null {
  return listOf(law?.articles).find((a) => listOf(a.machine_readable?.execution?.output).some((o) => o?.name === output)) ?? null;
}

/** Where an input comes from in the corpus: a regelwerk with an output or an article; null when from outside. */
function originOf(input: ExecutionField, lawId: string): { lawId: string; output: string; article: string | null } | null {
  const source = input.source;
  const target = typeof source?.article === 'string' && !source.article.startsWith('$') ? source.article.split('#') : null;
  const output = source?.output ?? input.name;
  if (target?.length === 2) return { lawId: target[0]!, output, article: target[1]! };
  if (!source?.regulation && !source?.output) return null;
  return { lawId: source.regulation ?? lawId, output, article: null };
}

const toField = (f: ExecutionField, given: boolean): ProvisionField => ({
  name: f.name,
  type: f.type ?? null,
  unit: moneyUnit(f.type, f.type_spec?.unit) ?? f.type_spec?.unit ?? null,
  description: typeof f.description === 'string' ? f.description : '',
  given,
});

/** What reaches a provision from the scenario, and what an ancestor already shows. */
interface Scope {
  passed: ReadonlySet<string>;
  shown: ReadonlySet<string>;
  /** Whether a declared parameter nobody passes is a question to the outside. */
  open: boolean;
}

interface OpenTerm {
  id: string;
  type?: string;
  [key: string]: unknown;
}

interface Implementation { law?: unknown; article?: unknown; open_term?: unknown }

/** What a scenario states: the parameters it passes in, and the columns of its tables. */
export interface Stated {
  /** Parameters with a value. */
  given: ReadonlySet<string>;
  /** Parameters it names without a value; the engine does as if they are not there. */
  blank?: ReadonlySet<string>;
  /** Whether a table states a field for a regelwerk. */
  tabled?: (field: string, lawId: string) => boolean;
}

interface Visit {
  node: ProvisionNode;
  scope: Scope;
}

/** What two routes to one provision bring together, or null when the second adds nothing. */
function widen(a: Scope, b: Scope): Scope | null {
  const passed = new Set([...a.passed, ...b.passed]);
  const shown = new Set([...a.shown].filter((n) => b.shown.has(n)));
  const open = a.open || b.open;
  return passed.size > a.passed.size || shown.size < a.shown.size || open !== a.open ? { passed, shown, open } : null;
}

/**
 * The tree behind one output. A provision is in it once, where it is first
 * used; a second user goes into `alsoFor`. What the scenario states wins over
 * the source a law names, as in the engine: a passed parameter first, then a
 * table with a column of that name.
 */
export function buildProvisions(
  laws: LawVersions,
  { lawId, output, date, given, blank = new Set(), tabled = () => false }: Stated & { lawId: string; output: string; date: string },
): ProvisionNode | null {
  const visits = new Map<string, Visit>();
  const inForce = [...laws.keys()].flatMap((id): LawDocument[] => {
    const law = versionOn(laws, id, date);
    return law ? [law] : [];
  });

  function implementations(law: LawDocument, article: LawArticle, term: unknown): [LawDocument, LawArticle][] {
    return inForce.flatMap((other) => listOf(other.articles)
      .filter((a) => listOf(a.machine_readable?.implements as Implementation[] | undefined).some(
        (i) => i?.law === law.$id && String(i?.article) === String(article.number) && i?.open_term === term,
      ))
      .map((a): [LawDocument, LawArticle] => [other, a]));
  }

  function visit(law: LawDocument, article: LawArticle, parent: ProvisionNode | null, provides: string, arriving: Scope): ProvisionNode {
    const id = nodeId(law, article);
    const known = visits.get(id);
    const node: ProvisionNode = known?.node ?? {
      id, lawId: String(law.$id), law, article, parent: parent?.id ?? null,
      alsoFor: [], provides: [], fields: [], children: [], links: new Map(), missing: [],
    };
    if (!node.provides.includes(provides)) node.provides.push(provides);
    if (known) {
      if (parent && parent.id !== node.parent && parent.id !== id && !node.alsoFor.includes(parent.id)) node.alsoFor.push(parent.id);
    } else {
      parent?.children.push(node);
    }
    // A second route can bring in values the first did not. The scope only
    // ever grows, so going round a cycle ends.
    const scope = known ? widen(known.scope, arriving) : arriving;
    if (!scope) return node;
    visits.set(id, { node, scope });

    const execution = article.machine_readable?.execution;
    const inputs = listOf(execution?.input).filter((i) => i?.name);
    const parameters = listOf(execution?.parameters).filter((p) => p?.name);
    const terms = listOf(article.machine_readable?.open_terms as OpenTerm[] | undefined)
      .filter((t) => t?.id).map((t): ExecutionField => ({ ...t, name: t.id }));
    const passed = (f: ExecutionField) => scope.passed.has(f.name);
    const fresh = (f: ExecutionField) => !scope.shown.has(f.name);
    const fromTable = (i: ExecutionField) => !(passed(i) && !blank.has(i.name)) && tabled(i.name, node.lawId);
    node.fields = [
      ...parameters.filter((p) => fresh(p) && (scope.open || passed(p))).map((p) => toField(p, true)),
      // What an authority judges per case arrives under the open term's own name.
      ...terms.filter((t) => t.decided_per_case_by && fresh(t) && (scope.open || passed(t))).map((t) => toField(t, true)),
      ...inputs.flatMap((i) => {
        if (fromTable(i)) return [toField(i, false)];
        if (passed(i)) return fresh(i) ? [toField(i, true)] : [];
        return originOf(i, node.lawId) ? [] : [toField(i, false)];
      }),
    ];
    const shown = new Set([...scope.shown, ...node.fields.filter((f) => f.given).map((f) => f.name)]);

    for (const input of inputs) {
      const answered = fromTable(input) || (passed(input) && !blank.has(input.name));
      const origin = answered ? null : originOf(input, node.lawId);
      if (!origin) continue;
      const from = origin.lawId === node.lawId ? law : versionOn(laws, origin.lawId, date);
      const target = origin.article === null
        ? withOutput(from, origin.output)
        : listOf(from?.articles).find((a) => String(a.number) === origin.article) ?? null;
      if (!from || !target) {
        if (!node.missing.includes(origin.lawId)) node.missing.push(origin.lawId);
        continue;
      }
      // A name the call fills in with something else is the caller's, not the scenario's.
      const filled = Object.entries(input.source?.parameters ?? {});
      const own = filled.filter(([name, ref]) => ref !== `$${name}` || !scope.passed.has(name)).map(([name]) => name);
      const here = origin.lawId === node.lawId
        ? { passed: new Set([...scope.passed].filter((n) => !own.includes(n))), shown: new Set([...shown, ...own]), open: true }
        : { passed: new Set(filled.map(([name]) => name).filter((n) => !own.includes(n))), shown, open: false };
      node.links.set(input.name, visit(from, target, node, origin.output, here).id);
    }
    for (const term of terms) {
      const found = implementations(law, article, term.name)
        .map(([other, a]) => visit(other, a, node, term.name, { passed: scope.passed, shown, open: true }).id);
      // With several, which one applies is decided per case; naming one would be a guess.
      if (found.length === 1) node.links.set(term.name, found[0]!);
    }
    return node;
  }

  const law = versionOn(laws, lawId, date);
  const start = withOutput(law, output);
  return law && start
    ? visit(law, start, null, output, { passed: new Set([...given, ...blank]), shown: new Set(), open: true })
    : null;
}

/** The tree in reading order. */
export function flatten(root: ProvisionNode | null): ProvisionNode[] {
  return root ? [root, ...root.children.flatMap(flatten)] : [];
}

/** How an output of the decision's own article is to be read. */
export function outputSpec(root: ProvisionNode | null, output: string): { type: string | null; unit: string | null } {
  const declared = listOf(root?.article.machine_readable?.execution?.output).find((o) => o?.name === output);
  return declared ? toField(declared, false) : { type: null, unit: null };
}
