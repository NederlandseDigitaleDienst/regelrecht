<script setup>
import { doorTekst } from '../lib/afweging.js';
// Het besluit als brief aan de aanvrager. Is het een beschikking en geldt de
// Awb, dan zoals de Awb het vraagt: het besluit, de motivering met het
// voorschrift waarop het berust (3:46, 3:47), en waar, bij wie en binnen welke
// termijn bezwaar kan (3:45, 6:7, 6:8, 7:1). Alleen de motivering past de
// behandelaar aan; de rest volgt uit de engine en uit REGELING in data/regeling.js.
const props = defineProps({
  brief: { type: Object, required: true },
  bewerken: { type: Boolean, default: false },
});
const emit = defineEmits(['motivering']);
const alinea = (t) => String(t ?? '').split(/\n{2,}/).filter((x) => x.trim());
</script>

<template>
  <article class="brief">
    <header class="briefkop">
      <div>
        <strong>{{ brief.van }}</strong>
        <div v-if="brief.afdeling" class="muted klein">{{ brief.afdeling }}</div>
      </div>
      <dl class="briefmeta klein">
        <div><dt>Aan</dt><dd>{{ brief.aan }}</dd></div>
        <div><dt>Datum</dt><dd>{{ brief.datum }}</dd></div>
        <div><dt>Kenmerk</dt><dd class="mono">{{ brief.kenmerk }}</dd></div>
        <div><dt>Onderwerp</dt><dd>{{ brief.onderwerp }}</dd></div>
      </dl>
    </header>

    <p>Geachte heer, mevrouw,</p>
    <p>{{ brief.inleiding }}</p>

    <h4>Besluit <span v-if="brief.artikel" class="chip">{{ brief.artikel }}</span></h4>
    <p v-for="(t, i) in alinea(brief.besluit)" :key="'b' + i">{{ t }}</p>

    <h4>Waarom wij zo beslissen <span v-if="brief.awb" class="chip hook">Awb 3:46</span></h4>
    <nldd-multi-line-text-field v-if="bewerken" :value="brief.motivering" rows="7" resize="vertical" width="100%" accessible-label="Motivering" @input="emit('motivering', $event.target?.value ?? $event.detail?.value ?? '')"></nldd-multi-line-text-field>
    <template v-else><p v-for="(t, i) in alinea(brief.motivering)" :key="'m' + i">{{ t }}</p></template>
    <p v-if="brief.grondslag">{{ brief.grondslag }}</p>

    <template v-if="brief.afweging?.length">
      <h4>Hoe wij tot dit besluit kwamen</h4>
      <p>Hieronder staat stap voor stap wat wij hebben nagegaan, wat de uitkomst was, op welk artikel dat rust en waar het uit volgt.</p>
      <ul class="afweging">
        <li v-for="r in brief.afweging" :key="r.tekst + r.artikel">
          {{ r.tekst }}: <strong>{{ r.antwoord }}</strong>.
          <span class="muted klein">{{ doorTekst(brief.org)[r.door] }}, {{ r.artikel }}</span>
        </li>
      </ul>
    </template>

    <template v-if="brief.bezwaar">
      <h4>Bent u het niet eens met dit besluit? <span class="chip hook">Awb 6:7</span> <span class="chip hook">Awb 6:8</span></h4>
      <p v-for="(t, i) in alinea(brief.bezwaar)" :key="'z' + i">{{ t }}</p>
    </template>

    <p>Met vriendelijke groet,</p>
    <p>{{ brief.van }}<br /><span class="muted">namens deze, de behandelaar</span></p>
  </article>
</template>

<style scoped>
.brief { padding: 20px 22px; border-radius: 10px; background: var(--semantics-surfaces-base-background-color, white); border: 1px solid var(--primitives-color-neutral-200, #ddd); line-height: 1.5; }
.brief p { margin: 0 0 10px; }
.brief h4 { margin: 16px 0 6px; font-size: 0.95em; display: flex; align-items: center; gap: 6px; flex-wrap: wrap; }
.brief h4 .chip { font-weight: 400; margin: 0; }
.briefkop { display: flex; justify-content: space-between; gap: 16px; flex-wrap: wrap; margin-bottom: 16px; padding-bottom: 12px; border-bottom: 1px solid var(--primitives-color-neutral-200, #ddd); }
.briefmeta { margin: 0; display: grid; grid-template-columns: auto 1fr; gap: 2px 12px; }
.briefmeta div { display: contents; }
.briefmeta dt { color: var(--semantics-content-secondary-color, #667); }
.briefmeta dd { margin: 0; }
.afweging { margin: 0 0 10px; padding-left: 20px; }
.afweging li { margin: 0 0 4px; }
.afweging li .klein { display: block; }
.klein { font-size: 0.85em; }
.muted { color: var(--semantics-content-secondary-color, #667); }
</style>
