<script setup lang="ts">
/** The scenario as a tree: the outcome, and below it the provisions it rests on. */
import { computed } from 'vue';
import { runStatus, type ScenarioRun } from '../run';
import { STATUS_BADGE, STATUS_TEXT } from '../statusSummary';
import type { ScenarioTree } from './useScenarioTree';
import ProvisionBranch from './ProvisionBranch.vue';
import { fieldLabel, showValue } from './labels';
import { outputSpec } from './provisions';

const props = defineProps<{ tree: ScenarioTree; run: ScenarioRun | null; loading: boolean }>();
const emit = defineEmits<{ 'show-result': [] }>();
const { root, question } = props.tree;

const outcome = computed(() => {
  const name = question.value?.outputName;
  if (props.run?.error) return 'De engine kon dit scenario niet uitrekenen';
  const outputs = props.run?.result?.outputs;
  if (!name || !outputs) return 'Nog niet uitgerekend';
  return `${fieldLabel(name)}: ${showValue(outputs[name], outputSpec(root.value, name))}`;
});
const status = computed(() => runStatus(props.run));
</script>

<template>
  <nldd-list appearance="box-tinted" accessible-label="Uitkomst">
    <nldd-list-item button data-testid="tree-outcome" @click="emit('show-result')">
      <nldd-text-cell :text="outcome" :supporting-text="run?.error ?? 'Bekijk het resultaat'"></nldd-text-cell>
      <nldd-cell v-if="status" width="fit-content">
        <nldd-badge size="sm" :color="STATUS_BADGE[status].color" :icon="STATUS_BADGE[status].icon" :accessible-label="STATUS_TEXT[status]"></nldd-badge>
      </nldd-cell>
      <nldd-icon-cell icon="chevron-right" size="16"></nldd-icon-cell>
    </nldd-list-item>
  </nldd-list>
  <nldd-spacer size="16"></nldd-spacer>
  <nldd-list v-if="root" type="tree" accessible-label="Bepalingen achter de beslissing" data-testid="provision-tree">
    <ProvisionBranch :tree="tree" :node="root" />
  </nldd-list>
  <nldd-inline-dialog
    v-else-if="!loading"
    text="Geen boom voor dit scenario"
    supporting-text="Het scenario vraagt geen uitkomst van een geladen regelwerk. Het formulier werkt wel."
  ></nldd-inline-dialog>
</template>
