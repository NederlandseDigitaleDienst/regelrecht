<script setup lang="ts">
// A text in which the name of an article is a link to where an editor shows
// it, as the UI spec says (`law_links`, keten.ts `verwijzingen`): in a new
// window, as the editor is another application. A web address is a link only
// with `webadressen`, for a text of the case itself, never for what an
// applicant typed. A name without a link, and every other word, stays text. It renders no element of its own, so it
// stands inside the paragraph or slot of whoever uses it.
import { computed } from 'vue';
import { verwijzingen } from './keten';

const props = defineProps<{ tekst: string; webadressen?: boolean }>();
const stukken = computed(() => verwijzingen(props.tekst, props.webadressen));
</script>

<template>
  <template v-for="(s, i) in stukken" :key="i">
    <template v-if="typeof s === 'string'">{{ s }}</template>
    <nldd-link v-else><a :href="s.link" target="_blank" rel="noopener" @click.stop>{{ s.naam }}</a></nldd-link>
  </template>
</template>
