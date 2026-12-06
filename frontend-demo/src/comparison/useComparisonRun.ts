/*
 * The live part of the comparison slides: the three runtimes each compute the
 * decision four times (the act alone, and once more after each regulation),
 * here in the browser. The runners and the payload are the docs site's, so the
 * slides run exactly what /concepts/other-languages runs.
 *
 * One run serves every slide. It starts when the slides open, so that by the
 * time the presenter presses Run the runtimes are loaded (Pyodide takes a few
 * seconds), and a slide shows its answers only once Run was pressed on it.
 */
import { reactive } from 'vue';
import { LAYER_RUN, type LayerKey } from '../../../docs/src/comparison/layer-sources';
import { KEYS, RUNNERS, type Key, type Step } from '../../../docs/src/comparison/layer-runners';
import { message } from '../../../docs/src/comparison/runtimes';

/** Per runtime: nothing yet, its four runs, or why it did not load. */
export type Outcome = { steps: Step[] } | { failed: string };

const outcomes = reactive<Partial<Record<Key, Outcome>>>({});
/** The runtimes that are loading or computing right now. */
const running = new Set<Key>();
const revealed = reactive(new Set<LayerKey>());

/** Start one runtime, unless it is already running or has an outcome. */
function start(key: Key): void {
  if (running.has(key) || outcomes[key]) return;
  running.add(key);
  RUNNERS[key](LAYER_RUN)
    .then(
      (steps) => {
        outcomes[key] = { steps };
      },
      (err: unknown) => {
        outcomes[key] = { failed: message(err) };
      },
    )
    .finally(() => running.delete(key));
}

/** Start the three runtimes. One that is running or has answered is left alone. */
function load(): void {
  for (const key of KEYS) start(key);
}

/** Show the answers on the slide of `step`; loads the runtimes if the slides did not already. */
function reveal(step: LayerKey): void {
  revealed.add(step);
  // A runtime that did not load gets another try. The ones that answered keep
  // their answers, and one that is still loading is not started a second time.
  for (const key of KEYS) {
    const have = outcomes[key];
    if (have && 'failed' in have) delete outcomes[key];
  }
  load();
}

export function useComparisonRun() {
  return { outcomes, revealed, load, reveal };
}
