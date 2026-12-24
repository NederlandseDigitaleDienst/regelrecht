<script setup>
import { computed, onMounted, reactive, ref } from 'vue';
import { useRouter } from 'vue-router';
import { parseFeature } from '@regelrecht/frontend-shared/gherkin';
import { useWetten } from '../engine/useWetten.js';
import { REGELING } from '../data/regeling.js';
import { bouwControle, STAPPEN } from '../lib/controle.js';
import { laadValidatie, notitie, oordeel, standVan, validatie } from '../lib/validatie.js';
import { voerScenarioUit } from '../lib/scenarios.js';
import { mens } from '../lib/wet.js';
import ArtikelTekst from '../components/ArtikelTekst.vue';

// Tabblad Controle: de eerste stap bij een nieuwe omgeving. Alles wat de
// regeling met iets anders verbindt, loop je hier na: de bronnen, de
// verwijzingen in de tekst, de bindingen in het model, de open termen, de
// besluiten met wat erop aanhaakt, en de scenario's. De app wijst aan wat zij
// zelf al ziet; of het klopt, zegt een mens. De bevindingen staan in
// dossier/validatie.json.
const router = useRouter();
const { wetten, features, scenarioMotor } = useWetten();
onMounted(laadValidatie);

const alles = computed(() => bouwControle(wetten.value, REGELING.id));
const stapId = ref('bronnen');
const stap = computed(() => STAPPEN.find((s) => s.id === stapId.value));
const bereik = ref('regeling'); // 'regeling': alleen wat van de regeling zelf uitgaat; 'stelsel': alles
const alleenOpen = ref(false);

// Scenario's: per bestand draaien en tellen.
const runs = reactive({});
const bezig = ref(false);
async function draaiScenarios() {
  bezig.value = true;
  try {
    for (const f of features.value) {
      const feature = parseFeature(f.tekst);
      const uitkomst = { goed: 0, fout: 0, mislukt: [] };
      for (const sc of feature.scenarios) {
        const staat = reactive({ status: 'bezig', stappen: [], traces: [] });
        await voerScenarioUit([...(feature.background ?? []), ...sc.steps], scenarioMotor(), staat); // eslint-disable-line no-await-in-loop
        if (staat.status === 'goed') uitkomst.goed++; else { uitkomst.fout++; uitkomst.mislukt.push({ naam: sc.name, fout: staat.stappen.find((s) => s.status === 'fout')?.fout ?? '' }); }
      }
      runs[f.pad] = uitkomst;
    }
  } finally { bezig.value = false; }
}
const scenarioPunten = computed(() => features.value.map((f) => {
  const r = runs[f.pad];
  return {
    id: `scen:${f.pad}`, pad: f.pad, naam: f.pad.split('/').pop(), eigen: f.motor === 'demo', aantal: (f.tekst.match(/^\s*Scenario/gm) ?? []).length, run: r ?? null,
    signaal: r?.fout ? `${r.fout} van ${r.goed + r.fout} mislukt: ${r.mislukt.map((m) => m.naam).join('; ')}` : null,
  };
}));

const vanRegeling = (p) => !p.van || p.van.wet === REGELING.id || p.bron?.wet === REGELING.id || p.doel?.wet === REGELING.id || (p.invullers ?? []).some((x) => x.wet === REGELING.id);
const puntenVan = (id) => (id === 'scenarios' ? scenarioPunten.value : alles.value[id] ?? []);
const inBereik = (id) => puntenVan(id).filter((p) => id === 'bronnen' || id === 'scenarios' || bereik.value === 'stelsel' || vanRegeling(p));
const punten = computed(() => inBereik(stapId.value).filter((p) => !alleenOpen.value || !standVan(p.id)?.oordeel));
const telling = (id) => {
  const ps = inBereik(id);
  return { totaal: ps.length, gedaan: ps.filter((p) => standVan(p.id)?.oordeel).length, nietGoed: ps.filter((p) => ['klopt-niet', 'vraag'].includes(standVan(p.id)?.oordeel)).length, signalen: ps.filter((p) => p.signaal && !standVan(p.id)?.oordeel).length };
};
const totaal = computed(() => STAPPEN.map((s) => telling(s.id)).reduce((a, t) => ({ totaal: a.totaal + t.totaal, gedaan: a.gedaan + t.gedaan, nietGoed: a.nietGoed + t.nietGoed }), { totaal: 0, gedaan: 0, nietGoed: 0 }));

// Wat er in het bestand komt te staan bij een punt: leesbaar zonder de app.
function beschrijving(p) {
  const s = stapId.value;
  if (s === 'bronnen') return `${p.titel}, versie ${p.versie}`;
  if (s === 'verwijzingen') return `${p.van.naam} verwijst naar ${p.doel.naam}: "${p.zin.link}"`;
  if (s === 'bindingen') return `${p.van.naam} leest "${p.invoer}" uit ${p.bron.naam} (uitkomst "${p.bron.uitvoer}")`;
  if (s === 'openTermen') return `${p.van.naam}: open term "${p.term}"${p.invullers.length ? `, ingevuld door ${p.invullers.map((x) => x.naam).join(', ')}` : ''}${p.perGeval ? `, per geval beslist door ${p.perGeval}` : ''}`;
  if (s === 'hooks') return `${p.van.naam} neemt een besluit (${p.soort}); aangehaakt: ${p.haken.map((h) => h.naam).join(', ') || 'niets'}`;
  return `Scenario's in ${p.naam}`;
}
const zet = (p, w) => oordeel(p, stapId.value, w, beschrijving(p));
const noteer = (p, e) => notitie(p, stapId.value, e.detail?.value ?? e.target?.value ?? '', beschrijving(p));
const is = (p, w) => standVan(p.id)?.oordeel === w;
const allesKlopt = () => { for (const p of punten.value) if (!standVan(p.id)?.oordeel && !p.signaal) zet(p, 'klopt'); };

const volgende = computed(() => STAPPEN[STAPPEN.findIndex((s) => s.id === stapId.value) + 1] ?? null);
function rondAf() { validatie.afgerond = new Date().toISOString(); router.push('/presentatie'); }
const heropen = () => { validatie.afgerond = null; };
const naarArtikel = (wet, nr) => router.push(`/regelwerken/${wet}/${nr}`);
const datum = (iso) => new Date(iso).toLocaleDateString('nl-NL', { day: 'numeric', month: 'long', year: 'numeric' });
</script>

<template>
  <nldd-page>
    <nldd-simple-section width="1280px">
      <nldd-title size="2" slot="header">
        <span slot="overline">Eerste stap · {{ REGELING.naam }}</span>
        <h1>Controle: klopt wat we hebben klaargezet?</h1>
        <span slot="supporting-text">Loop na wat de regeling met andere artikelen en regelwerken verbindt, voordat u de presentatie en de aanvraag gebruikt. De app wijst aan wat zij zelf ziet; of het klopt, zegt u.</span>
      </nldd-title>

      <nldd-banner v-if="validatie.afgerond" variant="success" icon="check-mark-circle" :text="`Controle afgerond op ${datum(validatie.afgerond)}`" :supporting-text="totaal.nietGoed ? `${totaal.nietGoed} punten kloppen niet of zijn een vraag: die staan in het dossier.` : 'Alle punten kloppen.'">
        <nldd-button slot="actions" size="sm" appearance="neutral-tinted" text="Heropenen" @click="heropen"></nldd-button>
      </nldd-banner>

      <div class="balk">
        <nldd-segmented-control size="sm" width="fit-content" :value="bereik" accessible-label="Bereik" @change="bereik = $event.detail?.value ?? bereik">
          <nldd-segmented-control-item value="regeling" text="Alleen de regeling"></nldd-segmented-control-item>
          <nldd-segmented-control-item value="stelsel" text="Het hele stelsel"></nldd-segmented-control-item>
        </nldd-segmented-control>
        <nldd-switch-field label="Alleen wat nog open staat" :checked="alleenOpen || undefined" @change="alleenOpen = $event.detail.checked"></nldd-switch-field>
        <span class="muted klein voortgang">{{ totaal.gedaan }} van {{ totaal.totaal }} punten nagelopen<template v-if="totaal.nietGoed"> · {{ totaal.nietGoed }} kloppen niet of zijn een vraag</template></span>
        <span class="muted klein">{{ validatie.opBestand ? 'Bewaard in dossier/validatie.json' : 'Bewaard in deze browser' }}</span>
      </div>

      <div class="twee">
        <nav class="stappen" aria-label="Stappen van de controle">
          <button v-for="(s, i) in STAPPEN" :key="s.id" type="button" :class="['stap', { actief: s.id === stapId, klaar: telling(s.id).totaal && telling(s.id).gedaan === telling(s.id).totaal }]" @click="stapId = s.id">
            <span class="nr">{{ i + 1 }}</span>
            <span class="staptekst">
              <strong>{{ s.titel }}</strong>
              <span class="muted klein">{{ telling(s.id).gedaan }} van {{ telling(s.id).totaal }}<template v-if="telling(s.id).signalen"> · {{ telling(s.id).signalen }} om naar te kijken</template><template v-if="telling(s.id).nietGoed"> · {{ telling(s.id).nietGoed }} niet goed</template></span>
            </span>
          </button>
          <nldd-button class="afronden" appearance="primary" :text="validatie.afgerond ? 'Naar de presentatie' : 'Controle afronden'" @click="rondAf"></nldd-button>
          <p v-if="!validatie.afgerond && totaal.gedaan < totaal.totaal" class="muted klein">Nog {{ totaal.totaal - totaal.gedaan }} punten open. Afronden kan; wat open staat, blijft open in het dossier.</p>
        </nav>

        <div class="inhoud">
          <div class="stapkop">
            <div>
              <h2>{{ stap.vraag }}</h2>
              <p class="muted">{{ stap.uitleg }}</p>
            </div>
            <div class="knoppen">
              <nldd-button v-if="stapId === 'scenarios'" size="sm" appearance="primary" :text="bezig ? 'Bezig…' : 'Draai alle scenario\'s'" :disabled="bezig || undefined" @click="draaiScenarios"></nldd-button>
              <nldd-button v-else-if="punten.some((p) => !standVan(p.id)?.oordeel && !p.signaal)" size="sm" appearance="neutral-tinted" text="Alles zonder signaal klopt" @click="allesKlopt"></nldd-button>
            </div>
          </div>

          <p v-if="!punten.length" class="muted leeg">{{ inBereik(stapId).length ? 'Alles in deze stap is nagelopen.' : 'Niets in deze stap. Bij "Het hele stelsel" staan ook de punten van de andere regelwerken.' }}</p>

          <nldd-box v-for="p in punten" :key="p.id" background="base" :class="['punt', { signaal: p.signaal, goed: is(p, 'klopt'), fout: is(p, 'klopt-niet'), vraag: is(p, 'vraag') }]">
            <div class="vak">
              <!-- 1. Bronnen -->
              <template v-if="stapId === 'bronnen'">
                <div class="kop"><strong>{{ p.titel }}</strong><span class="chip">{{ p.laag }}</span></div>
                <dl class="feiten">
                  <div><dt>Versie</dt><dd>geldt vanaf {{ p.versie }}</dd></div>
                  <div><dt>In de app</dt><dd>{{ p.artikelen }} artikelen, waarvan {{ p.uitvoerbaar }} uitvoerbaar</dd></div>
                  <div v-if="p.bwb"><dt>Wettenbank</dt><dd>{{ p.bwb }}</dd></div>
                </dl>
                <div class="knoppen">
                  <a v-if="p.url" :href="p.url" target="_blank" rel="noopener">Open de bron</a>
                  <router-link :to="`/regelwerken/${p.wet}`">Open in Regelwerken</router-link>
                </div>
              </template>

              <!-- 2. Verwijzingen in de tekst -->
              <template v-else-if="stapId === 'verwijzingen'">
                <div class="naast">
                  <div>
                    <button type="button" class="art" @click="naarArtikel(p.van.wet, p.van.nr)">{{ p.van.naam }}</button>
                    <p class="zin">{{ p.zin.voor }}<mark>{{ p.zin.link }}</mark>{{ p.zin.na }}</p>
                  </div>
                  <div>
                    <button v-if="p.doel.wet && p.doel.nr" type="button" class="art" @click="naarArtikel(p.doel.wet, p.doel.nr)">{{ p.doel.naam }}</button>
                    <a v-else-if="p.url" :href="p.url" target="_blank" rel="noopener" class="art buiten">{{ p.doel.naam }}</a>
                    <span v-else class="art buiten">{{ p.doel.naam }}</span>
                    <div v-if="p.doel.tekst" class="doeltekst"><ArtikelTekst :tekst="p.doel.tekst" /></div>
                    <p v-else class="muted klein">De tekst van het doel staat niet in de app.<template v-if="p.url"> <a :href="p.url" target="_blank" rel="noopener">Open op wetten.overheid.nl</a></template></p>
                  </div>
                </div>
                <p v-if="p.herkend" class="klein muted"><span class="chip">uit de tekst herkend</span> Deze wet heeft geen links in de tekst; de verwijzing is aan de woorden herkend.</p>
                <p v-if="p.leest.length" class="klein"><span class="chip accent">in het model</span> {{ p.van.naam }} leest hieruit: {{ p.leest.map(mens).join(', ') }}.</p>
                <p v-else-if="p.hint" class="klein hint">{{ p.hint }}</p>
              </template>

              <!-- 3. Bindingen -->
              <template v-else-if="stapId === 'bindingen'">
                <div class="naast">
                  <div>
                    <button type="button" class="art" @click="naarArtikel(p.van.wet, p.van.nr)">{{ p.van.naam }}</button>
                    <p><span class="muted klein">leest</span> <strong>{{ mens(p.invoer) }}</strong></p>
                    <p v-if="p.uitleg" class="muted klein">{{ p.uitleg }}</p>
                  </div>
                  <div>
                    <button v-if="p.bron.nr" type="button" class="art" @click="naarArtikel(p.bron.wet, p.bron.nr)">{{ p.bron.naam }}</button>
                    <span v-else class="art buiten">{{ p.bron.naam }}</span>
                    <p><span class="muted klein">levert</span> <strong>{{ mens(p.bron.uitvoer) }}</strong> <span v-if="p.overGrens" class="chip">ander regelwerk</span></p>
                    <p v-if="p.bron.uitleg" class="muted klein">{{ p.bron.uitleg }}</p>
                    <details v-if="p.bron.tekst"><summary class="klein">Tekst van {{ p.bron.naam }}</summary><div class="doeltekst"><ArtikelTekst :tekst="p.bron.tekst" /></div></details>
                  </div>
                </div>
              </template>

              <!-- 4. Open termen -->
              <template v-else-if="stapId === 'openTermen'">
                <div class="kop"><button type="button" class="art" @click="naarArtikel(p.van.wet, p.van.nr)">{{ p.van.naam }}</button><strong>{{ mens(p.term) }}</strong></div>
                <p v-if="p.uitleg" class="muted klein">{{ p.uitleg }}</p>
                <dl class="feiten">
                  <div v-if="p.gedelegeerd"><dt>De wet laat het aan</dt><dd>{{ p.gedelegeerd }}</dd></div>
                  <div v-if="p.invullers.length"><dt>Ingevuld door</dt><dd><template v-for="(x, i) in p.invullers" :key="x.naam"><template v-if="i">, </template><button type="button" :class="['art', { beleid: x.beleid }]" @click="naarArtikel(x.wet, x.nr)">{{ x.naam }}</button></template></dd></div>
                  <div v-if="p.perGeval"><dt>Per geval beslist door</dt><dd>{{ p.perGeval }}</dd></div>
                </dl>
                <p v-for="x in p.invullers.filter((y) => y.geletOp)" :key="x.naam" class="klein muted">{{ x.naam }}: "{{ x.geletOp }}"</p>
              </template>

              <!-- 5. Besluiten en hooks -->
              <template v-else-if="stapId === 'hooks'">
                <div class="kop"><button type="button" class="art" @click="naarArtikel(p.van.wet, p.van.nr)">{{ p.van.naam }}</button><span>neemt een besluit</span><span class="chip">{{ p.soort.toLowerCase() }}</span></div>
                <ul v-if="p.haken.length" class="haken">
                  <li v-for="h in p.haken" :key="h.naam"><button type="button" class="art" @click="naarArtikel(h.wet, h.nr)">{{ h.naam }}</button> <span class="muted klein">{{ h.punt === 'pre_actions' ? 'vóór het besluit' : 'na het besluit' }} · levert {{ h.levert.map(mens).join(', ') || 'niets' }}</span></li>
                </ul>
              </template>

              <!-- 6. Scenario's -->
              <template v-else>
                <div class="kop"><strong>{{ p.naam }}</strong><span class="chip">{{ p.eigen ? 'van deze demo' : 'uit de RegelRecht-repo' }}</span></div>
                <p class="klein">{{ p.aantal }} scenario's<template v-if="p.run"> · {{ p.run.goed }} geslaagd<template v-if="p.run.fout">, {{ p.run.fout }} mislukt</template></template><template v-else> · nog niet gedraaid</template></p>
                <ul v-if="p.run?.mislukt.length" class="haken">
                  <li v-for="m in p.run.mislukt" :key="m.naam"><strong>{{ m.naam }}</strong> <span class="muted klein">{{ m.fout }}</span></li>
                </ul>
                <router-link to="/scenarios">Open in Scenario's</router-link>
              </template>

              <p v-if="p.signaal" class="signaalregel"><nldd-icon icon="warning" size="16"></nldd-icon> {{ p.signaal }}</p>

              <div class="oordeel">
                <nldd-button size="sm" :appearance="is(p, 'klopt') ? 'primary' : 'neutral-tinted'" start-icon="check-mark" text="Klopt" @click="zet(p, 'klopt')"></nldd-button>
                <nldd-button size="sm" :appearance="is(p, 'klopt-niet') ? 'primary' : 'neutral-tinted'" start-icon="dismiss" text="Klopt niet" @click="zet(p, 'klopt-niet')"></nldd-button>
                <nldd-button size="sm" :appearance="is(p, 'vraag') ? 'primary' : 'neutral-tinted'" text="Vraag" @click="zet(p, 'vraag')"></nldd-button>
                <nldd-text-field class="notitie" size="sm" placeholder="Notitie" :value="standVan(p.id)?.notitie ?? ''" accessible-label="Notitie" @change="noteer(p, $event)"></nldd-text-field>
              </div>
            </div>
          </nldd-box>

          <div v-if="volgende" class="knoppen onder"><nldd-button appearance="neutral-tinted" end-icon="arrow-right" :text="`Volgende: ${volgende.titel}`" @click="stapId = volgende.id"></nldd-button></div>
        </div>
      </div>
    </nldd-simple-section>
  </nldd-page>
</template>

<style scoped>
.balk { display: flex; align-items: center; gap: 16px; flex-wrap: wrap; margin: 12px 0 16px; }
.balk .voortgang { margin-left: auto; }
.twee { display: grid; grid-template-columns: 280px minmax(0, 1fr); gap: 20px; align-items: start; }
.stappen { position: sticky; top: 12px; display: flex; flex-direction: column; gap: 6px; }
.stap { all: unset; cursor: pointer; display: flex; gap: 10px; align-items: center; padding: 10px 12px; border-radius: 10px; border: 1.5px solid transparent; }
.stap:hover { background: var(--semantics-surfaces-base-background-color, white); }
.stap.actief { background: var(--semantics-surfaces-base-background-color, white); border-color: var(--primitives-color-accent-600, #154273); }
.stap:focus-visible { box-shadow: var(--semantics-focus-ring-box-shadow, 0 0 0 3px #7aa7e0); }
.nr { flex: none; display: inline-grid; place-items: center; width: 26px; height: 26px; border-radius: 50%; background: var(--primitives-color-neutral-300, #ccc); color: #111; font-size: 0.85em; font-weight: 600; }
.stap.klaar .nr { background: #00a888; color: #00231c; }
.staptekst { display: flex; flex-direction: column; }
.afronden { margin-top: 10px; }
.inhoud { display: flex; flex-direction: column; gap: 12px; min-width: 0; }
.stapkop { display: flex; justify-content: space-between; align-items: flex-start; gap: 16px; }
.stapkop h2 { margin: 0; font-size: 1.2em; }
.stapkop p { margin: 4px 0 0; }
.vak { padding: 14px 16px; display: flex; flex-direction: column; gap: 8px; }
.vak p { margin: 0; }
.punt { border-left: 4px solid transparent; border-radius: 10px; }
.punt.signaal { border-left-color: #e0a100; }
.punt.goed { border-left-color: #00a888; }
.punt.fout { border-left-color: var(--primitives-color-critical-600, #d52b1e); }
.punt.vraag { border-left-color: #6b3fa0; }
.kop { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
.naast { display: grid; grid-template-columns: 1fr 1fr; gap: 20px; }
.naast > div { display: flex; flex-direction: column; gap: 6px; min-width: 0; align-items: flex-start; }
.zin { line-height: 1.5; }
.zin mark { background: #ffd24d; color: #1a1200; padding: 1px 2px; border-radius: 3px; }
.doeltekst { max-height: 220px; overflow-y: auto; padding: 8px 10px; border-radius: 8px; font-size: 0.9em; white-space: pre-wrap; align-self: stretch; background: var(--semantics-surfaces-tinted-background-color, #f4f6f9); }
.art { all: unset; cursor: pointer; font-size: 0.85em; font-weight: 600; padding: 2px 10px; border-radius: 999px; border: 1.5px solid var(--primitives-color-accent-600, #154273); color: var(--primitives-color-accent-600, #154273); }
.art.beleid { border-color: #c27400; color: #8a5300; }
.art.buiten { border-style: dashed; border-color: var(--primitives-color-neutral-500, #888); color: inherit; text-decoration: none; }
.art:hover, .art:focus-visible { outline: 2px solid currentColor; outline-offset: 1px; }
.feiten { margin: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: 8px 20px; }
.feiten dt { font-size: 0.8em; color: var(--semantics-content-secondary-color, #667); }
.feiten dd { margin: 2px 0 0; }
.haken { margin: 0; padding-left: 0; list-style: none; display: flex; flex-direction: column; gap: 6px; }
.signaalregel { display: flex; gap: 6px; align-items: flex-start; padding: 8px 10px; border-radius: 8px; background: #fff1cc; color: #4a3500; font-size: 0.9em; }
.hint { color: #8a5300; }
.oordeel { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; margin-top: 4px; padding-top: 10px; border-top: 1px solid var(--primitives-color-neutral-200, #ddd); }
.oordeel .notitie { flex: 1; min-width: 200px; }
.knoppen { display: flex; gap: 12px; flex-wrap: wrap; align-items: center; }
.knoppen.onder { justify-content: flex-end; }
.leeg { padding: 24px 0; }
.muted { color: var(--semantics-content-secondary-color, #667); }
.klein { font-size: 0.85em; }
@media (prefers-color-scheme: dark) { .signaalregel { background: #4a3a0a; color: #f5dc8f; } .hint { color: #f5dc8f; } .art { color: #9cc4f2; border-color: #6ea8e6; } .art.beleid { color: #f5dc8f; } .nr { color: #111; } }
@media (max-width: 900px) { .twee { grid-template-columns: 1fr; } .stappen { position: static; } .naast { grid-template-columns: 1fr; } }
</style>
