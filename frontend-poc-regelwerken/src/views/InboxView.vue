<script setup>
// What lies ready for the bestuurder: the vaststellingen of their own organisation, with
// where each stands. Only one that has been through analysis is ready to be established.
import { computed } from 'vue';
import { store, ACTING_FOR } from '../winkel/store.js';
import { date, plural } from '../winkel/format.js';

const own = computed(() => store.vaststellingen.filter((v) => v.uitvoerder.id === ACTING_FOR));
const organ = computed(() => own.value[0]?.bevoegd_gezag.naam ?? '');

const STATUS = {
  'ter-vaststelling': { color: 'accent', text: 'Klaar om vast te stellen' },
  'in-analyse': { color: 'warning', text: 'Analyse loopt nog' },
  gepubliceerd: { color: 'success', text: 'Vastgesteld en gepubliceerd' },
};

function supporting(v) {
  const n = plural(v.files.length, 'regelwerk', 'regelwerken');
  if (v.status === 'gepubliceerd') return `${n} · vastgesteld op ${date(v.vaststelling.datum)}`;
  return `${n} · analyse door ${v.analyse.uitgevoerd_door}, ${date(v.analyse.afgerond_op)}`;
}
</script>

<template>
  <nldd-page landmarks="page" sticky-header>
    <nldd-top-title-bar slot="header" text="Ter vaststelling" collapse-anchor="inbox-titel"></nldd-top-title-bar>
    <nldd-simple-section>
      <nldd-title
        id="inbox-titel"
        slot="header"
        :overline="organ"
        text="Ter vaststelling"
        supporting-text="Regelwerken die jouw organisatie heeft laten vertalen en analyseren. Stel ze vast als je de analyse hebt gezien; daarna komen ze in de winkel."
        heading-level="1"
      ></nldd-title>
      <nldd-list appearance="box-base" accessible-label="Ter vaststelling">
        <nldd-list-item v-for="v in own" :key="v.slug" :href="`#/vaststellen/${v.slug}`">
          <nldd-text-cell :text="v.titel" :supporting-text="supporting(v)"></nldd-text-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-cell hide-below="md">
            <nldd-badge :color="STATUS[v.status].color" :text="STATUS[v.status].text"></nldd-badge>
          </nldd-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-icon-cell size="20" color="secondary" icon="chevron-right"></nldd-icon-cell>
        </nldd-list-item>
      </nldd-list>
    </nldd-simple-section>
  </nldd-page>
</template>
