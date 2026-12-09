// The RegelRecht engine as WebAssembly, loaded once. The same loading pattern as the other
// pocs: Vite allows no import from /public, so the JS glue goes through a blob URL, and the
// .wasm comes from public/wasm/pkg (scripts/copy-wasm.js copies it there from `just wasm-build`).
let wasmModule = null;

async function text(url) {
  const res = await fetch(url);
  if (!res.ok) throw new Error(`Ophalen mislukt (${res.status}): ${url}`);
  return res.text();
}

/** Load the WASM module in the browser. Resolves to the module with WasmEngine on it. */
export async function loadEngineModule(base = import.meta.env.BASE_URL) {
  if (wasmModule) return wasmModule;
  const blob = new Blob([await text(`${base}wasm/pkg/regelrecht_engine.js`)], { type: 'application/javascript' });
  const url = URL.createObjectURL(blob);
  const wasm = await import(/* @vite-ignore */ url);
  URL.revokeObjectURL(url);
  await wasm.default({ module_or_path: `${base}wasm/pkg/regelrecht_engine_bg.wasm` });
  wasmModule = wasm;
  return wasm;
}

/** Use an already initialised module (tests initialise it from disk). */
export function useEngineModule(wasm) {
  wasmModule = wasm;
}

/** A fresh engine; each round gets its own, so rounds cannot leak laws into each other. */
export function createEngine() {
  if (!wasmModule) throw new Error('De engine is nog niet geladen.');
  return new wasmModule.WasmEngine();
}
