// Runs scenarios against the engine with the shared Gherkin runner, the same canonical
// grammar the editor, the demo and the Rust harness speak (bdd/grammar.yaml). Every
// evaluation goes through executeWithTrace, so the test track can see afterwards what each
// scenario reached, which branch it took and on which bytes the engine computed.
import {
  ExecutionContext,
  dispatch,
  matchStep,
  parseFeature,
  typedArgs,
} from '@regelrecht/frontend-shared/gherkin';

const ROUND_TAG = /^@ronde:(\d+)$/;
const KINDS = ['voorbeeld', 'tegenvoorbeeld', 'grensgeval', 'foutgeval'];

/** The round a scenario was added in: its @ronde:N tag, or 1 without one. */
export function addedInRound(tags) {
  for (const t of tags) {
    const m = ROUND_TAG.exec(t);
    if (m) return Number(m[1]);
  }
  return 1;
}

/** voorbeeld, tegenvoorbeeld, grensgeval or foutgeval, from the tags; null without one. */
export function kindOf(tags) {
  return KINDS.find((k) => tags.includes(`@${k}`)) ?? null;
}

function errorText(e) {
  if (typeof e === 'string') return e;
  if (e?.message) return e.message;
  if (e?.error) return String(e.error);
  try {
    return JSON.stringify(e);
  } catch {
    return String(e);
  }
}

/**
 * Run one scenario. Returns { name, tags, kind, ok, failedStep, error, evaluations }, where
 * each evaluation is { law, output, regulationHash, trace } and `asserted` lists the
 * { law, output } pairs a Then step checked.
 */
export async function runScenario(engine, background, scenario) {
  // Register data is per scenario: what one scenario registered must not answer for the next.
  engine.clearDataSources?.();
  const ctx = new ExecutionContext();
  const evaluations = [];
  const asserted = [];
  let lastLaw = null;

  // The engine as the dispatch sees it: execute is traced, nothing else changes.
  const traced = {
    hasLaw: (id) => engine.hasLaw(id),
    registerDataSource: (...a) => engine.registerDataSource(...a),
    registerDataSourceForLaw: (...a) => engine.registerDataSourceForLaw(...a),
    execute: (law, output, parameters, date) => {
      lastLaw = law;
      const result = engine.executeWithTrace(law, output, parameters, date);
      evaluations.push({ law, output, regulationHash: result.regulation_hash ?? null, trace: result.trace ?? null });
      return result;
    },
  };
  const options = {
    // Everything a round needs is loaded up front; a scenario that asks for more is
    // reaching outside the round, and that is a finding, not something to fetch.
    loadDependency: async (id) => {
      throw new Error(`Regelwerk ${id} hoort niet bij deze ronde.`);
    },
  };

  const steps = [...(background ?? []), ...scenario.steps];
  for (const step of steps) {
    const match = matchStep(step.text);
    if (!match) {
      return result(false, step, `Onbekende stap: "${step.text}".`);
    }
    if (match.entry.tier !== 'core') {
      return result(false, step, `De stap "${step.text}" hoort niet bij de kern van de taal.`);
    }
    const said = /^output "([^"]+)"/.exec(step.text);
    if (said && match.entry.id.startsWith('assert_')) asserted.push({ law: lastLaw, output: said[1] });
    try {
      const args = [...typedArgs(match.entry, match.args), ...match.entry.literals];
      await dispatch(ctx, traced, match.entry.action, args, step.dataTable ?? null, options);
    } catch (e) {
      return result(false, step, errorText(e));
    }
  }
  return result(true, null, null);

  function result(ok, failedStep, error) {
    return {
      name: scenario.name,
      tags: scenario.tags,
      kind: kindOf(scenario.tags),
      round: addedInRound(scenario.tags),
      ok,
      failedStep: failedStep ? `${failedStep.keyword} ${failedStep.text}` : null,
      error,
      evaluations,
      asserted,
    };
  }
}

/**
 * The scenarios of a feature that belong to the given round, each with the background it runs
 * after and the canonical form a fingerprint is taken of: what the scenario does, not where in
 * the file it sits. A scenario added in a later round does not change the fingerprint of one
 * that was already there, so a signed round can be driven again after the file grew.
 */
export function scenariosOf(featureText, round) {
  const parsed = parseFeature(featureText);
  const background = parsed.background ?? [];
  const plain = (steps) => steps.map((s) => ({ keyword: s.keyword, text: s.text, table: s.dataTable ?? null }));
  return parsed.scenarios
    .filter((scenario) => addedInRound(scenario.tags) <= round)
    .map((scenario) => ({
      scenario,
      background,
      canonical: {
        naam: scenario.name,
        tags: [...scenario.tags].sort(),
        achtergrond: plain(background),
        stappen: plain(scenario.steps),
      },
    }));
}
