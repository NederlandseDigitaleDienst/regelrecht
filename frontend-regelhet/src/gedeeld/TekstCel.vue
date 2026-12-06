<script setup lang="ts">
// An nldd-text-cell whose text and supporting text may name an article that
// links to where an editor shows it (Verwezen.vue, `law_links` of the UI
// spec). A text without such a name stays an attribute, as it was; one with
// it goes in the cell's slot, so the link can stand in it. Every other
// attribute, such as `width` or `overline`, goes to the cell itself. A web
// address is a link only with `webadressen` (Verwezen.vue). With `naar` the
// whole text is a link to that address, such as a name that leads to the
// document it comes from (`link: {url}` on a column of a table).
import { computed } from 'vue';
import { heeftVerwijzing } from './keten';
import Verwezen from './Verwezen.vue';

const props = defineProps<{
  text?: string;
  supportingText?: string;
  webadressen?: boolean;
  /** Where the whole text leads: a web address of a document, which opens beside the screen. */
  naar?: { url: string; title?: string };
}>();
const inText = computed(() => heeftVerwijzing(props.text, props.webadressen));
const inSupportingText = computed(() => heeftVerwijzing(props.supportingText, props.webadressen));
</script>

<template>
  <nldd-text-cell :text="inText || (naar && text) ? undefined : text" :supporting-text="inSupportingText ? undefined : supportingText">
    <p v-if="naar && text">
      <nldd-link><a :href="naar.url" target="_blank" rel="noopener noreferrer" :title="naar.title" data-kolomlink>{{ text }}</a></nldd-link>
    </p>
    <p v-else-if="inText"><Verwezen :tekst="text ?? ''" :webadressen="webadressen" /></p>
    <span v-if="inSupportingText" slot="supporting-text"><Verwezen :tekst="supportingText ?? ''" :webadressen="webadressen" /></span>
  </nldd-text-cell>
</template>
