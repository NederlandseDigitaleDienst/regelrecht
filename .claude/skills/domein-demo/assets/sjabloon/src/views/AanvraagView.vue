<script setup>
import { computed, onActivated, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { useWetten } from '../engine/useWetten.js';
import { REGELING } from '../data/regeling.js';
import { kopie, leesVeld, schrijfVeld, situatieUit, toon } from '../lib/aanvraag.js';
import { afwegingUitTrace, bedrag, eenheidVan } from '../lib/afweging.js';
import TraceBoom from '../components/TraceBoom.vue';
import BesluitBrief from '../components/BesluitBrief.vue';
import FlowGraaf from '../components/FlowGraaf.vue';
import ArtikelTekst from '../components/ArtikelTekst.vue';
import { artikel, herkomst, KORT, mens } from '../lib/wet.js';
import { vindplaats } from '../lib/vindplaats.js';
import { nieuwste } from '../lib/controle.js';

// Het aanvraagsysteem van de regeling, in twee rollen. De aanvrager kiest een
// situatie (een scenario uit de tests), vult in wat de organisatie nog niet
// weet en dient in. De behandelaar ziet de aanvraag alleen-lezen, oordeelt
// waar de regeling dat aan de organisatie laat en neemt het besluit. De app
// beslist zelf niets: de engine rekent elke uitkomst uit, met trace.
//
// Eén scherm: de graaf met de artikelen vult het scherm, de aanvraag ligt er
// als paneel overheen. De graaf volgt de stap en het veld waar je staat; een
// dubbelklik op een artikel opent de tekst.
const { features, voerUit, wetten, wet: wetVan } = useWetten();
const R = REGELING;
const ORG = R.organisatie;

const STAPPEN = {
  aanvrager: [{ id: 'kies', tekst: 'Wat wilt u doen' }, { id: 'invullen', tekst: 'Aanvraag' }, { id: 'indienen', tekst: 'Controleren en indienen' }, { id: 'verstuurd', tekst: 'Verstuurd' }],
  behandelaar: [{ id: 'lijst', tekst: 'Aanvragen' }, { id: 'overzicht', tekst: 'Aanvraag' }, { id: 'beoordeling', tekst: 'Beoordeling' }, { id: 'besluit', tekst: 'Besluit' }],
};
const rol = ref('aanvrager');
const stap = reactive({ aanvrager: 'kies', behandelaar: 'lijst' });
const stappen = computed(() => STAPPEN[rol.value]);
const huidigeStap = computed(() => stap[rol.value]);
const stapNr = computed(() => stappen.value.findIndex((s) => s.id === huidigeStap.value) + 1);
const naar = (id) => { stap[rol.value] = id; };

// De situaties: de scenario's die in data/regeling.js zijn gekozen, met hun gegevens uit de feature.
const situaties = computed(() => R.situaties.map((s) => {
  const f = features.value.find((x) => x.pad === s.pad);
  const sit = f ? situatieUit(f.tekst, s.scenario) : null;
  return { ...s, sit, fout: sit ? null : `Scenario "${s.scenario}" niet gevonden in ${s.pad}` };
}));

const gekozen = ref(null); // de situatie (uit de lijst hierboven)
const aanvraag = ref(null); // de kopie die de aanvrager invult
const ingediend = ref(null); // wat is ingediend: { situatie, aanvraag }
const oordelen = reactive({});
const besluitGenomen = ref(null); // de verzonden brief
const afwegingMee = ref(false);
const eigenMotivering = ref(null);

function kies(s) {
  gekozen.value = s;
  aanvraag.value = kopie(s.sit);
  naar('invullen');
}
function indienen() {
  ingediend.value = { situatie: gekozen.value, aanvraag: kopie(aanvraag.value) };
  for (const k of Object.keys(oordelen)) delete oordelen[k];
  Object.assign(oordelen, standaardOordelen(aanvraag.value));
  besluitGenomen.value = null;
  eigenMotivering.value = null;
  stap.behandelaar = 'lijst';
  naar('verstuurd');
}
function reset() {
  gekozen.value = null; aanvraag.value = null; ingediend.value = null; besluitGenomen.value = null;
  afwegingMee.value = false; eigenMotivering.value = null;
  for (const k of Object.keys(oordelen)) delete oordelen[k];
  stap.aanvrager = 'kies'; stap.behandelaar = 'lijst'; rol.value = 'aanvrager';
}

// Velden: wat de aanvrager invult, en wat de organisatie al weet (uit een register).
const velden = R.velden;
const zelf = computed(() => velden.filter((v) => v.aanvrager));
const bekend = computed(() => velden.filter((v) => !v.aanvrager));
const waarde = (sit, v) => (sit ? leesVeld(sit, v) : undefined);
function zet(v, e) {
  const t = e.detail?.value ?? e.target?.value ?? '';
  let w = t;
  if (v.type === 'getal' || v.type === 'bedrag') w = t === '' ? null : Number(String(t).replace(',', '.'));
  schrijfVeld(aanvraag.value, v, w);
}
const zetJaNee = (v, e) => schrijfVeld(aanvraag.value, v, !!e.detail?.checked);
const leegVeld = (sit, v) => { const w = waarde(sit, v); return w === undefined || w === ''; };
const ontbreekt = computed(() => (ingediend.value ? zelf.value.filter((v) => leegVeld(ingediend.value.aanvraag, v)).map((v) => v.label) : []));
const toonVeld = (sit, v) => {
  const w = waarde(sit, v);
  if (v.type === 'bedrag' && typeof w === 'number') return bedrag(w, v.eenheid ?? 'eurocent');
  return toon(w);
};

// Oordelen van de behandelaar: wat het scenario al zette, anders de standaard uit data/regeling.js.
function standaardOordelen(sit) {
  const o = {};
  for (const x of R.oordelen) o[x.id] = sit.oordelen[x.id] ?? x.standaard ?? false;
  for (const [k, v] of Object.entries(sit.oordelen)) o[k] ??= v;
  return o;
}

// De uitkomst: de engine, met de ingediende aanvraag en de oordelen.
const uitkomst = computed(() => {
  if (!ingediend.value) return null;
  const a = ingediend.value.aanvraag;
  return voerUit(R.besluit.wet, R.besluit.outputs, a.parameters, { ...oordelen }, { datum: a.datum ?? undefined, bronnen: a.bronnen });
});
const positief = computed(() => uitkomst.value?.outputs && uitkomst.value.outputs[R.besluit.ja.output] === R.besluit.ja.waarde);
const weken = computed(() => {
  const o = uitkomst.value?.outputs ?? {};
  const k = Object.keys(o).find((x) => /weken/.test(x));
  return k ? o[k] : null;
});
const verwachtAnders = computed(() => {
  const v = ingediend.value?.aanvraag.verwacht ?? {};
  const o = uitkomst.value?.outputs ?? {};
  return Object.entries(v).filter(([k, w]) => k in o && o[k] !== w).map(([k, w]) => ({ k, w, o: o[k] }));
});
const uitkomstRegels = computed(() => Object.entries(uitkomst.value?.outputs ?? {}).map(([k, w]) => ({
  naam: k.replaceAll('_', ' '),
  waarde: bedrag(w, eenheidVan(R.besluit.wet, k)) ?? toon(w),
})));

// De brief: besluit, motivering, grondslag en bezwaar (Awb 6:7, 6:8), met de afweging erbij als het vinkje aan staat.
const datum = (d) => d.toLocaleDateString('nl-NL', { day: 'numeric', month: 'long', year: 'numeric' });
const dagPlus = (d, n) => { const x = new Date(d); x.setDate(x.getDate() + n); return x; };
const afweging = computed(() => afwegingUitTrace(uitkomst.value?.trace?.root ?? uitkomst.value?.trace, wetten.value, { oordelen, parameters: ingediend.value?.aanvraag.parameters ?? {} }));
const briefVoorstel = computed(() => {
  if (!uitkomst.value?.outputs) return null;
  const nu = new Date();
  const b = R.besluit;
  const bedragTekst = b.bedrag ? bedrag(uitkomst.value.outputs[b.bedrag], eenheidVan(b.wet, b.bedrag)) : null;
  // Awb 6:8: de termijn begint op de dag na de bekendmaking (hier: de datum van de brief)
  // en duurt het aantal weken dat Awb 6:7 geeft. De engine levert de weken, de app telt de dagen.
  const begin = dagPlus(nu, 1);
  const eind = weken.value ? dagPlus(begin, weken.value * 7 - 1) : null;
  return {
    van: ORG.naam, afdeling: ORG.afdeling ?? '', org: ORG.naam,
    aan: ingediend.value.situatie.aanvrager ?? 'De aanvrager',
    datum: datum(nu),
    kenmerk: `${R.kenmerk ?? 'AV'}/${nu.getFullYear()}/${ingediend.value.situatie.id}`,
    onderwerp: `Besluit op uw aanvraag: ${R.naam}`,
    inleiding: `U heeft een aanvraag gedaan op grond van ${R.naamInZin ?? R.naam}. In deze brief leest u ons besluit.`,
    artikel: b.artikelKort ?? '',
    besluit: positief.value ? `${b.tekstJa}${bedragTekst ? ` Het bedrag is ${bedragTekst}.` : ''}` : b.tekstNee,
    motivering: eigenMotivering.value ?? (positief.value ? b.motiveringJa : b.motiveringNee) ?? '',
    grondslag: b.artikel ? `Dit besluit berust op ${b.artikel}.` : '',
    afweging: afwegingMee.value ? afweging.value : null,
    awb: !!weken.value,
    bezwaar: weken.value ? [
      `Dan kunt u bezwaar maken bij ${ORG.naam}. Dat moet binnen ${weken.value} weken. Die termijn begint op de dag na de datum van deze brief, ${datum(begin)}, en loopt tot en met ${datum(eind)}.`,
      'Zet in uw bezwaarschrift ten minste uw naam en adres, de datum, het kenmerk van dit besluit en waarom u het er niet mee eens bent. Onderteken het bezwaarschrift.',
      'U kunt pas in beroep gaan bij de rechter nadat op uw bezwaar is beslist.',
    ].join('\n\n') : '',
  };
});
function verzend() { besluitGenomen.value = { ...briefVoorstel.value, verzonden: new Date().toISOString() }; }
watch(() => ingediend.value, () => { eigenMotivering.value = null; });

const toonTrace = ref(false);

// ------------------------------------------------------------ de graaf
// Welke artikelen gaan over een naam uit het model (een gegeven, een open term, een uitkomst)?
const perNaam = computed(() => {
  const m = {};
  for (const w of nieuwste(wetten.value)) for (const a of w.doc.articles ?? []) {
    const mr = a.machine_readable;
    if (!mr) continue;
    const ex = mr.execution ?? {};
    for (const x of [...(ex.parameters ?? []), ...(ex.input ?? []), ...(ex.output ?? [])]) (m[x.name] ??= new Set()).add(`${w.id}#${a.number}`);
    for (const t of mr.open_terms ?? []) (m[t.id] ??= new Set()).add(`${w.id}#${a.number}`);
  }
  return m;
});
const naamVan = (v) => v.bron?.parameter ?? v.bron?.kolom ?? v.id;
const artNaam = (id) => { const [w, nr] = id.split('#'); return `${KORT[w] ?? w} ${nr}`; };
const artikelenVan = (naam) => [...(perNaam.value[naam] ?? [])];
const besluitIds = computed(() => artikelenVan(R.besluit.ja.output));
// Wie in een veld of oordeel staat, ziet in de graaf alleen de artikelen daarvan.
const veldActief = ref(null); // { naam, ids, punten }
const licht = (label, naam) => { const ids = artikelenVan(naam); veldActief.value = ids.length ? { naam: label, ids, punten: [naam] } : null; };
function naarGraaf(id, naam = null) {
  veldActief.value = { naam: artNaam(id), artikel: true, ids: [id], punten: naam ? [naam] : [] };
  breedKeuze.value = false;
  dicht.value = false;
  graafZicht.value = 'stap';
}
// De artikelen van de stap: wat de velden raken, wat de oordelen raken, of wat de engine gebruikte.
const inTrace = computed(() => {
  const set = new Set();
  const loop = (k) => { if (k?.anchor?.law_id && k.anchor.article) set.add(`${k.anchor.law_id}#${k.anchor.article}`); for (const c of k?.children ?? []) loop(c); };
  loop(uitkomst.value?.trace?.root ?? uitkomst.value?.trace);
  return [...set];
});
const stapIds = computed(() => {
  const s = huidigeStap.value;
  if (s === 'kies' || s === 'lijst') return null;
  if (s === 'beoordeling') return [...new Set([...R.oordelen.flatMap((o) => artikelenVan(o.id)), ...besluitIds.value])];
  if (s === 'besluit' || (s === 'verstuurd' && besluitGenomen.value)) return inTrace.value.length ? inTrace.value : besluitIds.value;
  return [...new Set(velden.flatMap((v) => artikelenVan(naamVan(v))))];
});
const graafZicht = ref('stap');
const graafActief = computed(() => (graafZicht.value === 'alles' ? null : veldActief.value?.ids ?? stapIds.value));
watch(huidigeStap, () => { veldActief.value = null; });

// Het paneel over de graaf. `vrij` zegt de graaf hoeveel ruimte het paneel afdekt.
const schermEl = ref(null);
const hoogte = ref(600);
const venster = ref(1280);
const dicht = ref(false);
const breedKeuze = ref(null); // null: de stap kiest (het besluit is breed)
const breed = computed(() => breedKeuze.value ?? huidigeStap.value === 'besluit');
const paneelBreedte = computed(() => Math.round(Math.min(venster.value - 24, breed.value ? Math.max(560, venster.value * 0.68) : 560)));
const vrij = computed(() => (dicht.value ? 0 : paneelBreedte.value + 12));
function meet() {
  venster.value = window.innerWidth;
  if (schermEl.value) hoogte.value = Math.max(360, window.innerHeight - schermEl.value.getBoundingClientRect().top);
}
onMounted(() => { meet(); window.addEventListener('resize', meet); });
onActivated(meet);
onBeforeUnmount(() => window.removeEventListener('resize', meet));

// Een artikel openen: de tekst in een blad rechts. Geopend vanaf een begrip in
// de graaf: dat begrip wordt in de tekst gearceerd.
const artikelOpen = ref(null);
const begripOpen = ref(null);
function openArtikel(id, naam = null) { artikelOpen.value = id; begripOpen.value = naam; }
const gelezen = computed(() => {
  if (!artikelOpen.value) return null;
  const [wetId, nr] = artikelOpen.value.split('#');
  const a = artikel(wetVan(wetId), nr);
  if (!a) return null;
  return { wet: wetId, nr, tekst: a.text, bron: herkomst(wetVan(wetId)), begrip: begripOpen.value, plek: begripOpen.value ? vindplaats(a, begripOpen.value) : null };
});
</script>

<template>
  <div ref="schermEl" class="scherm" :style="{ height: `${hoogte}px` }">
    <FlowGraaf vol flow-id="aanvraag-graaf" :actief="graafActief" :punten="veldActief?.punten" :gekozen="artikelOpen" :vrij="vrij" @kies="openArtikel" @los="graafZicht = 'alles'" />

    <nldd-segmented-control class="graaf-zicht" size="sm" width="fit-content" :value="graafZicht" accessible-label="Wat de graaf toont" @change="graafZicht = $event.detail?.value ?? graafZicht">
      <nldd-segmented-control-item value="stap" text="Deze stap"></nldd-segmented-control-item>
      <nldd-segmented-control-item value="alles" text="Alle artikelen"></nldd-segmented-control-item>
    </nldd-segmented-control>

    <nldd-button v-if="dicht" class="paneel-open" appearance="primary" start-icon="arrow-left" text="Aanvraag tonen" @click="dicht = false"></nldd-button>

    <aside v-show="!dicht" :class="['paneel', { smal: !breed }]" :style="{ width: `${paneelBreedte}px` }" aria-label="De aanvraag">
      <header class="paneelkop">
        <div class="paneeltitel">
          <div>
            <span class="overline">{{ R.tab }} · simulatie met fictieve gegevens</span>
            <h1>{{ R.titel }}</h1>
          </div>
          <span class="kopknoppen">
            <nldd-icon-button size="sm" appearance="neutral-tinted" :icon="breed ? 'collapse' : 'expand'" :text="breed ? 'Paneel smaller maken' : 'Paneel breder maken'" @click="breedKeuze = !breed"></nldd-icon-button>
            <nldd-button size="sm" appearance="neutral-tinted" end-icon="arrow-right" text="Naar de graaf" @click="dicht = true"></nldd-button>
          </span>
        </div>

      <div class="rolbalk">
        <nldd-segmented-control width="fit-content" size="sm" :value="rol" accessible-label="Rol" @change="rol = $event.detail?.value ?? rol">
          <nldd-segmented-control-item value="aanvrager" text="Aanvrager"></nldd-segmented-control-item>
          <nldd-segmented-control-item value="behandelaar" :text="`Behandelaar ${ORG.kort}`"></nldd-segmented-control-item>
        </nldd-segmented-control>
        <nldd-tag v-if="ingediend" size="sm" color="success" icon="check-mark" text="Aanvraag ingediend"></nldd-tag>
        <nldd-icon-button class="reset" size="sm" appearance="neutral-tinted" icon="refresh" text="Opnieuw beginnen: alles terug naar het begin" @click="reset"></nldd-icon-button>
      </div>
      <nldd-step-indicator :key="rol" class="voortgang" :current="stapNr" accessible-label="Stappen">
        <nldd-step-indicator-item v-for="s in stappen" :key="s.id" :text="s.tekst" button @click="naar(s.id)"></nldd-step-indicator-item>
      </nldd-step-indicator>
      </header>

      <p v-if="veldActief" class="klein uitgelicht">
        In de graaf uitgelicht: <template v-if="!veldActief.artikel">wie vraagt om </template><strong>{{ veldActief.naam }}</strong>. Dubbelklik op het kader in de graaf voor de tekst.
        <nldd-button size="sm" appearance="neutral-tinted" text="Toon de hele stap" @click="veldActief = null"></nldd-button>
      </p>
      <p v-else-if="huidigeStap === 'kies'" class="klein muted">{{ R.uitleg }}</p>

      <!-- ============ Aanvrager ============ -->
      <template v-if="rol === 'aanvrager'">
        <section v-if="huidigeStap === 'kies'" class="vlak">
          <h2>Wat wilt u doen?</h2>
          <p class="muted">Elke situatie is een scenario uit de tests van de regeling, met fictieve gegevens.</p>
          <div class="kaarten">
            <nldd-box v-for="s in situaties" :key="s.id" background="base" class="kaart">
              <div class="vak">
                <h3>{{ s.titel }} <nldd-tag v-if="s.aanrader" size="sm" color="accent" text="Voor de demo"></nldd-tag></h3>
                <p>{{ s.wat }}</p>
                <p v-if="s.fout" class="fout klein">{{ s.fout }}</p>
                <nldd-button v-else size="sm" appearance="primary" text="Kies" @click="kies(s)"></nldd-button>
              </div>
            </nldd-box>
          </div>
        </section>

        <section v-else-if="huidigeStap === 'invullen' && aanvraag" class="vlak">
          <h2>{{ gekozen.titel }}</h2>
          <h3>Wat u invult</h3>
          <p v-if="!zelf.length" class="muted">Er is niets in te vullen: {{ ORG.naam }} weet alles al.</p>
          <div v-for="v in zelf" :key="v.id" class="veld" @focusin="licht(v.label, naamVan(v))" @click="licht(v.label, naamVan(v))">
            <nldd-switch-field v-if="v.type === 'jaNee'" :label="v.label" :checked="waarde(aanvraag, v) || undefined" @change="zetJaNee(v, $event)"></nldd-switch-field>
            <nldd-text-field v-else :label="v.label" :value="waarde(aanvraag, v) ?? ''" :placeholder="v.voorbeeld" width="100%" @input="zet(v, $event)"></nldd-text-field>
            <p class="muted klein">{{ v.uitleg }}</p>
            <p v-if="artikelenVan(naamVan(v)).length" class="waarom"><span class="muted">Gevraagd door</span> <button v-for="id in artikelenVan(naamVan(v))" :key="id" type="button" class="art" title="Toon in de graaf" @click.stop="naarGraaf(id, naamVan(v))">{{ artNaam(id) }}</button></p>
          </div>
          <h3>Wat {{ ORG.naam }} al weet</h3>
          <p class="muted klein">Niet gevraagd: dit staat al in een register.</p>
          <dl class="overzicht">
            <template v-for="v in bekend" :key="v.id"><dt><button type="button" class="rijknop" title="Toon in de graaf wie dit gebruikt" @click="licht(v.label, naamVan(v))">{{ v.label }}</button></dt><dd>{{ toonVeld(aanvraag, v) }} <span class="muted klein">uit {{ v.registerNaam ?? v.bron.register ?? 'de aanvraag' }}</span></dd></template>
          </dl>
          <div class="knoppen"><nldd-button appearance="primary" end-icon="arrow-right" text="Naar controleren" @click="naar('indienen')"></nldd-button></div>
        </section>

        <section v-else-if="huidigeStap === 'indienen' && aanvraag" class="vlak">
          <h2>Controleren en indienen</h2>
          <dl class="overzicht">
            <template v-for="v in velden" :key="v.id"><dt>{{ v.label }}</dt><dd :class="{ leeg: v.aanvrager && leegVeld(aanvraag, v) }">{{ toonVeld(aanvraag, v) }}</dd></template>
          </dl>
          <h3>Hoe het verder gaat</h3>
          <ol class="klein">
            <li>{{ ORG.naam }} bekijkt uw aanvraag.</li>
            <li>Waar de regeling dat aan {{ ORG.naam }} laat, oordeelt de behandelaar.</li>
            <li>U krijgt een brief met het besluit. Bent u het er niet mee eens, dan kunt u bezwaar maken.</li>
          </ol>
          <div class="knoppen"><nldd-button appearance="primary" start-icon="send" text="Indienen" @click="indienen"></nldd-button></div>
        </section>

        <section v-else-if="huidigeStap === 'verstuurd'" class="vlak">
          <template v-if="besluitGenomen">
            <nldd-banner variant="accent" :text="`Bericht van ${ORG.naam}: besluit op uw aanvraag`"></nldd-banner>
            <BesluitBrief :brief="besluitGenomen" />
          </template>
          <template v-else-if="ingediend">
            <nldd-banner variant="success" text="Uw aanvraag is verstuurd" :supporting-text="`${ORG.naam} beslist en stuurt u een brief.`"></nldd-banner>
            <p class="muted">Wilt u zien wat er met de aanvraag gebeurt? Kies bovenaan <strong>Behandelaar {{ ORG.kort }}</strong>.</p>
          </template>
          <p v-else class="muted">Nog niets ingediend.</p>
        </section>
      </template>

      <!-- ============ Behandelaar ============ -->
      <template v-else>
        <section v-if="huidigeStap === 'lijst'" class="vlak">
          <h2>Aanvragen</h2>
          <p v-if="!ingediend" class="muted">Er is nog geen aanvraag. Dien er een in als aanvrager.</p>
          <nldd-box v-else background="base" class="kaart">
            <div class="vak">
              <h3>{{ ingediend.situatie.titel }}</h3>
              <p class="muted klein">{{ ingediend.situatie.aanvrager }} · {{ besluitGenomen ? 'besluit verzonden' : 'te behandelen' }}</p>
              <nldd-button size="sm" appearance="primary" text="Openen" @click="naar('overzicht')"></nldd-button>
            </div>
          </nldd-box>
        </section>

        <template v-else-if="!ingediend"><p class="muted">Er is nog geen aanvraag.</p></template>

        <section v-else-if="huidigeStap === 'overzicht'" class="vlak">
          <h2>De aanvraag</h2>
          <nldd-banner v-if="ontbreekt.length" variant="warning" :text="`Niet ingevuld: ${ontbreekt.join(', ')}`"></nldd-banner>
          <p class="muted klein">Alleen-lezen: dit gaf de aanvrager op of dit staat in een register.</p>
          <dl class="overzicht">
            <template v-for="v in velden" :key="v.id"><dt><button type="button" class="rijknop" title="Toon in de graaf wie dit gebruikt" @click="licht(v.label, naamVan(v))">{{ v.label }}</button></dt><dd :class="{ leeg: v.aanvrager && leegVeld(ingediend.aanvraag, v) }">{{ toonVeld(ingediend.aanvraag, v) }} <span class="muted klein">{{ v.aanvrager ? 'opgegeven' : `uit ${v.registerNaam ?? v.bron.register ?? 'de aanvraag'}` }}</span></dd></template>
          </dl>
          <div class="knoppen"><nldd-button appearance="primary" end-icon="arrow-right" text="Naar de beoordeling" @click="naar('beoordeling')"></nldd-button></div>
        </section>

        <section v-else-if="huidigeStap === 'beoordeling'" class="vlak">
          <h2>Beoordeling</h2>
          <p v-if="!R.oordelen.length" class="muted">De regeling laat in dit deel niets aan het oordeel van {{ ORG.naam }}: de engine rekent alles uit.</p>
          <div v-for="o in R.oordelen" :key="o.id" class="veld" @focusin="licht(o.vraag, o.id)" @click="licht(o.vraag, o.id)">
            <nldd-switch-field v-if="typeof oordelen[o.id] === 'boolean'" :label="o.vraag" :checked="oordelen[o.id] || undefined" @change="oordelen[o.id] = $event.detail.checked"></nldd-switch-field>
            <nldd-text-field v-else :label="o.vraag" :value="oordelen[o.id] ?? ''" width="100%" @input="oordelen[o.id] = $event.detail?.value ?? $event.target?.value"></nldd-text-field>
            <p class="muted klein">{{ o.uitleg }}</p>
            <p v-if="artikelenVan(o.id).length" class="waarom"><span class="muted">De wet laat dit open in</span> <button v-for="id in artikelenVan(o.id)" :key="id" type="button" class="art" title="Toon in de graaf" @click.stop="naarGraaf(id, o.id)">{{ artNaam(id) }}</button></p>
          </div>
          <nldd-box background="base" class="advies">
            <div class="vak">
              <h3>Advies van de engine</h3>
              <nldd-banner v-if="uitkomst?.fout" variant="critical" text="De engine kon niet rekenen" :supporting-text="uitkomst.fout"></nldd-banner>
              <template v-else-if="uitkomst">
                <p><strong>{{ positief ? R.besluit.labelJa : R.besluit.labelNee }}</strong></p>
                <p><span v-for="r in uitkomstRegels" :key="r.naam" class="chip">{{ r.naam }}: {{ r.waarde }}</span></p>
                <p v-if="verwachtAnders.length" class="fout klein">Het scenario verwacht iets anders: {{ verwachtAnders.map((x) => `${x.k.replaceAll('_', ' ')} ${toon(x.w)} (engine: ${toon(x.o)})`).join(', ') }}. Kijk in de trace waar het verschil ontstaat.</p>
              </template>
            </div>
          </nldd-box>
          <div class="knoppen"><nldd-button appearance="primary" end-icon="arrow-right" text="Naar het besluit" @click="naar('besluit')"></nldd-button></div>
        </section>

        <section v-else-if="huidigeStap === 'besluit'" class="vlak">
          <h2>Het besluit</h2>
          <nldd-banner v-if="uitkomst?.fout" variant="critical" text="De engine kon niet rekenen" :supporting-text="uitkomst.fout"></nldd-banner>
          <template v-else-if="briefVoorstel">
            <nldd-banner :variant="positief ? 'success' : 'critical'" :text="positief ? R.besluit.labelJa : R.besluit.labelNee"></nldd-banner>
            <div class="knoppen">
              <nldd-button size="sm" appearance="neutral-tinted" :text="toonTrace ? 'Verberg de trace' : 'Toon de trace'" @click="toonTrace = !toonTrace"></nldd-button>
            </div>
            <ul v-if="toonTrace && uitkomst?.trace" class="boom"><TraceBoom :knoop="uitkomst.trace.root ?? uitkomst.trace" /></ul>
            <nldd-checkbox-field v-if="!besluitGenomen" label="De hele afweging meesturen: elke stap die tot het besluit leidde, met het artikel" :checked="afwegingMee || undefined" @change="afwegingMee = $event.detail.checked"></nldd-checkbox-field>
            <BesluitBrief :brief="besluitGenomen ?? briefVoorstel" :bewerken="!besluitGenomen" @motivering="eigenMotivering = $event" />
            <div v-if="!besluitGenomen" class="knoppen">
              <nldd-button appearance="primary" start-icon="send" text="Besluit verzenden" @click="verzend"></nldd-button>
              <nldd-button v-if="eigenMotivering !== null" appearance="neutral-tinted" text="Motivering terugzetten" @click="eigenMotivering = null"></nldd-button>
            </div>
            <nldd-tag v-else size="sm" color="success" icon="check-mark" text="Verzonden. Kies bovenaan Aanvrager om de brief te zien."></nldd-tag>
          </template>
        </section>
      </template>
    </aside>

    <Teleport to="body">
      <nldd-sheet placement="right" width="640px" accessible-label="Tekst van het artikel" :open="gelezen ? true : undefined" @close="openArtikel(null)">
        <nldd-page v-if="gelezen">
          <nldd-container slot="header" padding="12">
            <nldd-top-title-bar :text="`${KORT[gelezen.wet] ?? gelezen.wet} artikel ${gelezen.nr}`" :supporting-text="gelezen.bron?.label" dismiss-text="Sluiten" @dismiss="openArtikel(null)"></nldd-top-title-bar>
          </nldd-container>
          <div :class="['artikelblad', gelezen.bron?.soort]">
            <p class="laagregel"><span class="herkomst" :class="gelezen.bron?.soort">{{ gelezen.bron?.soort === 'beleid' ? 'Uitvoeringsbeleid' : 'Wet- en regelgeving' }}</span>
              {{ gelezen.bron?.soort === 'beleid' ? `Dit stelt ${ORG.naam} zelf vast om een open norm in te vullen. Het bindt ${ORG.naam}, het is geen wet.` : 'Dit is de tekst die we volgen.' }}</p>
            <p v-if="gelezen.begrip" class="begripregel">Begrip: <strong>{{ mens(gelezen.begrip) }}</strong></p>
            <ArtikelTekst :tekst="gelezen.tekst" :markeer="gelezen.plek?.woorden ?? []" />
            <router-link :to="`/regelwerken/${gelezen.wet}/${gelezen.nr}`" @click="openArtikel(null)">Open in Regelwerken</router-link>
          </div>
        </nldd-page>
      </nldd-sheet>
    </Teleport>
  </div>
</template>

<style scoped>
.scherm { position: relative; overflow: hidden; }
.paneel { position: absolute; top: 12px; right: 12px; bottom: 12px; box-sizing: border-box; overflow-y: auto; padding: 0 18px 18px; border-radius: 14px; z-index: 20;
  background: color-mix(in srgb, var(--semantics-surfaces-tinted-background-color, #f4f6f9) 94%, transparent); backdrop-filter: blur(10px);
  border: 1px solid var(--primitives-color-neutral-300, #ccc); box-shadow: 0 10px 40px rgb(0 0 0 / 0.28); transition: width 0.25s ease; }
.paneelkop { position: sticky; top: 0; z-index: 3; margin: 0 -18px 12px; padding: 14px 18px 4px; background: var(--semantics-surfaces-tinted-background-color, #f4f6f9); border-bottom: 1px solid var(--primitives-color-neutral-200, #ddd); }
.paneeltitel { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; }
.paneeltitel h1 { margin: 0; font-size: 1.25em; }
.overline { font-size: 0.75em; text-transform: uppercase; letter-spacing: 0.05em; color: var(--primitives-color-neutral-600, gray); }
.kopknoppen { display: flex; gap: 6px; flex: none; }
.paneel-open { position: absolute; top: 16px; right: 16px; z-index: 20; }
.graaf-zicht { position: absolute; top: 16px; left: 16px; z-index: 20; }
.uitgelicht { margin: 0 0 12px; padding: 10px 12px; border-radius: 10px; border: 1px solid var(--primitives-color-neutral-200, #ddd); }
.waarom { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; font-size: 0.8em; }
.art { all: unset; cursor: pointer; font-weight: 600; padding: 1px 9px; border-radius: 999px; border: 1.5px solid var(--primitives-color-accent-600, #154273); color: var(--primitives-color-accent-600, #154273); }
.art:hover, .art:focus-visible { outline: 2px solid currentColor; outline-offset: 1px; }
.rijknop { all: unset; cursor: pointer; text-decoration: underline dotted; text-underline-offset: 3px; }
.rijknop:focus-visible { outline: 2px solid currentColor; outline-offset: 2px; }
.artikelblad { padding: 16px 20px; display: flex; flex-direction: column; gap: 12px; border: 1.5px solid var(--primitives-color-accent-600, #154273); white-space: pre-wrap; }
.artikelblad.beleid { border-color: #e0a100; }
.laagregel, .begripregel { margin: 0; white-space: normal; }
.herkomst { font-size: 0.8em; padding: 1px 8px; border-radius: 4px; white-space: nowrap; margin-right: 4px; }
.herkomst.wet { background: var(--primitives-color-accent-100, #dbe7f3); color: #0e3d7e; }
.herkomst.beleid { background: #fff1cc; color: #6b4b00; }
@media (prefers-color-scheme: dark) { .art { color: #9cc4f2; border-color: #6ea8e6; } .herkomst.wet { background: #1d3557; color: #cce3fd; } .herkomst.beleid { background: #4a3a0a; color: #f5dc8f; } }
.rolbalk { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; margin: 8px 0 12px; }
.rolbalk .reset { margin-left: auto; }
.voortgang { margin-bottom: 16px; }
.vlak { display: flex; flex-direction: column; gap: 12px; }
.vlak h2 { margin: 8px 0 0; }
.vlak h3 { margin: 12px 0 0; font-size: 1.05em; display: flex; gap: 8px; align-items: center; }
.kaarten { display: grid; grid-template-columns: repeat(auto-fill, minmax(280px, 1fr)); gap: 12px; }
.vak { padding: 14px 16px; display: flex; flex-direction: column; gap: 8px; }
.vak h3 { margin: 0; }
.vak p { margin: 0; }
.veld p { margin: 4px 0 0; }
.overzicht { display: grid; grid-template-columns: minmax(200px, auto) 1fr; gap: 6px 16px; margin: 0; }
.overzicht dt { color: var(--semantics-content-secondary-color, #667); }
.overzicht dd { margin: 0; }
.overzicht dd.leeg { color: var(--semantics-feedback-critical-content-color, #b42318); }
.knoppen { display: flex; gap: 8px; flex-wrap: wrap; }
.advies { margin-top: 8px; }
.boom { list-style: none; padding: 0; margin: 0; }
.muted { color: var(--semantics-content-secondary-color, #667); }
.klein { font-size: 0.85em; }
.fout { color: var(--semantics-feedback-critical-content-color, #b42318); }
</style>
