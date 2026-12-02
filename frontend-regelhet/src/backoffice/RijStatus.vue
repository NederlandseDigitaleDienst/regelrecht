<script setup lang="ts">
// How a row of the executor's data stands, in one cell of its table
// (GegevensView.vue): the day of its record and how often it was changed; in
// a table of proposals (`confirm_from`) whether the proposal is confirmed, on
// which day and by which account, with a link to that record in the chronicle
// for an account that reads it, or the day it was proposed.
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
const tekst = computed(() => {
  const b = bevestigd.value;
  return b ? `Bevestigd op ${longDate(b.op)}${b.door ? ` door ${b.door}` : ''}` : rijRegel(props.rij);
});
</script>

<template>
  <component :is="kaal ? 'div' : 'nldd-cell'" data-status :data-bevestigd="bevestigd ? bevestigd.stuk : undefined">
    <nldd-container gap="2">
      <nldd-text size="sm">
        <p>
          <nldd-link v-if="naar"><a :href="naar" title="Open de vastlegging in de kroniek">{{ tekst }}</a></nldd-link>
          <template v-else>{{ tekst }}</template>
        </p>
      </nldd-text>
      <nldd-text v-if="bevestigd && rij.eerder" size="sm" color="secondary"><p>{{ rij.eerder }}× daarna gewijzigd</p></nldd-text>
    </nldd-container>
  </component>
</template>
