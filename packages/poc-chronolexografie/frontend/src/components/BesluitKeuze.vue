<script setup>
// A choice of the decision a record refers to (`refers_to`): none, or one of
// `besluiten`. A chosen id that is none of those, such as a scenario's
// reference to a record in the begin of the cell, is offered too, so the
// form shows what it submits. Shared by the form of an ex officio decision
// (AmbtshalveBesluiten.vue) and the form of a fact or act (FeitVastleggen.vue).
import { computed } from 'vue';
import { kort, longDate } from '../state.js';

const props = defineProps({
  modelValue: { type: String, default: '' },
  besluiten: { type: Array, required: true },
  label: { type: String, required: true },
  supportingLabel: { type: String, required: true },
});
const emit = defineEmits(['update:modelValue']);
const extra = computed(() =>
  props.modelValue && !props.besluiten.some((b) => b.id === props.modelValue) ? [props.modelValue] : [],
);
</script>

<template>
  <nldd-form-field :label="label" :supporting-label="supportingLabel" optional>
    <nldd-dropdown>
      <select :value="modelValue" @change="emit('update:modelValue', $event.target.value)">
        <option value="">Geen</option>
        <option v-for="id in extra" :key="id" :value="id">Record {{ kort(id) }}</option>
        <option v-for="b in besluiten" :key="b.id" :value="b.id">
          Besluit {{ kort(b.id) }} van {{ longDate(b.recorded_on) }}
        </option>
      </select>
    </nldd-dropdown>
  </nldd-form-field>
</template>
