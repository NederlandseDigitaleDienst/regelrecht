<script setup lang="ts">
/** Who takes part in the scenario, and what the law asks about each. Read from the rulework and the scenario, never stored. */
import { computed } from 'vue';
import FactCells from './FactCells.vue';
import { NOT_ASKED, fieldLabel, partyName, showValue } from './labels';
import { partyOf, type Party } from './parties';
import type { Fact } from './facts';
import type { AskedFact, ScenarioTree } from './useScenarioTree';

const props = defineProps<{ tree: ScenarioTree }>();
const { root, asked, placed, parties, authority, onlyParty, selection, select, isUsed, labelOf, partyFor } = props.tree;

const all = computed(() => [...asked.value.values()]);
const groups = computed(() => parties.value.map((party) => ({
  party,
  items: all.value.filter((i) => partyOf(i.fact) === party.id),
})));
/** What is stated without a key. The key a party goes by is its heading already. */
const loose = computed(() => all.value.filter((i) => partyOf(i.fact) === null
  && !parties.value.some((p) => p.subject && p.keyValue === i.fact.raw && [p.keyField, p.role?.name].includes(i.fact.field))));
// A value the run did use belongs to a provision the tree does not reach.
const unplaced = computed(() => placed.value.unasked.filter(isUsed));
const unasked = computed(() => placed.value.unasked.filter((f) => !unplaced.value.includes(f)));

function basisOf({ role, subject }: Party): string {
  const about = subject ? 'Hierover gaat de beslissing. ' : '';
  if (role?.basis.kind === 'law') return `${about}Rol uit ${labelOf(role.basis.provision)}.`;
  if (role?.basis.kind === 'scenario') return `Zo genoemd in het scenario (${role.basis.path}). In deze berekening geeft geen bepaling een rol.`;
  return `${about}In deze berekening geeft geen bepaling een rol.`;
}
const authorityName = computed(() => authority.value?.name ?? (authority.value ? 'Wordt berekend' : 'Niet vastgelegd'));
/** Whose value it is, where there is more than one it could be. */
const whose = (fact: Fact) => {
  const party = parties.value.length > 1 ? partyFor(fact) : null;
  return party ? ` · ${partyName(party)}` : '';
};
const authorityBasis = computed(() => {
  if (!root.value) return '';
  if (!authority.value) return 'Het regelwerk noemt geen bevoegd gezag voor deze beslissing.';
  return authority.value.name ? 'Bevoegd gezag volgens het regelwerk' : `Volgt uit ${fieldLabel(authority.value.output ?? '')}`;
});
const show = ({ node, field, fact }: AskedFact) => select(node, field.name, fact);
</script>

<template>
  <nldd-container gap="24" data-testid="party-panel">
    <nldd-list v-if="root" accessible-label="Wie beslist">
      <nldd-list-item size="sm" button data-testid="party-authority" @click="select(root.id)">
        <nldd-text-cell overline="Wie beslist" :text="authorityName" :supporting-text="authorityBasis"></nldd-text-cell>
      </nldd-list-item>
    </nldd-list>

    <nldd-container v-for="{ party, items } in groups" :key="party.id" gap="4" :data-testid="`party-${party.id}`">
      <nldd-container layout="row" gap="8" vertical-alignment="center">
        <nldd-title
          size="display-6"
          :heading-level="2"
          :text="partyName(party)"
          :supporting-text="`${fieldLabel(party.keyField)} ${party.keyValue}. ${basisOf(party)}`"
        ></nldd-title>
        <nldd-spacer size="flexible" direction="horizontal"></nldd-spacer>
        <nldd-icon-button
          v-if="parties.length > 1"
          size="sm"
          appearance="neutral-transparent"
          :icon="onlyParty === party.id ? 'eye-slash' : 'eye'"
          :text="onlyParty === party.id ? 'Toon alles in de boom' : `Toon alleen ${partyName(party)} in de boom`"
          @click="onlyParty = onlyParty === party.id ? null : party.id"
        ></nldd-icon-button>
      </nldd-container>
      <nldd-list v-if="items.length" :accessible-label="partyName(party)">
        <nldd-list-item v-for="i in items" :key="i.fact.id" size="sm" button :current="selection?.fact === i.fact.id || undefined" @click="show(i)">
          <FactCells :tree="tree" :field="i.field" :fact="i.fact" />
        </nldd-list-item>
      </nldd-list>
      <nldd-list v-else :accessible-label="partyName(party)">
        <nldd-list-item size="sm">
          <nldd-text-cell color="secondary" text="Geen bepaling in de boom vraagt hier iets over"></nldd-text-cell>
        </nldd-list-item>
      </nldd-list>
    </nldd-container>

    <nldd-container v-if="loose.length" gap="4">
      <nldd-title
        size="display-6"
        :heading-level="2"
        text="Los meegegeven"
        supporting-text="Niet in een tabel met een sleutel, dus niet aan een betrokkene te koppelen."
      ></nldd-title>
      <nldd-list accessible-label="Los meegegeven">
        <nldd-list-item v-for="i in loose" :key="i.fact.id" size="sm" button :current="selection?.fact === i.fact.id || undefined" @click="show(i)">
          <FactCells :tree="tree" :field="i.field" :fact="i.fact" />
        </nldd-list-item>
      </nldd-list>
    </nldd-container>

    <nldd-container
      v-for="rest in [
        { title: NOT_ASKED, text: 'Staat wel in het scenario.', facts: unasked },
        { title: 'Wel gebruikt, niet in de boom', text: 'De engine gebruikt dit, maar de boom kent de bepaling nog niet.', facts: unplaced },
      ].filter((r) => r.facts.length)"
      :key="rest.title"
      gap="4"
    >
      <nldd-title size="display-6" :heading-level="2" :text="`${rest.title} (${rest.facts.length})`" :supporting-text="rest.text"></nldd-title>
      <nldd-list :accessible-label="rest.title">
        <nldd-list-item v-for="f in rest.facts" :key="f.id" size="sm">
          <nldd-text-cell color="secondary" :text="fieldLabel(f.field)" :supporting-text="showValue(f.raw, { type: null, unit: null }) + whose(f)"></nldd-text-cell>
        </nldd-list-item>
      </nldd-list>
    </nldd-container>
  </nldd-container>
</template>
