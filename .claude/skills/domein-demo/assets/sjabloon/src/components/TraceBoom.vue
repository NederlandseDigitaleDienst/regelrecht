<script setup>
import { computed, ref } from 'vue';
import { herkomst, mens } from '../lib/wet.js';
import { useWetten } from '../engine/useWetten.js';

// Eén knoop uit de trace van de engine, recursief. Elke knoop toont wat er
// berekend werd, met welke uitkomst, en bij een actie het artikel en lid
// waarop de berekening rust. Waar de engine een ander regelwerk in gaat,
// staat erbij of dat wet- en regelgeving is of uitvoeringsbeleid; alles wat
// uit het beleid komt, heeft een gele lijn.
defineOptions({ name: 'TraceBoom' });
const props = defineProps({ knoop: { type: Object, required: true }, diepte: { type: Number, default: 0 }, ouderWet: { type: String, default: null } });
const { wet } = useWetten();
const wetId = computed(() => props.knoop.anchor?.law_id ?? props.ouderWet);
const bron = computed(() => herkomst(wet(wetId.value)));
const wisselt = computed(() => bron.value && wetId.value !== props.ouderWet);
const ouderIsBeleid = computed(() => herkomst(wet(props.ouderWet))?.soort === 'beleid');
// Zit er verderop in deze tak beleid? Dan klapt de tak vanzelf open tot daar,
// zodat je de overgang van wet naar beleid niet hoeft te zoeken.
const naarBeleid = (k) => (k.children ?? []).some((c) => (c.anchor?.law_id && herkomst(wet(c.anchor.law_id))?.soort === 'beleid') || naarBeleid(c));
const leidtNaarBeleid = computed(() => bron.value?.soort !== 'beleid' && naarBeleid(props.knoop));
const open = ref(props.diepte < 2 || leidtNaarBeleid.value);

const kinderen = computed(() => props.knoop.children ?? []);

const SOORT = { article: 'artikel', action: 'uitkomst', operation: 'bewerking', resolve: 'opzoeken', cross_law: 'ander regelwerk', open_term: 'open term', open_term_resolution: 'open term', cross_law_reference: 'ander regelwerk', cached: 'eerder berekend', delegation: 'delegatie' };
function waarde(v) {
  if (v === true) return 'ja';
  if (v === false) return 'nee';
  if (v === null || v === undefined) return '';
  return typeof v === 'object' ? JSON.stringify(v) : String(v);
}
const label = computed(() => {
  const k = props.knoop;
  if (k.node_type === 'operation') return k.name;
  return mens(String(k.name ?? '').replace(/^\$/, '').toLowerCase().replace(/^[a-z0-9_]+#/, ''));
});
const isFout = computed(() => /failed|Error in|Untranslatable/i.test(props.knoop.message ?? ''));
</script>

<template>
  <li class="knoop" :class="[bron?.soort, { overgang: wisselt && diepte > 0 }]">
    <div v-if="wisselt && bron.soort === 'beleid'" class="grens beleid">Uitvoeringsbeleid · {{ bron.kort }}<span>vanaf hier rekent de engine met beleid, niet met de wet</span></div>
    <div v-else-if="wisselt && diepte > 0 && ouderIsBeleid" class="grens wet">Terug in {{ bron.label === 'besluit' ? 'het besluit' : 'de wet' }} · {{ bron.kort }}<span>het beleid leest hier een uitkomst van de wet</span></div>
    <button type="button" class="kop" :class="{ leeg: !kinderen.length }" @click="open = !open">
      <span class="pijl">{{ kinderen.length ? (open ? '▾' : '▸') : '·' }}</span>
      <span class="soort">{{ SOORT[knoop.node_type] ?? knoop.node_type }}</span>
      <span v-if="wisselt" class="herkomst" :class="bron.soort" :title="bron.label">{{ bron.soort === 'beleid' ? 'beleid' : bron.label }} · {{ bron.kort }}</span>
      <span class="naam">{{ label }}</span>
      <span v-if="'result' in knoop" class="chip" :class="knoop.result === true ? 'ok' : knoop.result === false ? 'nee' : ''">{{ waarde(knoop.result) }}</span>
      <span v-if="isFout" class="chip nee">fout</span>
      <a v-if="knoop.anchor?.url" class="bron" :href="knoop.anchor.url" target="_blank" rel="noopener" @click.stop>
        art. {{ knoop.anchor.article }}<template v-if="knoop.legal_basis?.paragraph"> lid {{ knoop.legal_basis.paragraph }}</template>
      </a>
    </button>
    <div v-if="open && (knoop.legal_basis?.explanation || (knoop.message && knoop.node_type !== 'action'))" class="uitleg">
      <div v-if="knoop.legal_basis?.explanation">{{ knoop.legal_basis.explanation }}</div>
      <div v-else class="mono muted">{{ knoop.message }}</div>
    </div>
    <ul v-if="open && kinderen.length">
      <TraceBoom v-for="(c, i) in kinderen" :key="c.node_id ?? i" :knoop="c" :diepte="diepte + 1" :ouder-wet="wetId" />
    </ul>
  </li>
</template>

<style scoped>
ul { list-style: none; margin: 0; padding-left: 18px; border-left: 1px dashed var(--primitives-color-neutral-300, #ccc); }
.knoop { margin: 2px 0; }
.kop { all: unset; cursor: pointer; display: flex; gap: 6px; align-items: baseline; flex-wrap: wrap; }
.kop.leeg { cursor: default; }
.pijl { width: 12px; color: var(--primitives-color-neutral-500, gray); }
.soort { font-size: 0.75em; text-transform: uppercase; letter-spacing: 0.04em; color: var(--primitives-color-neutral-600, gray); }
.naam { font-weight: 500; }
.bron { font-size: 0.8em; }
.herkomst { font-size: 0.75em; padding: 0 6px; border-radius: 4px; white-space: nowrap; }
.herkomst.wet { background: var(--primitives-color-accent-100, #dbe7f3); color: #0e3d7e; }
.herkomst.beleid { background: #fff1cc; color: #6b4b00; }
.knoop.beleid.overgang { background: #fff8e0; border: 1.5px solid #e0a100; border-radius: 6px; padding: 4px 6px 4px 8px; margin: 6px 0; color: #2b1d00; }
.knoop.wet.overgang { background: var(--semantics-surfaces-base-background-color, white); border: 1.5px solid var(--primitives-color-accent-600, #154273); border-radius: 6px; padding: 4px 6px 4px 8px; margin: 6px 0; color: var(--semantics-content-color, inherit); }
.knoop.overgang:not(.beleid):not(.wet) { }
.grens { font-size: 0.8em; font-weight: 700; text-transform: uppercase; letter-spacing: 0.04em; margin-bottom: 2px; }
.grens span { font-weight: 400; text-transform: none; letter-spacing: 0; margin-left: 8px; }
.grens.beleid { color: #6b4b00; }
.grens.wet { color: #0e3d7e; }
@media (prefers-color-scheme: dark) {
  .herkomst.wet { background: #1d3557; color: #cce3fd; }
  .herkomst.beleid { background: #4a3a0a; color: #f5dc8f; }
  .knoop.beleid.overgang { background: #33290a; color: #f5e9c4; }
  .grens.beleid { color: #f5dc8f; }
  .grens.wet { color: #9dc8f7; }
}
.uitleg { margin: 2px 0 4px 18px; font-size: 0.85em; max-width: 70ch; }
</style>
