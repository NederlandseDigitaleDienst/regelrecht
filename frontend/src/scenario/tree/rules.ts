/**
 * The rules of a provision as RegelRijm (RFC-054), limited to those the
 * decision needs: an article can compute more than it is asked for.
 */
import { articleContext, formatLiteral, references, renderAction, type Segment } from '@regelrecht/frontend-shared/regelrijm/index';
import { originHint, resolveReference } from '../../regelrijm/regelrijmNav';
import { humanize } from '../../utils/outputFormat';
import type { ProvisionNode } from './provisions';

export interface Rule {
  output: string;
  segments: Segment[];
  /** Per reference (`$naam`): where its value comes from. */
  hints: Map<string, string>;
  /** Every reference in the rule. */
  refs: string[];
}

const nameOf = (ref: string) => ref.slice(1).split('.')[0] ?? '';

/** `provisionLabel` names the provision that provides a value ("Zorgverzekeringswet, artikel 2"). */
export function rulesOf(node: ProvisionNode, provisionLabel: (id: string) => string): Rule[] {
  const actions = node.article.machine_readable?.execution?.actions;
  if (!Array.isArray(actions)) return [];
  const ctx = articleContext(node.article);
  const rules = new Map<unknown, Rule>();
  const wanted = [...node.provides];
  for (let output = wanted.pop(); output !== undefined; output = wanted.pop()) {
    const action = actions.find((a) => a?.output === output);
    if (!action || rules.has(action)) continue;
    const { segments } = renderAction(action, { ctx });
    const hints = new Map<string, string>();
    const refs = [...references(segments)];
    for (const ref of refs) {
      const name = nameOf(ref);
      wanted.push(name);
      const from = node.links.get(name);
      const hint = from
        ? `Komt uit ${provisionLabel(from)}`
        : originHint(ref, resolveReference(ref, node.law, node.article), {
            destination: () => 'dit artikel',
            format: (t) => formatLiteral(t.value, ctx.declared.get(t.name) ?? null) ?? JSON.stringify(t.value),
            label: humanize,
          });
      if (hint) hints.set(ref, hint);
    }
    rules.set(action, { output, segments, hints, refs });
  }
  // In the order of the law.
  return actions.flatMap((a) => rules.get(a) ?? []);
}
