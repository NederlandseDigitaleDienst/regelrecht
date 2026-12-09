<script setup>
// The store front: every vaststelling that a bestuursorgaan has signed and published. Each
// row checks its own authenticity as it appears, so what the badge says is computed here,
// in this browser, and not taken from the publisher.
import { computed, onMounted, reactive } from 'vue';
import { store, verify } from '../winkel/store.js';
import { date, plural } from '../winkel/format.js';

const published = computed(() =>
  store.vaststellingen
    .filter((v) => v.status === 'gepubliceerd')
    .sort((a, b) => b.vaststelling.datum.localeCompare(a.vaststelling.datum)),
);

const authentic = reactive({});

onMounted(async () => {
  for (const v of published.value) {
    const result = await verify(v);
    authentic[v.slug] = result?.authentic ?? false;
  }
});
</script>

<template>
  <nldd-page landmarks="page" sticky-header>
    <nldd-top-title-bar slot="header" text="Regelwerk aan de winkel" collapse-anchor="winkel-titel"></nldd-top-title-bar>
    <nldd-simple-section>
      <nldd-title
        id="winkel-titel"
        slot="header"
        overline="RR"
        text="Regelwerk aan de winkel"
        supporting-text="Regelwerken die een bestuursorgaan heeft vastgesteld en ondertekend. Elk regelwerk draagt zijn eigen bewijs van echtheid, en dat bewijs controleert je browser zelf."
        heading-level="1"
      ></nldd-title>
      <nldd-list appearance="box-base" accessible-label="Vastgestelde regelwerken">
        <nldd-list-item v-for="v in published" :key="v.slug" :href="`#/winkel/${v.slug}`">
          <nldd-text-cell
            :overline="v.uitvoerder.naam"
            :text="v.titel"
            :supporting-text="`${plural(v.files.length, 'regelwerk', 'regelwerken')} · vastgesteld op ${date(v.vaststelling.datum)}`"
          ></nldd-text-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-cell hide-below="md">
            <nldd-badge
              v-if="v.slug in authentic"
              :color="authentic[v.slug] ? 'success' : 'critical'"
              :icon="authentic[v.slug] ? 'verified' : 'error'"
              :text="authentic[v.slug] ? 'Echtheid nagegaan' : 'Niet echt'"
            ></nldd-badge>
          </nldd-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-icon-cell size="20" color="secondary" icon="chevron-right"></nldd-icon-cell>
        </nldd-list-item>
        <nldd-inline-dialog
          slot="empty"
          icon="cart"
          text="Er staan nog geen regelwerken in de winkel"
          supporting-text="Een regelwerk komt hier zodra een bestuursorgaan het heeft vastgesteld en ondertekend."
        ></nldd-inline-dialog>
      </nldd-list>
    </nldd-simple-section>
  </nldd-page>
</template>
