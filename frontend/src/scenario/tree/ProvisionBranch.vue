<script setup lang="ts">
/** One provision in the tree: its values as rows below it, then the provisions it uses. */
import { computed, ref } from 'vue';
import type { ProvisionNode } from './provisions';
import type { ScenarioTree } from './useScenarioTree';
import { partyOf } from './parties';
import FactCells from './FactCells.vue';
import { fieldLabel } from './labels';

const props = withDefaults(defineProps<{ tree: ScenarioTree; node: ProvisionNode; depth?: number }>(), { depth: 0 });
const { selection, hovered, onlyParty, placed, notes, select, labelOf, lawName } = props.tree;

const open = ref(true);
// With one party chosen every provision stays, with only that party's
// values: that shows where in the law it comes back.
const rows = computed(() => (placed.value.byNode.get(props.node.id) ?? []).map(({ field, facts }) => ({
  field, facts: facts.filter((f) => onlyParty.value === null || partyOf(f) === onlyParty.value),
})));
const proposals = computed(() => notes.value.proposals.filter((p) => p.provision === props.node.id).length);
const provides = computed(() => {
  const also = props.node.alsoFor.map(labelOf);
  return `Levert ${props.node.provides.map((p) => fieldLabel(p)).join(', ')}${also.length ? ` · ook voor ${also.join(' en ')}` : ''}`;
});
const isCurrent = (fact: string | null, field: string | null) =>
  selection.value?.node === props.node.id && selection.value.fact === fact && selection.value.field === field;
</script>

<template>
  <nldd-list-item
    :expanded="open || undefined"
    :data-testid="`provision-${node.id}`"
    @mouseover.stop="hovered = node.id"
    @focusin.stop="hovered = node.id"
  >
    <nldd-spacer-cell v-for="i in depth" :key="i" size="20"></nldd-spacer-cell>
    <nldd-list-item-segment
      button
      disclosure
      :accessible-label="`Gegevens en onderliggende bepalingen van ${labelOf(node.id)}`"
      @click.stop="open = !open"
    >
      <nldd-icon-cell icon="chevron-right" size="16"></nldd-icon-cell>
    </nldd-list-item-segment>
    <nldd-list-item-segment button width="full" :current="isCurrent(null, null) || undefined" @click.stop="select(node.id)">
      <nldd-text-cell :overline="lawName(node.lawId)" :text="`Artikel ${node.article.number}`" :supporting-text="provides"></nldd-text-cell>
      <nldd-cell v-if="proposals" width="fit-content">
        <nldd-badge size="sm" color="accent" icon="idea" :text="String(proposals)" :accessible-label="`Voorstellen: ${proposals}`"></nldd-badge>
      </nldd-cell>
    </nldd-list-item-segment>

    <template v-for="{ field, facts } in rows" :key="field.name">
      <nldd-list-item
        v-for="fact in facts"
        :key="fact.id"
        slot="children"
        size="sm"
        button
        :current="isCurrent(fact.id, field.name) || undefined"
        :data-testid="`fact-${fact.id}`"
        @click.stop="select(node.id, field.name, fact)"
      >
        <nldd-spacer-cell v-for="i in depth + 2" :key="i" size="20"></nldd-spacer-cell>
        <FactCells :tree="tree" :field="field" :fact="fact" party />
      </nldd-list-item>
      <nldd-list-item
        v-if="!facts.length && onlyParty === null"
        slot="children"
        size="sm"
        button
        :current="isCurrent(null, field.name) || undefined"
        @click.stop="select(node.id, field.name)"
      >
        <nldd-spacer-cell v-for="i in depth + 2" :key="i" size="20"></nldd-spacer-cell>
        <nldd-text-cell color="secondary" :text="fieldLabel(field.name)" supporting-text="Niet opgegeven in dit scenario"></nldd-text-cell>
      </nldd-list-item>
    </template>
    <nldd-list-item v-if="node.missing.length" slot="children" size="sm">
      <nldd-spacer-cell v-for="i in depth + 2" :key="i" size="20"></nldd-spacer-cell>
      <nldd-text-cell color="warning" text="Niet gevonden" :supporting-text="node.missing.map(lawName).join(', ')"></nldd-text-cell>
    </nldd-list-item>
    <ProvisionBranch v-for="child in node.children" :key="child.id" slot="children" :tree="tree" :node="child" :depth="depth + 1" />
  </nldd-list-item>
</template>
