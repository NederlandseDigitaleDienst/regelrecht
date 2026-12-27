<script setup lang="ts">
// A choice of the decision a record refers to (`refers_to`): one of
// `besluiten`, each in the words the app gives it, or the empty choice
// `leeg`. With `verplicht` the empty choice is no answer, and the form does
// not go without one. A chosen id that is none of `besluiten`, such as a
// scenario's reference to a record in the begin of the cell, is offered too,
// so the form shows what it submits. Shared by the chronolexografie poc and
// RegelHet.
import { computed } from 'vue';

const props = withDefaults(
  defineProps<{
    modelValue?: string;
    besluiten: { id: string; tekst: string }[];
    label: string;
    supportingLabel: string;
    /** The text of the empty choice. */
    leeg?: string;
    verplicht?: boolean;
  }>(),
  { modelValue: '', leeg: 'Geen', verplicht: false },
);
const emit = defineEmits<{ 'update:modelValue': [id: string] }>();
const extra = computed(() => (props.modelValue && !props.besluiten.some((b) => b.id === props.modelValue) ? [props.modelValue] : []));
</script>

<template>
  <nldd-form-field :label="label" :supporting-label="supportingLabel" :optional="!verplicht || undefined">
    <nldd-dropdown>
      <select :value="modelValue" :required="verplicht" @change="emit('update:modelValue', ($event.target as HTMLSelectElement).value)">
        <option value="">{{ leeg }}</option>
        <option v-for="id in extra" :key="id" :value="id">Record {{ id.slice(-8) }}</option>
        <option v-for="b in besluiten" :key="b.id" :value="b.id">{{ b.tekst }}</option>
      </select>
    </nldd-dropdown>
    <!-- Empty, it says itself that a required answer is missing. -->
    <nldd-validation-list v-if="verplicht"></nldd-validation-list>
  </nldd-form-field>
</template>
