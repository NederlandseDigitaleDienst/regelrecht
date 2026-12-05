/*
 * Runs the zorgtoeslag for a single person in three implementations, in the
 * visitor's browser, on the income the reader enters.
 *
 * Each runtime loads the first time Run is pressed and stays loaded:
 *   - the RegelRecht engine, through the shared loader (~/scripts/engine), so a
 *     reader who came from another page with a run panel waits for nothing;
 *   - Catala's own web interpreter, a js_of_ocaml build of the Catala compiler,
 *     added as a script tag; it interprets the source shown on the page;
 *   - Pyodide with OpenFisca Core, installed from wheels served by this site.
 *
 * The three run independently and each fills its own cell as it finishes, so
 * the reader sees the engine and Catala answer while Python is still starting.
 */
import { prepare } from "./engine";
import catalaSource from "~/comparison/zorgtoeslag/zorgtoeslag.catala_en?raw";
import openfiscaSource from "~/comparison/zorgtoeslag/zorgtoeslag_openfisca.py?raw";
import pyodideFiles from "~/comparison/pyodide-files.json";

const BASE = import.meta.env.BASE_URL ?? "/";
const DATE = "2025-06-01";
const STANDAARDPREMIE = 2112;

const euro = new Intl.NumberFormat("nl-NL", {
  style: "currency",
  currency: "EUR",
});
const wholeEuro = new Intl.NumberFormat("nl-NL", {
  style: "currency",
  currency: "EUR",
  minimumFractionDigits: 0,
});

/** What a runner computed, and how long the computation took once loaded. */
type Outcome = { amount: number; ms: number };
type Runner = (income: number) => Promise<Outcome>;

/*
 * Time the computation only, not the load and not the wait. The three runners
 * share one event loop and Catala and Python compute synchronously, so a clock
 * started at the click would charge each runner for the others.
 */
function timed(compute: () => number): Outcome {
  const t0 = performance.now();
  const amount = compute();
  return { amount, ms: performance.now() - t0 };
}

/** The engine runs the regelwerk from the corpus; amounts are in eurocent. */
const runEngine: Runner = async (income) => {
  const { engine } = await prepare(BASE);
  return timed(() => {
    const result = engine.execute(
      "wet_op_de_zorgtoeslag",
      "hoogte_zorgtoeslag",
      {
        bsn: "999990019",
        is_verzekerde: true,
        heeft_toeslagpartner: false,
        bsn_toeslagpartner: null,
        toetsingsinkomen: Math.round(income * 100),
        toetsingsinkomen_toeslagpartner: 0,
        standaardpremie: STANDAARDPREMIE * 100,
        vermogen_onder_grens: true,
      },
      DATE,
    );
    const cents = result?.outputs?.hoogte_zorgtoeslag;
    if (typeof cents !== "number")
      throw new Error("the engine returned no amount");
    return cents / 100;
  });
};

let catalaLoaded: Promise<void> | null = null;

function loadCatala(): Promise<void> {
  if (!catalaLoaded) {
    catalaLoaded = new Promise<void>((resolve, reject) => {
      const s = document.createElement("script");
      s.src = `${BASE}comparison/catala/catala_web_interpreter.js`;
      s.onload = () => resolve();
      s.onerror = () => {
        catalaLoaded = null;
        reject(new Error("the Catala interpreter did not load"));
      };
      document.head.append(s);
    });
  }
  return catalaLoaded;
}

/** Catala money literal: $32,000.50 */
function catalaMoney(amount: number): string {
  const [whole, cents] = amount.toFixed(2).split(".");
  return `$${Number(whole).toLocaleString("en-US")}.${cents}`;
}

const runCatala: Runner = async (income) => {
  await loadCatala();
  // The source on the page runs one case at € 32.000; the reader's income
  // replaces that literal and nothing else.
  const INCOME_LITERAL = /toetsingsinkomen: \$[\d,.]+/;
  // Without the literal Catala would run the € 32.000 case under the reader's
  // income; fail instead.
  if (!INCOME_LITERAL.test(catalaSource))
    throw new Error("the Catala source has no income literal to replace");
  const code = catalaSource.replace(
    INCOME_LITERAL,
    `toetsingsinkomen: ${catalaMoney(income)}`,
  );
  // js_of_ocaml exports the interpreter's methods on the global object.
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const interpret = (globalThis as any).interpret as (o: object) => {
    success: boolean;
    output: string;
  };
  return timed(() => {
    const r = interpret({
      files: { "main.catala_en": code },
      scope: "Case",
      language: "en",
    });
    if (!r.success) throw new Error(r.output || "Catala reported an error");
    const m = r.output.match(/hoogte_zorgtoeslag = \$([\d,]+\.\d{2})/);
    if (!m) throw new Error("no amount in the Catala output");
    return Number(m[1].replace(/,/g, ""));
  });
};

// The Pyodide module is imported at run time from this site's own copy, so
// there is no type to import; the only members used are loadPackage,
// globals, runPython(Async) and FS.writeFile, each as Pyodide documents them.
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

function loadOpenFisca() {
  if (!pyodideReady) {
    pyodideReady = (async () => {
      const dir = `${BASE}comparison/pyodide/`;
      const { loadPyodide } = await import(
        /* @vite-ignore */ `${dir}pyodide.mjs`
      );
      const py = await loadPyodide({ indexURL: dir });
      await py.loadPackage([
        "micropip",
        "numpy",
        "pyyaml",
        "python-dateutil",
        "typing-extensions",
      ]);
      const wheels = pyodideFiles.files
        .map((f) => f.file)
        .filter(
          (f) =>
            !/pyemscripten|^micropip|^numpy|^pyyaml|^python_dateutil|^six|^typing_extensions/.test(
              f,
            ),
        )
        .map((f) => new URL(`${dir}${f}`, location.href).href);
      py.globals.set("WHEELS", wheels);
      await py.runPythonAsync(`${STUBS}
import micropip
await micropip.install(list(WHEELS.to_py()), deps=False)
`);
      py.FS.writeFile(
        "/home/pyodide/zorgtoeslag_openfisca.py",
        openfiscaSource,
      );
      await py.runPythonAsync(
        'import sys; sys.path.insert(0, "/home/pyodide"); import zorgtoeslag_openfisca',
      );
      return py;
    })().catch((err) => {
      pyodideReady = null;
      throw err;
    });
  }
  return pyodideReady;
}

const runOpenFisca: Runner = async (income) => {
  const py = await loadOpenFisca();
  py.globals.set("INKOMEN", income);
  return timed(() =>
    Number(py.runPython("zorgtoeslag_openfisca.run(float(INKOMEN))")),
  );
};

const RUNNERS: Record<string, Runner> = {
  engine: runEngine,
  catala: runCatala,
  openfisca: runOpenFisca,
};

/*
 * Incomes are whole euros. The three disagree by a cent on some amounts with
 * cents, because each rounds differently: Catala rounds every product of money
 * and a rate to the cent, OpenFisca computes in float32, and the regelwerk
 * rounds once, at the end. That is a real difference between the languages,
 * but it is not what this table is for.
 */
const MAX_INCOME = 1_000_000;

class LanguageComparison extends HTMLElement {
  connectedCallback() {
    const button = this.querySelector<HTMLElement>("[data-run]");
    const field = this.querySelector<HTMLElement & { value?: number | null }>(
      "nldd-number-field[data-income]",
    );
    if (!button || !field) return;
    const cell = (key: string) =>
      this.querySelector<HTMLElement>(`[data-result="${key}"]`);
    const show = (key: string, text: string) =>
      cell(key)?.setAttribute("text", text);
    button.hidden = false;
    button.addEventListener("click", () => {
      const raw = field.value;
      const income = Math.round(Number(raw));
      if (
        raw == null ||
        !Number.isFinite(income) ||
        income < 0 ||
        income > MAX_INCOME
      ) {
        for (const key of Object.keys(RUNNERS))
          show(
            key,
            `enter an income from € 0 to ${wholeEuro.format(MAX_INCOME)}`,
          );
        return;
      }
      button.setAttribute("loading", "");
      const runs = Object.entries(RUNNERS).map(([key, run]) => {
        show(key, "running…");
        return run(income).then(
          ({ amount, ms }) =>
            show(
              key,
              `${euro.format(amount)} at ${wholeEuro.format(income)} (${Math.max(1, Math.round(ms))} ms)`,
            ),
          (err: unknown) =>
            show(
              key,
              `failed: ${err instanceof Error ? err.message : String(err)}`,
            ),
        );
      });
      void Promise.all(runs).then(() => button.removeAttribute("loading"));
    });
  }
}

customElements.define("rr-language-comparison", LanguageComparison);
