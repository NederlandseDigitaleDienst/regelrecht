// Copy the WASM engine from `just wasm-build` (frontend/public/wasm/pkg) into this app's
// public/wasm/pkg, as the other pocs do. The copy is gitignored (frontend-poc-*/public/wasm/).
import { cpSync, existsSync, mkdirSync } from 'node:fs';
import { resolve } from 'node:path';

const appRoot = resolve(import.meta.dirname, '..');
const src = resolve(appRoot, '..', 'frontend', 'public', 'wasm', 'pkg');
const dest = resolve(appRoot, 'public', 'wasm', 'pkg');
if (!existsSync(resolve(src, 'regelrecht_engine_bg.wasm'))) {
  console.error(`De engine staat niet in ${src}. Draai eerst 'just wasm-build'.`);
  process.exit(1);
}
mkdirSync(dest, { recursive: true });
cpSync(src, dest, { recursive: true });
console.log(`wasm: engine gekopieerd uit ${src}`);
