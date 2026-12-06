<script setup>
// The technical parts of a signed vaststelling, one row per layer, each opening the part
// itself as JSON with the question it answers.
import { ref } from 'vue';
import { layers } from '../winkel/layers.js';
import { json } from '../winkel/format.js';
import ReadSheet from './ReadSheet.vue';

const props = defineProps({
  bundle: { type: Object, required: true },
});

const parts = layers.filter((l) => l.step !== 'digests');
const openLayer = ref(null);
</script>

<template>
  <nldd-list appearance="box-base" accessible-label="Technische onderdelen">
    <nldd-list-item v-for="l in parts" :key="l.step" button @click="openLayer = l">
      <nldd-text-cell :overline="l.title" :text="l.question"></nldd-text-cell>
      <nldd-spacer-cell size="12"></nldd-spacer-cell>
      <nldd-icon-cell size="20" color="secondary" icon="chevron-right"></nldd-icon-cell>
    </nldd-list-item>
  </nldd-list>

  <ReadSheet
    :open="!!openLayer"
    :title="openLayer?.title ?? ''"
    :supporting-text="openLayer?.question ?? ''"
    width="800px"
    @close="openLayer = null"
  >
    <nldd-rich-text v-if="openLayer">
      <p>{{ openLayer.explanation }}</p>
      <p><strong>In productie.</strong> {{ openLayer.production }}</p>
    </nldd-rich-text>
    <nldd-spacer size="16"></nldd-spacer>
    <nldd-code-viewer v-if="openLayer" language="json" wrap>{{ json(openLayer.pick(props.bundle)) }}</nldd-code-viewer>
  </ReadSheet>
</template>
