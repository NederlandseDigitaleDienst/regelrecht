/**
 * Puts in public/ what the app runs in the browser:
 *
 *  - public/bron.json: the source the cell plays, as a list of one source
 *    (`Bron` in packages/poc-chronolexografie/src/bundel.rs): the files the
 *    manifest corpus-poc/invulhulp/bron.yaml names, the UI spec with the
 *    invulhulp included. Read with the same code as the sources of the
 *    chronolexografie poc (`filesFromManifest` in
 *    packages/poc-chronolexografie/frontend/scripts/bron-dev.js), not a copy.
 *  - public/wasm/pkg/: the kern of the chronolexografie poc as WASM, from the
 *    build of that poc (`just poc-chronolexografie-wasm`, or the wasm-builder
 *    stage of the poc image), copied on every run so a new build is never
 *    left behind. Without that build, a WASM copied earlier stays.
 *
 * A manifest that does not read, or no WASM at all, is a hard error: skipping
 * it quietly gives an app that only says in the browser what is missing.
 */
import { copyFileSync, existsSync, mkdirSync, readdirSync, writeFileSync } from 'fs';
import { dirname, relative, resolve } from 'path';
import { fileURLToPath } from 'url';
import { filesFromManifest } from '../../packages/poc-chronolexografie/frontend/scripts/bron-dev.js';

const appRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const repoRoot = resolve(appRoot, '..');
const manifest = resolve(repoRoot, 'corpus-poc', 'invulhulp', 'bron.yaml');

let bestanden;
try {
  bestanden = filesFromManifest(manifest);
} catch (e) {
  console.error(`${relative(repoRoot, manifest)}: ${e.message}`);
  process.exit(1);
}
mkdirSync(resolve(appRoot, 'public'), { recursive: true });
writeFileSync(resolve(appRoot, 'public', 'bron.json'), JSON.stringify([{ naam: 'invulhulp', versie: 'build', bestanden }]));
console.log(`bron: ${Object.keys(bestanden).length} file(s) from ${relative(repoRoot, manifest)}`);

const WASM = 'regelrecht_poc_chronolexografie_bg.wasm';
const hier = resolve(appRoot, 'public', 'wasm', 'pkg');
const daar = resolve(repoRoot, 'packages', 'poc-chronolexografie', 'frontend', 'public', 'wasm', 'pkg');
if (existsSync(resolve(daar, WASM))) {
  mkdirSync(hier, { recursive: true });
  for (const naam of readdirSync(daar)) copyFileSync(resolve(daar, naam), resolve(hier, naam));
} else if (!existsSync(resolve(hier, WASM))) {
  console.error(`${relative(repoRoot, resolve(daar, WASM))} is missing: run 'just poc-chronolexografie-wasm' first.`);
  process.exit(1);
}
console.log(`wasm: ${relative(repoRoot, resolve(hier, WASM))}`);
