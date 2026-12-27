<script setup>
// The shared choice of a decision, with the decisions in the words of this
// poc. Shared by the form of an ex officio decision (AmbtshalveBesluiten.vue)
// and the form of a fact or act (FeitVastleggen.vue).
import { computed } from 'vue';
import BesluitKeuze from '@regelrecht/frontend-shared/components/chronolex/BesluitKeuze.vue';
import { kort, longDate } from '../state.js';

const props = defineProps({ besluiten: { type: Array, required: true } });
const opties = computed(() =>
  props.besluiten.map((b) => ({ id: b.id, tekst: `Besluit ${kort(b.id)} van ${longDate(b.recorded_on)}` })),
);
</script>

<template>
  <BesluitKeuze :besluiten="opties" />
</template>
