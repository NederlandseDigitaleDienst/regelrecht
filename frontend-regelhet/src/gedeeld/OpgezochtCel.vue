<script setup lang="ts">
// A cell of a table whose value the server looked up in another record
// (`lookup` on a column of the UI spec): the value, read-only, and under it
// the record it comes from: the cell that recorded it, the fact and the day
// ("Uit Telbureau, uitslag vastgesteld, 5 januari 2026"). Where the reader
// may open that record, the line links to it in the chronicle (`link`). A row
// no record matched leaves the cell empty. With `compact`, for a cell of a
// plain table (Groepstabel.vue), it is a block and not a cell of the design
// system, and the line under the value stays on one line: what does not fit
// is cut off with an ellipsis and reads in full on hover. That line takes its
// width from the cell and never makes the column wider.
import { computed } from 'vue';
import { opgezochtTekst } from './tabel';
import type { Tabelbron } from './types';

const props = withDefaults(
  defineProps<{
    /** What the cell says. */
    tekst: string;
    /** The record the value comes from; none when no record matched. */
    bron?: Tabelbron;
    celNaam?: (cel: string) => string;
    /** Where the record opens in the chronicle, for a reader who may read it. */
    link?: string;
    /** A block in a plain table cell, with where the value comes from on one line. */
    compact?: boolean;
    /** Where the value itself leads: a web address of a document, which opens beside the screen (`link: {url}` on the column). */
    naar?: { url: string; title?: string };
  }>(),
  { bron: undefined, celNaam: (c: string) => c, link: undefined, compact: false, naar: undefined },
);
const herkomst = computed(() => (props.bron ? opgezochtTekst(props.bron, props.celNaam) : ''));
</script>

<template>
  <div v-if="compact" class="opgezocht" data-opgezocht :data-stuk="bron?.stuk">
    <nldd-text size="sm">
      <p>
        <nldd-link v-if="naar && tekst"><a :href="naar.url" target="_blank" rel="noopener noreferrer" :title="naar.title" data-kolomlink>{{ tekst }}</a></nldd-link>
        <template v-else>{{ tekst }}</template>
      </p>
    </nldd-text>
    <div v-if="bron" class="opgezocht-herkomst" :title="herkomst">
      <nldd-text size="sm" color="secondary">
        <p>
          <nldd-link v-if="link"><a :href="link" title="Open deze vastlegging in de kroniek">{{ herkomst }}</a></nldd-link>
          <template v-else>{{ herkomst }}</template>
        </p>
      </nldd-text>
    </div>
  </div>
  <nldd-cell v-else data-opgezocht :data-stuk="bron?.stuk">
    <nldd-container gap="2">
      <nldd-text size="sm">
      <p>
        <nldd-link v-if="naar && tekst"><a :href="naar.url" target="_blank" rel="noopener noreferrer" :title="naar.title" data-kolomlink>{{ tekst }}</a></nldd-link>
        <template v-else>{{ tekst }}</template>
      </p>
    </nldd-text>
      <nldd-text v-if="bron" size="sm" color="secondary">
        <p>
          <nldd-link v-if="link"><a :href="link" title="Open deze vastlegging in de kroniek">{{ herkomst }}</a></nldd-link>
          <template v-else>{{ herkomst }}</template>
        </p>
      </nldd-text>
    </nldd-container>
  </nldd-cell>
</template>

<style scoped>
/* Wide enough to read where the value comes from, whatever the value is. */
.opgezocht {
  min-width: 12rem;
  /* In a cell of the design system, which lays its content out as a column: as wide as the cell. */
  align-self: stretch;
}
/*
 * One line, cut off where the cell ends. `width: 0` with `min-width: 100%`
 * keeps the line out of the width of the column: the column is as wide as its
 * values and heading ask, and this line fills that width and no more.
 */
.opgezocht-herkomst {
  width: 0;
  min-width: 100%;
  overflow: hidden;
}
.opgezocht-herkomst p {
  margin: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
