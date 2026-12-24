<script setup lang="ts">
/** What people would change about the parameters of a provision. A note, no change to the law. */
import { computed, ref } from 'vue';
import { PROPOSAL_KINDS, type ProposalKind } from './annotations';
import { eventValue } from './fieldEvents';
import { PROPOSALS } from './labels';
import type { ScenarioTree } from './useScenarioTree';

const props = defineProps<{ tree: ScenarioTree; provision: string; field: string | null }>();
const { notes, addProposal, removeProposal, selection, select } = props.tree;

const proposals = computed(() => notes.value.proposals.filter((p) => p.provision === props.provision));
const writing = ref(false);
const kind = ref<ProposalKind>('ontbreekt');
const text = ref('');
const basis = ref('');
const failed = ref(false);

function start() {
  // Pin the provision: without a choice the pane follows the pointer, and the draft with it.
  if (selection.value === null) select(props.provision);
  // From a field the proposal is about that field; from the provision, about what is not there.
  kind.value = props.field ? 'anders' : 'ontbreekt';
  text.value = props.field ? `${props.field}: ` : '';
  basis.value = '';
  failed.value = false;
  writing.value = true;
}
function add() {
  failed.value = !text.value.trim();
  if (failed.value) return;
  addProposal({ provision: props.provision, kind: kind.value, text: text.value, basis: basis.value });
  writing.value = false;
}
</script>

<template>
  <nldd-container gap="8" data-testid="proposals">
    <nldd-title size="display-6" :heading-level="3" text="Voorstellen" supporting-text="Een notitie bij dit scenario. Ze verandert de wet en de uitkomst niet."></nldd-title>
    <nldd-list v-if="proposals.length" accessible-label="Voorstellen bij deze bepaling">
      <nldd-list-item v-for="(p, i) in proposals" :key="i" size="sm">
        <nldd-text-cell :overline="PROPOSALS[p.kind]" :text="p.text" :supporting-text="p.basis ? `Vindplaats: ${p.basis}` : 'Geen vindplaats genoemd'"></nldd-text-cell>
        <nldd-list-item-segment button :accessible-label="`Verwijder voorstel: ${p.text}`" @click="removeProposal(p)">
          <nldd-icon-cell icon="delete" size="20"></nldd-icon-cell>
        </nldd-list-item-segment>
      </nldd-list-item>
    </nldd-list>
    <nldd-button v-if="!writing" size="sm" start-icon="idea" text="Voorstel doen" data-testid="proposal-start" @click="start"></nldd-button>
    <template v-else>
      <nldd-form-field label="Wat is er met het gegeven?">
        <nldd-dropdown>
          <select :value="kind" @change="kind = ($event.target as HTMLSelectElement).value as ProposalKind">
            <option v-for="k in PROPOSAL_KINDS" :key="k" :value="k">{{ PROPOSALS[k] }}</option>
          </select>
        </nldd-dropdown>
      </nldd-form-field>
      <nldd-form-field label="Toelichting">
        <nldd-multi-line-text-field
          rows="2"
          :value="text"
          :invalid="failed || undefined"
          :unmet="failed ? 'proposal-text-rule' : undefined"
          data-testid="proposal-text"
          @input="text = eventValue($event)"
        ></nldd-multi-line-text-field>
        <nldd-validation-list>
          <nldd-validation-item id="proposal-text-rule">Schrijf op wat je voorstelt</nldd-validation-item>
        </nldd-validation-list>
      </nldd-form-field>
      <nldd-form-field label="Vindplaats" optional>
        <nldd-text-field width="full" :value="basis" @input="basis = eventValue($event)"></nldd-text-field>
      </nldd-form-field>
      <nldd-button-group orientation="horizontal">
        <nldd-button size="sm" appearance="primary" text="Voorstel toevoegen" data-testid="proposal-add" @click="add"></nldd-button>
        <nldd-button size="sm" text="Annuleren" @click="writing = false"></nldd-button>
      </nldd-button-group>
    </template>
  </nldd-container>
</template>
