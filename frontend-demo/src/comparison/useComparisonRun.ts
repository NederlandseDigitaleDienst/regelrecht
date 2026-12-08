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

/** A passage as the slide showed it, and what the presenter made of it. */
export type Edit = { from: string; to: string };

/**
 * Every occurrence of one shown passage replaced by its edit. The slide shows
 * a passage with its common indentation stripped (`cut` in layer-sources), so
 * a passage from inside a YAML article does not occur in the file as shown:
 * it is matched at whatever indentation it has there, and the edit is put back
 * at that indentation.
 */
function spliceOne(source: string, { from, to }: Edit): string {
  const want = from.split('\n');
  const lines = source.split('\n');
  const out: string[] = [];
  let i = 0;
  while (i < lines.length) {
    const indent = (lines[i] ?? '').match(/^[ \t]*/)?.[0] ?? '';
    const matches =
      i + want.length <= lines.length &&
      want.every((w, j) => (w === '' ? (lines[i + j] ?? '').trim() === '' : lines[i + j] === indent + w));
    if (matches) {
      out.push(...to.split('\n').map((l) => (l === '' ? '' : indent + l)));
      i += want.length;
    } else {
      out.push(lines[i] ?? '');
      i += 1;
    }
  }
  return out.join('\n');
}

/** Every occurrence of each shown passage replaced by its edit, in one source. */
export function splice(source: string, edits: Edit[]): string {
  return edits.reduce(spliceOne, source);
}

/**
 * The run of one runtime on its full sources with the edited passages put
 * back in. The slide shows a passage cut from a file; the runtime still gets
 * every file, and only the lines the presenter changed differ.
 */
async function runEdited(key: Key, edits: Edit[]): Promise<Outcome> {
  const files = (f: Record<string, string>) => Object.fromEntries(Object.entries(f).map(([k, v]) => [k, splice(v, edits)]));
  const run = {
    ...LAYER_RUN,
    regelrecht: { ...LAYER_RUN.regelrecht, files: files(LAYER_RUN.regelrecht.files) },
    openfisca: { ...LAYER_RUN.openfisca, files: files(LAYER_RUN.openfisca.files) },
    catala: { steps: LAYER_RUN.catala.steps.map((p) => Object.fromEntries(Object.entries(p).map(([k, v]) => [k, splice(v, edits)])) as typeof p) },
  };
  try {
    return { steps: await RUNNERS[key](run) };
  } catch (err) {
    return { failed: message(err) };
  }
}

export function useComparisonRun() {
  return { outcomes, revealed, load, reveal, runEdited };
}
