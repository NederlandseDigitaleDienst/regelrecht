/*
 * Put the Python runtime for /concepts/other-languages in place before the
 * site is built.
 *
 * That page runs the same rule in OpenFisca, a Python framework, in the
 * visitor's browser. Python there is Pyodide, and the site's Content Security
 * Policy allows scripts and fetches from its own origin only (docs/nginx.conf),
 * so everything Pyodide loads has to be served from here: its core, the
 * packages it ships (numpy among them) and the pure-Python wheels of
 * OpenFisca and its dependencies.
 *
 * The core comes from the `pyodide` npm package, pinned in package.json. The
 * wheels are listed in src/comparison/pyodide-files.json with the sha256 of
 * each; a file whose hash does not match fails the build instead of being
 * served. The result lands in public/comparison/pyodide, which is gitignored,
 * and the browser only fetches it when a reader presses Run on that page.
 *
 * A file already present with the right hash is not downloaded again, so a
 * second build on the same checkout is offline.
 */
import { createHash } from 'node:crypto';
import { copyFileSync, existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const docs = dirname(dirname(fileURLToPath(import.meta.url)));
const out = join(docs, 'public', 'comparison', 'pyodide');
const pkg = join(docs, 'node_modules', 'pyodide');
const list = JSON.parse(readFileSync(join(docs, 'src', 'comparison', 'pyodide-files.json'), 'utf8'));

const CORE = ['pyodide.mjs', 'pyodide.asm.js', 'pyodide.asm.wasm', 'python_stdlib.zip', 'pyodide-lock.json'];

const sha256 = (buf) => createHash('sha256').update(buf).digest('hex');

mkdirSync(out, { recursive: true });

const installed = JSON.parse(readFileSync(join(pkg, 'package.json'), 'utf8')).version;
if (installed !== list.pyodide) {
  throw new Error(
    `comparison-assets: pyodide ${installed} is installed, pyodide-files.json lists the wheels of ${list.pyodide}`,
  );
}
for (const f of CORE) copyFileSync(join(pkg, f), join(out, f));

/** One download, retried twice: a CDN that stumbles once should not fail the docs image. */
async function download(url) {
  let last;
  for (let attempt = 1; attempt <= 3; attempt += 1) {
    try {
      const res = await fetch(url, { signal: AbortSignal.timeout(60_000) });
      if (res.ok) return Buffer.from(await res.arrayBuffer());
      last = new Error(`${res.status}`);
      if (res.status < 500 && res.status !== 429) break;
    } catch (err) {
      last = err;
    }
    await new Promise((r) => setTimeout(r, attempt * 2000));
  }
  throw new Error(`comparison-assets: ${url}: ${last?.message ?? last}`);
}

let fetched = 0;
for (const { file, url, sha256: want } of list.files) {
  const target = join(out, file);
  if (existsSync(target) && sha256(readFileSync(target)) === want) continue;
  const buf = await download(url);
  const got = sha256(buf);
  if (got !== want) throw new Error(`comparison-assets: ${file}: sha256 ${got}, expected ${want}`);
  writeFileSync(target, buf);
  fetched += 1;
}

console.log(`comparison-assets: pyodide ${installed}, ${list.files.length} files (${fetched} downloaded)`);
