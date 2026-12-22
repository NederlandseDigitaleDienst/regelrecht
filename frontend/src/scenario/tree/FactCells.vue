<script setup lang="ts">
/** The cells of one value: its name, what it is, whose it is, and what stands out about it. */
import { computed } from 'vue';
import type { Fact } from './facts';
import type { ProvisionField } from './provisions';
import type { ScenarioTree } from './useScenarioTree';
import { NOTABLE } from './sensitivity';
import { EFFECTS, NOT_NEEDED, fieldLabel, partyName, showValue } from './labels';

const props = defineProps<{
  tree: ScenarioTree;
  field: ProvisionField;
  fact: Fact;
  /** Whether to say whose it is; not in a list that is already about one party. */
  party?: boolean;
}>();

const read = computed(() => props.tree.isRead(props.fact));
// With one party there is nobody to confuse it with.
const owner = computed(() => (props.party && props.tree.parties.value.length > 1 ? props.tree.partyFor(props.fact) : null));
const badge = computed(() => {
  const effect = props.tree.effects.value.get(props.fact.id)?.effect;
  if (effect && NOTABLE.includes(effect)) return EFFECTS[effect];
  return read.value ? null : { text: NOT_NEEDED, color: 'neutral' as const };
});
</script>

<template>
  <nldd-text-cell
    :text="fieldLabel(field.name)"
    :supporting-text="fact.collection ? fact.raw : showValue(fact.raw, field)"
    :color="read ? 'content' : 'secondary'"
  ></nldd-text-cell>
  <nldd-cell v-if="owner" width="fit-content">
    <nldd-tag size="sm" :text="partyName(owner)" :color="tree.colorOf(owner.id)"></nldd-tag>
  </nldd-cell>
  <nldd-spacer-cell v-if="tree.crucialOf(fact)" size="8"></nldd-spacer-cell>
  <nldd-cell v-if="tree.crucialOf(fact)" width="fit-content">
    <nldd-badge size="sm" color="accent" icon="user" accessible-label="Door iemand als cruciaal gemarkeerd"></nldd-badge>
  </nldd-cell>
  <nldd-spacer-cell v-if="badge" size="8"></nldd-spacer-cell>
  <nldd-cell v-if="badge" width="fit-content">
    <nldd-badge size="sm" :color="badge.color" :text="badge.text"></nldd-badge>
  </nldd-cell>
</template>
