<script setup>
import { computed, ref } from 'vue';
import { useRouter } from 'vue-router';
import { BEGRIPPEN } from '../data/begrippen.js';
import { KORT } from '../lib/wet.js';

// De begrippen zoals de wet ze omschrijft: per begrip de wettekst, letterlijk
// uit het artikel, en waar die staat. Geen eigen omschrijving: de wet is de bron.
// Verwijzingen in de tekst staan er zonder link (de markdown-verwijzing valt weg).
const router = useRouter();
const kaal = (t) => String(t ?? '').replace(/\[([^\]]*)\]\[[^\]]*\]/g, '$1').replace(/\[([^\]]*)\]\([^)]*\)/g, '$1');
const zoek = ref('');
const lijst = computed(() => {
  const z = zoek.value.trim().toLowerCase();
  return BEGRIPPEN.filter((b) => !z || b.term.toLowerCase().includes(z) || kaal(b.wettekst).toLowerCase().includes(z))
    .sort((a, b) => a.term.localeCompare(b.term, 'nl'));
});
</script>

<template>
  <nldd-page>
    <nldd-simple-section width="1000px">
      <nldd-title size="2" slot="header">
        <span slot="overline">De begrippen</span>
        <h1>Begrippen</h1>
        <span slot="supporting-text">De begrippen waar de regeling op draait, letterlijk zoals de wet ze omschrijft. Klik op het artikel om de hele tekst en het model te zien.</span>
      </nldd-title>

      <nldd-search-field :value="zoek" placeholder="Zoek een begrip" width="100%" accessible-label="Zoek een begrip" @input="zoek = $event.detail?.value ?? $event.target?.value ?? ''"></nldd-search-field>
      <p class="muted klein">{{ lijst.length }} van {{ BEGRIPPEN.length }} begrippen</p>

      <div class="lijst">
        <nldd-box v-for="b in lijst" :key="b.term + b.wet" background="base">
          <div class="vak">
            <div class="kop">
              <h3>{{ b.term }}</h3>
              <button v-if="b.wet" type="button" class="chip accent" @click="router.push(`/regelwerken/${b.wet}/${encodeURIComponent(b.artikel)}`)">{{ KORT[b.wet] ?? b.wet }} {{ b.artikel }}</button>
            </div>
            <blockquote>{{ kaal(b.wettekst) }}</blockquote>
            <p v-if="b.inModel?.length" class="muted klein">In het model: <span class="mono">{{ b.inModel.join(', ') }}</span></p>
          </div>
        </nldd-box>
      </div>
    </nldd-simple-section>
  </nldd-page>
</template>

<style scoped>
.lijst { display: flex; flex-direction: column; gap: 10px; margin-top: 8px; }
.vak { padding: 14px 16px; display: flex; flex-direction: column; gap: 6px; }
.vak p { margin: 0; line-height: 1.5; }
.kop { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
.kop h3 { margin: 0; font-size: 1.1em; }
.kop .chip { border: 0; cursor: pointer; font: inherit; font-size: 0.85em; }
blockquote { margin: 0; padding: 8px 12px; border-left: 3px solid var(--primitives-color-neutral-300, #ccc); line-height: 1.5; }
.mono { font-family: ui-monospace, monospace; font-size: 0.9em; }
.muted { color: var(--semantics-content-secondary-color, #667); }
.klein { font-size: 0.85em; }
</style>
