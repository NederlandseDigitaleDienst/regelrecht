<script setup lang="ts">
// One field of a form that follows from the law and the UI spec. A yes or no
// that may stay empty, and every judgement of the authority (`oordeel`),
// asks ja, nee or empty; a checkbox knows only on and off. Where the UI spec
// words the answers (`when_true`, `when_false`), the choices say them, so a
// decider scanning the findings reads the answer without the question:
// "Onderzoek nodig" rather than "Nee". An empty judgement is "Niet
// beoordeeld". A yes or no the UI spec asks as a checkbox (`widget:
// checkbox`) is one, on the form of a party. Every other field
// is the shared VeldInvoer of the chronolexografie poc. `fout` is what the
// form holds against the answer once it judged it: a judgement still missing,
// or a text of another shape than the UI spec asks (`format`).
import OordeelKeuze from '@regelrecht/frontend-shared/components/chronolex/OordeelKeuze.vue';
import VeldInvoer from '@regelrecht/frontend-shared/components/chronolex/VeldInvoer.vue';
import type { Formulierveld } from './formulier';

const props = withDefaults(
  defineProps<{ veld: Formulierveld; modelValue?: unknown; oordeel?: boolean; kaal?: boolean; artikel?: boolean; fout?: string; headingLevel?: number }>(),
  { modelValue: undefined, oordeel: false, kaal: false, artikel: true, fout: '', headingLevel: 3 },
);
const emit = defineEmits<{ 'update:modelValue': [waarde: unknown] }>();

// A checkbox the UI spec chooses (`widget: checkbox`) holds on the form of a
// party, also where the law lets the answer be empty; a judgement keeps its three.
// A question the UI spec asks with yes and no (`widget: choice`) has no third
// answer and none chosen to start with: where the law lets it be empty, left
// unanswered is the empty answer, and where it does not, the form holds that
// against it (`onbeantwoord`).
const keuze = () =>
  props.veld.veld.type === 'boolean' && (props.oordeel || !!props.veld.keuze || (!!props.veld.veld.mag_leeg && !props.veld.vinkje));
const leeg = () => (props.oordeel ? 'Niet beoordeeld' : props.veld.keuze ? '' : 'Niet opgegeven');
const alsKeuze = (v: unknown): boolean | undefined => (typeof v === 'boolean' ? v : undefined);
</script>

<template>
  <OordeelKeuze
    v-if="keuze()"
    :veld="veld.veld"
    :label="veld.label"
    :model-value="alsKeuze(modelValue)"
    :leeg="leeg()"
    :ja="veld.ja ?? 'Ja'"
    :nee="veld.nee ?? 'Nee'"
    :toelichting="veld.help || (artikel ? veld.veld.basis : '')"
    :artikel="artikel"
    :fout="fout"
    @update:model-value="emit('update:modelValue', $event)"
  />
  <VeldInvoer
    v-else
    :kaal="kaal"
    :artikel="artikel"
    :autocomplete="veld.deel?.autocomplete"
    :keyboard="veld.deel?.keyboard"
    :width="veld.deel?.width"
    :verplicht="veld.verplicht"
    :regels="veld.regels"
    :fout="fout"
    :veld="veld.veld"
    :label="veld.label"
    :help="veld.help"
    :heading-level="headingLevel"
    :model-value="modelValue"
    @update:model-value="emit('update:modelValue', $event)"
  />
</template>
