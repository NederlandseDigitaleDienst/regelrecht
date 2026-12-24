<script setup lang="ts">
/** One value: change it, see whose it is, and see whether it carries the decision. */
import { computed } from 'vue';
import ScenarioParameterInput from '../../components/ScenarioParameterInput.vue';
import type { Trial } from './sensitivity';
import type { AskedFact, ScenarioTree } from './useScenarioTree';
import { eventChecked, eventValue } from './fieldEvents';
import { EFFECTS, NOT_NEEDED, fieldLabel, partyName, showValue } from './labels';
import { outputSpec } from './provisions';

const props = defineProps<{ tree: ScenarioTree; item: AskedFact; outputs: Record<string, unknown> | null }>();
const { root, partyFor, crucialOf, identifies, isRead, effects, measuring, setCrucial, setValue } = props.tree;

const fact = computed(() => props.item.fact);
const field = computed(() => props.item.field);
const owner = computed(() => partyFor(fact.value));
const note = computed(() => [
  owner.value ? `Van ${partyName(owner.value)} (${owner.value.keyValue}), uit tabel ${fact.value.source} van het scenario.` : '',
  field.value.unit === 'eurocent' || field.value.unit === 'euro' ? 'In euro.' : '',
  field.value.type === 'number' && !field.value.unit ? 'De wet noemt geen eenheid.' : '',
  isRead(fact.value) ? '' : `${NOT_NEEDED}.`,
].filter(Boolean).join(' '));

const crucial = computed(() => crucialOf(fact.value));
const effect = computed(() => effects.value.get(fact.value.id) ?? null);
/** What a trial changed about the outcomes of this scenario. */
function consequence({ outputs }: Trial): string {
  if (!outputs) return 'De engine kon niet rekenen';
  const changed = Object.entries(outputs).filter(([k, v]) => JSON.stringify(v) !== JSON.stringify(props.outputs?.[k]));
  return changed.map(([k, v]) => `${fieldLabel(k)}: ${showValue(v, outputSpec(root.value, k))}`).join(' · ') || 'Zelfde uitkomst';
}
</script>

<template>
  <nldd-container gap="16">
    <nldd-inline-dialog v-if="fact.collection" :text="fact.raw" supporting-text="Een lijst pas je aan in het formulier."></nldd-inline-dialog>
    <nldd-form-field v-else label="Waarde" :supporting-label="note || undefined" data-testid="fact-value">
      <ScenarioParameterInput
        :type="field.type ?? undefined"
        :unit="field.unit"
        :value="fact.raw"
        :name="fieldLabel(field.name)"
        @update="setValue(fact, String($event))"
      />
    </nldd-form-field>

    <!-- The engine's finding and a person's judgement stand side by side and are never merged. -->
    <nldd-container gap="8">
      <nldd-title size="display-6" :heading-level="4" text="Invloed op de beslissing"></nldd-title>
      <nldd-banner
        v-if="identifies(fact)"
        size="sm"
        text="Niet geprobeerd"
        supporting-text="Dit gegeven wijst een betrokkene aan. Een andere waarde is een ander scenario."
      ></nldd-banner>
      <nldd-banner
        v-else-if="effect"
        size="sm"
        :variant="EFFECTS[effect.effect].color"
        :text="EFFECTS[effect.effect].text"
        :supporting-text="EFFECTS[effect.effect].explanation"
      ></nldd-banner>
      <nldd-activity-indicator v-else-if="measuring" text="Andere waarden proberen" show-text></nldd-activity-indicator>
      <nldd-list v-if="effect?.trials.length" accessible-label="Geprobeerde waarden">
        <nldd-list-item v-for="(t, i) in effect.trials" :key="i" size="sm">
          <nldd-text-cell :text="showValue(t.value, field)" :supporting-text="consequence(t)"></nldd-text-cell>
        </nldd-list-item>
      </nldd-list>
      <nldd-switch-field
        label="Volgens mij cruciaal"
        :checked="crucial ? true : undefined"
        data-testid="fact-crucial"
        @change="setCrucial(fact, eventChecked($event) ? '' : null)"
      ></nldd-switch-field>
      <nldd-form-field v-if="crucial" label="Waarom" optional>
        <nldd-multi-line-text-field rows="2" :value="crucial.reason" @change="setCrucial(fact, eventValue($event))"></nldd-multi-line-text-field>
      </nldd-form-field>
    </nldd-container>
  </nldd-container>
</template>
