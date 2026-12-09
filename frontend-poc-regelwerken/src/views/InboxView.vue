<script setup>
// What lies ready for the bestuurder, the keurmeester: the packages of their own
// organisation, with where each stands on the test track. Only a package whose last round is
// green and covered can be attested.
import { computed } from 'vue';
import { store, ACTING_FOR, lastRound } from '../winkel/store.js';
import { date, plural } from '../winkel/format.js';
import { greenCount, trackStatus } from '../testbaan/words.js';

const own = computed(() => store.vaststellingen.filter((v) => v.uitvoerder.id === ACTING_FOR));
const organ = computed(() => own.value[0]?.bevoegd_gezag.naam ?? '');

function supporting(v) {
  const n = plural(v.files.length, 'regelwerk', 'regelwerken');
  if (v.status === 'gepubliceerd') return `${n} · vastgesteld op ${date(v.vaststelling.datum)}`;
  const last = lastRound(v);
  return last ? `${n} · ronde ${last.round.nummer} op de testbaan, ${greenCount(last)}` : n;
}
</script>

<template>
  <nldd-page landmarks="page" sticky-header>
    <nldd-top-title-bar slot="header" text="Ter keuring" collapse-anchor="inbox-titel"></nldd-top-title-bar>
    <nldd-simple-section>
      <nldd-title
        id="inbox-titel"
        slot="header"
        :overline="organ"
        text="Ter keuring"
        supporting-text="Regelwerken van jouw organisatie die van de testbaan komen. Je keurt een gesloten ronde: je stelt de regelwerken vast door te ondertekenen, en daarna komen ze in de winkel. Een ronde die rood is of blinde vlekken openlaat, gaat eerst terug de pitstraat in."
        heading-level="1"
      ></nldd-title>
      <nldd-list appearance="box-base" accessible-label="Ter keuring">
        <nldd-list-item v-for="v in own" :key="v.slug" :href="`#/vaststellen/${v.slug}`">
          <nldd-text-cell :text="v.titel" :supporting-text="supporting(v)"></nldd-text-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-cell hide-below="md">
            <nldd-badge :color="trackStatus(v, lastRound(v)).color" :text="trackStatus(v, lastRound(v)).text"></nldd-badge>
          </nldd-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-icon-cell size="20" color="secondary" icon="chevron-right"></nldd-icon-cell>
        </nldd-list-item>
      </nldd-list>
    </nldd-simple-section>
  </nldd-page>
</template>
