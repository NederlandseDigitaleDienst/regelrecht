<script setup lang="ts">
/** The provision next to the tree: the chosen value, its rules or its text, and the proposals on it. */
import { computed, ref } from 'vue';
import type { Token } from '@regelrecht/frontend-shared/regelrijm/index';
import RegelRijmText from '../../regelrijm/RegelRijmText.vue';
import ArticleText from '../../components/ArticleText.vue';
import FactDetail from './FactDetail.vue';
import ProposalList from './ProposalList.vue';
import { eventValue } from './fieldEvents';
import { fieldLabel, showValue } from './labels';
import { rulesOf, type Rule } from './rules';
import type { ScenarioTree } from './useScenarioTree';

const props = defineProps<{ tree: ScenarioTree; outputs: Record<string, unknown> | null }>();
const { shown: node, selection, chosen, placed, select, labelOf } = props.tree;

const reading = ref('regelrijm');
const field = computed(() => {
  const s = selection.value;
  return s?.field && s.node === node.value?.id ? node.value.fields.find((f) => f.name === s.field) ?? null : null;
});

/** The rules, or why they cannot be read: half-way through an edit a rule may not render. */
const rules = computed((): { list: Rule[]; error: string | null } => {
  if (!node.value) return { list: [], error: null };
  try {
    return { list: rulesOf(node.value, labelOf), error: null };
  } catch (e) {
    return { list: [], error: e instanceof Error ? e.message : String(e) };
  }
});

const nameOf = (ref: string) => ref.slice(1).split('.')[0] ?? '';
const askedHere = computed(() => new Map((placed.value.byNode.get(node.value?.id ?? '') ?? []).map((a) => [a.field.name, a])));
/** The hint on a name: its value in this scenario, or the provision that provides it. */
function hintsOf(rule: Rule): Map<string, string> {
  const hints = new Map(rule.hints);
  for (const ref of rule.refs) {
    const asked = askedHere.value.get(nameOf(ref));
    if (asked) hints.set(ref, asked.facts.map((f) => showValue(f.raw, asked.field)).join(' / ') || 'Niet opgegeven in dit scenario');
  }
  return hints;
}
const elsewhere = (rule: Rule) => new Set(rule.refs.filter((r) => node.value?.links.has(nameOf(r))));
const followable = (rule: Rule) => new Set([...elsewhere(rule), ...rule.refs.filter((r) => askedHere.value.has(nameOf(r)))]);
function follow(seg: Token) {
  if (!node.value || seg.ref === undefined) return;
  const name = nameOf(seg.ref);
  const target = node.value.links.get(name);
  if (target) select(target);
  else select(node.value.id, name, askedHere.value.get(name)?.facts[0] ?? null);
}
</script>

<template>
  <nldd-container v-if="node" gap="24" data-testid="provision-detail">
    <nldd-container v-if="field" gap="16">
      <nldd-title size="display-6" :heading-level="3" :text="fieldLabel(field.name)" :supporting-text="field.description || field.name"></nldd-title>
      <FactDetail v-if="chosen" :key="chosen.fact.id" :tree="tree" :item="chosen" :outputs="outputs" />
      <nldd-banner v-else size="sm" text="Niet opgegeven" supporting-text="Deze bepaling vraagt dit gegeven, maar het scenario noemt het niet."></nldd-banner>
    </nldd-container>

    <nldd-container gap="8">
      <nldd-segmented-control width="full" size="sm" accessible-label="Bepaling lezen als" :value="reading" @change="reading = eventValue($event)">
        <nldd-segmented-control-item value="regelrijm" text="RegelRijm"></nldd-segmented-control-item>
        <nldd-segmented-control-item value="wettekst" text="Wettekst"></nldd-segmented-control-item>
      </nldd-segmented-control>
      <template v-if="reading === 'regelrijm'">
        <nldd-inline-dialog v-if="rules.error" variant="alert" text="Deze regel is nog niet te lezen" :supporting-text="rules.error"></nldd-inline-dialog>
        <nldd-banner
          v-else-if="!rules.list.length"
          size="sm"
          text="Geen rekenregel"
          supporting-text="Deze bepaling geeft een gegeven door zonder iets uit te rekenen. Kies Wettekst om haar te lezen."
        ></nldd-banner>
        <nldd-box v-for="rule in rules.list" :key="rule.output" background="tinted">
          <nldd-container padding="12">
            <RegelRijmText
              :segments="rule.segments"
              interactive
              :navigable="followable(rule)"
              :blocks="elsewhere(rule)"
              :hints="hintsOf(rule)"
              @follow="follow"
            />
          </nldd-container>
        </nldd-box>
      </template>
      <ArticleText v-else :article="node.article" />
      <nldd-link v-if="node.article.url" size="sm" :href="node.article.url" target="_blank" text="Bekijk op wetten.overheid.nl" end-icon="external-link"></nldd-link>
    </nldd-container>

    <ProposalList :key="`${node.id}|${field?.name ?? ''}`" :tree="tree" :provision="node.id" :field="field?.name ?? null" />
  </nldd-container>
</template>
