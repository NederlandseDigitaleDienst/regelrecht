/**
 * Does a value carry the decision? Change one value of a scenario, run it
 * again and compare. This is a trial and no proof: `none` means that none of
 * the tried values changed anything, so the tried values go with the result.
 */
import { isUnknown } from '@regelrecht/frontend-shared';
import { tableCellValue } from '../../gherkin/actions';
import type { EngineInputs } from '../inputs';
import { runScenario, type RunEngine } from '../run';
import type { Fact } from './facts';

export type Effect =
  /** Another value turns the decision around. */
  | 'flips'
  /** It settles whether there is an outcome at all. */
  | 'decides'
  /** Another value changes an outcome, but not the decision. */
  | 'changes'
  | 'none'
  | 'error'
  | 'untried';

/** The effects that show a value took part in the outcome. */
export const NOTABLE: readonly Effect[] = ['flips', 'decides', 'changes'];

export interface Trial {
  value: unknown;
  effect: Effect;
  outputs: Record<string, unknown> | null;
}
export interface Sensitivity {
  effect: Effect;
  trials: Trial[];
}

const MAX_VALUES = 8;
const RANK: Record<Effect, number> = { untried: 0, none: 1, error: 2, changes: 3, decides: 4, flips: 5 };

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** The values to try: those of the other scenarios, and for a number zero and double. */
export function candidates(type: string | null, current: unknown, elsewhere: readonly unknown[]): unknown[] {
  if (type === 'boolean' || typeof current === 'boolean') return [current !== true];
  const numeric = typeof current === 'number' && type !== 'string';
  const all = numeric ? [0, current * 2, ...elsewhere] : elsewhere;
  return all.filter((v, i) => !same(v, current) && all.findIndex((w) => same(v, w)) === i).slice(0, MAX_VALUES);
}

function withValue(inputs: EngineInputs, fact: Fact, value: unknown): EngineInputs {
  if (fact.source === null) return { ...inputs, parameters: { ...inputs.parameters, [fact.field]: value } };
  return {
    ...inputs,
    dataSources: inputs.dataSources.map((ds) => (ds.sourceName !== fact.source ? ds : {
      ...ds, records: ds.records.map((r, i) => (i === fact.row ? { ...r, [fact.field]: value } : r)),
    })),
  };
}

function compare(before: Record<string, unknown>, after: Record<string, unknown>, decision: string): Effect {
  const changed = Object.keys(after).filter((k) => !same(before[k], after[k]) && !(isUnknown(before[k]) && isUnknown(after[k])));
  if (changed.some((k) => isUnknown(before[k]) !== isUnknown(after[k]))) return 'decides';
  if (changed.includes(decision) && typeof before[decision] === 'boolean') return 'flips';
  return changed.length > 0 ? 'changes' : 'none';
}

export interface TrialSubject {
  fact: Fact;
  type: string | null;
  elsewhere: readonly unknown[];
}

/**
 * Try every subject on the scenario `inputs`, in turns, so the screen keeps
 * responding. Each run sets the engine's data sources itself, so another run
 * in between does no harm. Null when `stopped()` or when the engine is
 * reloading the regelwerk.
 */
export async function measure(
  engine: RunEngine,
  inputs: EngineInputs,
  subjects: readonly TrialSubject[],
  stopped: () => boolean,
): Promise<Map<string, Sensitivity> | null> {
  const out = new Map<string, Sensitivity>();
  const decision = inputs.outputName;
  const before = runScenario(engine, inputs, []);
  if (before.pending) return null;
  const outputs = before.result?.outputs;
  if (!outputs || !decision) return out;
  for (const { fact, type, elsewhere } of subjects) {
    await new Promise((resolve) => { setTimeout(resolve, 0); });
    if (stopped()) return null;
    const trials: Trial[] = [];
    for (const value of candidates(type, tableCellValue(fact.raw), elsewhere)) {
      const run = runScenario(engine, withValue(inputs, fact, value), []);
      if (run.pending) return null;
      const after = run.result?.outputs;
      trials.push(after ? { value, effect: compare(outputs, after, decision), outputs: after } : { value, effect: 'error', outputs: null });
    }
    out.set(fact.id, {
      effect: trials.reduce<Effect>((top, t) => (RANK[t.effect] > RANK[top] ? t.effect : top), 'untried'),
      trials,
    });
  }
  return out;
}
