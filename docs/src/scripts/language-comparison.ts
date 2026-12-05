/*
 * The computing parts of /concepts/other-languages: three runtimes compute the
 * zorgtoeslag for 181 incomes in the visitor's browser. The page shows each
 * runtime's answer for the income on the slider under the step of the article
 * that produces it, says whether the three agree, and draws the whole range.
 *
 * Each runtime loads the first time Run is pressed and stays loaded:
 *   - the RegelRecht engine, the same WASM module the other run panels on this
 *     site use, with only the comparison regelwerk loaded into it;
 *   - Catala's own web interpreter, a js_of_ocaml build of the Catala compiler,
 *     added as a script tag;
 *   - Pyodide with OpenFisca Core, installed from wheels served by this site.
 *
 * Every run reads the sources from the editor on the page, so a reader who
 * changes one program sees that program's answer leave the other two.
 * Nothing in this file knows what the law says: the rates, the threshold and
 * the formula are only in the three sources.
 */
import pyodideFiles from '~/comparison/pyodide-files.json';

const BASE = import.meta.env.BASE_URL ?? '/';
const DATE = '2025-06-01';
const YEAR = '2025';

/** 0 to 45.000 in steps of 250: 181 incomes, past the point where the allowance ends. */
const STEP = 250;
const MAX = 45_000;
const INCOMES = Array.from({ length: MAX / STEP + 1 }, (_, i) => i * STEP);

type Key = 'regelrecht' | 'catala' | 'openfisca';
const KEYS: Key[] = ['regelrecht', 'catala', 'openfisca'];
const NAMES: Record<Key, string> = { regelrecht: 'RegelRecht', catala: 'Catala', openfisca: 'OpenFisca' };

/** What one runtime computed, in euro, one value per income, and how long that took. */
type Curve = { normpremie: number[]; hoogte_zorgtoeslag: number[]; ms: number };
type Result = { ok: true; curve: Curve } | { ok: false; error: string };

const euro = new Intl.NumberFormat('nl-NL', { style: 'currency', currency: 'EUR' });
const wholeEuro = new Intl.NumberFormat('nl-NL', { style: 'currency', currency: 'EUR', maximumFractionDigits: 0 });

function message(err: unknown): string {
  const text = err instanceof Error ? err.message : String(err);
  // A Python traceback ends in the line that says what went wrong.
  const lines = text.trim().split('\n').filter((l) => l.trim());
  return lines[lines.length - 1] ?? text;
}

// ------------------------------------------------------------------ engine

// The generated bindings of the WASM module have no type declarations here;
// the members used are WasmEngine, loadLaw and execute, as the other run panels
// on this site use them.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let wasmReady: Promise<any> | null = null;

function loadWasm() {
  if (!wasmReady) {
    wasmReady = (async () => {
      const wasm = await import(/* @vite-ignore */ `${BASE}wasm/pkg/regelrecht_engine.js`);
      await wasm.default({ module_or_path: `${BASE}wasm/pkg/regelrecht_engine_bg.wasm` });
      return wasm;
    })().catch((err) => {
      wasmReady = null;
      throw err;
    });
  }
  return wasmReady;
}

async function runEngine(yaml: string): Promise<Curve> {
  const wasm = await loadWasm();
  const id = yaml.match(/^\$id:\s*(\S+)/m)?.[1];
  if (!id) throw new Error('the regelwerk has no $id');
  // A fresh engine per run, so an edited regelwerk never meets the last one.
  const engine = new wasm.WasmEngine();
  try {
    const t0 = performance.now();
    engine.loadLaw(yaml);
    const normpremie: number[] = [];
    const hoogte: number[] = [];
    for (const income of INCOMES) {
      const out = engine.execute(id, 'hoogte_zorgtoeslag', { toetsingsinkomen: income * 100 }, DATE)?.outputs;
      if (typeof out?.hoogte_zorgtoeslag !== 'number') throw new Error('the engine returned no hoogte_zorgtoeslag');
      hoogte.push(out.hoogte_zorgtoeslag / 100);
      if (typeof out.normpremie !== 'number') throw new Error('the engine returned no normpremie');
      normpremie.push(out.normpremie / 100);
    }
    return { normpremie, hoogte_zorgtoeslag: hoogte, ms: performance.now() - t0 };
  } finally {
    engine.free?.();
  }
}

// ------------------------------------------------------------------ Catala

let catalaLoaded: Promise<void> | null = null;

function loadCatala(): Promise<void> {
  if (!catalaLoaded) {
    catalaLoaded = new Promise<void>((resolve, reject) => {
      const s = document.createElement('script');
      s.src = `${BASE}comparison/catala/catala_web_interpreter.js`;
      s.onload = () => resolve();
      s.onerror = () => {
        catalaLoaded = null;
        reject(new Error('the Catala interpreter did not load'));
      };
      document.head.append(s);
    });
  }
  return catalaLoaded;
}

/** Catala money literal: $32,000.00 */
const catalaMoney = (amount: number) =>
  `$${Math.trunc(amount).toLocaleString('en-US')}.${amount.toFixed(2).split('.')[1]}`;

/** A list of money as the interpreter prints it, by name: `hoogtes = [ $1,577.31; … ]`. */
function catalaList(output: string, name: string): number[] {
  // A long list starts on the next line, behind the box-drawing border.
  const m = output.match(new RegExp(`${name}\\s*=[\\s│]*\\[([^\\]]*)\\]`));
  if (!m) throw new Error(`no ${name} in the Catala output`);
  return [...m[1].matchAll(/(-?)\$([\d,]+\.\d{2})/g)].map(([, sign, v]) => Number(sign + v.replace(/,/g, '')));
}

/*
 * The source on the page computes one case. For the curve a scope is added
 * that maps the scope Zorgtoeslag over the 181 incomes, with the
 * standaardpremie the reader's source gives in its own case.
 */
async function runCatala(source: string): Promise<Curve> {
  await loadCatala();
  const premie = source.match(/--\s*standaardpremie:\s*(\$[\d,.]+)/)?.[1];
  if (!premie) throw new Error('the Catala source gives no standaardpremie in its case');
  const list = INCOMES.map(catalaMoney).join('; ');
  const call = (field: string) => `
    map each inkomen among [${list}] to
      (output of Zorgtoeslag with {
        -- toetsingsinkomen: inkomen
        -- standaardpremie: ${premie}
      }).${field}`;
  const code = `${source}

\`\`\`catala
declaration scope Curve:
  output hoogtes content list of money
  output normpremies content list of money

scope Curve:
  definition hoogtes equals ${call('hoogte_zorgtoeslag')}
  definition normpremies equals ${call('normpremie')}
\`\`\`
`;
  // js_of_ocaml exports the interpreter's methods on the global object.
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const interpret = (globalThis as any).interpret as (o: object) => { success: boolean; output: string };
  const t0 = performance.now();
  const r = interpret({ files: { 'main.catala_en': code }, scope: 'Curve', language: 'en' });
  const ms = performance.now() - t0;
  if (!r.success) throw new Error(r.output || 'Catala reported an error');
  return { normpremie: catalaList(r.output, 'normpremies'), hoogte_zorgtoeslag: catalaList(r.output, 'hoogtes'), ms };
}

// --------------------------------------------------------------- OpenFisca

// The Pyodide module is imported at run time from this site's own copy, so
// there is no type to import; the members used are loadPackage, globals,
// runPython(Async) and FS.writeFile, each as Pyodide documents them.
// eslint-disable-next-line @typescript-eslint/no-explicit-any
let pyodideReady: Promise<any> | null = null;

/*
 * OpenFisca Core imports two C extensions that Pyodide does not ship. Neither
 * runs in this calculation, so they are stubbed and say so if called: psutil
 * only decides whether to spill arrays to disk, which is off unless a memory
 * configuration is given, and numexpr only evaluates inputs given as strings.
 */
const STUBS = `
import sys, types
psutil = types.ModuleType("psutil")
def _virtual_memory():
    raise RuntimeError("psutil is not available in the browser")
psutil.virtual_memory = _virtual_memory
sys.modules["psutil"] = psutil
numexpr = types.ModuleType("numexpr")
def _evaluate(expression):
    raise TypeError("numexpr is not available in the browser")
numexpr.evaluate = _evaluate
sys.modules["numexpr"] = numexpr
`;

const MODULE = 'zorgtoeslag_openfisca';

function loadPyodide() {
  if (!pyodideReady) {
    pyodideReady = (async () => {
      const dir = `${BASE}comparison/pyodide/`;
      const { loadPyodide: load } = await import(/* @vite-ignore */ `${dir}pyodide.mjs`);
      const py = await load({ indexURL: dir });
      await py.loadPackage(['micropip', 'numpy', 'pyyaml', 'python-dateutil', 'typing-extensions']);
      const wheels = pyodideFiles.files
        .map((f) => f.file)
        .filter((f) => !/pyemscripten|^micropip|^numpy|^pyyaml|^python_dateutil|^six|^typing_extensions/.test(f))
        .map((f) => new URL(`${dir}${f}`, location.href).href);
      py.globals.set('WHEELS', wheels);
      await py.runPythonAsync(`${STUBS}
import micropip
await micropip.install(list(WHEELS.to_py()), deps=False)
import sys
sys.path.insert(0, "/home/pyodide")
`);
      return py;
    })().catch((err) => {
      pyodideReady = null;
      throw err;
    });
  }
  return pyodideReady;
}

async function runOpenFisca(source: string): Promise<Curve> {
  const py = await loadPyodide();
  py.FS.writeFile(`/home/pyodide/${MODULE}.py`, source);
  py.globals.set('INKOMENS', INCOMES);
  const t0 = performance.now();
  // Imported afresh on every run: the reader may have changed the module.
  const proxy = py.runPython(`
import importlib, sys
sys.modules.pop("${MODULE}", None)
importlib.invalidate_caches()
import ${MODULE}
${MODULE}.curve([float(i) for i in INKOMENS.to_py()], "${YEAR}")
`);
  const ms = performance.now() - t0;
  const out = proxy.toJs({ dict_converter: Object.fromEntries }) as Record<string, number[]>;
  proxy.destroy();
  if (!Array.isArray(out.hoogte_zorgtoeslag)) throw new Error('curve() returned no hoogte_zorgtoeslag');
  if (!Array.isArray(out.normpremie)) throw new Error('curve() returned no normpremie');
  return { normpremie: out.normpremie, hoogte_zorgtoeslag: out.hoogte_zorgtoeslag, ms };
}

/** A curve is one finite number per income, or the page would count a missing value as agreement. */
function checked(curve: Curve): Curve {
  for (const output of ['normpremie', 'hoogte_zorgtoeslag'] as const) {
    const values = curve[output];
    if (values.length !== INCOMES.length)
      throw new Error(`${output}: ${values.length} values for ${INCOMES.length} incomes`);
    if (!values.every(Number.isFinite)) throw new Error(`${output}: not every value is a number`);
  }
  return curve;
}

const RUNNERS: Record<Key, (source: string) => Promise<Curve>> = {
  regelrecht: async (s) => checked(await runEngine(s)),
  catala: async (s) => checked(await runCatala(s)),
  openfisca: async (s) => checked(await runOpenFisca(s)),
};

// ------------------------------------------------------------------- chart

/** ECharts draws on a canvas and cannot read CSS variables; resolve them to rgb(). */
function color(expr: string): string {
  const probe = document.createElement('span');
  probe.style.display = 'none';
  probe.style.color = expr;
  document.body.append(probe);
  const resolved = getComputedStyle(probe).color;
  probe.remove();
  const ctx = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
  if (!ctx) return resolved;
  ctx.fillStyle = resolved;
  ctx.fillRect(0, 0, 1, 1);
  const [r, g, b] = ctx.getImageData(0, 0, 1, 1).data;
  return `rgb(${r}, ${g}, ${b})`;
}

/*
 * One hue per runtime, checked with the dataviz palette validator in light and
 * dark mode (dark blue next to sky blue, the site's other charts' second
 * colour, fails it). A runtime only gets a line of its own when it differs
 * from the others; what they agree on is drawn once, in the text colour.
 */
const STYLE: Record<Key, { token: string }> = {
  regelrecht: { token: 'var(--primitives-color-donkerblauw-600)' },
  catala: { token: 'var(--primitives-color-violet-600)' },
  openfisca: { token: 'var(--primitives-color-oranje-600)' },
};

// eslint-disable-next-line @typescript-eslint/no-explicit-any
type Chart = any;

async function makeChart(el: HTMLElement): Promise<Chart> {
  const [core, charts, components, renderers] = await Promise.all([
    import('echarts/core'),
    import('echarts/charts'),
    import('echarts/components'),
    import('echarts/renderers'),
  ]);
  core.use([
    charts.LineChart,
    components.GridComponent,
    components.TooltipComponent,
    components.LegendComponent,
    renderers.CanvasRenderer,
  ]);
  const chart = core.init(el, null, { renderer: 'canvas' });
  new ResizeObserver(() => chart.resize()).observe(el);
  return chart;
}

type Output = 'normpremie' | 'hoogte_zorgtoeslag';

/** The middle of the values; with two, their mean. */
function middle(values: number[]): number {
  const sorted = [...values].sort((x, y) => x - y);
  return sorted.length % 2 ? sorted[(sorted.length - 1) / 2] : (sorted[0] + sorted[sorted.length - 1]) / 2;
}

/*
 * Per runtime, at each income, its value minus the middle of the runtimes that
 * answered. While they agree every difference is zero; when one language is
 * changed, it is the only one that moves.
 */
function deviations(results: Partial<Record<Key, Result>>, output: Output): Partial<Record<Key, number[]>> {
  const done = KEYS.filter((k) => results[k]?.ok);
  const curve = (k: Key) => (results[k] as { ok: true; curve: Curve }).curve[output];
  const out: Partial<Record<Key, number[]>> = {};
  for (const key of done) {
    out[key] = INCOMES.map((_, i) => Math.round((curve(key)[i] - middle(done.map((k) => curve(k)[i]))) * 100) / 100);
  }
  return out;
}

const list = (keys: Key[]) => keys.map((k) => NAMES[k]).join(', ').replace(/, (?=[^,]*$)/, ' and ');

/*
 * One line for what the runtimes agree on and a line per runtime that differs
 * anywhere. With a runtime that differs, a second panel shows by how much: the
 * difference between the letter and the practice is a few euros, two pixels on
 * the upper panel's scale and plain to see on its own.
 */
function chartOption(results: Partial<Record<Key, Result>>, income: number, font: string) {
  const text = color('var(--semantics-content-color)');
  const muted = color('var(--semantics-content-secondary-color)');
  const grid = color('var(--primitives-color-coolgray-200)');
  const dev = deviations(results, 'hoogte_zorgtoeslag');
  const done = KEYS.filter((k) => dev[k]);
  const differs = done.filter((k) => (dev[k] ?? []).some((d) => Math.abs(d) >= 0.005));
  const agreeing = done.filter((k) => !differs.includes(k));
  const curve = (k: Key) => (results[k] as { ok: true; curve: Curve }).curve.hoogte_zorgtoeslag;
  const index = Math.round(income / STEP);

  const line = (name: string, c: string, width: number, data: number[][], axis: number) => ({
    name,
    type: 'line',
    xAxisIndex: axis,
    yAxisIndex: axis,
    symbol: 'none',
    animation: false,
    color: c,
    lineStyle: { color: c, width, cap: 'round' },
    emphasis: { disabled: true },
    data,
  });
  /** The chosen income on a line: a dot with a ring in the surface colour. */
  const dot = (name: string, c: string, value: number) => ({
    name,
    type: 'line',
    xAxisIndex: 0,
    yAxisIndex: 0,
    symbol: 'circle',
    symbolSize: 14,
    animation: false,
    color: c,
    itemStyle: { color: c, borderColor: color('var(--semantics-surfaces-base-background-color)'), borderWidth: 2 },
    tooltip: { show: false },
    emphasis: { disabled: true },
    z: 5,
    data: [[income, value]],
  });

  const series: unknown[] = [];
  if (agreeing.length) {
    const name = done.length === 1 ? NAMES[agreeing[0]] : agreeing.length === done.length ? `${list(agreeing)}: the same line` : list(agreeing);
    const values = curve(agreeing[0]);
    series.push(line(name, text, 3, INCOMES.map((x, i) => [x, values[i]]), 0), dot(name, text, values[index]));
  }
  for (const key of differs) {
    const c = color(STYLE[key].token);
    series.push(line(NAMES[key], c, 3, INCOMES.map((x, i) => [x, curve(key)[i]]), 0), dot(NAMES[key], c, curve(key)[index]));
    series.push(line(NAMES[key], c, 2, INCOMES.map((x, i) => [x, (dev[key] as number[])[i]]), 1));
  }

  const two = differs.length > 0;
  // Never a scale finer than a euro either way, so a cent of rounding stays a cent.
  const spread = Math.ceil(Math.max(1, ...differs.flatMap((k) => (dev[k] ?? []).map(Math.abs))));
  const xAxis = (gridIndex: number, labelled: boolean) => ({
    type: 'value',
    gridIndex,
    min: 0,
    max: MAX,
    interval: 5000,
    ...(labelled
      ? { name: 'Toetsingsinkomen per year', nameLocation: 'middle', nameGap: 28, nameTextStyle: { color: muted } }
      : {}),
    axisLabel: { show: labelled, color: muted, fontSize: 13, formatter: (v: number) => wholeEuro.format(v) },
    axisTick: { show: labelled },
    axisLine: { lineStyle: { color: grid } },
    splitLine: { show: false },
  });
  const yName = { color: muted, align: 'left' as const };
  const yAxis = (gridIndex: number, name: string, extra: object) => ({
    type: 'value',
    gridIndex,
    name,
    nameTextStyle: yName,
    axisLabel: { color: muted, fontSize: 13, formatter: (v: number) => wholeEuro.format(v) },
    splitLine: { lineStyle: { color: grid } },
    ...extra,
  });
  return {
    textStyle: { fontFamily: font, color: text, fontSize: 14 },
    // Fixed margins, not containLabel: the two panels share their x axis and must line up.
    grid: two
      ? [
          { left: 72, right: 24, top: 72, height: '38%' },
          { left: 72, right: 24, bottom: 48, height: '20%' },
        ]
      : [{ left: 72, right: 24, top: 72, bottom: 48 }],
    legend: { top: 0, left: 0, itemWidth: 32, textStyle: { color: text, fontSize: 14 } },
    tooltip: {
      trigger: 'axis',
      axisPointer: { type: 'line', lineStyle: { color: muted } },
      valueFormatter: (v: number) => euro.format(v),
    },
    axisPointer: { link: [{ xAxisIndex: 'all' }] },
    xAxis: two ? [xAxis(0, false), xAxis(1, true)] : [xAxis(0, true)],
    yAxis: [
      yAxis(0, 'Zorgtoeslag per year', { min: 0 }),
      ...(two ? [yAxis(1, 'Difference from the others', { min: -spread, max: spread, interval: spread })] : []),
    ],
    series,
  };
}

// ----------------------------------------------------------- the component

/** How far two curves are apart: at how many incomes, and by how much at most. */
function difference(a: number[], b: number[]) {
  let count = 0;
  let max = 0;
  let at = 0;
  a.forEach((v, i) => {
    const d = Math.abs(v - b[i]);
    if (d >= 0.005) count += 1;
    if (d > max) {
      max = d;
      at = INCOMES[i];
    }
  });
  return { count, max, at };
}

function agreement(results: Partial<Record<Key, Result>>): string {
  const done = KEYS.filter((k) => results[k]?.ok);
  if (done.length < 2) return '';
  const curve = (k: Key) => (results[k] as { ok: true; curve: Curve }).curve.hoogte_zorgtoeslag;
  const n = INCOMES.length;
  const describe = (a: Key, b: Key, d: ReturnType<typeof difference>) =>
    d.max < 0.015
      ? `${NAMES[a]} and ${NAMES[b]} are one cent apart at ${d.count} of ${n} incomes: each rounds at another step.`
      : `${NAMES[a]} differs from ${NAMES[b]} at ${d.count} of ${n} incomes, by up to ${euro.format(d.max)} (at ${wholeEuro.format(d.at)}).`;
  if (done.length === 2) {
    const d = difference(curve(done[0]), curve(done[1]));
    return d.count === 0 ? `${list(done)} agree on all ${n} incomes, to the cent.` : describe(done[0], done[1], d);
  }
  const pairs = ([[0, 1], [0, 2], [1, 2]] as const).map(([i, j]) => ({
    a: done[i],
    b: done[j],
    d: difference(curve(done[i]), curve(done[j])),
  }));
  const same = pairs.filter((p) => p.d.count === 0);
  if (same.length === 3) return `${list(done)} agree on all ${n} incomes, to the cent.`;
  if (same.length === 1) {
    // Two agree; say how the third leaves them.
    const odd = done.find((k) => k !== same[0].a && k !== same[0].b) as Key;
    const vs = pairs.find((p) => (p.a === odd && p.b === same[0].a) || (p.b === odd && p.a === same[0].a));
    const d = vs?.d ?? difference(curve(odd), curve(same[0].a));
    return `${list([same[0].a, same[0].b])} agree on all ${n} incomes. ${
      d.max < 0.015
        ? `${NAMES[odd]} is one cent apart from them at ${d.count}: it rounds at another step.`
        : `${NAMES[odd]} leaves them at ${d.count} of ${n} incomes, by up to ${euro.format(d.max)} (at ${wholeEuro.format(d.at)}).`
    }`;
  }
  return pairs.filter((p) => p.d.count > 0).map((p) => describe(p.b, p.a, p.d)).join(' ');
}

/** What the runtimes answer for the allowance at one income, in a sentence. */
function verdict(results: Partial<Record<Key, Result>>, i: number): string {
  const failed = KEYS.filter((k) => results[k] && !results[k]?.ok);
  const done = KEYS.filter((k) => results[k]?.ok);
  if (done.length + failed.length < KEYS.length) return done.length + failed.length ? 'Computing…' : '';
  if (!done.length) return 'None of the three runtimes computed an answer.';
  const value = (k: Key) => (results[k] as { ok: true; curve: Curve }).curve.hoogte_zorgtoeslag[i];
  const mid = middle(done.map(value));
  const same = done.filter((k) => Math.abs(value(k) - mid) < 0.005);
  const count = ['No', 'One', 'Two', 'Three'][same.length];
  const head =
    same.length === done.length
      ? `${count} runtime${same.length === 1 ? '' : 's'}, one answer: ${euro.format(mid)} a year.`
      : `${list(same)} ${same.length === 1 ? 'says' : 'say'} ${euro.format(mid)} a year.`;
  const others = done
    .filter((k) => !same.includes(k))
    .map((k) => `${NAMES[k]} says ${euro.format(value(k))}: ${euro.format(Math.abs(value(k) - mid))} ${value(k) > mid ? 'more' : 'less'}.`);
  const broken = failed.length ? [`${list(failed)} failed.`] : [];
  return [head, ...others, ...broken].join(' ');
}

/** The two changes the page suggests, as text replacements per source. */
const PRESETS: Record<string, Record<Key, [RegExp, string][]>> = {
  // Article 1(f) by the letter: € 28.405,73 instead of the € 28.200,96 the practice reproduces.
  letter: {
    regelrecht: [[/value: 2820096\b/, 'value: 2840573']],
    catala: [[/\$28,200\.96/, '$28,405.73']],
    openfisca: [[/28200\.96/, '28405.73']],
  },
  // Article 2(3): 13,7% becomes 15%.
  rate: {
    regelrecht: [[/value: 0\.137\b/, 'value: 0.15']],
    // The prose above the code says 13.7% too; only the code is changed.
    catala: [[/\* 13\.7%/, '* 15%']],
    openfisca: [[/0\.137\b/, '0.15']],
  },
};

type Editor = HTMLElement & { value: string; language: string };

class LanguageComparison extends HTMLElement {
  private results: Partial<Record<Key, Result>> = {};
  private chart: Promise<Chart> | null = null;
  private income = 32_000;
  /** The sources as the page shipped them, and as the reader has them now. */
  private originals = new Map<Key, { grammar: string; source: string }>();
  private sources = new Map<Key, string>();
  private shown: Key = 'regelrecht';

  connectedCallback() {
    const compute = [...this.querySelectorAll<HTMLElement>('[data-compute]')];
    const editor = this.querySelector<Editor>('[data-editor]');
    const data = this.querySelector('[data-sources]')?.textContent;
    if (!compute.length || !editor || !data) return;
    for (const el of compute) el.hidden = false;

    const shipped = JSON.parse(data) as Record<Key, { grammar: string; source: string }>;
    for (const key of KEYS) {
      this.originals.set(key, shipped[key]);
      this.sources.set(key, shipped[key].source);
    }
    // The editor holds the source of the tab that is open; the others wait here.
    const source = (key: Key) => (key === this.shown ? editor.value : (this.sources.get(key) ?? ''));
    const show = (key: Key) => {
      this.sources.set(this.shown, editor.value);
      this.shown = key;
      editor.language = this.originals.get(key)?.grammar ?? '';
      editor.value = this.sources.get(key) ?? '';
      editor.setAttribute('accessible-label', `${NAMES[key]} source`);
      this.querySelectorAll<HTMLElement & { current: boolean }>('[data-tab]').forEach((t) => {
        t.current = t.dataset.tab === key;
      });
      this.querySelector('[data-editor-panel]')?.setAttribute('aria-labelledby', `tab-${key}`);
    };

    const buttons = [...this.querySelectorAll<HTMLElement>('[data-run]')];
    const status = this.querySelector<HTMLElement>('[data-status]');
    const computeAll = async () => {
      buttons.forEach((b) => b.setAttribute('loading', ''));
      status?.setAttribute('text', 'Loading the runtimes and computing…');
      try {
        this.chart ??= makeChart(this.querySelector<HTMLElement>('[data-chart]') as HTMLElement).catch((err) => {
          // Let the next run try again; the table and the text still work without the chart.
          this.chart = null;
          throw err;
        });
        // Compare only this run's curves with each other, never with the last run's.
        this.results = {};
        await this.draw();
        for (const key of KEYS) for (const output of ['normpremie', 'hoogte_zorgtoeslag']) this.cell(key, output, '…');
        const texts = Object.fromEntries(KEYS.map((k) => [k, source(k)])) as Record<Key, string>;
        await Promise.all(
          KEYS.map(async (key) => {
            try {
              this.results[key] = { ok: true, curve: await RUNNERS[key](texts[key]) };
            } catch (err) {
              this.results[key] = { ok: false, error: message(err) };
            }
            await this.draw();
          }),
        );
        const times = KEYS.map((k) => {
          const r = this.results[k];
          return r?.ok ? `${NAMES[k]} ${Math.max(1, Math.round(r.curve.ms))} ms` : null;
        }).filter(Boolean);
        if (this.chart) status?.setAttribute('text', `${INCOMES.length} incomes each. ${times.join(', ')}.`);
      } finally {
        buttons.forEach((b) => b.removeAttribute('loading'));
      }
    };
    // Runs one after another: a click during a run computes again once it is done,
    // with the sources as they are then.
    let queue: Promise<void> = Promise.resolve();
    const run = () => {
      queue = queue.then(computeAll);
      return queue;
    };
    buttons.forEach((b) => b.addEventListener('click', () => void run()));

    const slider = this.querySelector<HTMLElement & { value?: number; formatValue?: unknown }>('[data-income]');
    if (slider) {
      slider.formatValue = (v: number) => wholeEuro.format(v);
      slider.addEventListener('input', (e) => {
        const v = Number((e as CustomEvent<{ value: number }>).detail?.value ?? slider.value);
        if (!Number.isFinite(v)) return;
        this.income = v;
        void this.draw();
      });
    }

    this.querySelector('[data-tabs]')?.addEventListener('tab-change', (e) => {
      const key = (e as CustomEvent<{ item: HTMLElement }>).detail?.item?.dataset.tab as Key | undefined;
      if (key && KEYS.includes(key) && key !== this.shown) show(key);
    });

    this.querySelectorAll<HTMLElement>('[data-preset]').forEach((b) =>
      b.addEventListener('click', () => {
        const key = this.shown;
        const preset = PRESETS[b.dataset.preset ?? '']?.[key];
        if (!preset) return;
        let text = editor.value;
        for (const [from, to] of preset) {
          if (!from.test(text)) {
            status?.setAttribute('text', `That value is no longer in the ${NAMES[key]} source. Undo your changes first.`);
            return;
          }
          text = text.replace(from, to);
        }
        editor.value = text;
        void run();
      }),
    );
    this.querySelector('[data-reset]')?.addEventListener('click', () => {
      for (const key of KEYS) this.sources.set(key, this.originals.get(key)?.source ?? '');
      editor.value = this.sources.get(this.shown) ?? '';
      void run();
    });
  }

  private cell(key: Key, output: string, text: string) {
    // An answer can stand in more than one place: under its step and in the bar that stays in view.
    this.querySelectorAll(`[data-cell="${key}:${output}"]`).forEach((el) => el.setAttribute('text', text));
  }

  private async draw() {
    const i = Math.round(this.income / STEP);
    this.querySelector('[data-at]')?.setAttribute('label', `Toetsingsinkomen of this person: ${wholeEuro.format(INCOMES[i])} a year`);
    for (const output of ['normpremie', 'hoogte_zorgtoeslag'] as const) {
      const dev = deviations(this.results, output);
      for (const key of KEYS) {
        const r = this.results[key];
        const d = dev[key]?.[i] ?? 0;
        // Named on the answer that differs, with how far it is from the others.
        this.querySelectorAll<HTMLElement>(`[data-dev="${key}:${output}"]`).forEach((tag) => {
          tag.hidden = Math.abs(d) < 0.005;
          tag.querySelector('nldd-tag')?.setAttribute('text', `${euro.format(Math.abs(d))} ${d > 0 ? 'more' : 'less'}`);
        });
        if (!r) continue;
        if (!r.ok) this.cell(key, output, output === 'hoogte_zorgtoeslag' ? `Failed: ${r.error}` : '–');
        else {
          const v = r.curve[output][i];
          this.cell(key, output, Number.isFinite(v) ? euro.format(v) : 'not an output');
        }
      }
    }
    const said = verdict(this.results, i);
    if (said) this.querySelector('[data-verdict]')?.setAttribute('text', said);
    const agree = this.querySelector('[data-agree]');
    if (agree) agree.textContent = agreement(this.results);
    if (!this.chart) return;
    const chart = await this.chart.catch((err) => {
      this.querySelector('[data-status]')?.setAttribute('text', `The chart did not load: ${message(err)}`);
      return null;
    });
    chart?.setOption(chartOption(this.results, INCOMES[i], getComputedStyle(this).fontFamily), { notMerge: true });
  }
}

customElements.define('rr-language-comparison', LanguageComparison);
