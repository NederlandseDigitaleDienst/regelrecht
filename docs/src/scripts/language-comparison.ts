/*
 * The Compute and Change parts of /concepts/other-languages: three runtimes
 * compute the zorgtoeslag for 181 incomes in the visitor's browser, and the
 * three curves are drawn on one chart.
 *
 * Each runtime loads the first time Compute is pressed and stays loaded:
 *   - the RegelRecht engine, the same WASM module the other run panels on this
 *     site use, with only the comparison regelwerk loaded into it;
 *   - Catala's own web interpreter, a js_of_ocaml build of the Catala compiler,
 *     added as a script tag;
 *   - Pyodide with OpenFisca Core, installed from wheels served by this site.
 *
 * Every run reads the sources from the editors on the page, so a reader who
 * changes one program sees that program's line move away from the other two.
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
 * colour, fails it), and a line style per runtime as well: where the three agree the lines lie on top of each
 * other, and the dashes are what still shows there are three.
 */
const STYLE: Record<Key, { token: string; type: 'solid' | number[]; width: number }> = {
  regelrecht: { token: 'var(--primitives-color-donkerblauw-600)', type: 'solid', width: 6 },
  catala: { token: 'var(--primitives-color-violet-600)', type: [8, 6], width: 2 },
  openfisca: { token: 'var(--primitives-color-oranje-600)', type: [1, 6], width: 3 },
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
    components.MarkLineComponent,
    renderers.CanvasRenderer,
  ]);
  const chart = core.init(el, null, { renderer: 'canvas' });
  new ResizeObserver(() => chart.resize()).observe(el);
  return chart;
}

/*
 * Per runtime, at each income, its allowance minus the middle of the three.
 * When the three agree every line is flat at zero; when one language is
 * changed, its line is the only one that moves. The difference between the
 * letter and the practice is € 3,88 below the drempelinkomen, two pixels on the
 * upper panel's scale and plain to see on this one.
 */
function deviations(results: Partial<Record<Key, Result>>): Partial<Record<Key, number[]>> {
  const done = KEYS.filter((k) => results[k]?.ok);
  const curve = (k: Key) => (results[k] as { ok: true; curve: Curve }).curve.hoogte_zorgtoeslag;
  const out: Partial<Record<Key, number[]>> = {};
  for (const key of done) {
    out[key] = INCOMES.map((_, i) => {
      const values = done.map((k) => curve(k)[i]).sort((x, y) => x - y);
      // With two runtimes there is no middle; the deviation is from their mean.
      const mid = values.length % 2 ? values[(values.length - 1) / 2] : (values[0] + values[values.length - 1]) / 2;
      return Math.round((curve(key)[i] - mid) * 100) / 100;
    });
  }
  return out;
}

function chartOption(results: Partial<Record<Key, Result>>, income: number, font: string) {
  const text = color('var(--semantics-content-color)');
  const muted = color('var(--semantics-content-secondary-color)');
  const grid = color('var(--primitives-color-coolgray-200)');
  const dev = deviations(results);
  const line = (key: Key, data: number[][], axis: number) => {
    const c = color(STYLE[key].token);
    return {
      name: NAMES[key],
      type: 'line',
      xAxisIndex: axis,
      yAxisIndex: axis,
      symbol: 'none',
      animation: false,
      color: c,
      z: key === 'regelrecht' ? 1 : 2,
      lineStyle: { color: c, width: STYLE[key].width, type: STYLE[key].type, cap: 'round' },
      emphasis: { disabled: true },
      data,
      ...(key === 'regelrecht'
        ? {
            markLine: {
              silent: true,
              symbol: 'none',
              // The income chosen with the slider under the chart; the table under
              // the slider has the three values at it. Named on the upper panel only.
              label:
                axis === 0
                  ? { show: true, position: 'end', color: muted, fontSize: 13, formatter: `Chosen income ${wholeEuro.format(income)}` }
                  : { show: false },
              lineStyle: { color: muted, type: 'solid', width: 1 },
              data: [{ xAxis: income }],
            },
          }
        : {}),
    };
  };
  const series = KEYS.flatMap((key) => {
    const r = results[key];
    const d = dev[key];
    return [
      line(key, r?.ok ? INCOMES.map((x, i) => [x, r.curve.hoogte_zorgtoeslag[i]]) : [], 0),
      line(key, d ? INCOMES.map((x, i) => [x, d[i]]) : [], 1),
    ];
  });
  // Never a scale finer than a euro either way, so a cent of rounding stays a cent.
  const spread = Math.ceil(Math.max(1, ...Object.values(dev).flatMap((d) => (d ?? []).map(Math.abs))));
  const xAxis = (index: number) => ({
    type: 'value',
    gridIndex: index,
    min: 0,
    max: MAX,
    interval: 5000,
    ...(index === 1
      ? { name: 'Toetsingsinkomen per year', nameLocation: 'middle', nameGap: 28, nameTextStyle: { color: muted } }
      : {}),
    axisLabel: { show: index === 1, color: muted, fontSize: 13, formatter: (v: number) => wholeEuro.format(v) },
    axisTick: { show: index === 1 },
    axisLine: { lineStyle: { color: grid } },
    splitLine: { show: false },
  });
  const yName = { color: muted, align: 'left' as const };
  return {
    textStyle: { fontFamily: font, color: text, fontSize: 14 },
    grid: [
      // Fixed margins, not containLabel: the two panels share their x axis and must line up.
      { left: 72, right: 24, top: 72, height: '50%' },
      { left: 72, right: 24, bottom: 48, height: '18%' },
    ],
    legend: { top: 0, left: 0, itemWidth: 32, textStyle: { color: text, fontSize: 14 } },
    tooltip: {
      trigger: 'axis',
      axisPointer: { type: 'line', lineStyle: { color: muted } },
      valueFormatter: (v: number) => euro.format(v),
    },
    axisPointer: { link: [{ xAxisIndex: 'all' }] },
    xAxis: [xAxis(0), xAxis(1)],
    yAxis: [
      {
        type: 'value',
        gridIndex: 0,
        min: 0,
        name: 'Zorgtoeslag per year',
        nameTextStyle: yName,
        axisLabel: { color: muted, fontSize: 13, formatter: (v: number) => wholeEuro.format(v) },
        splitLine: { lineStyle: { color: grid } },
      },
      {
        type: 'value',
        gridIndex: 1,
        min: -spread,
        max: spread,
        interval: spread,
        name: 'Difference from the other two',
        nameTextStyle: yName,
        axisLabel: { color: muted, fontSize: 13, formatter: (v: number) => wholeEuro.format(v) },
        splitLine: { lineStyle: { color: grid } },
      },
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
  const list = (keys: Key[]) => keys.map((k) => NAMES[k]).join(', ').replace(/, (?=[^,]*$)/, ' and ');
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
    const compute = this.querySelector<HTMLElement>('[data-compute]');
    const editor = this.querySelector<Editor>('[data-editor]');
    const data = this.querySelector('[data-sources]')?.textContent;
    if (!compute || !editor || !data) return;
    compute.hidden = false;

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
        for (const key of KEYS) for (const output of ['normpremie', 'hoogte_zorgtoeslag']) this.cell(key, output, 'computing…');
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
    this.querySelector(`[data-cell="${key}:${output}"]`)?.setAttribute('text', text);
  }

  private async draw() {
    const i = Math.round(this.income / STEP);
    this.querySelector('[data-at]')?.setAttribute('text', `At ${wholeEuro.format(INCOMES[i])}`);
    for (const key of KEYS) {
      const r = this.results[key];
      if (!r) continue;
      for (const output of ['normpremie', 'hoogte_zorgtoeslag'] as const) {
        if (!r.ok) this.cell(key, output, output === 'hoogte_zorgtoeslag' ? `failed: ${r.error}` : '–');
        else {
          const v = r.curve[output][i];
          this.cell(key, output, Number.isFinite(v) ? euro.format(v) : 'not an output');
        }
      }
    }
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
