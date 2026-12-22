<script setup>
import { computed, ref } from 'vue';

// Tabblad Regelwerken: links de artikelen, daarnaast de letterlijke tekst en
// het model van het gekozen artikel. De tekst en het model staan altijd naast
// elkaar, zodat je ziet wat er is toegevoegd en wat de wet zelf zegt.
//
// Sjabloon: vervang ARTIKELEN door wat je uit de regelwerken leest (YAML uit
// public/laws). De stand per artikel komt uit de stelselanalyse.
const STAND = {
  tekst: { tekst: 'alleen tekst', klas: '' },
  uitvoerbaar: { tekst: 'uitvoerbaar', klas: 'ok' },
  open: { tekst: 'open term', klas: 'let' },
  markering: { tekst: 'markering', klas: 'nee' },
};
const ARTIKELEN = [
  { id: 'a1', regelwerk: '%%Wet%%', nr: '1', stand: 'uitvoerbaar', tekst: '%%De letterlijke tekst van het artikel, ongewijzigd.%%', model: 'output:\n  - name: %%uitkomst%%\n    type: boolean', grondslag: '%%lid 1, onder a%%' },
  { id: 'a2', regelwerk: '%%Wet%%', nr: '8', stand: 'open', tekst: '%%Een artikel dat iets aan een ander overlaat.%%', model: 'open_terms:\n  - id: %%open_term%%', grondslag: '%%onderdeel b%%' },
  { id: 'a3', regelwerk: '%%Besluit%%', nr: '3', stand: 'markering', tekst: '%%Een artikel waarvan een deel nog niet te modelleren is.%%', model: '# markering: %%wat het format nog niet kan%%', grondslag: '%%lid 3%%' },
  { id: 'a4', regelwerk: '%%Besluit%%', nr: '12', stand: 'tekst', tekst: '%%Een artikel buiten de keten van de casus.%%', model: null },
];
const gekozen = ref(ARTIKELEN[0].id);
const artikel = computed(() => ARTIKELEN.find((a) => a.id === gekozen.value));
</script>

<template>
  <nldd-page>
    <nldd-simple-section width="1400px">
      <div class="drie">
        <nav class="lijst" aria-label="Artikelen">
          <button v-for="a in ARTIKELEN" :key="a.id" type="button" :class="{ actief: a.id === gekozen }" @click="gekozen = a.id">
            <span><strong>{{ a.regelwerk }} {{ a.nr }}</strong></span>
            <span :class="['chip', STAND[a.stand].klas]">{{ STAND[a.stand].tekst }}</span>
          </button>
        </nav>
        <nldd-box background="base">
          <div class="vak">
            <h2>De tekst</h2>
            <p class="wettekst">{{ artikel.tekst }}</p>
          </div>
        </nldd-box>
        <nldd-box background="base">
          <div class="vak">
            <h2>Het model</h2>
            <template v-if="artikel.model">
              <pre class="mono">{{ artikel.model }}</pre>
              <p class="muted">Rust op: {{ artikel.grondslag }}</p>
            </template>
            <p v-else class="muted">Alleen tekst: dit artikel is geharvest, niet uitvoerbaar gemaakt.</p>
          </div>
        </nldd-box>
      </div>
    </nldd-simple-section>
  </nldd-page>
</template>

<style scoped>
.drie { display: grid; grid-template-columns: 260px 1fr 1fr; gap: 16px; align-items: start; }
@media (max-width: 900px) { .drie { grid-template-columns: 1fr; } }
.lijst { display: flex; flex-direction: column; gap: 4px; }
.lijst button { all: unset; cursor: pointer; display: flex; justify-content: space-between; align-items: center; gap: 8px; padding: 8px 12px; border-radius: 8px; }
.lijst button:hover, .lijst button.actief { background: var(--primitives-color-accent-100, #dfe8f3); }
.vak { padding: 16px 20px; }
.vak h2 { margin: 0 0 8px; font-size: 1.1rem; }
pre { margin: 0 0 8px; white-space: pre-wrap; }
</style>
