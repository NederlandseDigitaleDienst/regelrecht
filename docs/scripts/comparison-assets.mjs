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
import { createRequire } from 'node:module';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const docs = dirname(dirname(fileURLToPath(import.meta.url)));
const list = JSON.parse(readFileSync(join(docs, 'src', 'comparison', 'pyodide-files.json'), 'utf8'));

/*
 * The demo runs the same comparison on its slides and calls this script with
 * `--out <its public/comparison>`. It then gets the Catala interpreter too,
 * which the docs site serves straight from its own public directory. With
 * `--optional` a failure is a warning: a dev server should start without a
 * network, and only the Run button on those slides then has nothing to load.
 */
const args = process.argv.slice(2);
const outArg = args.includes('--out') ? args[args.indexOf('--out') + 1] : null;
const optional = args.includes('--optional');
const base = outArg ? resolve(outArg) : join(docs, 'public', 'comparison');
const out = join(base, 'pyodide');
// The package of whoever runs the script: docs has its own node_modules, the demo shares the workspace's.
const pyodidePackage = () => dirname(createRequire(join(process.cwd(), 'package.json')).resolve('pyodide/package.json'));

const CORE = ['pyodide.mjs', 'pyodide.asm.js', 'pyodide.asm.wasm', 'python_stdlib.zip', 'pyodide-lock.json'];

const sha256 = (buf) => createHash('sha256').update(buf).digest('hex');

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

async function main() {
  const pkg = pyodidePackage();
  mkdirSync(out, { recursive: true });

  const installed = JSON.parse(readFileSync(join(pkg, 'package.json'), 'utf8')).version;
  if (installed !== list.pyodide) {
    throw new Error(
      `comparison-assets: pyodide ${installed} is installed, pyodide-files.json lists the wheels of ${list.pyodide}`,
    );
  }
  for (const f of CORE) copyFileSync(join(pkg, f), join(out, f));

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

  if (outArg) {
    const catala = join(base, 'catala');
    mkdirSync(catala, { recursive: true });
    copyFileSync(join(docs, 'public', 'comparison', 'catala', 'catala_web_interpreter.js'), join(catala, 'catala_web_interpreter.js'));
  }
}

try {
  await main();
} catch (err) {
  if (!optional) throw err;
  console.warn(`comparison-assets: skipped, the comparison slides cannot run: ${err?.message ?? err}`);
}
