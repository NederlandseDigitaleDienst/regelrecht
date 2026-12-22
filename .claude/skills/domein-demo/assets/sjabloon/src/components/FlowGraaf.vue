<script setup>
import { computed, nextTick, ref, watch } from 'vue';
import { VueFlow, Handle, Position, useVueFlow } from '@vue-flow/core';
import { Background } from '@vue-flow/background';
import '@vue-flow/core/dist/style.css';
import '@vue-flow/core/dist/theme-default.css';
import { useWetten } from '../engine/useWetten.js';
import { bouwFlow } from '../lib/flowGraaf.js';
import { mens } from '../lib/wet.js';
import { REGELING } from '../data/regeling.js';
const ORG_KORT = REGELING.organisatie?.kort ?? 'oordeel';

// De graaf zoals in de RegelRecht-demo (vue-flow), met een kader per artikel.
// Eén klik op een kader: dat artikel en wat ermee in verband staat blijft
// helder, de rest dimt. Dubbelklik op een kader: de tekst van het artikel
// opent. Dubbelklik naast de kaders: alles weer zichtbaar; één klik ernaast
// doet niets, zodat je kunt schuiven zonder je keuze kwijt te raken.
// Een begrip binnen een kader: één klik licht het uit en toont de hele naam
// als die was afgekapt, zonder de artikelen eromheen te dimmen; dubbelklik
// opent de tekst van het artikel met het begrip erin gearceerd.
// `actief`: de artikelen van de stap waar het portaal is; de rest dimt en de
// graaf zoomt erop in. `compact`: zonder schakelaars, lager, voor in het portaal.
const props = defineProps({ gekozen: { type: String, default: null }, actief: { type: Array, default: null }, compact: { type: Boolean, default: false }, vol: { type: Boolean, default: false }, vrij: { type: Number, default: 0 }, punten: { type: Array, default: null }, flowId: { type: String, default: 'artikel-graaf' } });
const emit = defineEmits(['kies', 'los']);
const { wetten } = useWetten();
const stand = ref('keten');
const toon = ref({ binding: true, delegatie: true, verwijzing: true, hook: true });
const graaf = computed(() => bouwFlow(wetten.value, stand.value, toon.value));
const { fitView, zoomIn, zoomOut, setViewport, dimensions } = useVueFlow(props.flowId);
const art = (id) => id.split('|')[0];
const focus = ref(null); // het aangeklikte artikel
const begrip = ref(null); // het aangeklikte begrip (id van de rij in het kader)
const buren = computed(() => {
  if (!focus.value) return null;
  const set = new Set([focus.value]);
  for (const e of graaf.value.edges) {
    if (art(e.source) === focus.value) set.add(art(e.target));
    if (art(e.target) === focus.value) set.add(art(e.source));
  }
  return set;
});
const licht = computed(() => buren.value ?? (props.actief?.length ? new Set(props.actief) : null));
const dof = (nodeId) => licht.value && !licht.value.has(nodeId.split('|')[0]);

const nodes = computed(() => graaf.value.nodes.map((n) => {
  if (n.type === 'item' && n.id === begrip.value) return { ...n, zIndex: 3000, data: { ...n.data, licht: true, uitgeklapt: true }, style: dof(n.id) ? { ...n.style, opacity: 1 } : n.style };
  const m = n.type === 'artikel' ? { ...n, data: { ...n.data, gekozen: n.id === props.gekozen || n.id === focus.value, actief: !!licht.value?.has(n.id) } }
    : n.type === 'item' && props.punten?.includes(n.data.naam) && licht.value?.has(n.id.split('|')[0]) ? { ...n, data: { ...n.data, licht: true } } : n;
  return dof(n.id) ? { ...m, style: { ...m.style, opacity: 0.22 } } : m;
}));
const edges = computed(() =>
  graaf.value.edges.map((e) => {
    if (focus.value) return { ...e, style: { ...e.style, opacity: art(e.source) === focus.value || art(e.target) === focus.value ? 1 : 0.08 } };
    if (licht.value) return { ...e, style: { ...e.style, opacity: dof(e.source) && dof(e.target) ? 0.08 : dof(e.source) || dof(e.target) ? 0.45 : 1 } };
    const raakt = props.gekozen && (e.source.startsWith(props.gekozen) || e.target.startsWith(props.gekozen));
    return { ...e, style: { ...e.style, opacity: props.gekozen && !raakt ? 0.15 : 1 } };
  }),
);
const kies = (node) => { focus.value = art(node.id); begrip.value = node.type === 'item' ? node.id : null; };
// Klik op een begrip: alleen dat begrip, de uitlichting van artikelen blijft zoals ze was.
const klik = ({ node }) => { if (node.type === 'item') begrip.value = begrip.value === node.id ? null : node.id; else kies(node); };
const dubbelklik = ({ node }) => { kies(node); emit('kies', art(node.id), node.type === 'item' ? node.data.naam : null); };
// Eén afhandeling voor elke dubbelklik in de graaf. De eerste klik tekent de
// kaders opnieuw, waardoor de browser de dubbelklik niet meer bij het kader
// zelf aflevert; daarom kijken we wat er op die plek staat.
function dubbelklikErnaast(e) {
  const op = document.elementFromPoint(e.clientX, e.clientY) ?? e.target;
  if (op.closest('.graph-zoom, .graaf-legenda')) return;
  const id = op.closest('.vue-flow__node')?.dataset.id;
  const node = id && graaf.value.nodes.find((n) => n.id === id);
  if (node) return dubbelklik({ node });
  if (focus.value) { focus.value = null; begrip.value = null; emit('los'); }
}
// Zet de uitgelichte artikelen in beeld. `vrij` is de breedte rechts die een
// paneel afdekt: de artikelen komen in het deel dat zichtbaar blijft.
let zoomWacht = null;
const zoomOpActief = (wacht = 60) => { clearTimeout(zoomWacht); zoomWacht = setTimeout(() => {
  const ks = graaf.value.nodes.filter((n) => n.type === 'artikel' && (!licht.value || licht.value.has(n.id)));
  const B = dimensions.value.width - props.vrij;
  const H = dimensions.value.height;
  if (!ks.length || B < 120 || !H) return fitView({ padding: 0.1, duration: 400 });
  const x0 = Math.min(...ks.map((n) => n.position.x));
  const y0 = Math.min(...ks.map((n) => n.position.y));
  const x1 = Math.max(...ks.map((n) => n.position.x + parseFloat(n.style.width)));
  const y1 = Math.max(...ks.map((n) => n.position.y + parseFloat(n.style.height)));
  const zoom = Math.max(0.05, Math.min(0.9, (B - 60) / (x1 - x0), (H - 130) / (y1 - y0)));
  setViewport({ x: B / 2 - ((x0 + x1) / 2) * zoom, y: (H - 40) / 2 - ((y0 + y1) / 2) * zoom, zoom }, { duration: 400 });
}, wacht); };
watch(() => `${(props.actief ?? []).join(',')}|${props.vrij}`, () => zoomOpActief());
// Na een klik even wachten met inzoomen: anders schuift het kader weg onder de tweede klik van een dubbelklik.
watch(focus, () => zoomOpActief(380));
// Volgt het portaal een andere stap of een ander veld, dan gaat de eigen keuze los.
watch(() => (props.actief ?? []).join(','), () => { focus.value = null; begrip.value = null; });
watch(stand, async () => {
  await nextTick();
  setTimeout(() => fitView({ padding: 0.1 }), 50);
});
</script>

<template>
  <div v-if="!compact && !vol" class="bovenbalk">
    <nldd-segmented-control width="fit-content" :value="stand" accessible-label="Welke artikelen" @change="stand = $event.detail?.value ?? stand">
      <nldd-segmented-control-item value="keten" text="De keten"></nldd-segmented-control-item>
      <nldd-segmented-control-item value="stelsel" text="Het hele stelsel"></nldd-segmented-control-item>
    </nldd-segmented-control>
    <nldd-switch-field :label="`Binding (${graaf.tellingen.binding})`" :checked="toon.binding || undefined" @change="toon = { ...toon, binding: $event.detail.checked }"></nldd-switch-field>
    <nldd-switch-field :label="`Delegatie (${graaf.tellingen.delegatie})`" :checked="toon.delegatie || undefined" @change="toon = { ...toon, delegatie: $event.detail.checked }"></nldd-switch-field>
    <nldd-switch-field :label="`Hook (${graaf.tellingen.hook})`" :checked="toon.hook || undefined" @change="toon = { ...toon, hook: $event.detail.checked }"></nldd-switch-field>
    <nldd-switch-field :label="`Verwijzing in de tekst (${graaf.tellingen.verwijzing})`" :checked="toon.verwijzing || undefined" @change="toon = { ...toon, verwijzing: $event.detail.checked }"></nldd-switch-field>
    <span class="muted klein">{{ graaf.tellingen.artikelen }} artikelen</span>
  </div>
  <div :class="['graph-canvas', { 'graph-canvas--compact': compact, 'graph-canvas--vol': vol }]" @dblclick="dubbelklikErnaast">
    <VueFlow :id="flowId" @pane-ready="(actief?.length || vrij) ? zoomOpActief() : fitView({ padding: 0.1 })" :nodes="nodes" :edges="edges" :min-zoom="0.05" :max-zoom="2" fit-view-on-init :nodes-connectable="false" :zoom-on-double-click="false" @node-click="klik">
      <template #node-artikel="{ data }">
        <div :class="['graph-law', { 'graph-law--selected': data.gekozen, 'graph-law--actief': data.actief, 'graph-law--tekst': !data.uitvoerbaar, 'graph-law--extra': data.extra, 'graph-law--beleid': data.beleid }]">
          <Handle type="target" :position="Position.Left" />
          <div class="graph-law__header">
            <div class="graph-law__title">
              <span class="graph-law__name">{{ data.label }}</span>
              <span class="graph-law__service">{{ data.sub }}</span>
            </div>
            <span v-if="data.laag" :class="['graph-law__laag', data.beleid ? 'beleid' : 'wet']">{{ data.beleid ? 'uitvoeringsbeleid' : data.laag }}</span>
          </div>
          <Handle type="source" :position="Position.Right" />
        </div>
      </template>
      <template #node-vak="{ data }">
        <div :class="['graph-box', `graph-box--${data.soort}`]"><span class="graph-box__label">{{ data.label }}</span></div>
      </template>
      <template #node-item="{ data }">
        <div :class="['graph-item', `graph-item--${data.soort}`, { 'graph-item--licht': data.licht, 'graph-item--uitgeklapt': data.uitgeklapt }]" :title="data.naam">
          <Handle v-if="data.soort === 'invoer' || data.soort === 'open'" type="target" :position="Position.Left" />
          <span class="graph-item__name">{{ mens(data.naam) }}</span>
          <span v-if="data.perGeval" class="graph-item__value">{{ ORG_KORT }}</span>
          <Handle v-if="data.soort === 'uitvoer'" type="source" :position="Position.Right" />
        </div>
      </template>
      <Background />
    </VueFlow>
    <nldd-button-bar class="graph-zoom" appearance="neutral-tinted">
      <nldd-icon-button icon="plus" text="Inzoomen" @click="zoomIn()"></nldd-icon-button>
      <nldd-icon-button icon="minus" text="Uitzoomen" @click="zoomOut()"></nldd-icon-button>
      <nldd-icon-button icon="expand" text="Passend maken" @click="vrij ? zoomOpActief() : fitView({ padding: 0.1 })"></nldd-icon-button>
    </nldd-button-bar>
    <div :class="['graaf-legenda', { 'graaf-legenda--staand': vol }]">
      <span><i class="k wet"></i> wet of besluit</span>
      <span><i class="k beleid"></i> uitvoeringsbeleid</span>
      <span><i class="l binding"></i> binding: leest een uitvoer</span>
      <span><i class="l delegatie"></i> delegatie: vult een open term in</span>
      <span><i class="l hook"></i> hook: haakt aan op het besluit</span>
      <span><i class="l verwijzing"></i> verwijzing in de tekst</span>
    </div>
  </div>
</template>

<style>
.graph-canvas { position: relative; height: 72vh; border-radius: 12px; overflow: hidden; background: var(--semantics-surfaces-tinted-background-color, #f4f6f9); }
.graph-zoom { position: absolute; left: 12px; bottom: 12px; z-index: 5; }
.graph-canvas .vue-flow__node { cursor: default; }
.graph-canvas .vue-flow__node-artikel, .graph-canvas .vue-flow__node-item { cursor: pointer; }
.graph-law { width: 100%; height: 100%; box-sizing: border-box; border: 1.5px solid var(--primitives-color-donkerblauw-600, #154273); background: var(--semantics-surfaces-base-background-color, white); color: var(--semantics-content-color, #111); border-radius: 12px; }
.graph-law--tekst { border-style: dashed; border-color: var(--primitives-color-coolgray-400, #9aa); }
.graph-law--extra { opacity: 0.85; }
.graph-law--beleid { border-color: #c27400; border-width: 2.5px; }
.graph-law--beleid .graph-law__header { background: #fff1cc; color: #4a3500; border-radius: 9px 9px 0 0; }
.graph-law--beleid .graph-law__service { color: #6b4b00; }
.graph-law--actief { box-shadow: 0 0 0 4px color-mix(in srgb, var(--primitives-color-lintblauw-750, #2a6fb0) 55%, transparent); }
.graph-law--beleid.graph-law--actief { box-shadow: 0 0 0 4px #e0a100; }
.graph-law__header { justify-content: space-between; }
.graph-law__laag { flex: none; font-size: 0.65rem; font-weight: 600; text-transform: uppercase; letter-spacing: 0.04em; padding: 1px 6px; border-radius: 4px; }
.graph-law__laag.wet { background: var(--primitives-color-accent-100, #dbe7f3); color: #0e3d7e; }
.graph-law__laag.beleid { background: #e0a100; color: #2b1d00; }
.graph-canvas--compact { height: 44vh; }
.graph-canvas--vol { height: 100%; border-radius: 0; }
.graaf-legenda.graaf-legenda--staand { right: auto; left: 12px; bottom: 60px; flex-direction: column; gap: 3px; }
.graaf-legenda .k { display: inline-block; width: 12px; height: 12px; border-radius: 3px; vertical-align: middle; margin-right: 4px; border: 2px solid; }
.graaf-legenda .k.wet { border-color: var(--primitives-color-donkerblauw-600, #154273); }
.graaf-legenda .k.beleid { border-color: #c27400; background: #fff1cc; }
.graph-law--selected { box-shadow: 0 0 0 3px color-mix(in srgb, var(--primitives-color-lintblauw-750, #2a6fb0) 40%, transparent); }
.graph-law__header { display: flex; align-items: center; gap: 8px; padding: 8px 12px; }
.graph-law__title { display: flex; flex-direction: column; min-width: 0; }
.graph-law__name { font-weight: 600; font-size: 0.9375rem; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.graph-law__service { font-size: 0.75rem; color: var(--semantics-content-secondary-color, #667); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.graph-box { width: 100%; height: 100%; box-sizing: border-box; border: 1px solid var(--primitives-color-donkerblauw-300, #a9bfd6); background: var(--semantics-surfaces-tinted-background-color, #f4f6f9); border-radius: 8px; }
.graph-box--open { border-color: #e0b066; }
.graph-box__label { display: block; padding: 4px 8px 0; font-size: 0.7rem; font-weight: 600; text-transform: uppercase; letter-spacing: 0.04em; color: var(--primitives-color-donkerblauw-700, #154273); }
.graph-item { width: 100%; height: 100%; box-sizing: border-box; display: flex; align-items: center; justify-content: space-between; gap: 8px; padding: 0 8px; border: 1px solid var(--semantics-dividers-color, #dde); background: color-mix(in srgb, var(--semantics-content-color, #111) 7%, var(--semantics-surfaces-base-background-color, white)); border-radius: 6px; font-size: 0.78rem; }
.graph-item--licht { border: 2px solid #ffd24d; background: #ffd24d; color: #1a1200; font-weight: 700; box-shadow: 0 0 0 4px color-mix(in srgb, #ffd24d 40%, transparent); }
.graph-item--uitgeklapt { width: max-content; min-width: 100%; }
.graph-item--uitgeklapt .graph-item__name { overflow: visible; }
.graph-item__name { white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.graph-item__value { flex: none; font-weight: 600; font-size: 0.7rem; color: #8a5300; }
.graph-item .vue-flow__handle, .graph-law .vue-flow__handle { width: 7px; height: 7px; min-width: 0; min-height: 0; background: var(--primitives-color-donkerblauw-600, #154273); border: 0; }
.graph-law > .vue-flow__handle { opacity: 0.4; }
.graaf-legenda { position: absolute; right: 12px; bottom: 12px; z-index: 5; display: flex; gap: 14px; font-size: 0.8em; padding: 6px 10px; border-radius: 8px; background: var(--semantics-surfaces-base-background-color, white); }
.graaf-legenda .l { display: inline-block; width: 22px; height: 0; border-top: 2px solid; vertical-align: middle; margin-right: 4px; }
.graaf-legenda .l.binding { border-color: var(--primitives-color-accent-600, #154273); }
.graaf-legenda .l.delegatie { border-color: #c27400; }
.graaf-legenda .l.hook { border-color: #6b3fa0; }
.graaf-legenda .l.verwijzing { border-color: #999; border-top-style: dashed; }
.bovenbalk { display: flex; gap: 20px; align-items: center; flex-wrap: wrap; margin: 16px 0 12px; }
</style>
