/**
 * De regelwerken en de engine, één keer geladen voor de hele app.
 *
 * - `wetten`: per regelwerk het geparste YAML-document, de korte en de volle naam;
 * - `features`: de scenario's (Gherkin) bij de regelwerken en van de demo zelf.
 *
 * De WASM-glue staat in /public en wordt via een blob-URL geïmporteerd
 * (Vite staat imports uit /public niet toe).
 */
import { ref, shallowRef } from 'vue';
import yaml from 'js-yaml';
import { b } from '../basePad.js';
import { KORT } from '../lib/wet.js';
import { leesEenheden, VOLLE_NAAM } from '../lib/afweging.js';

const ready = ref(false);
const fout = ref(null);
const wetten = shallowRef([]);
const features = shallowRef([]);
let engine = null;
let wasmModule = null;
let bezig = null;

function maakEngine() {
  const e = new wasmModule.WasmEngine();
  for (const w of wetten.value) e.loadLaw(w.bron);
  return e;
}

async function tekst(url) {
  const res = await fetch(b(url));
  if (!res.ok) throw new Error(`Ophalen mislukt (${res.status}): ${url}`);
  return res.text();
}

async function laad() {
  if (bezig) return bezig;
  bezig = (async () => {
    try {
      const js = await tekst('/wasm/pkg/regelrecht_engine.js');
      const url = URL.createObjectURL(new Blob([js], { type: 'application/javascript' }));
      const wasm = await import(/* @vite-ignore */ url);
      URL.revokeObjectURL(url);
      await wasm.default(b('/wasm/pkg/regelrecht_engine_bg.wasm'));
      wasmModule = wasm;
      const index = JSON.parse(await tekst('/laws/index.json'));
      const geladen = [];
      for (const w of index.wetten) {
        const bron = await tekst(w.path);
        const doc = yaml.load(bron);
        // Zonder valid_from in de YAML geldt de datum uit de index (uit de bestandsnaam), om de nieuwste versie te kiezen.
        if (!doc.valid_from && w.valid_from) doc.valid_from = w.valid_from;
        geladen.push({ ...w, doc, bron });
        KORT[w.id] = w.kort;
        VOLLE_NAAM[w.id] = w.naam;
      }
      wetten.value = geladen;
      leesEenheden(geladen);
      engine = maakEngine();
      features.value = await Promise.all(index.features.map(async (f) => ({ ...f, tekst: await tekst(f.pad) })));
      ready.value = true;
    } catch (e) {
      fout.value = e instanceof Error ? e : new Error(String(e?.error ?? e));
      throw fout.value;
    }
  })();
  return bezig;
}

/**
 * Eén of meer outputs van een regelwerk, met trace.
 *
 * - `parameters`: wat de aanroep meegeeft (bijvoorbeeld het bsn);
 * - `oordelen`: de findings, de oordelen van de behandelaar op open termen;
 * - `bronnen`: de registers, `[{ naam, sleutel, wet?, rijen }]`, zoals een
 *   scenario ze met "the following … data with key …" zet.
 *
 * Niet elk oordeel wordt in elk geval gevraagd. Een oordeel dat niemand
 * vraagt, is voor de engine een fout die de ids noemt; die laten we weg en we
 * rekenen opnieuw. Wat wegviel staat in `nietGevraagd`.
 *
 * Gooit nooit: een fout komt terug als `{ fout, trace }`.
 */
function voerUit(wetId, outputs, parameters, oordelen = {}, { datum = new Date().toISOString().slice(0, 10), bronnen = [] } = {}) {
  engine.clearDataSources();
  for (const br of bronnen) {
    if (br.wet) engine.registerDataSourceForLaw(br.wet, br.naam, br.sleutel, br.rijen);
    else engine.registerDataSource(br.naam, br.sleutel, br.rijen);
  }
  const f = { ...oordelen };
  const nietGevraagd = [];
  for (let poging = 0; poging < 4; poging++) {
    try {
      // Oordelen gaan alleen mee als de engine findings kent (executeMultipleWithTraceAndFindings).
      const metOordelen = Object.keys(f).length && engine.executeMultipleWithTraceAndFindings;
      const r = metOordelen
        ? engine.executeMultipleWithTraceAndFindings(wetId, outputs, parameters, f, datum)
        : engine.executeMultipleWithTrace(wetId, outputs, parameters, datum);
      return { outputs: r.outputs, trace: r.trace, traceTekst: r.trace_text, nietGevraagd, gebruikt: f };
    } catch (x) {
      const t = String(x?.error ?? x?.message ?? x);
      const ids = /asked by none/.test(t) ? [...t.matchAll(/'(\w+)'/g)].map((m) => m[1]) : [];
      if (!ids.length) return { fout: t, trace: x?.trace ?? null, nietGevraagd, gebruikt: f };
      for (const id of ids) { delete f[id]; nietGevraagd.push(id); }
    }
  }
  return { fout: 'Te veel oordelen die niemand vraagt.', trace: null, nietGevraagd, gebruikt: f };
}

/** Een eigen engine voor de scenario's: die zetten hun eigen registers en markeringsstand. */
let scenarioEngine = null;
function scenarioMotor() {
  scenarioEngine ??= maakEngine();
  return scenarioEngine;
}

export function useWetten() {
  return { ready, fout, wetten, features, laad, voerUit, scenarioMotor, wet: (id) => wetten.value.find((w) => w.id === id) };
}
