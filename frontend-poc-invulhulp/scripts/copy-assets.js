/**
 * Zet in public/ wat de app in de browser draait:
 *
 *  - public/bron.json: de bron die de cel speelt, als lijst met één bron
 *    (`Bron` in packages/poc-chronolexografie/src/bundel.rs): de bestanden
 *    die het manifest corpus-poc/invulhulp/bron.yaml noemt, de UI-beschrijving
 *    met de invulhulp incluis. Gelezen met dezelfde code als de bronnen van
 *    de chronolexografie-poc (`filesFromManifest` in
 *    packages/poc-chronolexografie/frontend/scripts/bron-dev.js), niet
 *    gekopieerd.
 *  - public/wasm/pkg/: de kern van de chronolexografie-poc als WASM. Staat
 *    hij er al (het poc-image zet hem daar), dan blijft hij; anders komt hij
 *    uit de build van die poc (`just poc-chronolexografie-wasm`).
 *
 * Een manifest dat niet leest of een ontbrekende WASM-build is een harde
 * fout: stil overslaan levert een app op die pas in de browser zegt dat er
 * iets ontbreekt.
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
console.log(`bron: ${Object.keys(bestanden).length} bestand(en) uit ${relative(repoRoot, manifest)}`);

const WASM = 'regelrecht_poc_chronolexografie_bg.wasm';
const hier = resolve(appRoot, 'public', 'wasm', 'pkg');
const daar = resolve(repoRoot, 'packages', 'poc-chronolexografie', 'frontend', 'public', 'wasm', 'pkg');
if (!existsSync(resolve(hier, WASM))) {
  if (!existsSync(resolve(daar, WASM))) {
    console.error(`${relative(repoRoot, resolve(daar, WASM))} ontbreekt: draai eerst 'just poc-chronolexografie-wasm'.`);
    process.exit(1);
  }
  mkdirSync(hier, { recursive: true });
  for (const naam of readdirSync(daar)) copyFileSync(resolve(daar, naam), resolve(hier, naam));
}
console.log(`wasm: ${relative(repoRoot, resolve(hier, WASM))}`);
