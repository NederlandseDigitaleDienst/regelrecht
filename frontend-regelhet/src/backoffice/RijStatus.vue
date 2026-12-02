<script setup lang="ts">
// How a row of the executor's data stands, in one cell of its table
// (GegevensView.vue): the day of its record and how often it was changed; in
// a table of proposals (`confirm_from`) whether the proposal is confirmed, on
// which day, with a link to that record in the chronicle for an account that
// reads it, and on a second short line by which account; or the day it was
// proposed.
import { computed } from 'vue';
import { longDate } from '../gedeeld/datum';
import type { Gegevensrij } from '../gedeeld/types';
import { rijRegel } from './gegevensbeheer';

const props = defineProps<{
  rij: Gegevensrij;
  /** Where a record of the executor opens in the chronicle, if the account reads it. */
  link?: (stuk: string) => string | undefined;
  /** A block in a plain table cell (Groepstabel.vue), not a cell of the design system. */
  kaal?: boolean;
}>();
const bevestigd = computed(() => props.rij.bevestigd ?? null);
const naar = computed(() => (bevestigd.value ? props.link?.(bevestigd.value.stuk) : undefined));
/** The first line: that it is confirmed and when, or the day of the record. */
const tekst = computed(() => (bevestigd.value ? `Bevestigd op ${longDate(bevestigd.value.op)}` : rijRegel(props.rij)));
/** The second, short line under a confirmed row: by whom, and how often it changed since. */
const onder = computed(() => {
  const b = bevestigd.value;
  if (!b) return '';
  return [b.door ? `door ${b.door}` : '', props.rij.eerder ? `${props.rij.eerder}× daarna gewijzigd` : ''].filter(Boolean).join(' · ');
});
</script>

<template>
  <component :is="kaal ? 'div' : 'nldd-cell'" data-status :data-bevestigd="bevestigd ? bevestigd.stuk : undefined">
    <nldd-container gap="2">
      <nldd-text size="sm">
        <p class="regel">
          <nldd-link v-if="naar"><a :href="naar" title="Open de vastlegging in de kroniek">{{ tekst }}</a></nldd-link>
          <template v-else>{{ tekst }}</template>
        </p>
      </nldd-text>
      <!-- One line: a long account is cut off where the cell ends, and reads in full on hover. -->
      <nldd-text v-if="onder" size="sm" color="secondary"><p class="regel onder" :title="onder">{{ onder }}</p></nldd-text>
    </nldd-container>
  </component>
</template>

<style scoped>
/* A line of the status never breaks inside a word; the second is cut off where its cell ends. */
.regel {
  margin: 0;
}
.onder {
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
</style>
