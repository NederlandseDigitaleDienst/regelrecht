/**
 * De inventaris van de regeling: wat er in de regelwerken en scenario's staat,
 * geteld en geordend, als grondstof voor de presentatie, het aanvraagsysteem
 * en de begrippen.
 *
 *   node scripts/inventaris.mjs            → src/data/inventaris.json
 *   node scripts/inventaris.mjs --concept  → ook een eerste versie van src/data/
 *                                            regeling.js, keten.js, dias.js
 *                                            en begrippen.js
 *
 * Een concept draait meteen en bevat geen plekhouders, maar zijn teksten zijn
 * machinaal: elk onderdeel dat nog geschreven moet worden, draagt
 * `concept: true` (zie de skill domein-demo; `npm run af` telt ze). Een
 * concept overschrijft wat er staat; draai --concept dus alleen bij de start.
 */
import { existsSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import yaml from 'js-yaml';

const appRoot = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const config = JSON.parse(readFileSync(resolve(appRoot, 'regeling.config.json'), 'utf8'));
const indexPad = resolve(appRoot, 'public/laws/index.json');
if (!existsSync(indexPad)) { console.error('inventaris: draai eerst node scripts/copy-assets.js'); process.exit(1); }
const index = JSON.parse(readFileSync(indexPad, 'utf8'));
const CONCEPT = process.argv.includes('--concept');

// Per regelwerk de nieuwste versie (op valid_from).
const perId = new Map();
for (const w of index.wetten) {
  const doc = yaml.load(readFileSync(resolve(appRoot, 'public', w.path), 'utf8'));
  const oud = perId.get(w.id);
  if (!oud || String(doc.valid_from) > String(oud.doc.valid_from)) perId.set(w.id, { ...w, doc });
}
const wetten = [...perId.values()];
const hoofd = perId.get(config.regeling);
if (!hoofd) { console.error(`inventaris: ${config.regeling} niet geladen`); process.exit(1); }

const mens = (n) => String(n ?? '').replaceAll('_', ' ');
const eersteZin = (t) => String(t ?? '').replace(/\s+/g, ' ').trim().replace(/\.\s+[A-Z].*$/, '').replace(/\s*\([^)]*\)\s*$/, '');
const kort = (id) => perId.get(id)?.kort ?? id;

// ------------------------------------------------------------ regelwerken
function artikelen(w) {
  return (w.doc.articles ?? []).map((a) => {
    const mr = a.machine_readable;
    const ex = mr?.execution ?? {};
    return {
      nr: String(a.number),
      uitvoerbaar: !!mr,
      // produces is een object (oud) of een lijst met { type } (nieuw); een beschikking gaat voor.
      produceert: (Array.isArray(ex.produces) ? (ex.produces.find((p) => p.type === 'BESCHIKKING') ?? ex.produces.find((p) => p.type !== 'AANVRAAG'))?.type : ex.produces?.legal_character) ?? null,
      besluitsoort: (Array.isArray(ex.produces) ? ex.produces.find((p) => p.type === 'BESCHIKKING')?.decision_type : ex.produces?.decision_type) ?? null,
      produces: ex.produces ?? null,
      parameters: (ex.parameters ?? []).map((p) => ({ naam: p.name, type: p.type, uitleg: p.description ?? null })),
      invoer: (ex.input ?? []).map((i) => ({
        naam: i.name, type: i.type, uitleg: i.description ?? null, eenheid: i.type_spec?.unit ?? null,
        bron: i.source?.regulation ? { soort: 'regelwerk', wet: i.source.regulation, output: i.source.output } : i.source?.output ? { soort: 'artikel', output: i.source.output } : i.source ? { soort: 'register' } : null,
      })),
      uitvoer: (ex.output ?? []).map((o) => ({ naam: o.name, type: o.type, uitleg: o.description ?? null, eenheid: o.type_spec?.unit ?? null })),
      openTermen: (mr?.open_terms ?? []).map((t) => ({ id: t.id, type: t.type, uitleg: t.description ?? null, wie: t.decided_per_case_by ?? null })),
      implementeert: (mr?.implements ?? []).map((x) => ({ wet: x.law, artikel: String(x.article), term: x.open_term })),
      hooks: (mr?.hooks ?? []).map((h) => ({ op: h.applies_to ?? null })),
      markeringen: (mr?.markings ?? mr?.untranslatables ?? []).map((m) => ({ over: m.about ?? m.construct ?? null, oplossing: m.resolution ?? null })),
      toelichtingen: (mr?.actions ?? ex.actions ?? []).map((x) => x.legal_basis?.explanation).filter(Boolean),
    };
  });
}
const regelwerken = wetten.map((w) => {
  const arts = artikelen(w);
  return {
    id: w.id, kort: w.kort, naam: w.naam, laag: w.doc.regulatory_layer, geldt: w.doc.valid_from, bwb: w.doc.bwb_id ?? null, url: w.doc.url ?? null, beleid: w.beleid,
    artikelen: arts.length, uitvoerbaar: arts.filter((a) => a.uitvoerbaar).length,
    openTermen: arts.reduce((n, a) => n + a.openTermen.length, 0), markeringen: arts.reduce((n, a) => n + a.markeringen.length, 0),
    detail: arts,
  };
});

// Verbanden tussen regelwerken: bindingen (input uit een ander regelwerk), implements, hooks.
const verbanden = [];
for (const r of regelwerken) for (const a of r.detail) {
  for (const i of a.invoer) if (i.bron?.soort === 'regelwerk') verbanden.push({ soort: 'binding', van: `${i.bron.wet}`, naar: `${r.id} ${a.nr}`, wat: i.bron.output });
  for (const x of a.implementeert) verbanden.push({ soort: 'implements', van: `${r.id} ${a.nr}`, naar: `${x.wet} ${x.artikel}`, wat: x.term });
  if (a.hooks.length) verbanden.push({ soort: 'hook', van: `${r.id} ${a.nr}`, naar: a.hooks.map((h) => h.op?.legal_character).filter(Boolean).join(', '), wat: a.uitvoer.map((o) => o.naam).join(', ') });
}

// ------------------------------------------------------------ scenario's
function scenarios(tekst) {
  const uit = [];
  let huidig = null;
  let tags = [];
  for (const regel of tekst.split('\n')) {
    const t = regel.trim();
    if (t.startsWith('@')) { tags = t.split(/\s+/); continue; }
    const m = /^Scenario(?: Outline)?:\s*(.*)$/.exec(t);
    if (m) { huidig = { naam: m[1].trim(), tags, vragen: [], verwacht: {}, registers: [], parameters: [], oordelen: [] }; uit.push(huidig); tags = []; continue; }
    if (!huidig) continue;
    let x;
    if ((x = /I evaluate (?:outputs )?"([^"]+)" of "([^"]+)"/.exec(t))) huidig.vragen.push({ outputs: x[1].split(',').map((s) => s.trim()), wet: x[2] });
    if ((x = /output "([^"]+)" is (true|false)/.exec(t))) huidig.verwacht[x[1]] = x[2] === 'true';
    if ((x = /output "([^"]+)" equals (-?[\d.]+)/.exec(t))) huidig.verwacht[x[1]] = Number(x[2]);
    if ((x = /the following "([^"]+)" data with key "([^"]+)"/.exec(t))) huidig.registers.push({ naam: x[1], sleutel: x[2] });
    if ((x = /parameter "([^"]+)" is/.exec(t))) huidig.parameters.push(x[1]);
    if (t === 'And the following findings:' || t === 'Given the following findings:') huidig._findings = true;
    else if (huidig._findings && t.startsWith('|')) huidig.oordelen.push(t.split('|')[1].trim());
    else if (huidig._findings && !t.startsWith('|')) huidig._findings = false;
  }
  return uit.map(({ _findings, ...s }) => s);
}
const features = index.features.map((f) => ({ pad: f.pad, motor: f.motor, scenarios: scenarios(readFileSync(resolve(appRoot, 'public', f.pad), 'utf8')) }));

// ------------------------------------------------------------ begrippen
// Uit de definitie-artikelen: "wordt verstaan onder: a. term: definitie; b. …".
function begrippenUit(w) {
  const uit = [];
  for (const a of w.doc.articles ?? []) {
    const tekst = String(a.text ?? '').replace(/\s+/g, ' ');
    const i = tekst.search(/verstaan onder:?/i);
    if (i < 0) continue;
    const romp = tekst.slice(i).replace(/^verstaan onder:?\s*/i, '');
    for (const m of romp.matchAll(/(?:^|\s)([a-z]{1,3}|\d{1,2}°)\.\s+([^:;]{2,80}?):\s+(.*?)(?=;\s+(?:[a-z]{1,3}|\d{1,2}°)\.\s|\.\s*\d+\.\s|$)/g)) {
      const term = m[2].trim().replace(/^\[|\]\[\w+\]$/g, '').replace(/^(de|het|een)\s+/i, '');
      if (/^\d/.test(term) || term.length > 60) continue;
      uit.push({ term, wet: w.id, artikel: String(a.number), wettekst: `${term}: ${m[3].trim().replace(/[;.]\s*$/, '')}` });
    }
  }
  return uit;
}
const begrippen = wetten.flatMap(begrippenUit);

const inventaris = { regeling: config.regeling, gemaakt: new Date().toISOString().slice(0, 10), regelwerken, verbanden, features, begrippen };
writeFileSync(resolve(appRoot, 'src/data/inventaris.json'), `${JSON.stringify(inventaris, null, 2)}\n`);
console.log(`inventaris: ${regelwerken.length} regelwerken, ${verbanden.length} verbanden, ${features.reduce((n, f) => n + f.scenarios.length, 0)} scenario's, ${begrippen.length} begrippen`);

if (!CONCEPT) process.exit(0);

// ============================================================ concepten
// Een concept is een eerste versie die draait en leesbaar is, maar die een mens
// nog moet schrijven. Elk onderdeel dat nog niet af is, draagt `concept: true`;
// haal die regel weg als de tekst geschreven is. `npm run af` weigert zolang er
// nog een staat.
const H = regelwerken.find((r) => r.id === config.regeling);
const zonderLidwoord = (n) => String(n ?? '').replace(/^(de|het) /, '');
const NAAM = zonderLidwoord(hoofd.naam ?? config.regeling);
const ORG = config.organisatie ?? 'De uitvoerder';
// Het besluit: het artikel dat een beschikking produceert, anders het eerste uitvoerbare artikel met uitvoer.
const besluitArt = H.detail.find((a) => a.produceert === 'BESCHIKKING') ?? H.detail.find((a) => a.produceert) ?? H.detail.find((a) => a.uitvoerbaar && a.uitvoer.length);
const uitvoer = besluitArt?.uitvoer ?? [];
const jaOutput = uitvoer.find((o) => o.type === 'boolean')?.naam ?? uitvoer[0]?.naam;
const bedragOutput = uitvoer.find((o) => o.type === 'amount' || o.eenheid === 'eurocent')?.naam ?? null;
const rw = (id) => regelwerken.find((r) => r.id === id);
const detail = (id, nr) => rw(id)?.detail.find((a) => a.nr === String(nr));
const mrVan = (id, nr) => perId.get(id)?.doc.articles.find((a) => String(a.number) === String(nr))?.machine_readable ?? null;
const tekstVan = (id, nr) => String(perId.get(id)?.doc.articles.find((a) => String(a.number) === String(nr))?.text ?? '');
// Op een dia: de volle naam als die past, anders de korte (die op de dia over de regelwerken is geïntroduceerd).
const artNaam = (id, nr, max = 40) => { const vol = `${zonderLidwoord(rw(id)?.naam ?? id)}, artikel ${nr}`; return vol.length <= max ? vol : `${kort(id)}, artikel ${nr}`; };
const soortVan = (id) => (rw(id)?.beleid ? 'beleid' : id === 'algemene_wet_bestuursrecht' ? 'algemeen' : /AMVB|REGELING|VERORDENING/.test(rw(id)?.laag ?? '') ? 'besluit' : 'wet');
const dump = (o, max = 9) => { const r = yaml.dump(o, { lineWidth: 60, noRefs: true }).trimEnd().split('\n'); return (r.length > max ? [...r.slice(0, max - 1), '# …'] : r).join('\n'); };
const schoon = (o) => Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined && v !== null));

// Situaties: scenario's van de hoofdregeling die een uitkomst van het besluit vragen, zonder @wip.
const kandidaten = features.flatMap((f) => f.scenarios.map((s) => ({ ...s, pad: f.pad })))
  .filter((s) => !s.tags.includes('@wip') && s.vragen.some((v) => v.wet === config.regeling));
const situaties = kandidaten.slice(0, 6).map((s, n) => ({
  id: `s${n + 1}`, pad: s.pad, scenario: s.naam, titel: s.naam, aanvrager: `Aanvrager ${n + 1}`,
  wat: `Een geval uit de tests van de regeling: ${s.naam.replace(/^./, (c) => c.toLowerCase())}.`, aanrader: n === 0, concept: true,
}));

// Velden: de parameters en registerkolommen van de gekozen scenario's. Waarden lezen we niet
// hier maar in de app (src/lib/aanvraag.js); hier alleen waar ze staan.
const velden = [];
const typeVan = (cel, eenheid) => (eenheid === 'eurocent' ? 'bedrag' : /^(true|false)$/.test(cel ?? '') ? 'jaNee' : /^-?\d+(\.\d+)?$/.test(cel ?? '') ? 'getal' : 'tekst');
const gezien = new Set();
const invoerUitleg = Object.fromEntries(regelwerken.flatMap((r) => r.detail.flatMap((a) => [...a.invoer, ...a.parameters].map((i) => [i.naam, { uitleg: i.uitleg, eenheid: i.eenheid ?? null }]))));
const hoofdletter = (t) => String(t).replace(/^./, (c) => c.toUpperCase());
for (const s of kandidaten.slice(0, 6)) {
  const tekst = readFileSync(resolve(appRoot, 'public', s.pad), 'utf8');
  const blok = tekst.slice(tekst.indexOf(s.naam));
  const eind = blok.slice(1).search(/\n\s*(@|Scenario)/);
  // Wat onder Background staat, geldt voor elk scenario in het bestand.
  const achtergrond = /^[ \t]*Background:[\s\S]*?(?=^[ \t]*(?:@|Scenario))/m.exec(tekst)?.[0] ?? '';
  const stuk = `${achtergrond}\n${eind > 0 ? blok.slice(0, eind + 1) : blok}`;
  // Parameters: losse stappen ('parameter "x" is …') en de tabel onder 'the following parameters:'.
  const paramTabel = /the following parameters:\s*\n((?:\s*\|[^\n]*\|\s*\n?)+)/.exec(stuk)?.[1] ?? '';
  const paramWaarde = Object.fromEntries(paramTabel.split('\n').map((r) => r.split('|').map((x) => x.trim())).filter((c) => c.length > 3).map((c) => [c[1], c[2]]));
  for (const p of [...[...stuk.matchAll(/parameter "([^"]+)" is/g)].map((m) => m[1]), ...Object.keys(paramWaarde)]) {
    if (gezien.has(`p:${p}`)) continue; gezien.add(`p:${p}`);
    const u = invoerUitleg[p];
    velden.push(schoon({ id: p, label: hoofdletter(mens(p)), uitleg: u?.uitleg ?? '', type: typeVan(paramWaarde[p], u?.eenheid), eenheid: u?.eenheid ?? undefined, bron: { parameter: p }, aanvrager: !/^(bsn|.*_id|.*_code)$/.test(p), concept: true }));
  }
  // Registers: de kolommen van elke tabel 'the following "x" data with key "y"', getypt naar de eerste rij.
  for (const m of stuk.matchAll(/the following "([^"]+)" data with key "([^"]+)"(?: for law "[^"]+")?:\s*\n\s*\|([^\n]+)\|\s*\n\s*\|([^\n]+)\|/g)) {
    const [, tabel, sleutel, kop, rij] = m;
    const kolommen = kop.split('|').map((x) => x.trim());
    const cellen = rij.split('|').map((x) => x.trim());
    kolommen.forEach((kolom, n) => {
      if (!kolom || kolom === sleutel || gezien.has(`r:${tabel}.${kolom}`)) return; gezien.add(`r:${tabel}.${kolom}`);
      const u = invoerUitleg[kolom];
      velden.push(schoon({ id: `${tabel}.${kolom}`, label: hoofdletter(mens(kolom)), uitleg: u?.uitleg ?? '', type: typeVan(cellen[n], u?.eenheid), eenheid: u?.eenheid ?? undefined, bron: { register: tabel, kolom }, registerNaam: `het register ${mens(tabel)}`, aanvrager: false, concept: true }));
    });
  }
}

// Oordelen: open termen die een mens per geval invult en die geen ander regelwerk implementeert.
const geimplementeerd = new Set(verbanden.filter((v) => v.soort === 'implements').map((v) => v.wat));
const oordelen = regelwerken.flatMap((r) => r.detail.flatMap((a) => a.openTermen.filter((t) => t.wie && !geimplementeerd.has(t.id)).map((t) => schoon({
  id: t.id, vraag: hoofdletter(t.uitleg ? eersteZin(t.uitleg) : mens(t.id)), uitleg: `De wet laat dit aan ${t.wie}.`, standaard: t.type === 'boolean' ? false : undefined, concept: true,
}))));

// ------------------------------------------------------------ de keten
// De artikelen waar het besluit op rust, in kolommen: wat het besluit leest, staat links ervan.
const levert = {};
for (const r of regelwerken) for (const a of r.detail) for (const o of a.uitvoer) levert[`${r.id}#${o.naam}`] = { wet: r.id, nr: a.nr };
const diepte = new Map();
if (besluitArt) {
  const rij = [[H.id, besluitArt.nr, 0]];
  while (rij.length) {
    const [wet, nr, d] = rij.shift();
    const k = `${wet}#${nr}`;
    if ((diepte.get(k) ?? -1) >= d || d > 8) continue;
    diepte.set(k, d);
    const a = detail(wet, nr);
    for (const i of a?.invoer ?? []) {
      const l = i.bron?.soort === 'regelwerk' ? levert[`${i.bron.wet}#${i.bron.output}`] : i.bron?.soort === 'artikel' ? levert[`${wet}#${i.bron.output}`] : null;
      if (l && `${l.wet}#${l.nr}` !== k) rij.push([l.wet, l.nr, d + 1]);
    }
    // Wie een open term van dit artikel invult, hoort erbij (beleid staat in de graaf in een eigen kolom).
    for (const r of regelwerken) if (!r.beleid) for (const x of r.detail) if (x.implementeert.some((m) => m.wet === wet && m.artikel === nr)) rij.push([r.id, x.nr, d + 1]);
  }
}
const maxD = Math.max(0, ...diepte.values());
const keten = [];
for (let d = maxD; d >= 0; d--) {
  const arts = [...diepte].filter(([, x]) => x === d).map(([k]) => { const [wet, nr] = k.split('#'); return { wet, nr }; });
  if (!arts.length) continue;
  const eerste = detail(arts[0].wet, arts[0].nr);
  const wat = eerste?.uitvoer[0];
  keten.push({
    id: d === 0 ? 'besluit' : `stap${maxD - d + 1}`,
    vraag: d === 0 ? 'Wat is het besluit?' : hoofdletter(arts.length === 1 && wat ? `${mens(wat.naam)}?` : `Wat is er nodig voor de volgende stap?`),
    artikelen: arts,
    uitleg: arts.map((a) => `${artNaam(a.wet, a.nr, 60)} bepaalt: ${(detail(a.wet, a.nr)?.uitvoer ?? []).map((o) => mens(o.naam)).join(', ') || 'niets'}.`).join(' '),
    concept: true,
  });
}

// ------------------------------------------------------------ de techniek: drie verbanden uit deze regeling
// 1. Binding: het artikel van de regeling dat het meest leest, met zijn bronnen.
function bindingDia() {
  const lezers = H.detail.filter((a) => a.invoer.some((i) => i.bron && i.bron.soort !== 'register'));
  const lezer = lezers.find((a) => a.nr === besluitArt?.nr) ?? lezers.sort((a, b) => b.invoer.length - a.invoer.length)[0];
  const basis = { deel: 'De techniek', kop: '1. Binding: lees de uitkomst van een ander artikel', tab: 'aanvragen', concept: true };
  if (!lezer) return { ...basis, regels: ['Een artikel hoeft niet opnieuw te bepalen wat een ander artikel al bepaalt: het leest de uitkomst. In het model heet dat een binding.', `In ${NAAM} komt geen binding voor: elk uitvoerbaar artikel staat op zichzelf.`] };
  const bronnen = [];
  for (const i of lezer.invoer) {
    const l = i.bron?.soort === 'regelwerk' ? levert[`${i.bron.wet}#${i.bron.output}`] : i.bron?.soort === 'artikel' ? levert[`${H.id}#${i.bron.output}`] : null;
    if (l && !bronnen.some((b) => b.wet === l.wet && b.nr === l.nr)) bronnen.push({ ...l, invoer: i, grens: l.wet !== H.id });
  }
  // Twee bronnen: één uit de regeling zelf en één over de grens van het regelwerk, als die er zijn.
  const keuze = [...bronnen.filter((b) => !b.grens).slice(0, 1), ...bronnen.filter((b) => b.grens).slice(0, 1), ...bronnen.slice(1)].filter((b, i, a) => a.indexOf(b) === i).slice(0, 2);
  if (!keuze.length) return { ...basis, regels: ['Een artikel hoeft niet opnieuw te bepalen wat een ander artikel al bepaalt: het leest de uitkomst.', `${artNaam(H.id, lezer.nr, 60)} leest uitkomsten van regelwerken die hier niet geladen zijn.`] };
  const y0 = 10;
  const knopen = keuze.map((b, n) => ({ id: `b${n}`, x: 20, y: y0 + n * 66, w: 330, soort: soortVan(b.wet), kop: artNaam(b.wet, b.nr), sub: eersteZin(detail(b.wet, b.nr)?.uitvoer.find((o) => o.naam === b.invoer.bron.output)?.uitleg ?? '').slice(0, 52) || 'levert de uitkomst', uit: b.invoer.bron.output }));
  knopen.push({ id: 'lezer', x: 640, y: y0 + ((keuze.length - 1) * 66) / 2 + 8, w: 340, soort: soortVan(H.id), kop: artNaam(H.id, lezer.nr), sub: 'leest deze uitkomsten' });
  const eigen = keuze.find((b) => !b.grens) ?? keuze[0];
  const grens = keuze.find((b) => b.grens);
  const blok = (b) => dump({ input: [{ name: b.invoer.naam, source: schoon({ regulation: b.grens ? b.wet : undefined, output: b.invoer.bron.output }) }] });
  return {
    ...basis,
    schema: { h: y0 + keuze.length * 66, knopen, pijlen: keuze.map((b, n) => schoon({ van: `b${n}`, naar: 'lezer', streep: b.grens || undefined, label: b.grens ? 'uit een ander regelwerk' : undefined, dy: b.grens ? 16 : undefined })) },
    code: [
      { titel: `${artNaam(H.id, lezer.nr)} · invoer`, yaml: blok(eigen) },
      grens && grens !== eigen ? { titel: `${artNaam(H.id, lezer.nr)} · invoer uit een ander regelwerk`, yaml: blok(grens) } : { titel: `${artNaam(eigen.wet, eigen.nr)} · uitvoer`, yaml: dump({ output: [{ name: eigen.invoer.bron.output }] }) },
    ],
    regels: [`${artNaam(H.id, lezer.nr, 60)} vraagt niet opnieuw naar ${mens(eigen.invoer.bron.output)}: het leest wat ${artNaam(eigen.wet, eigen.nr, 60)} bepaalt.`],
  };
}
// 2. Implements: een open term en wie hem invult.
function implementsDia() {
  const basis = { deel: 'De techniek', kop: '2. Implements: de wet laat het aan een ander over', tab: 'aanvragen', concept: true };
  const alle = regelwerken.flatMap((r) => r.detail.flatMap((a) => a.implementeert.map((m) => ({ van: { wet: r.id, nr: a.nr }, naar: { wet: m.wet, nr: m.artikel }, term: m.term }))));
  const inSet = alle.filter((x) => detail(x.naar.wet, x.naar.nr));
  const kies = inSet.find((x) => x.naar.wet === H.id) ?? inSet[0];
  if (kies) {
    const doel = (mrVan(kies.naar.wet, kies.naar.nr)?.open_terms ?? []).find((t) => t.id === kies.term) ?? { id: kies.term };
    const imp = (mrVan(kies.van.wet, kies.van.nr)?.implements ?? []).find((m) => m.open_term === kies.term);
    return {
      ...basis,
      schema: { h: 96, koppen: [[20, 'De wet laat open'], [640, 'Wie het invult']], knopen: [
        { id: 'open', x: 20, y: 24, w: 340, soort: soortVan(kies.naar.wet), kop: artNaam(kies.naar.wet, kies.naar.nr), sub: eersteZin(doel.description ?? '').slice(0, 52) || 'laat een term open', uit: `open: ${kies.term}` },
        { id: 'vult', x: 640, y: 24, w: 340, soort: soortVan(kies.van.wet), kop: artNaam(kies.van.wet, kies.van.nr), sub: rw(kies.van.wet)?.beleid ? 'uitvoeringsbeleid' : 'lagere regeling', uit: `vult in: ${kies.term}` },
      ], pijlen: [{ van: 'vult', naar: 'open', label: 'vult in', dy: -7 }] },
      code: [
        { titel: `${artNaam(kies.naar.wet, kies.naar.nr)} · de wet laat open`, yaml: dump({ open_terms: [schoon({ id: doel.id, delegated_to: doel.delegated_to, delegation_type: doel.delegation_type, decided_per_case_by: doel.decided_per_case_by })] }) },
        { titel: `${artNaam(kies.van.wet, kies.van.nr)} · vult in`, yaml: dump({ implements: [schoon({ law: imp?.law, article: imp?.article, open_term: imp?.open_term, gelet_op: imp?.gelet_op })] }) },
      ],
      regels: ['Beide kanten verklaren de koppeling, zoals een regeling dat doet met "gelet op". Is er geen invulling geladen, dan beslist de behandelaar.'],
    };
  }
  const open = regelwerken.flatMap((r) => r.detail.flatMap((a) => a.openTermen.map((t) => ({ wet: r.id, nr: a.nr, t })))).sort((a, b) => (b.wet === H.id) - (a.wet === H.id))[0];
  if (open) {
    const t = (mrVan(open.wet, open.nr)?.open_terms ?? []).find((x) => x.id === open.t.id) ?? {};
    return {
      ...basis, kop: '2. Open term: de wet laat het aan een ander over',
      schema: { h: 96, koppen: [[20, 'De wet laat open'], [640, 'Wie het invult']], knopen: [
        { id: 'open', x: 20, y: 24, w: 340, soort: soortVan(open.wet), kop: artNaam(open.wet, open.nr), sub: eersteZin(open.t.uitleg ?? '').slice(0, 52) || 'laat een term open', uit: `open: ${open.t.id}` },
        { id: 'wie', x: 640, y: 24, w: 340, soort: 'beleid', kop: hoofdletter(open.t.wie ?? t.delegated_to ?? 'nog niemand'), sub: open.t.wie ? 'beslist per geval' : 'nog geen invulling geladen' },
      ], pijlen: [{ van: 'wie', naar: 'open', streep: true, label: 'vult in', dy: -7 }] },
      code: [
        { titel: `${artNaam(open.wet, open.nr)} · de wet laat open`, yaml: dump({ open_terms: [schoon({ id: t.id ?? open.t.id, type: t.type, delegated_to: t.delegated_to, decided_per_case_by: t.decided_per_case_by })] }) },
        { titel: 'Zo zou een invulling eruitzien', yaml: dump({ implements: [{ law: open.wet, article: open.nr, open_term: open.t.id }] }) },
      ],
      regels: ['Een lagere regeling of beleid kan zo\'n term invullen; het model noemt dat implements. In dit stelsel is geen invulling geladen: de behandelaar beslist per geval.'],
    };
  }
  return { ...basis, regels: ['Waar de wet iets openlaat, legt het model dat vast als open term. Een lagere regeling of beleid kan die invullen (implements); anders beslist de behandelaar.', `In ${NAAM} laat de wet in de gemodelleerde artikelen niets open: de engine rekent alles uit.`] };
}
// 3. Hooks: het besluit en wat erop aanhaakt.
function hookDia() {
  const basis = { deel: 'De techniek', kop: '3. Hooks: algemene regels haken zelf aan', tab: 'aanvragen', concept: true };
  const haken = regelwerken.flatMap((r) => r.detail.filter((a) => a.hooks.length).map((a) => ({ wet: r.id, nr: a.nr, a }))).slice(0, 3);
  if (!besluitArt?.produceert || !haken.length) return { ...basis, regels: ['Een algemene wet geldt zonder dat een regeling haar noemt. In het model haakt zo\'n wet zelf aan op elk besluit: dat heet een hook.', besluitArt?.produceert ? 'Het besluit van deze regeling is een beschikking, maar er is geen algemene wet geladen die erop aanhaakt.' : `In het model van ${NAAM} is de uitkomst niet als besluit aangemerkt, dus er haakt niets aan.`] };
  const y = 4;
  const knopen = [{ id: 'besluit', x: 20, y: y + ((haken.length - 1) * 54) / 2, w: 330, soort: soortVan(H.id), kop: artNaam(H.id, besluitArt.nr), sub: 'noemt de algemene wet nergens', uit: `legal_character: ${besluitArt.produceert}` }];
  haken.forEach((h, n) => knopen.push({ id: `h${n}`, x: 640, y: y + n * 54, w: 340, soort: soortVan(h.wet), kop: artNaam(h.wet, h.nr), sub: (h.a.uitvoer.map((o) => mens(o.naam)).join(', ') || 'geldt voor elk besluit').slice(0, 52) }));
  const hk = (mrVan(haken[0].wet, haken[0].nr)?.hooks ?? [])[0];
  return {
    ...basis,
    schema: { h: Math.max(haken.length * 54 + 6, 76), knopen, pijlen: haken.map((h, n) => ({ van: `h${n}`, naar: 'besluit', streep: true })) },
    code: [
      { titel: `${artNaam(H.id, besluitArt.nr)} · dit is een besluit`, yaml: dump({ execution: { produces: besluitArt.produces ?? { legal_character: besluitArt.produceert } } }) },
      { titel: `${artNaam(haken[0].wet, haken[0].nr)} · geldt voor elk besluit`, yaml: dump({ hooks: [hk] }) },
    ],
    regels: [`${NAAM} noemt de ${zonderLidwoord(rw(haken[0].wet)?.naam ?? '')} niet. Toch geldt zij voor elk besluit: het model laat haar zelf aanhaken.`],
  };
}

// ------------------------------------------------------------ de dia's
const totArt = regelwerken.reduce((n, r) => n + r.artikelen, 0);
const totUitv = regelwerken.reduce((n, r) => n + r.uitvoerbaar, 0);
const totScen = features.reduce((n, f) => n + f.scenarios.length, 0);
const totOpen = regelwerken.reduce((n, r) => n + r.openTermen, 0);
const totMark = regelwerken.reduce((n, r) => n + r.markeringen, 0);
const nBind = regelwerken.reduce((n, r) => n + r.detail.reduce((m, a) => m + a.invoer.filter((i) => i.bron && i.bron.soort !== 'register').length, 0), 0);
const anderen = regelwerken.filter((r) => r.id !== config.regeling).sort((a, b) => b.uitvoerbaar - a.uitvoerbaar);
const metKort = (r) => (zonderLidwoord(r.naam) === r.kort ? r.kort : `${zonderLidwoord(r.naam)} (${r.kort})`);
const waarom = (r) => config.wetten.find((w) => w.id === r.id)?.waarom ?? '';
const rest = anderen.slice(4);
const regelwerkRijen = [[metKort(H), `De regeling zelf: ${H.uitvoerbaar} van ${H.artikelen} artikelen uitvoerbaar.`], ...anderen.slice(0, 4).map((r) => [metKort(r), `${hoofdletter(waarom(r) || 'hoort bij het stelsel')}.`]), ...(rest.length ? [[`En ${rest.length} andere`, `${rest.map(metKort).join(', ')}.`]] : [])];
const toelichting = regelwerken.flatMap((r) => r.detail.flatMap((a) => a.toelichtingen.map((t) => ({ r, a, t })))).sort((a, b) => (b.r.id === H.id) - (a.r.id === H.id))[0];
const kernTekst = besluitArt ? tekstVan(H.id, besluitArt.nr).split('\n').filter((l) => l.trim() && !/^\s*\[ref\d+\]:/.test(l)).join(' ').replace(/\[([^\]]+)\]\[ref\d+\]/g, '$1').replace(/\s+/g, ' ') : '';
const wikkel = (t, breed = 58, max = 7) => { const r = []; let regel = ''; for (const w of t.split(' ')) { if ((regel + ' ' + w).trim().length > breed) { r.push(regel.trim()); regel = w; } else regel += ` ${w}`; } if (regel.trim()) r.push(regel.trim()); return (r.length > max ? [...r.slice(0, max - 1), '…'] : r).join('\n'); };
const kernMr = besluitArt ? mrVan(H.id, besluitArt.nr) : null;

const DIAS = [
  { soort: 'titel', kop: NAAM, sub: 'Van wettekst tot aanvraag, met RegelRecht', voet: `${ORG} en RegelRecht · werksessie`, concept: true },
  {
    deel: 'De regeling', kop: `Waar gaat de regeling over?`,
    regels: [`${hoofdletter(hoofd.naam ?? NAAM)} wordt uitgevoerd door ${ORG}. Het besluit staat in artikel ${besluitArt?.nr ?? '?'}.`],
    lijst: [['Wie vraagt aan', 'De burger of organisatie die onder de regeling valt.'], ['Wie beslist', ORG], ['Wat het oplevert', hoofdletter(uitvoer.map((o) => mens(o.naam)).join(', ') || 'een besluit')], ['Waar het staat', `${hoofdletter(hoofd.naam ?? NAAM)}, artikel ${besluitArt?.nr ?? '?'}`]],
    tab: 'regelwerken', concept: true,
  },
  { deel: 'De regeling', kop: `Welke regelwerken erbij horen: ${regelwerken.length}`, regels: ['Een regeling staat niet op zichzelf: zij leest uit andere wetten en valt onder algemene regels.'], lijst: regelwerkRijen, tab: 'regelwerken', concept: true },
  { deel: 'De regeling', kop: 'De vragen die de regeling stelt', regels: ['In de volgorde waarin een behandelaar ze beantwoordt, met de artikelen die het antwoord geven.'], keten: keten.slice(-5).map((s) => ({ vraag: s.vraag, artikelen: s.artikelen.slice(0, 5).map((a) => artNaam(a.wet, a.nr, 30)) })), tab: 'aanvragen', concept: true },
  {
    deel: 'De techniek', kop: 'De wettekst als bron',
    regels: [
      'RegelRecht maakt de wet zelf uitvoerbaar. Er zit geen vertaling naar specificaties of code tussen die uit de pas kan lopen met de wet.',
      'De bron is de geldende tekst bij een vaste versiedatum, ongewijzigd. Elke uitkomst heeft een trace terug naar artikel en lid.',
      'Uitvoerbaar maken vraagt soms een interpretatie. Die leggen we vast bij het lid waarop ze rust: zo is ze expliciet en te toetsen.',
      `Waar de wet ${ORG} laat oordelen, blijft dat een oordeel van een mens.`,
    ],
    ...(toelichting ? { codeNa: true, code: [{ titel: `${artNaam(toelichting.r.id, toelichting.a.nr)} · de interpretatie staat bij het lid`, yaml: dump({ legal_basis: { article: toelichting.a.nr, explanation: toelichting.t } }, 5) }] } : {}),
    tab: 'regelwerken', concept: true,
  },
  bindingDia(), implementsDia(), hookDia(),
  {
    deel: 'De modellering', kop: 'Van bron tot uitvoerbaar regelwerk',
    // Stand van src/data/inventaris.json op de datum bovenaan dit bestand.
    kolommen: '1fr auto 1.4fr',
    opbouw: [
      { kop: 'Waar het vandaan komt', blokken: [
        { titel: 'Wetten en besluiten', regels: ['Officiële tekst uit de wettenbank, vaste versiedatum', `${regelwerken.filter((r) => !r.beleid).length} regelwerken`] },
        { titel: 'Uitvoeringsbeleid', regels: [regelwerken.some((r) => r.beleid) ? `${regelwerken.filter((r) => r.beleid).length} beleidsregelwerk(en) uitvoerbaar gemaakt` : 'Onderzocht; niets uitvoerbaar gemaakt'] },
      ] },
      { kop: 'Stappen naar uitvoerbaar', blokken: [
        { status: 'klaar', titel: '1. Binnenhalen', aantal: totArt, regels: [`Artikelen als tekst, ${regelwerken.length} regelwerken`] },
        { status: totUitv ? 'deels' : 'klaar', titel: '2. Uitvoerbaar maken', aantal: totUitv, regels: [`${H.kort}: ${H.uitvoerbaar} van ${H.artikelen} artikelen`, `${nBind} bindingen, ${totOpen} open termen`] },
        { status: 'klaar', titel: '3. Testen', aantal: totScen, regels: ["Scenario's in gewone taal, in elke build gedraaid"] },
        { status: 'deels', titel: '4. Controleren', regels: ['Verwijzingen, bindingen en open termen nagelopen in het tabblad Controle'] },
      ] },
    ],
    sleutels: [['klaar', 'klaar'], ['deels', 'deels']],
    conclusie: `Uitvoerbaar is wat het besluit nodig heeft. De rest staat als tekst klaar.`,
    tab: 'regelwerken', concept: true,
  },
  {
    deel: 'De modellering', kop: `Van artikel naar model: ${besluitArt ? artNaam(H.id, besluitArt.nr, 60) : NAAM}`,
    code: [
      { titel: 'Wat de wet zegt', yaml: wikkel(kernTekst) },
      { titel: 'Wat het model vastlegt', yaml: dump(schoon({ produces: kernMr?.execution?.produces, output: (kernMr?.execution?.output ?? []).map((o) => schoon({ name: o.name, type: o.type })) }), 7) },
    ],
    lijst: [
      ['Wat het vraagt', hoofdletter([...(besluitArt?.parameters ?? []), ...(besluitArt?.invoer ?? [])].map((x) => mens(x.naam)).slice(0, 6).join(', ') || 'niets') + '.'],
      ['Wat het oplevert', hoofdletter(uitvoer.map((o) => mens(o.naam)).join(', ') || 'niets') + '.'],
      ['Wat open blijft', oordelen.length ? `${hoofdletter(oordelen.map((o) => mens(o.id)).slice(0, 4).join(', '))}.` : 'Niets: de engine rekent alles uit.'],
    ],
    tab: 'regelwerken', concept: true,
  },
  {
    deel: 'De modellering', kop: 'Keuzes die we maakten',
    regels: ['Waar de tekst meer dan één lezing toelaat, staat onze lezing bij het lid waarop ze rust.'],
    lijst: regelwerken.flatMap((r) => r.detail.flatMap((a) => a.toelichtingen.map((t) => [artNaam(r.id, a.nr, 30), eersteZin(t).slice(0, 150)]))).slice(0, 4).concat(totMark ? [[`Nog niet te modelleren · ${totMark}`, 'Constructies die het format nog niet kan uitdrukken, gemarkeerd bij het artikel.']] : []),
    tab: 'regelwerken', concept: true,
  },
  { deel: 'De begrippen', kop: 'De woorden waar het om draait', regels: ['Zo omschrijft de wet ze, letterlijk, met het artikel waar het staat.'], lijst: begrippen.slice(0, 3).map((b) => [`${b.term} · ${artNaam(b.wet, b.artikel, 50)}`, b.wettekst]), tab: 'begrippen', concept: true },
  {
    deel: 'De tests', kop: `Hoe we weten dat het klopt: ${totScen} scenario's`,
    regels: ['Een scenario zegt in gewone taal: gegeven deze gegevens, dan is dit de uitkomst. Ze draaien in de browser tegen dezelfde engine als de testsuite.'],
    lijst: features.slice(0, 5).map((f) => [`${f.pad.split('/').pop().replace('.feature', '').replaceAll('_', ' ')} · ${f.scenarios.length}`, f.motor === 'demo' ? 'Eigen gevallen van deze demo, om te controleren.' : (f.scenarios[0]?.naam ?? '')]),
    tab: 'scenarios', concept: true,
  },
  { deel: 'Nu in de app', kop: 'Laten zien', demo: [
    ['1', 'De regelwerken', 'De wettekst naast het model.', 'regelwerken'],
    ['2', 'De aanvraag', 'Van aanvraag tot besluit, met de artikelen in de graaf erachter.', 'aanvragen'],
    ['3', 'De begrippen', 'De begrippen zoals de wet ze omschrijft.', 'begrippen'],
    ['4', "De scenario's", 'De tests, in de browser.', 'scenarios'],
  ] },
];


// ------------------------------------------------------------ wegschrijven
// Leesbaar JavaScript: sleutels zonder aanhalingstekens, YAML als tekst over meer regels.
const js = (x) => JSON.stringify(x, null, 2)
  .replace(/"([a-zA-Z_][a-zA-Z0-9_]*)":/g, '$1:')
  .replace(/yaml: ("(?:[^"\\]|\\.)*")/g, (_, t) => `yaml: \`${JSON.parse(t).replaceAll('\\', '\\\\').replaceAll('`', '\\`').replaceAll('${', '\\${')}\``);
const kopje = (wat) => `/**\n * ${wat}\n *\n * Eerste versie gemaakt door scripts/inventaris.mjs op ${inventaris.gemaakt}, uit\n * src/data/inventaris.json van die datum. Elk onderdeel met \`concept: true\` is\n * machinaal en moet nog geschreven worden; haal die regel weg als het af is.\n * \`npm run af\` zegt wat er nog open staat. Zie de skill domein-demo.\n */\n`;

writeFileSync(resolve(appRoot, 'src/data/regeling.js'), `${kopje(`De regeling en haar aanvraagsysteem, als gegevens.
 *
 * - besluit: welke uitkomsten de engine uitrekent en hoe het besluit luidt;
 * - velden: wat de aanvrager invult (aanvrager: true) of wat al in een register staat;
 *   bron is { parameter } of { register, kolom }, zoals in de scenario's;
 * - oordelen: open termen die de behandelaar per geval invult (findings);
 * - situaties: scenario's uit de tests, als keuzes voor de aanvrager.`)}export const REGELING = ${js({
  id: config.regeling,
  wet: config.regeling,
  naam: NAAM,
  naamInZin: hoofd.naam ?? config.regeling,
  titel: `Een aanvraag op grond van ${hoofd.naam ?? NAAM}`,
  tab: 'Aanvragen',
  uitleg: 'Een aanvraag van begin tot besluit, met de artikelen in de graaf erachter. Alle gegevens zijn fictief.',
  organisatie: { naam: ORG, kort: config.organisatieKort ?? ORG },
  kenmerk: 'AV',
  begin: { [config.regeling]: besluitArt?.nr ?? '1' },
  concept: true,
  besluit: {
    wet: config.regeling,
    outputs: uitvoer.map((o) => o.naam),
    ja: { output: jaOutput, waarde: true },
    bedrag: bedragOutput,
    labelJa: 'Toekennen',
    labelNee: 'Afwijzen',
    tekstJa: 'Wij kennen uw aanvraag toe.',
    tekstNee: 'Wij wijzen uw aanvraag af.',
    motiveringJa: `U voldoet aan de voorwaarden van artikel ${besluitArt?.nr ?? '?'} van ${hoofd.naam ?? NAAM}.`,
    motiveringNee: `U voldoet niet aan de voorwaarden van artikel ${besluitArt?.nr ?? '?'} van ${hoofd.naam ?? NAAM}.`,
    artikel: besluitArt ? `artikel ${besluitArt.nr} van ${hoofd.naam ?? config.regeling}` : '',
    artikelKort: besluitArt ? `${H.kort} ${besluitArt.nr}` : '',
    beschikking: !!besluitArt?.produceert,
    concept: true,
  },
  velden,
  oordelen,
  situaties,
})};
`);
writeFileSync(resolve(appRoot, 'src/data/dias.js'), `${kopje(`De dia's van de presentatie, als gegevens; PresentatieView.vue tekent ze. De
 * soorten inhoud en hun velden: skill domein-demo, references/dias.md.
 *
 * Vaste volgorde (skill domein-demo, references/verhaal.md): de regeling, de
 * techniek (de wettekst als bron, binding, implements, hooks), de modellering,
 * de begrippen, de tests, de demo.`)}export const DIAS = ${js(DIAS)};
`);
writeFileSync(resolve(appRoot, 'src/data/keten.js'), `${kopje(`De keten van de regeling: de vragen die een behandelaar in volgorde beantwoordt,
 * met per vraag de artikelen die het antwoord geven. De graaf zet elke vraag in
 * een kolom; de dia over de vragen gebruikt hem ook.
 * Voeg kolommen samen tot de vragen die een mens zou stellen, en schrijf de vraag.`)}export const KETEN = ${js(keten)};

export const KETEN_ARTIKELEN = KETEN.flatMap((s) => s.artikelen.map((a) => ({ ...a, stap: s.id })));
`);
writeFileSync(resolve(appRoot, 'src/data/begrippen.js'), `${kopje(`De begrippen zoals de wet ze omschrijft, uit de definitie-artikelen ("wordt verstaan onder").
 * Houd alleen wat de aanvraag raakt en laat de wettekst letterlijk staan, met de
 * vindplaats. Geen eigen omschrijving: de wet is de bron. npm run af controleert dat
 * elke wettekst letterlijk in het artikel staat.`)}export const BEGRIPPEN = ${js(begrippen.map((b) => ({ ...b, inModel: [], concept: true })))};
`);
console.log(`concept: regeling.js (${velden.length} velden, ${oordelen.length} oordelen, ${situaties.length} situaties), keten.js (${keten.length} stappen, ${diepte.size} artikelen), dias.js (${DIAS.length} dia's), begrippen.js (${begrippen.length})`);
