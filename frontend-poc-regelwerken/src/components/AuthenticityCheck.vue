<script setup>
// The five questions that make up authenticity, each answered by computation in this
// browser. A row opens the details: which values were compared, against what.
import { ref } from 'vue';
import ReadSheet from './ReadSheet.vue';

defineProps({
  result: { type: Object, default: null },
});

const openQuestion = ref(null);
</script>

<template>
  <nldd-list appearance="box-base" accessible-label="Echtheid">
    <nldd-list-item v-for="q in result?.questions ?? []" :key="q.id" button @click="openQuestion = q">
      <nldd-icon-cell
        :icon="q.ok ? 'check-mark-circle' : 'dismiss-circle'"
        :color="q.ok ? 'success' : 'critical'"
        vertical-alignment="top"
      ></nldd-icon-cell>
      <nldd-spacer-cell size="12"></nldd-spacer-cell>
      <nldd-text-cell :overline="q.question" :text="q.answer" :color="q.ok ? 'content' : 'critical'"></nldd-text-cell>
      <nldd-spacer-cell size="12"></nldd-spacer-cell>
      <nldd-icon-cell size="20" color="secondary" icon="chevron-right"></nldd-icon-cell>
    </nldd-list-item>
  </nldd-list>

  <ReadSheet
    :open="!!openQuestion"
    :title="openQuestion?.question ?? ''"
    :supporting-text="openQuestion?.answer ?? ''"
    @close="openQuestion = null"
  >
    <nldd-list appearance="box-base" accessible-label="Wat er is vergeleken">
      <nldd-list-item v-for="(d, i) in openQuestion?.details ?? []" :key="i">
        <nldd-description-cell>
          <nldd-text slot="title" size="sm" color="secondary" :text="d.label"></nldd-text>
          <nldd-text slot="description" :text="String(d.value)"></nldd-text>
        </nldd-description-cell>
      </nldd-list-item>
    </nldd-list>
  </ReadSheet>
</template>
