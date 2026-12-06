<script setup>
// The transparency log: every vaststelling ever signed, in the order it arrived, and the
// signed tree head that commits to all of them. Anyone keeping the tree head can later
// notice an entry that was removed or replaced.
import { computed, onMounted, ref, watch } from 'vue';
import { store, logEntries, signedTreeHead } from '../winkel/store.js';
import { dateTime, shortHash, json } from '../winkel/format.js';
import ReadSheet from '../components/ReadSheet.vue';

const head = ref(null);
const entries = computed(() => {
  void store.logSize; // re-read when the log grows
  return [...logEntries()].reverse();
});
const openEntry = ref(null);

async function refresh() {
  head.value = await signedTreeHead();
}
onMounted(refresh);
watch(() => store.logSize, refresh);

function subjects(entry) {
  const s = entry?.entry?.subject ?? [];
  return s.map((x) => x.name.replace(/^regelwerk:/, '')).join(', ');
}
</script>

<template>
  <nldd-page landmarks="page" sticky-header>
    <nldd-top-title-bar slot="header" text="Transparantielog" collapse-anchor="log-titel"></nldd-top-title-bar>
    <nldd-simple-section>
      <nldd-title
        id="log-titel"
        slot="header"
        text="Transparantielog"
        supporting-text="Elke vaststelling die ooit is ondertekend, in de volgorde waarin ze binnenkwam. Het log is bedoeld om alleen te groeien. Een inclusiebewijs laat zien dat een vermelding erin staat. Dat een vermelding nooit is weggehaald, bewijzen in productie consistentiebewijzen en getuigen; die zitten niet in deze demo."
        heading-level="1"
      ></nldd-title>
      <nldd-list v-if="head" appearance="box-base" accessible-label="Boomkop">
        <nldd-list-item>
          <nldd-description-cell>
            <nldd-text slot="title" size="sm" color="secondary" text="Aantal vermeldingen"></nldd-text>
            <nldd-text slot="description" :text="String(head.grootte ?? head.size)"></nldd-text>
          </nldd-description-cell>
        </nldd-list-item>
        <nldd-list-item>
          <nldd-description-cell>
            <nldd-text slot="title" size="sm" color="secondary" text="Wortel van de boom"></nldd-text>
            <nldd-text slot="description" :text="head.wortel ?? head.root"></nldd-text>
          </nldd-description-cell>
        </nldd-list-item>
        <nldd-list-item>
          <nldd-description-cell>
            <nldd-text slot="title" size="sm" color="secondary" text="Ondertekend door het log op"></nldd-text>
            <nldd-text slot="description" :text="dateTime(head.tijd ?? head.time)"></nldd-text>
          </nldd-description-cell>
        </nldd-list-item>
      </nldd-list>
    </nldd-simple-section>

    <nldd-simple-section>
      <nldd-title slot="header" text="Vermeldingen" heading-level="2"></nldd-title>
      <nldd-list appearance="box-base" accessible-label="Vermeldingen">
        <nldd-list-item v-for="e in entries" :key="e.index" button @click="openEntry = e">
          <nldd-text-cell :text="`Vermelding ${e.index}`" :supporting-text="subjects(e)"></nldd-text-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-text-cell hide-below="md" width="fit-content" color="secondary" :text="shortHash(e.leafHash)"></nldd-text-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-icon-cell size="20" color="secondary" icon="chevron-right"></nldd-icon-cell>
        </nldd-list-item>
      </nldd-list>
    </nldd-simple-section>
  </nldd-page>

  <ReadSheet
    :open="!!openEntry"
    :title="openEntry ? `Vermelding ${openEntry.index}` : ''"
    supporting-text="Wat het log bewaart: de vingerafdrukken van de verklaring, het certificaat en het tijdstempel. De regelwerken zelf staan in de winkel."
    width="800px"
    @close="openEntry = null"
  >
    <nldd-code-viewer v-if="openEntry" language="json" wrap>{{ json(openEntry) }}</nldd-code-viewer>
  </ReadSheet>
</template>
