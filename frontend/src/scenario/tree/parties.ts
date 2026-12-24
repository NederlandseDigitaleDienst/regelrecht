/**
 * Who takes part in a scenario, as far as the ruleworks and the scenario say so
 * themselves. Nothing here is stored and nothing is guessed: a role that no
 * provision names stays open, because that is a gap in the rulework.
 */
import type { TraceNode } from '../../lib/traceEdges';
import { speaksOf, type Fact } from './facts';
import { listOf, type ProvisionNode } from './provisions';

/** Where a role is laid down: a provision, or no more than a table in the scenario. */
export type RoleBasis = { kind: 'law'; provision: string } | { kind: 'scenario'; path: string };

export interface Role {
  /** The name as written, as `bsn_toeslagpartner`. */
  name: string;
  basis: RoleBasis;
}

/** Someone or something with a key of its own: a person, a business, an address. */
export interface Party {
  id: string;
  keyField: string;
  keyValue: string;
  /** Whether the scenario asks the decision for this key. */
  subject: boolean;
  role: Role | null;
  /** What the rulework says of the key the decision is asked for, as `BSN van de belanghebbende`. */
  description: string;
}

const partyId = (keyField: string, keyValue: string) => `${keyField}|${keyValue}`;
export const partyOf = (fact: Fact): string | null =>
  (fact.keyField !== null && fact.keyValue ? partyId(fact.keyField, fact.keyValue) : null);

interface Binding { provision: string; name: string; keyField: string }

/** The names under which provisions hand a key on, as in `bsn: $bsn_toeslagpartner`. */
function bindingsOf(nodes: readonly ProvisionNode[], keyFields: ReadonlySet<string>): Binding[] {
  return nodes.flatMap((node) => listOf(node.article.machine_readable?.execution?.input).flatMap(
    (input) => Object.entries(input?.source?.parameters ?? {}).flatMap(([keyField, ref]) => (
      keyFields.has(keyField) && typeof ref === 'string' && ref.startsWith('$') && ref !== `$${keyField}`
        ? [{ provision: node.id, name: ref.slice(1), keyField }] : [])),
  ));
}

/** The roles the run gave out: which key each binding stood for. */
function rolesInRun(trace: TraceNode | null, bindings: readonly Binding[]): Map<string, Role> {
  const roles = new Map<string, Role>();
  const walk = (node: TraceNode) => {
    for (const child of node.children ?? []) {
      if (node.node_type === 'cross_law_reference' && child.node_type === 'resolve') {
        const provision = `${child.anchor?.law_id}#${child.anchor?.article}`;
        const binding = bindings.find((b) => b.provision === provision && b.name === child.name);
        const id = binding && partyId(binding.keyField, String(child.result));
        if (id && !roles.has(id)) roles.set(id, { name: child.name, basis: { kind: 'law', provision } });
      }
      walk(child);
    }
  };
  if (trace) walk(trace);
  return roles;
}

/** The parties in the scenario, the one the decision is about first. */
export function partiesOf(nodes: readonly ProvisionNode[], facts: readonly Fact[], trace: TraceNode | null): Party[] {
  const keys = new Map<string, { keyField: string; keyValue: string }>();
  for (const { keyField, keyValue } of facts) {
    if (keyField !== null && keyValue) keys.set(partyId(keyField, keyValue), { keyField, keyValue });
  }
  const roles = rolesInRun(trace, bindingsOf(nodes, new Set([...keys.values()].map((k) => k.keyField))));
  const parties = [...keys].map(([id, { keyField, keyValue }]): Party => {
    const given = facts.filter((f) => f.source === null && f.raw === keyValue);
    const byLaw = roles.get(id) ?? null;
    // Another party's row that points here, as `partner_bsn`. The name has to
    // speak of the key, or any equal number would do.
    const pointer = facts.find((f) => f.raw === keyValue && f.keyField !== null && f.keyValue !== keyValue
      && f.field !== f.keyField && speaksOf(f.field, keyField));
    const own = given.find((f) => f.field === keyField || f.field === byLaw?.name);
    return {
      id, keyField, keyValue,
      subject: own !== undefined,
      description: (own && nodes[0]?.fields.find((f) => f.given && f.name === own.field)?.description) ?? '',
      // A pointer says what this one is to another, not what the subject is to the decision.
      role: byLaw ?? (pointer && !own ? { name: pointer.field, basis: { kind: 'scenario', path: pointer.path } } : null),
    };
  });
  return parties.sort((a, b) => Number(b.subject) - Number(a.subject));
}

/** The body that decides: its name, or the reference when the rulework only works it out. */
export interface Authority {
  name: string | null;
  /** The output that provides it, when the rulework refers to one. */
  output: string | null;
}

/** The authority over the decision: the article's own, else the rulework's. */
export function authorityOf(root: ProvisionNode | null): Authority | null {
  const stated: unknown = root?.article.machine_readable?.competent_authority ?? root?.law.competent_authority;
  if (typeof stated === 'string' && stated.startsWith('#')) {
    const output = stated.slice(1);
    const action = listOf(root?.law.articles).flatMap((a) => listOf(a?.machine_readable?.execution?.actions)).find((a) => a?.output === output);
    // Only a name that is written out; anything else takes a calculation.
    const name = typeof action?.value === 'string' && !action.value.startsWith('$') ? action.value : null;
    return { name, output };
  }
  if (stated && typeof stated === 'object' && 'name' in stated && typeof stated.name === 'string') return { name: stated.name, output: null };
  return null;
}
