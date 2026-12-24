#!/usr/bin/env node
/**
 * Van één regeling naar een draaiende demo-omgeving.
 *
 *   node maak-omgeving.mjs zoek <naam | $id | BWBR…>
 *       Zoekt de regeling in de corpora (deze werkmap en elke andere worktree) en toont
 *       per vondst het corpus, de versies, hoeveel artikelen uitvoerbaar zijn en
 *       hoeveel scenario's er zijn.
 *
 *   node maak-omgeving.mjs maak <$id> --doel map [--corpus pad] [--beleid map] [--org "Naam"] [--org-kort "Kort"]
 *       Verzamelt de regeling en alles waar ze van afhangt en zet het project neer:
 *
 *         <doel>/app       de omgeving (het sjabloon), met de regelwerken en de engine
 *         <doel>/bronnen   wat er is opgehaald: wetteksten, beleid, formulieren
 *         <doel>/beleid    uitvoeringsbeleid dat uitvoerbaar is gemaakt (YAML), buiten de repo
 *         <doel>/dossier   het stelsel, de vergelijking van wet en beleid, de bevindingen
 *
 *       en maakt een eerste versie van de aanvraag, de keten, de dia's
 *       en de begrippen. Regelwerken in <doel>/beleid (of --beleid) gaan mee als beleid.
 *
 *   node maak-omgeving.mjs ververs <doel>
 *       Na een wijziging in het corpus of in <doel>/beleid: bepaalt het stelsel opnieuw,
 *       kopieert de regelwerken en maakt de inventaris opnieuw. De teksten blijven staan.
 *
 *   node maak-omgeving.mjs vorm "<titel>" --doel map [--org "Naam"] [--tab "Aanvragen"]
 *       Zonder regeling: alleen de vorm en de presentatie, met voorbeeldgegevens. De app
 *       komt rechtstreeks in <doel>.
 *
 * Omgevingsvariabelen: RR_REPO (standaard de repo waar deze skill in staat), RR_CASUSSEN
 * (map voor de projecten; zonder --doel komt een project daarin, onder zijn eigen naam),
 * RR_WASM (map met regelrecht_engine_bg.wasm; standaard frontend/public/wasm/pkg bij het
 * gekozen corpus, anders in de repo).
 */
import { cpSync, existsSync, readdirSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { basename, dirname, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { execFileSync, execSync } from 'node:child_process';

const SKILL = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const REPO = resolve(process.env.RR_REPO ?? resolve(SKILL, '../../..'));
const args = process.argv.slice(2);
const opt = (naam, standaard = null) => { const i = args.indexOf(`--${naam}`); return i >= 0 ? args[i + 1] : standaard; };
const fail = (m) => { console.error(`maak-omgeving: ${m}`); process.exit(1); };
// Een project komt waar --doel het zegt, of onder zijn eigen naam in RR_CASUSSEN.
function projectMap(naam) {
  const map = opt('doel') ?? (process.env.RR_CASUSSEN ? resolve(process.env.RR_CASUSSEN, naam) : null);
  if (!map) fail('geef --doel <map>, of zet RR_CASUSSEN op de map waar je projecten staan');
  return resolve(map);
}
const gevuld = (map) => existsSync(map) && readdirSync(map).some((f) => !f.startsWith('.'));

// ------------------------------------------------------------ vorm
if (args[0] === 'vorm') {
  const titel = args[1];
  if (!titel || titel.startsWith('--')) fail('geef een titel: vorm "<titel>" --doel <map>');
  const slug = titel.normalize('NFD').toLowerCase().replace(/\p{M}/gu, '').replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');
  const map = projectMap(slug);
  if (gevuld(map)) fail(`${map} bestaat al en is niet leeg`);
  // Wat voor beide startpunten gelijk is, staat alleen in het volledige sjabloon.
  const gedeeld = ['index.html', 'vite.config.js', 'src/main.js', 'src/basePad.js', 'src/assets/base.css', 'src/lib/presentatieStand.js', 'src/views/PresentatieView.vue'];
  for (const f of gedeeld) cpSync(resolve(SKILL, 'assets/sjabloon', f), resolve(map, f), { recursive: true });
  cpSync(resolve(SKILL, 'assets/sjabloon-vorm'), map, { recursive: true });
  const vul = { '%%SLUG%%': slug, '%%TITEL%%': titel, '%%UITVOEREN%%': opt('tab', 'Uitvoeren'), ...(opt('org') ? { '%%ORGANISATIE%%': opt('org') } : {}) };
  // In JSON en JavaScript staat de waarde in een tekst tussen aanhalingstekens.
  const veilig = (f, v) => {
    if (f.endsWith('.json')) return JSON.stringify(v).slice(1, -1);
    if (f.endsWith('.js')) return v.replace(/[\\']/g, (c) => '\\' + c);
    return v.replace(/&/g, '&amp;').replace(/</g, '&lt;');
  };
  for (const f of ['index.html', 'package.json', 'src/lib/presentatieStand.js', 'src/router.js', 'src/data/dias.js', 'src/views/UitvoerenView.vue']) {
    let tekst = readFileSync(resolve(map, f), 'utf8');
    for (const [van, naar] of Object.entries(vul)) tekst = tekst.replaceAll(van, () => veilig(f, naar));
    writeFileSync(resolve(map, f), tekst);
  }
  writeFileSync(resolve(map, '.gitignore'), 'node_modules/\ndist/\n.DS_Store\n');
  console.log(`klaargezet: ${map}\nstart met: cd ${map} && npm install && npm run dev\nVervang daarna elke %%...%% in src/.`);
  process.exit(0);
}

// ------------------------------------------------------------ corpora
// De repo zelf voorop, dan elke andere worktree die git kent, waar die ook staat.
function werkmappen() {
  let andere = [];
  try {
    const lijst = execFileSync('git', ['-C', REPO, 'worktree', 'list', '--porcelain'], { encoding: 'utf8' });
    andere = [...lijst.matchAll(/^worktree (.+)$/gm)].map((m) => resolve(m[1])).filter((p) => p !== REPO);
  } catch { /* geen git-repo: dan alleen de map zelf */ }
  return [REPO, ...andere];
}
function corpora() {
  return werkmappen()
    .map((map, i) => ({ naam: i ? `worktree ${basename(map)}` : 'deze werkmap', pad: resolve(map, 'corpus/regulation/nl') }))
    .filter((c) => existsSync(c.pad));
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
// Een lichte lezing van een regelwerk, zonder YAML-parser: genoeg om te zoeken en te verzamelen.
function lees(file) {
  const t = readFileSync(file, 'utf8');
  const veld = (k) => (new RegExp(`^${k.replace('$', '\\$')}:[ \\t]*['"]?([^'"\\n]+)`, 'm').exec(t) ?? [])[1]?.trim() ?? null;
  const waardeVan = (out) => (new RegExp(`- output: ${out}\\s*\\n\\s*value:\\s*['"]?([^'"\\n]+)`).exec(t) ?? [])[1]?.trim() ?? null;
  const los = (v) => (v?.startsWith('#') ? waardeVan(v.slice(1)) : v);
  return {
    file, tekst: t,
    id: veld('$id'), naam: los(veld('name')), bevoegd: los(veld('competent_authority') ?? /^competent_authority:[ \t]*\n[ \t]+name:[ \t]*['"]?([^'"\n]+)/m.exec(t)?.[1]?.trim()), bwb: veld('bwb_id'),
    laag: veld('regulatory_layer'), geldt: veld('valid_from'),
    artikelen: (t.match(/^  - number:/gm) ?? []).length,
    uitvoerbaar: (t.match(/^    machine_readable:/gm) ?? []).length,
    refs: [...t.matchAll(/^\s+(?:regulation|law):\s*['"]?([a-z0-9_]+)['"]?\s*$/gm)].map((m) => m[1]),
    implementeert: [...t.matchAll(/implements:\s*\n((?:\s+-\s+law:[^\n]*\n(?:\s+(?!-)[^\n]*\n)*)+)/g)].flatMap((m) => [...m[1].matchAll(/law:\s*['"]?([a-z0-9_]+)/g)].map((x) => x[1])),
    beschikking: /legal_character:\s*BESCHIKKING|type: BESCHIKKING/.test(t),
  };
}
function index(corpus) {
  const per = new Map();
  for (const f of walk(corpus, '.yaml')) {
    const w = lees(f);
    if (!w.id) continue;
    const dir = relative(corpus, dirname(f));
    const oud = per.get(w.id);
    if (!oud || String(w.geldt) > String(oud.geldt)) per.set(w.id, { ...w, dir, root: corpus, versies: [...(oud?.versies ?? []), w.geldt] });
    else oud.versies.push(w.geldt);
  }
  return per;
}
const features = (corpus, dir) => walk(resolve(corpus, dir), '.feature');
const scenarioTelling = (files) => files.reduce((n, f) => n + (readFileSync(f, 'utf8').match(/^\s*Scenario/gm) ?? []).length, 0);

// ------------------------------------------------------------ zoek
if (args[0] === 'zoek') {
  const q = (args[1] ?? '').toLowerCase();
  if (!q) fail('geef een naam, $id of BWB-id');
  let n = 0;
  for (const c of corpora()) {
    for (const w of index(c.pad).values()) {
      const hit = w.id === q || w.bwb?.toLowerCase() === q || w.id.includes(q.replaceAll(' ', '_')) || w.naam?.toLowerCase().includes(q);
      if (!hit) continue;
      n++;
      console.log(`${w.id}  [${c.naam}]\n  ${w.naam ?? '(geen naam)'} · ${w.laag} · versies ${w.versies.sort().join(', ')}\n  ${w.uitvoerbaar} van ${w.artikelen} artikelen uitvoerbaar · ${scenarioTelling(features(c.pad, w.dir))} scenario's · ${c.pad}/${w.dir}\n`);
    }
  }
  if (!n) console.log('Niet gevonden in een corpus. Haal de regeling eerst op en maak haar uitvoerbaar (repo-skills law-download en law-interpret).');
  process.exit(0);
}

// ------------------------------------------------------------ maak
if (!['maak', 'ververs'].includes(args[0])) fail('gebruik: zoek <regeling> | maak <$id> --doel map [--corpus pad] [--beleid map] | ververs <doel> | vorm <titel> --doel map');
const VERVERS = args[0] === 'ververs';
let oudeConfig = null;
if (VERVERS) {
  const cp = resolve(args[1] ?? '.', 'app/regeling.config.json');
  if (!existsSync(cp)) fail(`geen omgeving in ${resolve(args[1] ?? '.')} (app/regeling.config.json ontbreekt)`);
  oudeConfig = JSON.parse(readFileSync(cp, 'utf8'));
}
const id = VERVERS ? oudeConfig.regeling : args[1];
if (!id) fail('geef het $id van de regeling');
const project = VERVERS ? resolve(args[1] ?? '.') : projectMap(id);
const doel = resolve(project, 'app');
const corpusKeuze = opt('corpus') ?? (VERVERS ? oudeConfig.corpus : null);
const kandidaten = corpora().filter((c) => (corpusKeuze ? [resolve(corpusKeuze), resolve(corpusKeuze, 'nl'), resolve(corpusKeuze, 'corpus/regulation/nl')].includes(c.pad) : true)).map((c) => ({ c, idx: index(c.pad) })).filter((x) => x.idx.has(id));
if (!kandidaten.length) fail(`${id} staat in geen corpus; zoek eerst met "zoek"`);
// Voorkeur: het corpus waar de regeling het meest uitvoerbaar is.
kandidaten.sort((a, b) => b.idx.get(id).uitvoerbaar - a.idx.get(id).uitvoerbaar);
const { c: corpus, idx } = kandidaten[0];
const hoofd = idx.get(id);
console.log(`regeling: ${hoofd.naam ?? id} uit ${corpus.naam} (${hoofd.uitvoerbaar}/${hoofd.artikelen} uitvoerbaar)`);

// Alles waar de regeling van afhangt: bindingen, implements, de regelwerken die haar
// scenario's laden, beleid dat haar open termen invult, en de Awb bij een beschikking.
// Uitvoeringsbeleid dat buiten de repo uitvoerbaar is gemaakt: <project>/beleid en --beleid.
const beleidMappen = [resolve(project, 'beleid'), opt('beleid') ? resolve(opt('beleid')) : null, ...(oudeConfig?.beleidMappen ?? [])].filter((m, i, a) => m && existsSync(m) && a.indexOf(m) === i);
const eigenBeleid = new Set();
for (const m of beleidMappen) for (const [k, w] of index(m)) { idx.set(k, w); eigenBeleid.add(k); }

const set = new Set([id]);
const rij = [id];
const waarom = { [id]: 'de regeling zelf' };
const voeg = (x, reden) => { if (idx.has(x) && !set.has(x)) { set.add(x); rij.push(x); waarom[x] = reden; console.log(`  + ${x} (${reden})`); } };
while (rij.length) {
  const w = idx.get(rij.shift());
  const naam = (idx.get(w.id).naam ?? w.id).replace(/^./, (c) => c.toUpperCase());
  for (const r of w.refs) voeg(r, `${naam} leest hieruit`);
  for (const f of features(w.root, w.dir)) for (const m of readFileSync(f, 'utf8').matchAll(/law "([^"]+)" is loaded/g)) voeg(m[1], `nodig voor de scenario's in ${basename(f)}`);
  if (w.beschikking) voeg('algemene_wet_bestuursrecht', 'geldt voor elk besluit, zonder dat de regeling haar noemt');
}
// Wie een open term van het stelsel invult, hoort erbij; herhaal tot er niets meer bijkomt.
for (let bij = true; bij;) {
  bij = false;
  for (const w of idx.values()) if (!set.has(w.id) && w.implementeert.some((x) => set.has(x))) { voeg(w.id, `vult een open term in van ${w.implementeert.find((x) => set.has(x)).replaceAll('_', ' ')}`); bij = true; }
}
// Wat het stelsel noemt maar niet in een corpus staat: dat moet nog worden opgehaald.
const mist = [...new Set([...set].flatMap((x) => idx.get(x).refs).filter((r) => !idx.has(r)))];
if (mist.length) console.log(`  ! niet in een corpus: ${mist.join(', ')} (ophalen met de repo-skill law-download, of bewust buiten het stelsel laten)`);

const KORT = { algemene_wet_bestuursrecht: 'Awb', algemene_wet_inkomensafhankelijke_regelingen: 'Awir', algemene_wet_inzake_rijksbelastingen: 'AWR', wet_inkomstenbelasting_2001: 'Wet IB 2001', wet_basisregistratie_personen: 'Wet BRP', zorgverzekeringswet: 'Zvw', wet_op_de_zorgtoeslag: 'Wzt', participatiewet: 'Pw', wet_open_overheid: 'Woo', wet_langdurige_zorg: 'Wlz', wet_minimumloon_en_minimumvakantiebijslag: 'Wml' };
const naamVan = (w) => w.naam ?? w.id.replaceAll('_', ' ').replace(/^./, (c) => c.toUpperCase());
const lidwoord = (n) => (/besluit/i.test(n) ? 'het' : /(wet|regeling|verordening|beleidsregel)/i.test(n) ? 'de' : 'het');
const kortVan = (w) => KORT[w.id] ?? (naamVan(w).length <= 22 ? naamVan(w) : naamVan(w).split(/\s+/).filter((x) => /^[A-Z0-9]/.test(x) || x.length > 3).map((x) => x[0].toUpperCase()).join(''));
const oudeWet = (x) => oudeConfig?.wetten.find((w) => w.id === x) ?? {};
const wetten = [...set].map((x) => idx.get(x)).map((w) => ({
  id: w.id, pad: w.dir, ...(w.root !== corpus.pad ? { corpus: w.root } : {}),
  // Bij verversen blijven de korte naam en de naam staan zoals ze zijn bijgewerkt.
  kort: oudeWet(w.id).kort ?? kortVan(w), naam: oudeWet(w.id).naam ?? `${lidwoord(naamVan(w))} ${naamVan(w)}`,
  beleid: eigenBeleid.has(w.id) ? 'uitvoeringsbeleid' : /BELEID/.test(w.laag ?? '') ? 'beleidsregel' : null,
  waarom: waarom[w.id] ?? '',
}));

// ------------------------------------------------------------ neerzetten
const run = (cmd) => { console.log(`$ ${cmd}`); execSync(cmd, { cwd: doel, stdio: 'inherit' }); };
// Bij verversen blijft de gekozen engine staan, tenzij RR_WASM of --corpus iets anders zegt.
const wasmKeuze = [
  process.env.RR_WASM, opt('corpus') ? null : oudeConfig?.wasm,
  resolve(corpus.pad, '../../../frontend/public/wasm/pkg'), resolve(REPO, 'frontend/public/wasm/pkg'), oudeConfig?.wasm,
].filter(Boolean).map((p) => resolve(p)).find((p) => existsSync(resolve(p, 'regelrecht_engine_bg.wasm')));
if (!wasmKeuze) fail('geen WASM-engine gevonden; draai "just wasm-build" in de RegelRecht-repo of zet RR_WASM');
if (VERVERS) {
  writeFileSync(resolve(doel, 'regeling.config.json'), `${JSON.stringify({ ...oudeConfig, corpus: corpus.pad, corpusNaam: corpus.naam, wasm: wasmKeuze, beleidMappen, wetten, ontbreekt: mist }, null, 2)}\n`);
  run('node scripts/copy-assets.js');
  run('node scripts/inventaris.mjs');
  console.log(`\nververst: ${doel}\nDe teksten in src/data zijn niet aangeraakt; kijk of de keten, de dia's en de aanvraag nog kloppen met het stelsel, en draai npm run af.`);
  process.exit(0);
}
if (gevuld(doel)) fail(`${doel} bestaat al en is niet leeg; gebruik "ververs ${project}" om het stelsel bij te werken`);
mkdirSync(doel, { recursive: true });
for (const m of ['bronnen', 'beleid', 'dossier']) mkdirSync(resolve(project, m), { recursive: true });
cpSync(resolve(SKILL, 'assets/sjabloon'), doel, { recursive: true });
if (!existsSync(resolve(project, 'dossier/stelsel.md'))) cpSync(resolve(SKILL, 'assets/dossier'), resolve(project, 'dossier'), { recursive: true });
const config = {
  regeling: id, corpus: corpus.pad, corpusNaam: corpus.naam, wasm: wasmKeuze,
  organisatie: opt('org') ?? hoofd.bevoegd ?? null, organisatieKort: opt('org-kort') ?? null,
  beleidMappen, wetten, ontbreekt: mist,
};
writeFileSync(resolve(doel, 'regeling.config.json'), `${JSON.stringify(config, null, 2)}\n`);

// Plekhouders die het script zelf kan invullen.
const slug = id.replaceAll('_', '-');
const titel = naamVan(hoofd);
for (const f of ['package.json', 'index.html', 'src/lib/presentatieStand.js']) {
  const p = resolve(doel, f);
  writeFileSync(p, readFileSync(p, 'utf8').replaceAll('%%SLUG%%', slug).replaceAll('%%TITEL%%', titel));
}

execSync('git init -q', { cwd: project, stdio: 'inherit' });
if (!existsSync(resolve(project, '.gitignore'))) writeFileSync(resolve(project, '.gitignore'), 'node_modules/\ndist/\n.DS_Store\n');
run('npm install --silent');
run('node scripts/copy-assets.js');
run('node scripts/inventaris.mjs --concept');
console.log(`\nklaargezet: ${project}\nstart met: cd ${doel} && PORT=3310 npm run dev\nDe app opent op de controle. Nog niet af: de teksten zijn machinaal (npm run af zegt wat er open staat).`);
