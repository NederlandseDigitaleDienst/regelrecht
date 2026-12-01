<script setup lang="ts">
// An output of a message whose value is a list of rows, as one NLDD block
// (`nldd-table`): a column per field, a row per entry. A block of its own, so a
// generic table from the chronicle can take its place without touching the
// rest of the message (Bericht.vue).
import { computed } from 'vue';
import type { Berichttabel } from './bericht';

const props = defineProps<{
  tabel: Berichttabel;
  label: string;
}>();

/** The columns of the grid: the first wide, the rest as wide as they need. */
const kolommen = computed(() => ['minmax(160px,2fr)', ...props.tabel.kolommen.slice(1).map(() => 'auto')].join(' '));
</script>

<template>
  <nldd-table :columns="kolommen" :accessible-label="label">
    <nldd-table-row slot="header">
      <nldd-text-cell v-for="(k, i) in tabel.kolommen" :key="i" :text="k"></nldd-text-cell>
    </nldd-table-row>
    <nldd-table-row v-for="(r, ri) in tabel.rijen" :key="ri">
      <nldd-text-cell v-for="(c, ci) in r" :key="ci" :text="c" :row-header="ci === 0"></nldd-text-cell>
    </nldd-table-row>
  </nldd-table>
</template>
