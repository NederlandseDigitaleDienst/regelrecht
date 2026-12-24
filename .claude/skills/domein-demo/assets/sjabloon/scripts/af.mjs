/**
 * Is de omgeving af? Loopt na of alles is ingevuld voordat iemand haar ziet:
 *
 *   node scripts/af.mjs        (of: npm run af)
 *
 * Fouten (de omgeving is niet af, exit 1):
 *  - een onderdeel draagt nog `concept: true`, of er staat een plekhouder (%%) in;
 *  - de presentatie mist een deel van het vaste verhaal, een dia is leeg, of de
 *    technische dia's over binding, implements en hooks ontbreken;
 *  - een afkorting staat op een dia voordat zij is geïntroduceerd ("Voluit (AFK)");
 *  - een begrip heeft geen wettekst of vindplaats, de wettekst staat niet letterlijk in
 *    dat artikel, of er staat een eigen omschrijving bij (de wet is de bron);
 *  - een label is nog de naam uit het model, of een situatie wijst naar een
 *    scenario dat niet bestaat.
 * Waarschuwingen (wel melden, niet blokkeren): de controle is niet afgerond,
 * er staan bevindingen open, er zijn minder dan drie situaties.
 */
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import yaml from 'js-yaml';

const appRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const data = (f) => resolve(appRoot, 'src/data', f);
const laad = async (f) => import(`${pathToFileURL(data(f)).href}?t=${Date.now()}`);
const fouten = [];
const waarschuwingen = [];
const fout = (waar, wat) => fouten.push(`${waar}: ${wat}`);
const let_op = (waar, wat) => waarschuwingen.push(`${waar}: ${wat}`);

// 1. Plekhouders en concepten.
function walk(dir, out = []) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (e.name === 'node_modules' || e.name === 'inventaris.json') continue;
    const p = resolve(dir, e.name);
    if (e.isDirectory()) walk(p, out); else if (/\.(js|vue|json|html)$/.test(e.name)) out.push(p);
  }
  return out;
}
for (const f of [...walk(resolve(appRoot, 'src')), resolve(appRoot, 'index.html'), resolve(appRoot, 'package.json')]) {
  const t = readFileSync(f, 'utf8');
  const n = (t.match(/%%/g) ?? []).length;
  if (n) fout(f.replace(`${appRoot}/`, ''), `${n / 2} plekhouder(s) (%%)`);
}
for (const f of ['regeling.js', 'keten.js', 'dias.js', 'begrippen.js']) {
  if (!existsSync(data(f))) { fout(`src/data/${f}`, 'ontbreekt'); continue; }
  const n = (readFileSync(data(f), 'utf8').match(/^\s*concept: true,?\s*$/gm) ?? []).length;
  if (n) fout(`src/data/${f}`, `${n} onderdeel(en) nog als concept (machinale tekst): schrijf ze en haal "concept: true" weg`);
}
if (fouten.some((f) => f.includes('ontbreekt'))) { console.error(fouten.join('\n')); process.exit(1); }

const { REGELING } = await laad('regeling.js');
const { DIAS } = await laad('dias.js');
const { BEGRIPPEN } = await laad('begrippen.js');
const { KETEN } = await laad('keten.js');
const index = JSON.parse(readFileSync(resolve(appRoot, 'public/laws/index.json'), 'utf8'));

// 2. De presentatie: het vaste verhaal, volledig.
const DELEN = ['De regeling', 'De techniek', 'De modellering', 'De begrippen', 'De tests', 'Nu in de app'];
const INHOUD = ['regels', 'lijst', 'keten', 'ketens', 'schema', 'code', 'opbouw', 'demo'];
if (DIAS[0]?.soort !== 'titel') fout('dias.js', 'de eerste dia is geen titeldia');
const volgorde = DIAS.filter((d) => d.deel).map((d) => d.deel).filter((d, i, a) => d !== a[i - 1]);
if (JSON.stringify(volgorde) !== JSON.stringify(DELEN)) fout('dias.js', `de delen staan niet in de vaste volgorde. Nu: ${volgorde.join(' → ') || 'geen'}. Moet zijn: ${DELEN.join(' → ')}`);
DIAS.forEach((d, i) => {
  const waar = `dias.js, dia ${i + 1} ("${d.kop ?? ''}")`;
  if (!d.kop) fout(waar, 'geen kop');
  if (d.soort === 'titel') { if (!d.sub || !d.voet) fout(waar, 'titeldia zonder ondertitel of voet'); return; }
  const heeft = INHOUD.filter((k) => (Array.isArray(d[k]) ? d[k].length : d[k]));
  if (!heeft.length) fout(waar, 'geen inhoud');
  for (const r of d.regels ?? []) if (String(r).trim().length < 25) fout(waar, `een regel van ${String(r).trim().length} tekens zegt te weinig: "${r}"`);
  for (const [k, v] of d.lijst ?? []) if (!String(k).trim() || String(v ?? '').trim().length < 8) fout(waar, `lijstregel "${k}" heeft geen uitleg`);
  for (const s of Array.isArray(d.keten) ? d.keten : []) if (!s.vraag || !(s.artikelen ?? []).length) fout(waar, 'een vraag in de keten mist tekst of artikelen');
  if (d.code && d.code.some((c) => !c.titel || !String(c.yaml ?? '').trim())) fout(waar, 'een codeblok is leeg');
  if (d.deel !== 'Nu in de app' && !d.tab) let_op(waar, 'geen tabblad om het te laten zien');
});
const techniek = DIAS.filter((d) => d.deel === 'De techniek');
for (const [naam, re] of [['binding', /binding/i], ['implements of open term', /implements|open term/i], ['hooks', /hook/i]]) {
  const d = techniek.find((x) => re.test(x.kop ?? ''));
  if (!d) fout('dias.js', `De techniek mist de dia over ${naam}`);
  else if (!d.schema && !(d.regels ?? []).some((r) => /komt .* niet voor|niets open|haakt niets|geen .* geladen|niet als besluit/i.test(r))) fout(`dias.js ("${d.kop}")`, 'geen schema met een voorbeeld uit deze regeling, en ook geen zin die zegt waarom het hier niet voorkomt');
}
if (DIAS.filter((d) => d.deel === 'De regeling').length < 2) fout('dias.js', 'De regeling heeft minder dan twee dia\'s: de introductie en de vragen');
if (DIAS.filter((d) => d.deel === 'De modellering').length < 2) fout('dias.js', 'De modellering heeft minder dan twee dia\'s');

// 3. Afkortingen: pas na introductie. Alleen leestekst; namen uit het model en YAML tellen niet.
const OVERSLAAN = new Set(['yaml', 'uit', 'tab', 'soort', 'deel', 'kolommen', 'id', 'van', 'naar', 'status', 'familie', 'concept']);
const leestekst = (x, sleutel = '') => (OVERSLAAN.has(sleutel) ? '' : typeof x === 'string' ? ` ${x} ` : Array.isArray(x) ? x.map((y) => leestekst(y)).join(' ') : x && typeof x === 'object' ? Object.entries(x).map(([k, v]) => leestekst(v, k)).join(' ') : '');
const BEKEND = new Set(['YAML', 'RegelRecht', 'DigiD', 'II', 'III', 'IV', 'BV', 'NV']);
const korteNamen = new Set(index.wetten.filter((w) => w.kort && !w.naam?.endsWith(w.kort)).map((w) => w.kort));
const geintroduceerd = new Set();
DIAS.forEach((d, i) => {
  const t = leestekst(d);
  // Wat op deze dia tussen haakjes staat na de volle naam, is vanaf hier geïntroduceerd.
  for (const m of t.matchAll(/\(([^()]{2,24})\)/g)) geintroduceerd.add(m[1].trim());
  const gevonden = new Set();
  for (const k of korteNamen) if (new RegExp(`(?<![\\wÀ-ÿ(])${k.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}(?![\\wÀ-ÿ])`).test(t)) gevonden.add(k);
  for (const m of t.matchAll(/(?<![\wÀ-ÿ])([A-Z]{2,}[a-z]?[A-Z]*|[A-Z][a-z]?[A-Z][A-Za-z]*)(?![\wÀ-ÿ])/g)) gevonden.add(m[1]);
  for (const a of gevonden) if (!geintroduceerd.has(a) && !BEKEND.has(a)) fout(`dias.js, dia ${i + 1} ("${d.kop ?? ''}")`, `afkorting "${a}" is nog niet geïntroduceerd: schrijf haar voluit, of introduceer haar eerder als "Voluit (${a})"`);
});

// 4. De begrippen.
if (!BEGRIPPEN.length) fout('begrippen.js', 'geen begrippen');
// Een begrip is wat de wet zegt, letterlijk en met vindplaats; geen eigen omschrijving.
const kaal = (t) => String(t ?? '').replace(/\[([^\]]*)\]\[[^\]]*\]/g, '$1').replace(/\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/\s+/g, ' ').trim();
const nieuwste = {};
for (const w of index.wetten) if (!nieuwste[w.id] || String(w.valid_from) > String(nieuwste[w.id].valid_from)) nieuwste[w.id] = w;
const artikelTekst = (wet, nr) => {
  const w = nieuwste[wet];
  if (!w) return null;
  const doc = yaml.load(readFileSync(resolve(appRoot, 'public', w.path), 'utf8'));
  return kaal((doc.articles ?? []).find((a) => String(a.number) === String(nr))?.text);
};
for (const b of BEGRIPPEN) {
  const waar = `begrippen.js, "${b.term}"`;
  if ('uitleg' in b) fout(waar, 'er staat een eigen omschrijving bij (uitleg): de begrippen volgen de wet, haal de uitleg weg');
  if (!b.wet || !b.artikel) { fout(waar, 'geen vindplaats (wet en artikel)'); continue; }
  if (!kaal(b.wettekst)) { fout(waar, 'geen wettekst'); continue; }
  const tekst = artikelTekst(b.wet, b.artikel);
  if (tekst == null) fout(waar, `artikel ${b.artikel} van ${b.wet} staat niet in de app`);
  else if (!tekst.includes(kaal(b.wettekst))) fout(waar, `de wettekst staat niet letterlijk in artikel ${b.artikel}: knip hem uit de tekst van het artikel`);
}

// 5. De aanvraag.
const modelnaam = (label, id) => /_/.test(label ?? '') || String(label ?? '').toLowerCase() === String(id ?? '').split('.').pop().replaceAll('_', ' ').toLowerCase();
for (const v of REGELING.velden ?? []) {
  if (modelnaam(v.label, v.id)) fout(`regeling.js, veld "${v.id}"`, `het label "${v.label}" is de naam uit het model: schrijf het in de taal van de aanvrager`);
  if (!v.aanvrager && /^het register /.test(v.registerNaam ?? '')) fout(`regeling.js, veld "${v.id}"`, `"${v.registerNaam}" is de naam van de tabel: noem wie het weet (bijvoorbeeld "de Basisregistratie Personen")`);
}
for (const o of REGELING.oordelen ?? []) if (!/\?$/.test(String(o.vraag ?? '').trim())) fout(`regeling.js, oordeel "${o.id}"`, 'het oordeel is geen vraag');
const featureTekst = Object.fromEntries(index.features.map((f) => [f.pad, readFileSync(resolve(appRoot, 'public', f.pad), 'utf8')]));
for (const s of REGELING.situaties ?? []) {
  if (!featureTekst[s.pad]) fout(`regeling.js, situatie "${s.id}"`, `${s.pad} bestaat niet`);
  else if (!featureTekst[s.pad].includes(`Scenario: ${s.scenario}`)) fout(`regeling.js, situatie "${s.id}"`, `scenario "${s.scenario}" staat niet in ${s.pad}`);
  if (/^Aanvrager \d+$/.test(s.aanvrager ?? '')) fout(`regeling.js, situatie "${s.id}"`, 'geef de aanvrager een fictieve naam');
}
if ((REGELING.situaties ?? []).length < 3) let_op('regeling.js', `${(REGELING.situaties ?? []).length} situatie(s): drie tot zes vertellen het verhaal (een toekenning, een afwijzing, een grensgeval)`);
if (!KETEN.length) fout('keten.js', 'geen keten');

// 6. De controle.
const vPad = [resolve(appRoot, '../dossier/validatie.json'), resolve(appRoot, 'validatie.json')].find(existsSync);
if (!vPad) let_op('controle', 'nog niet begonnen: open de app op /controle en loop de stappen na');
else {
  const v = JSON.parse(readFileSync(vPad, 'utf8'));
  const open = (v?.punten ?? []).filter((p) => ['klopt-niet', 'vraag'].includes(p.oordeel));
  if (!v?.afgerond) let_op('controle', `nog niet afgerond (${(v?.punten ?? []).filter((p) => p.oordeel).length} punten nagelopen)`);
  if (open.length) let_op('controle', `${open.length} bevinding(en) in ${vPad.replace(`${resolve(appRoot, '..')}/`, '')}: verwerk ze`);
}

for (const w of waarschuwingen) console.log(`let op   ${w}`);
for (const f of fouten) console.error(`niet af  ${f}`);
console.log(fouten.length ? `\n${fouten.length} punt(en) niet af.` : `\nAf: ${DIAS.length} dia's, ${BEGRIPPEN.length} begrippen, ${(REGELING.velden ?? []).length} gegevens, ${(REGELING.situaties ?? []).length} situaties.`);
process.exit(fouten.length ? 1 : 0);
