<script setup>
import { computed } from 'vue';
import { KORT } from '../lib/wet.js';
import { besluitSoorten, haaktOp } from '../lib/besluit.js';

// De YAML van één artikel zoals hij in het regelwerk staat, vanaf
// machine_readable. Regels die naar een ander artikel wijzen, krijgen een
// kleur en een knop naar dat artikel:
//
//  - binding:   input.source.output (en regulation) → het artikel dat die uitvoer maakt;
//  - delegatie: implements (law + article) → de open term, en omgekeerd;
//  - hook:      produces.legal_character → de artikelen die erop haken, en omgekeerd.
const props = defineProps({
  wetten: { type: Array, required: true },
  wet: { type: Object, required: true },
  artikel: { type: Object, required: true },
});
const emit = defineEmits(['kies']);

const label = (w, nr) => `${KORT[w] ?? w} ${nr}`;

// Indexen over alle geladen regelwerken.
const index = computed(() => {
  const maakt = {}; // `${wet}#${output}` -> artikel
  const vult = {}; // `${wet}#${art}#${term}` -> [{wet, nr}]
  const haakt = {}; // legal_character -> [{wet, nr}]
  const besluit = {}; // legal_character -> [{wet, nr}]
  for (const w of props.wetten) {
    for (const a of w.doc.articles ?? []) {
      const mr = a.machine_readable;
      if (!mr) continue;
      const nr = String(a.number);
      for (const o of mr.execution?.output ?? []) maakt[`${w.id}#${o.name}`] = nr;
      for (const i of mr.implements ?? []) (vult[`${i.law}#${i.article}#${i.open_term}`] ??= []).push({ wet: w.id, nr });
      for (const h of mr.hooks ?? []) if (haaktOp(h.applies_to)) (haakt[haaktOp(h.applies_to)] ??= []).push({ wet: w.id, nr });
      for (const lc of besluitSoorten(mr.execution?.produces)) (besluit[lc] ??= []).push({ wet: w.id, nr });
    }
  }
  return { maakt, vult, haakt, besluit };
});

// Het stuk van het bestand voor dit artikel, vanaf machine_readable.
const regels = computed(() => {
  const bron = props.wet.bron ?? '';
  const nr = String(props.artikel.number).replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  const begin = bron.search(new RegExp(`^  - number: '?${nr}'?$`, 'm'));
  if (begin < 0) return [];
  const rest = bron.slice(begin + 1);
  const volgende = rest.search(/^  - number: /m);
  const stuk = bron.slice(begin, volgende < 0 ? bron.length : begin + 1 + volgende);
  const mr = stuk.indexOf('    machine_readable:');
  if (mr < 0) return [];
  return stuk.slice(mr).replace(/\s+$/, '').split('\n').map((r) => r.replace(/^ {4}/, ''));
});

// Per regel: soort verwijzing en waarheen.
const regelsMet = computed(() => {
  const { maakt, vult, haakt, besluit } = index.value;
  const mr = props.artikel.machine_readable ?? {};
  const eigen = props.wet.id;
  const uit = [];
  let blok = null; // 'source' | 'implements' | 'produces' | 'hooks' | 'open_terms'
  let blokInspring = -1;
  let regulation = null;
  let law = null;
  let openTerm = null;
  for (const tekst of regels.value) {
    const inspring = tekst.search(/\S/);
    const sleutel = tekst.trim().replace(/^- /, '').split(':')[0];
    if (inspring >= 0 && inspring <= blokInspring && !(blok === 'implements' && tekst.trim().startsWith('- '))) {
      blok = null;
      blokInspring = -1;
    }
    if (['source', 'implements', 'produces', 'hooks', 'open_terms'].includes(sleutel) && tekst.trim().endsWith(':')) {
      blok = sleutel;
      blokInspring = inspring;
      regulation = null;
    }
    const r = { tekst, soort: null, naar: [] };
    const waarde = tekst.split(': ').slice(1).join(': ').replace(/^'|'$/g, '').trim();
    if (blok === 'source') {
      r.soort = 'binding';
      if (sleutel === 'regulation') regulation = waarde;
      if (sleutel === 'output') {
        const w = regulation ?? eigen;
        const doel = maakt[`${w}#${waarde}`];
        if (doel) r.naar.push({ wet: w, nr: doel, tekst: `uitvoer van ${label(w, doel)}` });
      }
    } else if (blok === 'implements') {
      r.soort = 'delegatie';
      if (sleutel === 'law') law = waarde;
      if (sleutel === 'open_term' && law) {
        const imp = (mr.implements ?? []).find((i) => i.law === law && i.open_term === waarde);
        if (imp) r.naar.push({ wet: law, nr: String(imp.article), tekst: `open term in ${label(law, imp.article)}` });
      }
    } else if (blok === 'open_terms') {
      if (sleutel === 'id') openTerm = waarde;
      const vullers = vult[`${eigen}#${props.artikel.number}#${openTerm}`] ?? [];
      if (vullers.length) {
        r.soort = 'delegatie';
        if (sleutel === 'id') for (const v of vullers) r.naar.push({ ...v, tekst: `ingevuld door ${label(v.wet, v.nr)}` });
      }
    } else if (blok === 'produces') {
      r.soort = 'hook';
      if (sleutel === 'legal_character') for (const h of haakt[waarde] ?? []) r.naar.push({ ...h, tekst: `hook ${label(h.wet, h.nr)}` });
    } else if (blok === 'hooks') {
      r.soort = 'hook';
      if (sleutel === 'legal_character') for (const b of besluit[waarde] ?? []) r.naar.push({ ...b, tekst: `haakt aan op ${label(b.wet, b.nr)}` });
    }
    uit.push(r);
  }
  return uit;
});
const telling = computed(() => ({
  binding: regelsMet.value.filter((r) => r.soort === 'binding' && r.naar.length).length,
  delegatie: regelsMet.value.filter((r) => r.soort === 'delegatie' && r.naar.length).length,
  hook: regelsMet.value.reduce((n, r) => n + (r.soort === 'hook' ? r.naar.length : 0), 0),
}));
</script>

<template>
  <div v-if="regels.length" class="yaml">
    <div class="legenda">
      <span><i class="binding"></i> binding <small>source</small> ({{ telling.binding }})</span>
      <span><i class="delegatie"></i> delegatie <small>implements, open_terms</small> ({{ telling.delegatie }})</span>
      <span><i class="hook"></i> hook <small>produces, hooks</small> ({{ telling.hook }})</span>
    </div>
    <pre><code><span v-for="(r, n) in regelsMet" :key="n" :class="['regel', r.soort]"><span class="nr">{{ n + 1 }}</span><span class="t">{{ r.tekst || ' ' }}</span><button v-for="d in r.naar" :key="d.wet + d.nr + d.tekst" type="button" class="naar" @click="emit('kies', d)">→ {{ d.tekst }}</button>
</span></code></pre>
  </div>
  <p v-else class="muted">Dit artikel is (nog) niet uitvoerbaar gemaakt: er staat alleen de tekst.</p>
</template>

<style scoped>
.legenda { display: flex; flex-wrap: wrap; gap: 14px; font-size: 0.8em; margin-bottom: 8px; }
.legenda i { display: inline-block; width: 12px; height: 12px; border-radius: 3px; vertical-align: -1px; margin-right: 4px; }
.legenda small { color: var(--semantics-content-secondary-color, #667); font-family: ui-monospace, monospace; }
pre { margin: 0; max-height: 70vh; overflow: auto; font-size: 0.78rem; line-height: 1.5; background: var(--primitives-color-neutral-50, #f7f8fa); border-radius: 8px; padding: 8px 0; }
.regel { display: block; padding: 0 10px 0 0; white-space: pre; }
.nr { display: inline-block; width: 3em; text-align: right; padding-right: 10px; color: var(--primitives-color-neutral-400, #aab); user-select: none; }
.binding, i.binding { background: color-mix(in srgb, #154273 12%, transparent); }
.delegatie, i.delegatie { background: color-mix(in srgb, #c27400 16%, transparent); }
.hook, i.hook { background: color-mix(in srgb, #6b3fa0 15%, transparent); }
.naar { all: unset; cursor: pointer; margin-left: 12px; padding: 0 8px; border-radius: 10px; font-family: system-ui, sans-serif; font-size: 0.72rem; background: var(--primitives-color-accent-600, #154273); color: white; }
.regel.delegatie .naar { background: #a86400; }
.regel.hook .naar { background: #6b3fa0; }
.naar:hover { filter: brightness(1.15); }
</style>
