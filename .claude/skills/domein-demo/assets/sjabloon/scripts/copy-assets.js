/**
 * Zet wat de app in de browser ophaalt in public/, op basis van regeling.config.json:
 *
 *  - de regelwerken en hun scenario's uit het corpus     → public/laws/ + index.json
 *  - de eigen scenario's van de demo (scenarios/)         → public/laws/demo/
 *  - de WASM-engine                                       → public/wasm/pkg/
 *
 * Ontbreekt het corpus (iemand zonder de RegelRecht-repo), dan blijft de
 * momentopname in public/ staan, als die compleet is.
 */
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import yaml from 'js-yaml';

const appRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const config = JSON.parse(readFileSync(resolve(appRoot, 'regeling.config.json'), 'utf8'));
const corpus = config.corpus;

function fail(msg) {
  console.error(`copy-assets: ${msg}`);
  process.exit(1);
}
function walk(dir, ext, out = []) {
  if (!existsSync(dir)) return out;
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    const full = resolve(dir, e.name);
    if (e.isDirectory()) walk(full, ext, out);
    else if (e.name.endsWith(ext)) out.push(full);
  }
  return out;
}

if (!existsSync(corpus)) {
  const mist = ['public/laws/index.json', 'public/wasm/pkg/regelrecht_engine_bg.wasm'].filter((f) => !existsSync(resolve(appRoot, f)));
  if (mist.length) fail(`geen corpus in ${corpus} en de momentopname is niet compleet: ${mist.join(', ')}`);
  console.log(`copy-assets: geen corpus in ${corpus}; de momentopname in public/ blijft staan`);
  process.exit(0);
}

// --- regelwerken en hun scenario's ---
const lawsDest = resolve(appRoot, 'public/laws');
rmSync(lawsDest, { recursive: true, force: true });
const ids = new Set(config.wetten.map((w) => w.id));
const index = [];
const features = [];
for (const w of config.wetten) {
  // Een regelwerk van buiten de repo (uitvoeringsbeleid in het project) heeft zijn eigen map.
  const wortel = w.corpus ?? corpus;
  const dir = resolve(wortel, w.pad);
  if (!existsSync(dir)) fail(`${dir} bestaat niet`);
  for (const file of walk(dir, '.yaml')) {
    const rel = relative(wortel, file);
    const text = readFileSync(file, 'utf8');
    const doc = yaml.load(text);
    // Regelwerken kunnen een map delen (losse bestanden in beleid/): neem alleen dit regelwerk.
    if (doc?.$id !== w.id || !Array.isArray(doc.articles)) continue;
    // Oudere versies in het corpus missen soms valid_from. De app kiest dan de verkeerde
    // versie als nieuwste; de datum staat wel in de bestandsnaam. Alleen de index krijgt
    // die datum: de YAML blijft zoals hij is, want de engine leest een versie zonder
    // valid_from als geldig op elke datum, en scenario's van eerdere jaren rekenen daarop.
    const geldt = doc.valid_from ?? /(\d{4}-\d{2}-\d{2})\.yaml$/.exec(file)?.[1] ?? null;
    mkdirSync(dirname(resolve(lawsDest, rel)), { recursive: true });
    writeFileSync(resolve(lawsDest, rel), text);
    index.push({
      id: doc.$id, kort: w.kort, naam: w.naam,
      regulatory_layer: doc.regulatory_layer, valid_from: geldt, bwb_id: doc.bwb_id, url: doc.url,
      beleid: w.beleid ?? null, path: `laws/${rel}`,
    });
  }
  for (const file of walk(dir, '.feature')) {
    // Alleen scenario's die met de geladen regelwerken kunnen draaien.
    const tekst = readFileSync(file, 'utf8');
    const nodig = [...tekst.matchAll(/law "([^"]+)" is loaded/g)].map((m) => m[1]);
    const mist = nodig.filter((n) => !ids.has(n));
    if (mist.length) { console.log(`scenario overgeslagen (mist ${mist.join(', ')}): ${relative(wortel, file)}`); continue; }
    const rel = relative(wortel, file);
    if (features.some((f) => f.pad === `laws/${rel}`)) continue;
    mkdirSync(dirname(resolve(lawsDest, rel)), { recursive: true });
    cpSync(file, resolve(lawsDest, rel));
    features.push({ pad: `laws/${rel}`, motor: 'corpus' });
  }
}
// Eigen scenario's van de demo: gevallen om met de organisatie te controleren.
for (const file of walk(resolve(appRoot, 'scenarios'), '.feature')) {
  const rel = `demo/${relative(resolve(appRoot, 'scenarios'), file)}`;
  mkdirSync(dirname(resolve(lawsDest, rel)), { recursive: true });
  cpSync(file, resolve(lawsDest, rel));
  features.push({ pad: `laws/${rel}`, motor: 'demo' });
}
writeFileSync(resolve(lawsDest, 'index.json'), `${JSON.stringify({ wetten: index, features }, null, 2)}\n`);
console.log(`wetten: ${index.length} bestand(en), ${features.length} scenario-bestand(en) uit ${corpus}`);

// --- wasm ---
const wasmSrc = config.wasm;
if (!existsSync(resolve(wasmSrc, 'regelrecht_engine_bg.wasm'))) fail(`geen WASM in ${wasmSrc}; draai 'just wasm-build' in de RegelRecht-repo`);
const wasmDest = resolve(appRoot, 'public/wasm/pkg');
mkdirSync(wasmDest, { recursive: true });
cpSync(wasmSrc, wasmDest, { recursive: true });
console.log(`wasm: gekopieerd uit ${wasmSrc}`);
