<script setup>
import { computed, onActivated, onDeactivated, onMounted, onUnmounted, toRef } from 'vue';
import { useRouter } from 'vue-router';
import { DIAS } from '../data/dias.js';
import { stand } from '../lib/presentatieStand.js';

// De presentatie: een kort verhaal in dia's, met pijltjestoetsen. De dia's staan
// als gegevens in src/data/dias.js; dit bestand tekent ze alleen. Elke dia kan
// naar het tabblad springen waar je het laat zien ("Laat zien").
const router = useRouter();
// De dia staat in de gedeelde stand: de pill in de balk toont hem ook.
const i = toRef(stand, 'dia');

stand.aantal = DIAS.length;
i.value = Math.min(DIAS.length - 1, Math.max(0, i.value));

const dia = computed(() => DIAS[i.value]);

// Schema: een pijl loopt van de zijkant van de ene knoop naar die van de andere.
const hoogte = (n) => (n.uit ? 60 : 44);
const pijlen = computed(() => {
  const sch = dia.value.schema;
  if (!sch) return [];
  const knoop = Object.fromEntries(sch.knopen.map((n) => [n.id, n]));
  return sch.pijlen.map((p) => {
    const a = knoop[p.van], b = knoop[p.naar];
    const heen = a.x < b.x;
    const x1 = heen ? a.x + a.w : a.x, x2 = heen ? b.x - 3 : b.x + b.w + 3;
    const y1 = a.y + hoogte(a) / 2, y2 = b.y + hoogte(b) / 2;
    const m = (x1 + x2) / 2;
    return { ...p, d: `M${x1} ${y1} C${m} ${y1} ${m} ${y2} ${x2} ${y2}`, lx: m, ly: (y1 + y2) / 2 + (p.dy ?? 0) };
  });
});
const naar = (n) => (i.value = Math.min(DIAS.length - 1, Math.max(0, n)));
function toets(e) {
  if (e.target?.closest?.('input, textarea, select, [contenteditable]')) return;
  if (['ArrowRight', 'PageDown', ' '].includes(e.key)) { e.preventDefault(); naar(i.value + 1); }
  if (['ArrowLeft', 'PageUp'].includes(e.key)) { e.preventDefault(); naar(i.value - 1); }
  if (e.key === 'f') document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen?.();
}
const aan = () => window.addEventListener('keydown', toets);
const uit = () => window.removeEventListener('keydown', toets);
onMounted(aan); onActivated(aan); onDeactivated(uit); onUnmounted(uit);
</script>

<template>
  <nldd-page>
    <nldd-simple-section width="1600px">
      <div class="doek">
      <div class="podium" :class="dia.soort">
        <template v-if="dia.soort === 'titel'">
          <span class="overline">{{ new Date().toLocaleDateString('nl-NL', { day: 'numeric', month: 'long', year: 'numeric' }) }}</span>
          <h1 class="groot">{{ dia.kop }}</h1>
          <p class="lead">{{ dia.sub }}</p>
          <p class="muted">{{ dia.voet }}</p>
        </template>
        <template v-else>
          <span v-if="dia.deel" class="overline">{{ dia.deel }}</span>
          <h1>{{ dia.kop }}</h1>
          <ol v-if="dia.demo" class="demo">
            <li v-for="[n, k, v, tab] in dia.demo" :key="n">
              <span class="nr">{{ n }}</span>
              <div><strong>{{ k }}</strong><span class="muted"> · {{ v }}</span></div>
              <nldd-button v-if="tab" size="sm" appearance="neutral-tinted" end-icon="arrow-right" text="Open" @click="router.push(`/${tab}`)"></nldd-button>
            </li>
          </ol>
          <svg v-if="dia.schema" class="schema" :viewBox="`0 0 1000 ${dia.schema.h}`" role="img" :aria-label="`Schema bij: ${dia.kop}`">
            <defs>
              <marker id="punt" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto"><path d="M0 0 10 5 0 10z" class="punt" /></marker>
            </defs>
            <text v-for="[x, t] in dia.schema.koppen ?? []" :key="t" :x="x" y="13" class="kolomkop">{{ t }}</text>
            <path v-for="p in pijlen" :key="p.d" :d="p.d" :class="['lijn', { streep: p.streep }]" marker-end="url(#punt)" />
            <g v-for="n in dia.schema.knopen" :key="n.id" :class="['knoop', n.soort]">
              <rect :x="n.x" :y="n.y" :width="n.w" :height="hoogte(n)" rx="6" class="vlak" />
              <rect :x="n.x" :y="n.y" width="5" :height="hoogte(n)" rx="2" class="rand" />
              <text :x="n.x + 16" :y="n.y + 19" class="k">{{ n.kop }}</text>
              <text :x="n.x + 16" :y="n.y + 35" class="s">{{ n.sub }}</text>
              <text v-if="n.uit" :x="n.x + 16" :y="n.y + 51" class="u">{{ n.uit }}</text>
            </g>
            <text v-for="p in pijlen.filter((q) => q.label)" :key="p.label + p.ly" :x="p.lx" :y="p.ly" class="pijllabel">{{ p.label }}</text>
          </svg>
          <ul v-if="dia.regels && dia.codeNa" class="regels">
            <li v-for="r in dia.regels" :key="r">{{ r }}</li>
          </ul>
          <div v-if="dia.code" class="code">
            <figure v-for="c in dia.code" :key="c.titel">
              <figcaption>{{ c.titel }}</figcaption>
              <pre>{{ c.yaml }}</pre>
            </figure>
          </div>
          <ul v-if="dia.regels && !dia.codeNa" class="regels">
            <li v-for="r in dia.regels" :key="r">{{ r }}</li>
          </ul>
          <ol v-if="dia.keten" class="keten">
            <li v-for="s in dia.keten" :key="s.vraag">
              <strong>{{ s.vraag }}</strong>
              <span class="arts"><span v-for="a in s.artikelen" :key="a" class="chip accent">{{ a }}</span></span>
            </li>
          </ol>
          <table v-if="dia.ketens" class="ketens">
            <tr v-for="r in dia.ketens" :key="r.term">
              <th>{{ r.term }}</th>
              <td>
                <template v-for="([a, s], n) in r.stappen" :key="a">
                  <span v-if="n" class="pijl">{{ r.tegen ? '≠' : '→' }}</span>
                  <span class="stapje"><strong>{{ a }}</strong><small>{{ s }}</small></span>
                </template>
              </td>
            </tr>
          </table>
          <div v-if="dia.opbouw" class="opbouw" :style="dia.kolommen ? { gridTemplateColumns: dia.kolommen } : null">
            <template v-for="(k, n) in dia.opbouw" :key="k.kop">
              <span v-if="n" class="opbouw-pijl" aria-hidden="true">→</span>
              <section class="kolom">
                <h3><span class="nr">{{ n + 1 }}</span> {{ k.kop }}</h3>
                <div v-for="b in k.blokken" :key="b.titel" :class="['blok', b.familie, b.status, { tegen: b.tegen }]">
                  <div class="blokkop"><strong>{{ b.titel }}</strong><span v-if="b.aantal" class="aantal">{{ b.aantal }}</span></div>
                  <small v-for="r in b.regels" :key="r">{{ r }}</small>
                </div>
              </section>
            </template>
          </div>
          <p v-if="dia.conclusie" class="conclusie"><span v-for="[k, t] in dia.sleutels ?? []" :key="k" :class="['sleutel', k]">{{ t }}</span>{{ dia.conclusie }}</p>
          <dl v-if="dia.lijst" class="lijst">
            <template v-for="[k, v] in dia.lijst" :key="k">
              <dt>{{ k }}</dt>
              <dd>{{ v }}</dd>
            </template>
          </dl>
        </template>
      </div>
      </div>

      <div class="bediening">
        <nldd-button appearance="neutral-tinted" start-icon="arrow-left" text="Vorige" :disabled="i === 0 || undefined" @click="naar(i - 1)"></nldd-button>
        <div class="stippen">
          <button v-for="(d, n) in DIAS" :key="n" type="button" :class="{ actief: n === i }" :aria-label="`Dia ${n + 1}`" @click="naar(n)"></button>
        </div>
        <nldd-button v-if="dia.tab" appearance="neutral-tinted" end-icon="arrow-right" :text="`Laat zien`" @click="router.push(`/${dia.tab}`)"></nldd-button>
        <nldd-button appearance="primary" end-icon="arrow-right" text="Volgende" :disabled="i === DIAS.length - 1 || undefined" @click="naar(i + 1)"></nldd-button>
      </div>
      <p class="muted hint">Pijltjestoetsen om te bladeren, <kbd>f</kbd> voor volledig scherm.</p>
    </nldd-simple-section>
  </nldd-page>
</template>

<style scoped>
/* Elke dia even groot: 16:9, zo breed als past. Tekst en ruimte schalen mee met de breedte (cqw). */
.doek { container-type: inline-size; width: min(100%, calc((100vh - 190px) * 16 / 9)); margin: 0 auto; }
:fullscreen .doek { width: min(100%, calc((100vh - 120px) * 16 / 9)); }
.podium { --vlak: var(--primitives-color-neutral-0, white); aspect-ratio: 16 / 9; overflow: hidden; font-size: 1.45cqw; display: flex; flex-direction: column; justify-content: flex-start; padding: 4cqw 4.8cqw; border-radius: 1.2cqw; background: var(--vlak); box-shadow: 0 1px 3px rgb(0 0 0 / 0.08); }
@media (prefers-color-scheme: dark) { .podium { --vlak: var(--primitives-color-neutral-50, #1b1b1b); } }
.podium.titel { justify-content: center; }
.podium.titel { background: var(--primitives-color-accent-700, #154273); color: white; }
.podium.titel .muted { color: rgb(255 255 255 / 0.75); }
.overline { text-transform: uppercase; letter-spacing: 0.08em; font-size: 0.85em; opacity: 0.8; }
h1 { font-size: 2.2em; margin: 0.2em 0 0.9em; line-height: 1.15; }
h1.groot { font-size: 3.4em; margin: 12px 0; }
.lead { font-size: 1.5em; margin: 0 0 24px; }
.regels { font-size: 1.35em; line-height: 1.5; padding-left: 1.1em; margin: 0; }
.regels li { margin-bottom: 12px; }
.keten { font-size: 1.25em; padding-left: 1.4em; margin: 0 0 16px; }
.keten li { margin-bottom: 14px; }
.arts { margin-left: 12px; }
.demo { list-style: none; padding: 0; margin: 0; font-size: 1.2em; display: grid; gap: 12px; }
.demo li { display: grid; grid-template-columns: 2.2em 1fr auto; gap: 12px; align-items: center; }
.demo .nr { width: 1.8em; height: 1.8em; border-radius: 50%; display: grid; place-items: center; font-weight: 600; background: var(--primitives-color-accent-100, #dfe8f3); color: var(--primitives-color-accent-700, #154273); }
.code { display: grid; grid-template-columns: 1fr 1fr; gap: 20px; margin: 0 0 20px; }
.code figure { margin: 0; }
.code figcaption { font-weight: 600; margin-bottom: 6px; }
.code pre { margin: 0; padding: 0.9em 1.1em; border-radius: 10px; font-size: 0.9em; line-height: 1.4; overflow: auto; background: var(--primitives-color-neutral-100, #f2f4f7); }
.ketens { border-collapse: separate; border-spacing: 0 12px; font-size: 1.1em; margin-top: 8px; }
.ketens th { text-align: left; padding-right: 24px; vertical-align: middle; white-space: nowrap; }
.ketens td { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.stapje { display: inline-flex; flex-direction: column; padding: 6px 10px; border-radius: 8px; background: var(--primitives-color-accent-100, #dfe8f3); line-height: 1.2; }
.stapje small { font-size: 0.75em; opacity: 0.8; }
.pijl { font-weight: 600; opacity: 0.6; }
.schema { display: block; width: 100%; height: auto; margin: 0 0 1em; overflow: visible; }
.schema text { fill: currentColor; }
.schema .kolomkop { font-size: 10.5px; text-transform: uppercase; letter-spacing: 0.08em; opacity: 0.7; }
.schema .vlak { fill: var(--primitives-color-neutral-100, #f2f4f7); }
.schema .rand { fill: #2f6fb3; }
.schema .besluit .rand { fill: #7b5cc4; }
.schema .beleid .rand { fill: #d0811b; }
.schema .algemeen .rand { fill: #2e7d4f; }
.schema .k { font-size: 13.5px; font-weight: 600; }
.schema .s { font-size: 11.5px; opacity: 0.85; }
.schema .u { font-size: 10.5px; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; opacity: 0.75; }
.schema .lijn { fill: none; stroke: currentColor; stroke-width: 1.4; opacity: 0.55; }
.schema .lijn.streep { stroke-dasharray: 5 4; }
.schema .punt { fill: currentColor; opacity: 0.7; }
.schema .pijllabel { font-size: 11px; text-anchor: middle; paint-order: stroke; stroke: var(--vlak); stroke-width: 5px; stroke-linejoin: round; }
.schema + .code pre { font-size: 0.78em; }
.schema + .code { margin-bottom: 6px; }
.regels + .lijst, .code + .regels, .code + .lijst { margin-top: 16px; }
.code + .lijst { font-size: 1.1em; gap: 10px 28px; }
.lijst { display: grid; grid-template-columns: minmax(220px, 0.6fr) 1fr; gap: 14px 28px; font-size: 1.2em; margin: 0; }
.lijst dt { font-weight: 600; }
.lijst dd { margin: 0; }
.opbouw { display: grid; grid-template-columns: 1fr auto 1fr auto 1fr auto 1fr; gap: 0 0.8em; align-items: start; font-size: 0.88em; }
.opbouw-pijl { align-self: center; font-size: 1.8em; opacity: 0.45; }
.kolom { display: flex; flex-direction: column; gap: 0.55em; }
.kolom h3 { display: flex; align-items: center; gap: 0.5em; margin: 0 0 0.2em; font-size: 1.05em; }
.kolom .nr { width: 1.6em; height: 1.6em; border-radius: 50%; display: inline-grid; place-items: center; font-size: 0.85em; background: var(--primitives-color-accent-100, #dfe8f3); color: var(--primitives-color-accent-700, #154273); }
.blok { display: flex; flex-direction: column; gap: 0.2em; padding: 0.55em 0.75em; border-radius: 8px; border: 1.5px solid var(--primitives-color-neutral-300, #c8ccd2); background: var(--primitives-color-neutral-100, #f2f4f7); line-height: 1.3; }
.blok small { font-size: 0.9em; opacity: 0.85; }
.blokkop { display: flex; justify-content: space-between; gap: 0.5em; }
.aantal { font-variant-numeric: tabular-nums; font-weight: 600; opacity: 0.7; }
.blok.a, .sleutel.a { border-color: #2f6fb3; }
.blok.b, .sleutel.b { border-color: #d0811b; }
.blok.klaar, .sleutel.klaar { border-color: #2e7d4f; }
.blok.deels, .sleutel.deels { border-color: #d0811b; }
.blok.tegen { border-color: #2f6fb3 #d0811b #d0811b #2f6fb3; }
.conclusie { margin: 1.2em 0 0; font-size: 1.1em; display: flex; flex-wrap: wrap; align-items: center; gap: 0.6em; }
.sleutel { font-size: 0.75em; padding: 0.1em 0.6em; border: 1.5px solid; border-radius: 4px; background: var(--primitives-color-neutral-100, #f2f4f7); }
.bediening { display: flex; align-items: center; gap: 12px; margin-top: 16px; }
.stippen { flex: 1; display: flex; justify-content: center; gap: 8px; }
.stippen button { all: unset; cursor: pointer; width: 10px; height: 10px; border-radius: 50%; background: var(--primitives-color-neutral-300, #ccc); }
.stippen button.actief { background: var(--primitives-color-accent-600, #154273); }
.hint { font-size: 0.85em; text-align: center; }
</style>
