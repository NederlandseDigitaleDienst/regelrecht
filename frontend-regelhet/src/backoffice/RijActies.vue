<script setup lang="ts">
// What the role does with a row of the executor's data, in the last cell of
// its table (GegevensView.vue): exactly what the UI spec turns on. A proposal
// nobody confirmed has the button that confirms it, in the words of the UI
// spec (`confirm_from.label`); a row that is kept has "Wijzigen" where rows
// are changed (`change`). Without either the cell is empty.
import { computed } from 'vue';
import type { Gegevensrij, Gegevenstabel } from '../gedeeld/types';
import { magWijzigen, rijNaam } from './gegevensbeheer';

const props = defineProps<{
  tabel: Gegevenstabel;
  rij: Gegevensrij;
  /** A block in a plain table cell (Groepstabel.vue), not a cell of the design system. */
  kaal?: boolean;
}>();
const emit = defineEmits<{ wijzig: []; bevestig: [] }>();
const naam = computed(() => rijNaam(props.tabel, props.rij));
const knop = computed(() => props.tabel.beheer.bevestigen?.knop ?? 'Bevestigen');
</script>

<template>
  <component :is="kaal ? 'div' : 'nldd-cell'" data-acties>
    <nldd-button
      v-if="rij.te_bevestigen"
      size="sm"
      appearance="primary"
      :text="knop"
      :accessible-label="`${knop}: ${naam}`"
      @click="emit('bevestig')"
    ></nldd-button>
    <nldd-button
      v-else-if="magWijzigen(tabel)"
      size="sm"
      appearance="secondary"
      text="Wijzigen"
      :accessible-label="`Wijzig ${naam}`"
      @click="emit('wijzig')"
    ></nldd-button>
  </component>
</template>
