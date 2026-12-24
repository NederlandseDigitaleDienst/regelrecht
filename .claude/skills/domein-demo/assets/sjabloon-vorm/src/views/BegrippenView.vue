<script setup>
// Tabblad Begrippen: per begrip de wettekst, letterlijk, met de vindplaats.
// Geen eigen omschrijving: de wet is de bron. Omschrijven twee regelwerken
// hetzelfde woord anders, dan staan ze er allebei, elk met hun eigen artikel.
//
// Sjabloon: vervang BEGRIPPEN door de begripsbepalingen uit de regelwerken.
const BEGRIPPEN = [
  { term: '%%begrip%%', bron: '%%Wet A, artikel 1%%', wettekst: '%%De omschrijving, letterlijk uit het artikel.%%' },
  { term: '%%begrip%%', bron: '%%Wet B, artikel 1%%', wettekst: '%%Hetzelfde woord, anders omschreven in een andere wet.%%' },
];
</script>

<template>
  <nldd-page>
    <nldd-simple-section width="1000px">
      <nldd-title size="2" slot="header">
        <span slot="overline">De begrippen</span>
        <h1>Begrippen</h1>
        <span slot="supporting-text">De begrippen waar de regeling op draait, letterlijk zoals de wet ze omschrijft.</span>
      </nldd-title>
      <div class="lijst">
        <nldd-box v-for="b in BEGRIPPEN" :key="b.term + b.bron" background="base">
          <div class="vak">
            <div class="kop"><h2>{{ b.term }}</h2><span class="chip accent">{{ b.bron }}</span></div>
            <blockquote>{{ b.wettekst }}</blockquote>
          </div>
        </nldd-box>
      </div>
    </nldd-simple-section>
  </nldd-page>
</template>

<style scoped>
.lijst { display: flex; flex-direction: column; gap: 10px; }
.vak { padding: 14px 16px; display: flex; flex-direction: column; gap: 6px; }
.kop { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
.kop h2 { margin: 0; font-size: 1.1em; }
blockquote { margin: 0; padding: 8px 12px; border-left: 3px solid var(--primitives-color-neutral-300, #ccc); line-height: 1.5; }
</style>
