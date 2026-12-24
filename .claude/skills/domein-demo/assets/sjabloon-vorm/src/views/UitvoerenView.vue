<script setup>
import { computed, ref } from 'vue';

// Tabblad Uitvoeren: links de graaf van de artikelen, rechts een paneel waarin
// je de casus stap voor stap doorloopt. Wie een veld of uitkomst aanklikt, ziet
// in de graaf welk artikel erom vraagt. Twee rollen: de aanvrager vult in, de
// behandelaar oordeelt waar de wet dat aan de organisatie laat.
//
// Sjabloon: de stappen, velden en uitkomst hieronder zijn voorbeelden. In een
// echte casus rekent de engine de uitkomst uit; de app beslist zelf niets.
const STAPPEN = [
  { id: 'inloggen', tekst: 'Inloggen' },
  { id: 'vraag', tekst: 'Wat wilt u doen' },
  { id: 'invullen', tekst: 'Invullen' },
  { id: 'controleren', tekst: 'Controleren en indienen' },
  { id: 'besluit', tekst: 'Besluit' },
];
const stap = ref(0);
const VELDEN = [
  { label: '%%Gegeven dat de wet vraagt%%', art: '%%Wet 11 lid 1 b%%' },
  { label: '%%Tweede gegeven%%', art: '%%Wet 11 lid 1 c%%' },
];
const KNOPEN = ['%%Wet 1%%', '%%Wet 5%%', '%%Wet 11%%', '%%Besluit 4%%', '%%Besluit 5%%'];
const uitgelicht = ref(null);
const nu = computed(() => STAPPEN[stap.value]);
</script>

<template>
  <div class="uitvoeren">
    <section class="graaf" aria-label="Graaf van de artikelen">
      <div v-for="k in KNOPEN" :key="k" :class="['knoop', { licht: uitgelicht && k.startsWith(uitgelicht) }]">{{ k }}</div>
      <p class="muted klein">Hier komt de graaf: bindingen, delegaties, hooks en verwijzingen.</p>
    </section>

    <aside class="paneel">
      <span class="overline">%%UITVOEREN%% · simulatie met fictieve gegevens</span>
      <h1>%%Wat de aanvrager komt doen%%</h1>
      <div class="voortgang">
        <span>{{ nu.tekst }}</span><span class="muted">Stap {{ stap + 1 }} van {{ STAPPEN.length }}</span>
      </div>
      <div class="balk"><i v-for="(s, n) in STAPPEN" :key="s.id" :class="{ vol: n <= stap }"></i></div>

      <template v-if="nu.id === 'invullen'">
        <p class="muted">We vragen alleen wat de organisatie nog niet weet. Bij elk veld staat het artikel dat erom vraagt.</p>
        <label v-for="v in VELDEN" :key="v.label" class="veld" @focusin="uitgelicht = v.art.split(' ').slice(0, 2).join(' ')">
          <span>{{ v.label }}</span>
          <input type="text" />
          <small class="muted">Gevraagd door de wet · <span class="chip accent">{{ v.art }}</span></small>
        </label>
      </template>
      <template v-else-if="nu.id === 'besluit'">
        <nldd-banner variant="success" text="%%De uitkomst%%" supporting-text="%%Met alleen de wet, en met de wet en het beleid.%%"></nldd-banner>
        <h2>Waarom</h2>
        <ol class="trace">
          <li>%%Uitkomst van de eerste stap%% <span class="chip accent">%%Wet 1%%</span></li>
          <li>%%Oordeel van de organisatie%% <span class="chip let">oordeel</span></li>
          <li>%%Het besluit%% <span class="chip accent">%%Besluit 4%%</span></li>
        </ol>
      </template>
      <p v-else class="muted">%%Inhoud van de stap "{{ nu.tekst }}".%%</p>

      <div class="knoppen">
        <nldd-button appearance="neutral-tinted" start-icon="arrow-left" text="Vorige" :disabled="stap === 0 || undefined" @click="stap--"></nldd-button>
        <nldd-button appearance="primary" end-icon="arrow-right" text="Volgende" :disabled="stap === STAPPEN.length - 1 || undefined" @click="stap++"></nldd-button>
      </div>
    </aside>
  </div>
</template>

<style scoped>
.uitvoeren { display: grid; grid-template-columns: 1fr minmax(360px, 440px); height: 100%; min-height: 0; }
@media (max-width: 900px) { .uitvoeren { grid-template-columns: 1fr; } }
.graaf { display: flex; flex-wrap: wrap; align-content: flex-start; gap: 16px; padding: 24px; }
.knoop { padding: 10px 14px; border-radius: 8px; border: 1.5px solid var(--primitives-color-accent-300, #9bb8d8); background: var(--semantics-surfaces-base-background-color, white); }
.knoop.licht { border-color: #d0811b; box-shadow: 0 0 0 3px rgb(208 129 27 / 0.25); }
.graaf p { flex-basis: 100%; }
.paneel { display: flex; flex-direction: column; gap: 12px; margin: 12px; padding: 20px; border-radius: var(--semantics-surfaces-corner-radius, 12px); background: var(--semantics-surfaces-base-background-color, white); box-shadow: var(--semantics-overlays-box-shadow, 0 6px 20px rgb(0 0 0 / 0.18)); overflow: auto; }
.overline { text-transform: uppercase; letter-spacing: 0.08em; font-size: 0.75rem; opacity: 0.7; }
h1 { margin: 0; font-size: 1.25rem; }
h2 { margin: 8px 0 0; font-size: 1rem; }
.voortgang { display: flex; justify-content: space-between; }
.balk { display: flex; gap: 4px; }
.balk i { flex: 1; height: 4px; border-radius: 2px; background: var(--primitives-color-neutral-200, #ddd); }
.balk i.vol { background: var(--primitives-color-accent-600, #154273); }
.veld { display: flex; flex-direction: column; gap: 4px; }
.veld input { font: inherit; padding: 8px 10px; border-radius: 8px; border: 1px solid var(--primitives-color-neutral-300, #c8ccd2); background: transparent; color: inherit; }
.trace { margin: 0; padding-left: 1.2em; display: grid; gap: 6px; }
.knoppen { display: flex; justify-content: space-between; margin-top: auto; padding-top: 12px; }
.klein { font-size: 0.85em; }
</style>
