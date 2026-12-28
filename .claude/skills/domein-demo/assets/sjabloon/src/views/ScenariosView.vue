<script setup>
import { computed, reactive, ref } from 'vue';
import { parseFeature } from '@regelrecht/frontend-shared/gherkin';
import { useWetten } from '../engine/useWetten.js';
import { toonStap, uitgevoerd, uitlegPerScenario, verschilInTaal, voerScenarioUit } from '../lib/scenarios.js';
import { KORT, mens } from '../lib/wet.js';
import TraceBoom from '../components/TraceBoom.vue';

// Tabblad Scenario's: de tests van deze casus, zoals in de RegelRecht-demo.
// Elk scenario draait op verzoek in de browser tegen dezelfde engine en
// dezelfde regelwerken als de testsuite, en laat stap voor stap zien wat
// slaagt, met de trace erbij.
const { features, scenarioMotor, wetten } = useWetten();

// De bestanden: de keten (wet) en de beleidsregel. Elk draait op de engine
// die past (zie scenarioMotor in useWetten.js).
const keuze = ref(0);
const bestand = computed(() => features.value[keuze.value] ?? null);
const NAAM = { corpus: 'uit de RegelRecht-repo', demo: 'van deze demo: om te controleren' };
function kiesBestand(i) {
  keuze.value = Number(i);
  for (const k of Object.keys(runs)) delete runs[k];
  for (const k of Object.keys(open)) delete open[k];
}
const feature = computed(() => (bestand.value ? parseFeature(bestand.value.tekst) : null));
const uitleg = computed(() => (bestand.value ? uitlegPerScenario(bestand.value.tekst) : []));
// Waarom een scenario mislukte: de verwachting tegenover de uitkomst, uit de
// foutmelding van de runner, en de uitleg die bij het scenario staat.
const waaromMislukt = computed(() => {
  const i = traceVan.value;
  const run = i === null ? null : runs[i];
  if (run?.status !== 'fout') return null;
  const fout = run.stappen.find((s) => s.status === 'fout')?.fout ?? null;
  return { verschil: verschilInTaal(fout), fout, uitleg: uitleg.value[i] ?? [] };
});
const toonBestand = ref(false);
const runs = reactive({});
const open = reactive({});
const allesBezig = ref(false);
const traceVan = ref(null);

// Waar de verwachte uitkomst van een scenario vandaan komt (de tag @bron-…).
// Bij 'wettekst' is de uitkomst onze lezing van het artikel; bij de andere
// komt zij uit een bron buiten ons.
const BRON = {
  '@bron-wettekst': { tekst: 'wettekst', kleur: 'neutral', uitleg: 'De uitkomst is onze lezing van het artikel.' },
  '@bron-toelichting': { tekst: 'toelichting', kleur: 'accent', uitleg: 'De uitkomst volgt uit de memorie of nota van toelichting.' },
  '@bron-beleidsregel': { tekst: 'beleidsregel', kleur: 'warning', uitleg: 'De uitkomst volgt uit een beleidsregel.' },
  '@bron-rechtspraak': { tekst: 'rechtspraak', kleur: 'success', uitleg: 'De uitkomst komt uit een uitspraak van het CBb.' },
  '@bron-use-case': { tekst: 'use case', kleur: 'success', uitleg: 'De uitkomst komt uit een bedrijfsregel in de use case van de organisatie.' },
  '@bron-praktijk': { tekst: 'praktijk', kleur: 'success', uitleg: 'Een echt geval uit de uitvoering.' },
  '@bron-controle': { tekst: 'te controleren', kleur: 'critical', uitleg: 'Een redelijke verwachting die het model niet haalt. De trace laat zien waar het verschil zit; de organisatie moet zeggen wat klopt.' },
  '@bron-aanname': { tekst: 'aanname', kleur: 'critical', uitleg: 'De uitkomst berust op een aanname van ons, die nog getoetst moet worden.' },
};
const bronnen = (sc) => (sc.tags ?? []).filter((t) => BRON[t]).map((t) => ({ tag: t, ...BRON[t] }));
const perBron = computed(() => {
  const t = {};
  for (const sc of feature.value?.scenarios ?? []) for (const b of bronnen(sc)) t[b.tag] = (t[b.tag] ?? 0) + 1;
  return Object.entries(t).map(([tag, n]) => ({ ...BRON[tag], tag, n }));
});

// Welk artikel een uitkomst oplevert: voor de chips "toetst Hrw 11".
const producent = computed(() => {
  const m = {};
  for (const w of wetten.value) for (const a of w.doc.articles ?? []) for (const o of a.machine_readable?.execution?.output ?? []) m[`${w.id}#${o.name}`] = { wet: w.id, nr: String(a.number) };
  return m;
});
function toetst(sc) {
  const gezien = new Map();
  for (const u of uitgevoerd(sc.steps)) {
    const p = producent.value[`${u.wet}#${u.output}`];
    if (p) gezien.set(`${p.wet}#${p.nr}`, p);
  }
  return [...gezien.values()];
}

const stappenVan = (sc) => [...(feature.value?.background ?? []), ...sc.steps];

async function draai(i) {
  const sc = feature.value.scenarios[i];
  runs[i] = reactive({ status: 'bezig', stappen: [], traces: [] });
  await voerScenarioUit(stappenVan(sc), scenarioMotor(), runs[i]);
  if (runs[i].status === 'fout') open[i] = true;
}
async function draaiEnToon(i) {
  await draai(i);
  traceVan.value = i;
}
async function draaiAlles() {
  allesBezig.value = true;
  try {
    for (let i = 0; i < feature.value.scenarios.length; i++) await draai(i); // eslint-disable-line no-await-in-loop
  } finally {
    allesBezig.value = false;
  }
}
const telling = computed(() => {
  const r = Object.values(runs);
  return { goed: r.filter((x) => x.status === 'goed').length, fout: r.filter((x) => x.status === 'fout').length, totaal: feature.value?.scenarios.length ?? 0 };
});

/** Resultaat per eigen stap (zonder achtergrond). */
function resultaat(i, j) {
  const bg = feature.value?.background?.length ?? 0;
  return runs[i]?.stappen?.[bg + j] ?? null;
}
const ICOON = { goed: 'check-mark-circle', fout: 'dismiss-circle', bezig: 'clock' };
const KLEUR = { goed: 'success', fout: 'critical', bezig: 'secondary-content' };

// Een tabel van gegevens of oordelen: naam en waarde, leesbaar.
const rijen = (tabel) => (tabel ?? []).map(([naam, waarde]) => ({ naam: mens(naam), waarde: waarde === 'true' ? 'ja' : waarde === 'false' ? 'nee' : waarde }));
const traceRun = computed(() => (traceVan.value === null ? null : runs[traceVan.value]));
</script>

<template>
  <nldd-page>
    <nldd-simple-section width="1200px">
      <nldd-title size="2" slot="header">
        <span slot="overline">Achtergrond · De tests</span>
        <h1>Scenario's</h1>
        <span slot="supporting-text">
          De tests van deze casus, in gewone taal: gegeven deze gegevens en deze oordelen, dan is de uitkomst zo. Ze draaien hier in de browser tegen dezelfde engine en dezelfde regelwerken als de testsuite bij elke wijziging.
        </span>
      </nldd-title>

      <div class="bestanden">
        <nldd-button
          v-for="(f, i) in features"
          :key="f.pad"
          size="sm"
          :appearance="keuze === i ? 'accent-filled' : 'neutral-tinted'"
          :text="f.pad.split('/').pop()"
          :supporting-text="NAAM[f.motor] ?? ''"
          @click="kiesBestand(i)"
        ></nldd-button>
      </div>
      <div v-if="feature" class="balk">
        <nldd-segmented-control width="fit-content" :value="toonBestand ? 'bestand' : 'stappen'" accessible-label="Weergave" @change="toonBestand = $event.detail?.value === 'bestand'">
          <nldd-segmented-control-item value="stappen" text="Scenario's"></nldd-segmented-control-item>
          <nldd-segmented-control-item value="bestand" text="Bestand"></nldd-segmented-control-item>
        </nldd-segmented-control>
        <nldd-tag v-if="telling.goed + telling.fout > 0" :color="telling.fout ? 'critical' : 'success'" :text="telling.fout ? `${telling.goed} geslaagd, ${telling.fout} mislukt` : `${telling.goed} van ${telling.totaal} geslaagd`"></nldd-tag>
        <span class="vul"></span>
        <nldd-button appearance="primary" start-icon="media-play" text="Alles uitvoeren" :loading="allesBezig || undefined" @click="draaiAlles"></nldd-button>
      </div>

      <nldd-code-viewer v-if="feature && toonBestand" language="gherkin" wrap>{{ bestand.tekst }}</nldd-code-viewer>

      <div v-else-if="feature" class="kaarten">
        <nldd-box background="base">
          <div class="vak">
            <div class="overline">Functionaliteit · {{ bestand.pad.split('/').pop() }}</div>
            <h2>{{ feature.feature }}</h2>
            <p v-if="feature.description" class="muted beschrijving">{{ feature.description }}</p>
            <p v-if="perBron.length" class="herkomst">
              <span class="muted klein">Waar de verwachte uitkomsten vandaan komen:</span>
              <span v-for="b in perBron" :key="b.tag" class="herkomstdeel" :title="b.uitleg"><nldd-tag size="sm" :color="b.kleur" :text="b.tekst"></nldd-tag> {{ b.n }}</span>
            </p>
            <div v-if="feature.background?.length" class="achtergrond">
              <strong class="accent">Achtergrond:</strong>
              <ol class="stappen">
                <li v-for="(s, j) in feature.background" :key="j">
                  <span class="kw">{{ toonStap(s).sleutelwoord }}</span>
                  <span>{{ toonStap(s).tekst }}</span>
                </li>
              </ol>
            </div>
          </div>
        </nldd-box>

        <nldd-box v-for="(sc, i) in feature.scenarios" :key="i" background="base" class="kaart">
          <div class="vak">
            <div class="kop">
              <button type="button" class="open" :aria-expanded="!!open[i]" @click="open[i] = !open[i]">
                <span class="pijl">{{ open[i] ? '▾' : '▸' }}</span>
                <nldd-icon :icon="ICOON[runs[i]?.status] ?? 'circle-dashed'" :color="KLEUR[runs[i]?.status] ?? 'secondary-content'" size="24"></nldd-icon>
                <span class="titel">{{ sc.name }}</span>
              </button>
              <nldd-tag v-if="runs[i]?.status === 'goed'" color="success" text="Geslaagd"></nldd-tag>
              <nldd-tag v-if="runs[i]?.status === 'fout'" color="critical" text="Mislukt"></nldd-tag>
              <nldd-button size="xs" appearance="secondary" start-icon="media-play" text="Uitvoeren" :loading="runs[i]?.status === 'bezig' || undefined" @click="draaiEnToon(i)"></nldd-button>
              <nldd-button v-if="runs[i]?.traces?.length" size="xs" appearance="neutral-tinted" start-icon="list" text="Trace" @click="traceVan = i"></nldd-button>
            </div>
            <div class="toetst">
              <span class="muted klein">Herkomst</span>
              <nldd-tag v-for="b in bronnen(sc)" :key="b.tag" size="sm" :color="b.kleur" :text="b.tekst" :title="b.uitleg"></nldd-tag>
              <span v-if="!bronnen(sc).length" class="muted klein">niet vastgelegd</span>
              <span class="muted klein">Toetst</span>
              <router-link v-for="a in toetst(sc)" :key="a.wet + a.nr" :to="`/regelwerken/${a.wet}/${a.nr}`" class="chip accent">{{ KORT[a.wet] }} {{ a.nr }}</router-link>
            </div>

            <ol v-if="open[i]" class="stappen">
              <li v-for="(s, j) in sc.steps" :key="j" :class="{ dan: toonStap(s).verwachting }">
                <span class="markering">
                  <span v-if="resultaat(i, j)?.status === 'goed'" class="ok">✓</span>
                  <span v-else-if="resultaat(i, j)?.status === 'fout'" class="nee">✗</span>
                </span>
                <span class="kw">{{ toonStap(s).sleutelwoord }}</span>
                <div class="regel">
                  <span>{{ toonStap(s).tekst }}</span>
                  <table v-if="s.dataTable" class="tabel">
                    <tr v-for="r in rijen(s.dataTable)" :key="r.naam"><td>{{ r.naam }}</td><td><strong>{{ r.waarde }}</strong></td></tr>
                  </table>
                  <div v-if="resultaat(i, j)?.fout" class="foutmelding">
                    <template v-if="verschilInTaal(resultaat(i, j).fout)">Verwacht {{ verschilInTaal(resultaat(i, j).fout).verwacht }}, de engine gaf {{ verschilInTaal(resultaat(i, j).fout).kreeg }}. Open de trace voor de uitleg.</template>
                    <template v-else>{{ resultaat(i, j).fout }}</template>
                  </div>
                </div>
              </li>
            </ol>
          </div>
        </nldd-box>
      </div>
    </nldd-simple-section>

    <Teleport to="body">
      <nldd-sheet placement="right" width="1100px" accessible-label="Trace van het scenario" :open="traceRun ? true : undefined" @close="traceVan = null">
        <nldd-page v-if="traceRun">
          <nldd-container slot="header" padding="12">
            <nldd-top-title-bar text="Trace" :supporting-text="feature?.scenarios[traceVan]?.name" dismiss-text="Sluiten" @dismiss="traceVan = null"></nldd-top-title-bar>
          </nldd-container>
          <div class="sheet">
            <nldd-box v-if="waaromMislukt" background="base" class="waarom">
              <div class="vak">
                <h3>Waarom dit scenario mislukt</h3>
                <p v-if="waaromMislukt.verschil" class="verschil">
                  Verwacht: <strong>{{ waaromMislukt.verschil.uitkomst }}</strong> is <span class="chip ok">{{ waaromMislukt.verschil.verwacht }}</span><span>, de engine gaf</span> <span class="chip nee">{{ waaromMislukt.verschil.kreeg }}</span>
                </p>
                <p v-else class="muted">{{ waaromMislukt.fout }}</p>
                <dl v-if="waaromMislukt.uitleg.length" class="uitleg">
                  <template v-for="(a, n) in waaromMislukt.uitleg" :key="n">
                    <dt v-if="a.kop">{{ a.kop }}</dt>
                    <dd>{{ a.tekst }}</dd>
                  </template>
                </dl>
                <p v-else class="muted klein">Bij dit scenario staat geen uitleg. Volg in de trace hieronder de uitkomst naar beneden tot de regel waar het verschil ontstaat.</p>
              </div>
            </nldd-box>
            <p v-if="traceRun.traces.length > 1" class="muted">Dit scenario vraagt de engine {{ traceRun.traces.length }} keer om een uitkomst (elke "When … is evaluated" in het scenario). Elke vraag is een eigen uitvoering met een eigen trace.</p>
            <div v-for="(t, k) in traceRun.traces" :key="k" class="tracevak">
              <h3><span v-if="traceRun.traces.length > 1" class="muted">Uitvoering {{ k + 1 }}: </span>{{ (t.gevraagd ?? []).map(mens).join(', ') }} <span class="chip accent">{{ KORT[t.wet] ?? t.wet }}</span></h3>
              <nldd-banner v-if="t.fout" variant="critical" text="De uitvoering mislukte" :supporting-text="t.fout"></nldd-banner>
              <p>
                <span v-for="(w, n) in t.outputs" :key="n" class="chip" :class="w === true ? 'ok' : w === false ? 'nee' : ''">{{ mens(n) }}: {{ w === true ? 'ja' : w === false ? 'nee' : w }}</span>
              </p>
              <ul v-if="t.trace" class="boom"><TraceBoom :knoop="t.trace" /></ul>
            </div>
          </div>
        </nldd-page>
      </nldd-sheet>
    </Teleport>
  </nldd-page>
</template>

<style scoped>
.bestanden { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 16px; }
.balk { display: flex; gap: 12px; align-items: center; margin: 16px 0; flex-wrap: wrap; }
.vul { flex: 1; }
.kaarten { display: flex; flex-direction: column; gap: 12px; }
.vak { padding: 14px 16px; }
.vak h2 { margin: 2px 0 6px; font-size: 1.2em; }
.overline { font-size: 0.75em; text-transform: uppercase; letter-spacing: 0.05em; color: var(--primitives-color-neutral-600, gray); }
.beschrijving { white-space: pre-line; margin: 0 0 8px; }
.accent { color: var(--primitives-color-accent-700, #154273); }
.kop { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; }
.open { all: unset; cursor: pointer; display: flex; align-items: center; gap: 10px; flex: 1; min-width: 300px; }
.pijl { width: 12px; color: var(--primitives-color-neutral-500, gray); }
.titel { font-weight: 600; }
.toetst { display: flex; align-items: center; gap: 6px; margin: 6px 0 0 46px; flex-wrap: wrap; }
.toetst .chip { text-decoration: none; color: inherit; margin: 0; }
.stappen { list-style: none; padding: 0; margin: 12px 0 0 22px; display: flex; flex-direction: column; gap: 6px; }
.stappen li { display: grid; grid-template-columns: 18px 70px 1fr; gap: 6px; align-items: baseline; }
.achtergrond .stappen li { grid-template-columns: 70px 1fr; }
.stappen li.dan .kw { color: var(--primitives-color-accent-700, #154273); }
.kw { font-weight: 600; }
.markering .ok { color: #0b7a2a; font-weight: 700; }
.markering .nee { color: #b42318; font-weight: 700; }
.tabel { margin: 6px 0 2px; border-collapse: collapse; font-size: 0.88em; }
.tabel td { padding: 2px 14px 2px 0; border-bottom: 1px solid var(--primitives-color-neutral-200, #e5e5e5); }
.waarom { margin-bottom: 16px; border-left: 4px solid var(--semantics-feedback-critical-border-color, #b42318); }
.waarom h3 { margin: 0 0 8px; }
.verschil { margin: 0 0 10px; }
.uitleg { margin: 0; display: grid; gap: 4px; }
.uitleg dt { font-weight: 600; margin-top: 6px; }
.uitleg dd { margin: 0; line-height: 1.5; }
.foutmelding { color: #b42318; font-size: 0.85em; margin-top: 4px; }
.klein { font-size: 0.85em; }
.sheet { padding: 16px; display: flex; flex-direction: column; gap: 20px; }
.tracevak h3 { margin: 0 0 6px; }
.boom { list-style: none; padding-left: 0; margin: 0; font-size: 0.85em; }
.herkomst { display: flex; flex-wrap: wrap; gap: 6px 14px; align-items: center; margin: 8px 0; }
.herkomstdeel { display: inline-flex; gap: 6px; align-items: center; font-size: 0.9em; }
</style>
