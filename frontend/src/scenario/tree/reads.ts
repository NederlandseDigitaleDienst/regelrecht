/**
 * What the engine read in a run, from its trace. A law does not always read
 * everything it asks for: without a partner, the partner's income stays unread.
 */
import type { TraceNode } from '../../lib/traceEdges';
import type { Fact } from './facts';
import { NOTABLE, type Effect } from './sensitivity';

/** Reads as `person|field`, `person` empty when the trace does not say who. */
export function readsOf(root: TraceNode, keys: ReadonlySet<string>, start: string | null): Set<string> {
  const reads = new Set<string>();
  const walk = (node: TraceNode, who: string | null) => {
    const children = node.children ?? [];
    let person = who;
    if (node.node_type === 'cross_law_reference') {
      // The engine lists the key it passes on as the call's first children.
      const passed = children.find((c) => c.node_type === 'resolve' && c.resolve_type !== 'DATA_SOURCE' && keys.has(String(c.result)));
      if (passed) person = String(passed.result);
    }
    if (node.node_type === 'resolve') {
      if (node.resolve_type === 'DATA_SOURCE') reads.add(`${person ?? ''}|${node.name}`);
      if (node.resolve_type === 'PARAMETER') reads.add(`given|${node.name}`);
    }
    for (const child of children) walk(child, person);
  };
  walk(root, start);
  return reads;
}

/** Whether the trace shows a run reading a fact. A read by an unknown person counts for everyone: better no label than a wrong one. */
export function wasRead(reads: ReadonlySet<string>, fact: Fact): boolean {
  if (fact.source === null) return reads.has(`given|${fact.field}`);
  return reads.has(`${fact.keyValue}|${fact.field}`) || reads.has(`|${fact.field}`);
}

/**
 * Whether there is ground to call a value unneeded: the trace does not show it
 * read, and trying others changed nothing. The trace alone is not enough. The
 * engine uses a parameter without tracing it to key a table, to choose an
 * implementation and in the default of an open term.
 */
export function wasNeeded(reads: ReadonlySet<string>, fact: Fact, effect: Effect | null): boolean {
  if (wasRead(reads, fact)) return true;
  if (effect && NOTABLE.includes(effect)) return true;
  return fact.source === null && effect !== 'none';
}
