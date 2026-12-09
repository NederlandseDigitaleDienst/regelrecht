<script setup>
// De andere cellen van de casus (RFC-048): wie de wet bevoegd maakt voor een
// waarde die het bestuursorgaan nodig heeft, zoals de GGD voor het
// geneeskundig advies. Elke cel houdt haar eigen kroniek bij. Een cel die een
// feit vastlegt (een executogram, RFC-051), krijgt hier een formulier
// (FeitVastleggen.vue). Wat een andere cel vóór het eerste scenario wist,
// komt uit de casus. De rechtbank is ook een andere cel (RFC-053): zij krijgt
// hier de beroepen en de uitspraken (RechterCel.vue).
//
// What the case's cell asks of another cell (RFC-061), such as the GGD's
// advice on an application, tops that cell's forms, one per application.
import { formsOf } from '../scenarioInvoer.js';
import { state } from '../state.js';
import FeitVastleggen from './FeitVastleggen.vue';
import RechterCel from './RechterCel.vue';

const kroniek = (cel) => state.andere.find((a) => a.cel === cel)?.grammen ?? [];
</script>

<template>
  <template v-for="c in state.vormen.andere_cellen" :key="c.cel">
    <RechterCel v-if="c.cel === state.casus.rechter?.cel" />
    <nldd-simple-section v-else>
      <nldd-title heading-level="2" slot="header" size="display-3" :text="c.cel_naam">
        <p slot="supporting-text">Een andere cel van de casus, met een eigen kroniek.</p>
      </nldd-title>
      <nldd-container gap="16" max-width="560px">
        <FeitVastleggen :cel="c.cel" :handelingen="formsOf(c)" />
        <nldd-text size="sm" color="secondary">
          <p>
            {{ kroniek(c.cel).length }} chronolexogram(men) in haar kroniek; ze staan onder Kroniek.
          </p>
        </nldd-text>
      </nldd-container>
    </nldd-simple-section>
  </template>
</template>
