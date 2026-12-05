/*
 * The computing part of the layered comparison on /concepts/other-languages:
 * three runtimes each compute one decision four times, with one regulation
 * more at every step, and the page shows what each answers under the step.
 *
 * Nothing in this file knows what the regulations say. The files and the order
 * they are added in come from the page (~/comparison/layers, as JSON), and an
 * answer is whatever the runtime returned, an error included: the first step
 * is meant to fail, and the page shows the runtime's own words for it.
 */
import { loadCatala, loadPyodide, loadWasm, message } from './comparison-runtimes';

type Key = 'regelrecht' | 'catala' | 'openfisca';
const KEYS: Key[] = ['regelrecht', 'catala', 'openfisca'];
const NAMES: Record<Key, string> = { regelrecht: 'RegelRecht', catala: 'Catala', openfisca: 'OpenFisca' };
const DATE = '2025-06-01';
const STEPS = 4;

type Run = {
  income: number;
  regelrecht: { files: Record<string, string>; steps: string[][] };
  catala: { steps: { zorgtoeslag: string; verblijfsvergunning?: string }[] };
  openfisca: { files: Record<string, string>; steps: string[][] };
};

/** What a runtime says about one decision: the amount in euro and the objection period, where it gave them. */
type Answer = { amount?: number; weeks?: number } | { error: string };
/** Per step the decision on the allowance and, once the Vreemdelingenwet is in, the one on a residence permit. */
type Step = { zorgtoeslag: Answer; verblijfsvergunning?: Answer };

const euro = new Intl.NumberFormat('nl-NL', { style: 'currency', currency: 'EUR' });
const number = (v: unknown) => (typeof v === 'number' && Number.isFinite(v) ? v : undefined);

async function attempt(run: () => Answer | Promise<Answer>): Promise<Answer> {
  try {
    return await run();
  } catch (err) {
    // A Python exception names its module first; the class and the sentence say enough.
    return { error: message(err).replace(/^(?:\w+\.)+(?=\w+: )/, '') };
  }
}

// ------------------------------------------------------------------ engine

async function runEngine(data: Run): Promise<Step[]> {
  const wasm = await loadWasm();
  const out: Step[] = [];
  for (const laws of data.regelrecht.steps) {
    // A fresh engine per step, holding only the regelwerken of that step.
    const engine = new wasm.WasmEngine();
    try {
      for (const law of laws) engine.loadLaw(data.regelrecht.files[law]);
      const step: Step = {
        zorgtoeslag: await attempt(() => {
          const o = engine.execute('wet_op_de_zorgtoeslag', 'hoogte_zorgtoeslag', { toetsingsinkomen: data.income * 100 }, DATE)?.outputs;
          const cents = number(o?.hoogte_zorgtoeslag);
          return { amount: cents === undefined ? undefined : cents / 100, weeks: number(o?.termijn_weken) };
        }),
      };
      if (laws.includes('vreemdelingenwet_2000')) {
        step.verblijfsvergunning = await attempt(() => {
          const o = engine.execute('vreemdelingenwet_2000', 'minister_is_bevoegd', {}, DATE)?.outputs;
          return { weeks: number(o?.termijn_weken) };
        });
      }
      out.push(step);
    } finally {
      engine.free?.();
    }
  }
  return out;
}

// ------------------------------------------------------------------ Catala

type CatalaResult = { success: boolean; output: string; diagnostics?: { level: string; message: string }[] };

/** The interpreter prints the decision as a structure; read the two fields the page shows out of it. */
function catalaAnswer(r: CatalaResult): Answer {
  // eslint-disable-next-line no-control-regex
  const plain = (s: string) => s.replace(/\x1b\[[0-9;]*m/g, '');
  if (!r.success) {
    const said = r.diagnostics?.find((d) => d.level === 'error')?.message ?? r.output ?? 'Catala reported an error';
    // The message comes in a box with the source position under it; keep the sentence.
    const words = plain(said)
      .split('\n')
      .map((l) => l.replace(/[│┌└├─➤]|\[ERROR\]/g, '').trim());
    const start = words.findIndex(Boolean);
    const end = words.findIndex((l, i) => i > start && !l);
    return { error: words.slice(start, end < 0 ? undefined : end).join(' ') };
  }
  const text = plain(r.output);
  const amount = text.match(/hoogte_zorgtoeslag\W+\$([\d,]+\.\d{2})/)?.[1];
  const weeks = text.match(/termijn_weken\W+(\d+)/)?.[1];
  return {
    amount: amount === undefined ? undefined : Number(amount.replace(/,/g, '')),
    weeks: weeks === undefined ? undefined : Number(weeks),
  };
}

async function runCatala(data: Run): Promise<Step[]> {
  await loadCatala();
  // js_of_ocaml exports the interpreter's methods on the global object.
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const interpret = (globalThis as any).interpret as (o: object) => CatalaResult;
  const decide = (code: string) =>
    attempt(() => catalaAnswer(interpret({ files: { 'main.catala_en': code }, scope: 'Case', language: 'en' })));
  const out: Step[] = [];
  for (const programs of data.catala.steps) {
    const step: Step = { zorgtoeslag: await decide(programs.zorgtoeslag) };
    if (programs.verblijfsvergunning) step.verblijfsvergunning = await decide(programs.verblijfsvergunning);
    out.push(step);
  }
  return out;
}

// --------------------------------------------------------------- OpenFisca

async function runOpenFisca(data: Run): Promise<Step[]> {
  const py = await loadPyodide();
  const modules = Object.keys(data.openfisca.files);
  for (const [name, source] of Object.entries(data.openfisca.files)) py.FS.writeFile(`/home/pyodide/${name}.py`, source);
  const decide = (names: string[], ask: string[], inputs: Record<string, unknown>) =>
    attempt(() => {
      py.globals.set('NAMES', names);
      py.globals.set('ASK', ask);
      py.globals.set('INPUTS', inputs);
      py.globals.set('MODULES', modules);
      // Imported afresh for every decision, so a module of a later step never lingers.
      const proxy = py.runPython(`
import importlib, sys
for _m in MODULES.to_py():
    sys.modules.pop(_m, None)
importlib.invalidate_caches()
import stelsel
stelsel.decide(list(NAMES.to_py()), list(ASK.to_py()), INPUTS.to_py())
`);
      const o = proxy.toJs({ dict_converter: Object.fromEntries }) as Record<string, unknown>;
      proxy.destroy();
      return { amount: number(o.hoogte_zorgtoeslag), weeks: number(o.bezwaartermijn_weken) };
    });
  const out: Step[] = [];
  for (const names of data.openfisca.steps) {
    // The caller asks for the objection period once a module that defines it is loaded.
    const awb = names.includes('algemene_wet_bestuursrecht');
    const step: Step = {
      zorgtoeslag: await decide(names, ['hoogte_zorgtoeslag', ...(awb ? ['bezwaartermijn_weken'] : [])], {
        toetsingsinkomen: data.income,
      }),
    };
    if (names.includes('vreemdelingenwet_2000')) {
      step.verblijfsvergunning = await decide(names, ['bezwaartermijn_weken'], { besluit_onder_vreemdelingenwet: true });
    }
    out.push(step);
  }
  return out;
}

const RUNNERS: Record<Key, (data: Run) => Promise<Step[]>> = {
  regelrecht: runEngine,
  catala: runCatala,
  openfisca: runOpenFisca,
};

// ----------------------------------------------------------- the component

const weeks = (n: number | undefined) => (n === undefined ? 'no objection period' : `${n} weeks to object`);

/** The two lines under a step: the answer, and what comes with it. */
function lines(step: Step): [string, string] {
  const z = step.zorgtoeslag;
  if ('error' in z) return ['Refuses to compute', z.error];
  const amount = z.amount === undefined ? 'No amount' : `${euro.format(z.amount)} a year`;
  const v = step.verblijfsvergunning;
  if (!v) return [amount, z.weeks === undefined ? '\u00a0' : `${z.weeks} weeks to object`];
  const permit = 'error' in v ? `failed: ${v.error}` : weeks(v.weeks);
  return [`Allowance: ${weeks(z.weeks)}`, `Residence permit: ${permit}`];
}

class LayerComparison extends HTMLElement {
  connectedCallback() {
    const json = this.querySelector('[data-layers]')?.textContent;
    const button = this.querySelector<HTMLElement>('[data-run]');
    if (!json || !button) return;
    const data = JSON.parse(json) as Run;
    this.querySelectorAll<HTMLElement>('[data-compute]').forEach((el) => (el.hidden = false));
    const status = this.querySelector<HTMLElement>('[data-status]');
    const set = (key: Key, n: number, line: number, text: string) =>
      this.querySelector(`[data-res="${key}:${n}:${line}"]`)?.setAttribute('text', text);

    let running = false;
    button.addEventListener('click', async () => {
      if (running) return;
      running = true;
      button.setAttribute('loading', '');
      status?.setAttribute('text', 'Loading the runtimes and computing…');
      for (const key of KEYS) for (let n = 0; n < STEPS; n += 1) set(key, n, 0, '…');
      const failed: string[] = [];
      await Promise.all(
        KEYS.map(async (key) => {
          try {
            (await RUNNERS[key](data)).forEach((step, n) => lines(step).forEach((text, line) => set(key, n, line, text)));
          } catch (err) {
            // The runtime itself did not load; say so under every step.
            failed.push(NAMES[key]);
            for (let n = 0; n < STEPS; n += 1) {
              set(key, n, 0, 'Did not run');
              set(key, n, 1, message(err));
            }
          }
        }),
      );
      status?.setAttribute(
        'text',
        failed.length
          ? `${failed.join(' and ')} did not load. The others computed every step.`
          : 'Three runtimes computed every step, in this browser. Scroll down to read what each answered.',
      );
      button.removeAttribute('loading');
      running = false;
    });
  }
}

customElements.define('rr-layer-comparison', LayerComparison);
