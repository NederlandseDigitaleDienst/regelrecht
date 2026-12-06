/*
 * The three runtimes the comparison pages run in the visitor's browser, each
 * loaded the first time it is asked for and kept:
 *   - the RegelRecht engine, the same WASM module the other run panels on this
 *     site use;
 *   - Catala's own web interpreter, a js_of_ocaml build of the Catala compiler,
 *     added as a script tag;
 *   - Pyodide with OpenFisca Core, installed from wheels served by this site.
 *
 * The demo's comparison slides import this module too, so it uses relative
 * imports only. Both sites serve the runtimes from their own origin, under
 * the same paths (scripts/comparison-assets.mjs puts them there).
 */
import pyodideFiles from './pyodide-files.json';

const BASE = import.meta.env.BASE_URL ?? '/';

export function message(err: unknown): string {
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

export function loadWasm() {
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

// ------------------------------------------------------------------ Catala

let catalaLoaded: Promise<void> | null = null;

export function loadCatala(): Promise<void> {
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

export function loadPyodide() {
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
