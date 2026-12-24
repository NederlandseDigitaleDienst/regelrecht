/**
 * The tree view of one scenario: the provisions behind its decision, the
 * scenario's values where the law asks for them, and what people note on them.
 *
 * It keeps no copy of the scenario. Values and notes are edits to the open file
 * (scenario/openScenario.ts), shared with the form next to it, so saving and
 * discarding work the same from either view.
 */
import { computed, onScopeDispose, ref, shallowRef, watch, type Ref } from 'vue';
import * as yaml from 'js-yaml';
import { useCorpus } from '../../corpus';
import type { EditorEngine } from '../../composables/useEngine';
import type { LawDocument } from '../../lib/lawFormat';
import { tableCellValue } from '../../gherkin/actions';
import type { ScenarioValues } from '../inputs';
import type { OpenScenario } from '../openScenario';
import type { ScenarioRun } from '../run';
import {
  crucialOf, formatAnnotations, markCrucial, parseAnnotations, type Annotations, type Proposal,
} from './annotations';
import { factsOf, identifies, placeFacts, statedBy, withFact, type Fact } from './facts';
import { authorityOf, partiesOf, partyOf } from './parties';
import { buildProvisions, flatten, type LawVersions, type ProvisionField, type ProvisionNode } from './provisions';
import { readsOf, wasNeeded, wasRead } from './reads';
import { NOTABLE, measure, type Sensitivity } from './sensitivity';

export interface ScenarioTreeInputs {
  file: Readonly<Ref<OpenScenario>>;
  index: Readonly<Ref<number>>;
  run: Readonly<Ref<ScenarioRun | null>>;
  engine: Readonly<Ref<EditorEngine | null>>;
  /** The regelwerken the scenarios need, without the open one. */
  documents: Readonly<Ref<LawVersions>>;
  /** The open regelwerk, unsaved edits included. */
  lawId: Readonly<Ref<string>>;
  lawYaml: Readonly<Ref<string | null>>;
  /** Whether the tree is on screen; nothing is measured while it is not. */
  active: Readonly<Ref<boolean>>;
}

/** What is chosen in the tree: a provision, and perhaps a field and value in it. */
export interface TreeSelection {
  node: string;
  field: string | null;
  fact: string | null;
}

/** A value the law asks for, with where it asks. */
export interface AskedFact {
  fact: Fact;
  field: ProvisionField;
  node: string;
}

const SETTLE_MS = 400;
const TAG_COLORS = ['hemelblauw', 'paars', 'mintgroen', 'oranje', 'roze', 'donkergeel'] as const;
export type TagColor = (typeof TAG_COLORS)[number];

function parseLaw(text: string): LawDocument | null {
  try {
    const doc: unknown = yaml.load(text);
    return doc && typeof doc === 'object' ? (doc as LawDocument) : null;
  } catch {
    return null;
  }
}

export function useScenarioTree(inputs: ScenarioTreeInputs) {
  const corpus = useCorpus();

  // --- Laws ---------------------------------------------------------------
  /** The open regelwerk's versions as saved; the edited one replaces its own. */
  const savedVersions = shallowRef<LawDocument[]>([]);
  watch([inputs.active, inputs.lawId, () => corpus.trajectRef], async ([active, lawId, traject]) => {
    if (!active) return;
    let versions: LawDocument[] = [];
    try {
      versions = (await corpus.versions(lawId)).yamls.map(parseLaw).filter((v) => v !== null);
    } catch (e) {
      console.warn('Could not read the other versions for the scenario tree:', e);
    }
    if (inputs.lawId.value === lawId && corpus.trajectRef === traject) savedVersions.value = versions;
  }, { immediate: true });

  // Half-way through an edit the YAML may not parse; the last tree that did stays.
  const edited = shallowRef<LawDocument | null>(null);
  watch([inputs.active, inputs.lawYaml], ([active, text]) => {
    const doc = active && text ? parseLaw(text) : null;
    if (doc) edited.value = doc;
  }, { immediate: true });

  const laws = computed((): LawVersions => {
    const own = edited.value;
    if (!own?.$id) return inputs.documents.value;
    const others = savedVersions.value.filter((v) => String(v.valid_from) !== String(own.valid_from));
    return new Map([...inputs.documents.value, [own.$id, [own, ...others]]]);
  });

  // --- The scenario ---------------------------------------------------------
  const values = computed((): ScenarioValues | null => inputs.file.value.values.value[inputs.index.value] ?? null);
  const facts = computed(() => (values.value ? factsOf(values.value) : []));
  const question = computed(() => inputs.file.value.inputsFor(inputs.index.value));

  const root = computed(() => {
    const asked = question.value;
    if (!inputs.active.value || !asked?.outputName) return null;
    return buildProvisions(laws.value, {
      lawId: asked.lawId, output: asked.outputName, date: asked.calculationDate, ...statedBy(facts.value),
    });
  });
  const nodes = computed(() => flatten(root.value));
  const placed = computed(() => placeFacts(nodes.value, facts.value));

  /** Every value the law asks for, once. */
  const asked = computed(() => {
    const out = new Map<string, AskedFact>();
    for (const node of nodes.value) {
      for (const { field, facts: hits } of placed.value.byNode.get(node.id) ?? []) {
        for (const fact of hits) if (!out.has(fact.id)) out.set(fact.id, { fact, field, node: node.id });
      }
    }
    return out;
  });

  const trace = computed(() => inputs.run.value?.result?.trace?.root ?? null);
  // --- Who takes part ---------------------------------------------------------
  const parties = computed(() => partiesOf(nodes.value, facts.value, trace.value));
  const authority = computed(() => authorityOf(root.value));
  const colorOf = (id: string): TagColor => TAG_COLORS[Math.max(0, parties.value.findIndex((p) => p.id === id)) % TAG_COLORS.length]!;

  const reads = computed(() => {
    if (!trace.value) return null;
    const keys = new Set(facts.value.flatMap((f) => (f.keyValue ? [f.keyValue] : [])));
    const keyField = facts.value.find((f) => f.keyField && question.value?.parameters[f.keyField] !== undefined)?.keyField;
    return readsOf(trace.value, keys, keyField ? String(question.value?.parameters[keyField]) : null);
  });
  /** Whether the run needed a value; without a trace there is nothing to say, so true. */
  const isRead = (fact: Fact) => reads.value === null
    || wasNeeded(reads.value, fact, effects.value.get(fact.id)?.effect ?? null);
  /** Whether a value outside the tree shows in the run after all, as one only a hook uses. */
  const isUsed = (fact: Fact) => {
    const effect = effects.value.get(fact.id)?.effect;
    return (reads.value !== null && wasRead(reads.value, fact)) || (effect !== undefined && NOTABLE.includes(effect));
  };

  // --- Notes ----------------------------------------------------------------
  const lines = computed(() => inputs.file.value.comments.value[inputs.index.value] ?? []);
  const notes = computed(() => parseAnnotations(lines.value));
  function writeNotes(next: Annotations) {
    inputs.file.value.setComments(new Map([[inputs.index.value, formatAnnotations(next, lines.value)]]));
  }

  const setCrucial = (fact: Fact, reason: string | null) => writeNotes(markCrucial(notes.value, fact, reason));
  const addProposal = (p: Proposal) => writeNotes({ ...notes.value, proposals: [...notes.value.proposals, p] });
  const removeProposal = (p: Proposal) => writeNotes({ ...notes.value, proposals: notes.value.proposals.filter((x) => x !== p) });

  function setValue(fact: Fact, raw: string) {
    if (values.value) inputs.file.value.setValues(inputs.index.value, withFact(values.value, fact, raw));
  }

  // --- Sensitivity ------------------------------------------------------------
  const effects = shallowRef<ReadonlyMap<string, Sensitivity>>(new Map());
  const measuring = ref(false);

  /** What other scenarios state for this field, and the largest number of its kind. */
  function elsewhere(fact: Fact, field: ProvisionField | null): unknown[] {
    const all = inputs.file.value.values.value.flatMap(factsOf).filter((f) => f.raw !== '' && !f.collection);
    const own = all.filter((f) => f.path === fact.path).map((f) => tableCellValue(f.raw));
    if (field?.type !== 'number' && field?.type !== 'amount') return own;
    // A field that is zero in every scenario would otherwise never be tried in earnest.
    const kin = new Set(nodes.value.flatMap((n) => n.fields).filter((f) => f.type === field.type && f.unit === field.unit).map((f) => f.name));
    const numbers = all.filter((f) => kin.has(f.field)).map((f) => tableCellValue(f.raw)).filter((v) => typeof v === 'number');
    return [Math.max(0, ...numbers), ...own];
  }

  let turn = 0;
  // Leaving the screen ends the trials that still run.
  onScopeDispose(() => { turn += 1; });
  watch([inputs.run, inputs.active, nodes], async ([run, active]) => {
    const mine = ++turn;
    effects.value = new Map();
    const engine = inputs.engine.value;
    const q = question.value;
    measuring.value = Boolean(active && engine && q && run?.result?.outputs);
    if (!measuring.value || !engine || !q) return;
    // While someone types, wait for the value to settle.
    await new Promise((resolve) => { setTimeout(resolve, SETTLE_MS); });
    if (mine !== turn) return;
    // A value that points at a person is no candidate: another person is another scenario.
    const measurable = (fact: Fact) => !fact.collection && fact.raw !== '' && !identifies(facts.value, fact);
    const subjects = [
      ...[...asked.value.values()].filter(({ fact }) => measurable(fact))
        .map((a) => ({ fact: a.fact, type: a.field.type, elsewhere: elsewhere(a.fact, a.field) })),
      // A value the tree has no place for can still matter: say so if it does.
      ...placed.value.unasked.filter(measurable).map((fact) => ({ fact, type: null, elsewhere: elsewhere(fact, null) })),
    ];
    const result = await measure(engine, q, subjects, () => mine !== turn);
    if (mine !== turn) return;
    effects.value = result ?? new Map();
    measuring.value = false;
  }, { immediate: true });

  // --- Selection ----------------------------------------------------------------
  const selection = ref<TreeSelection | null>(null);
  const hovered = ref<string | null>(null);
  /** The party whose values are the only ones shown; null shows all. */
  const chosenParty = ref<string | null>(null);
  const onlyParty = computed({
    // An edit can take the party away; its filter goes with it.
    get: () => (parties.value.some((p) => p.id === chosenParty.value) ? chosenParty.value : null),
    set: (id) => { chosenParty.value = id; },
  });
  watch([inputs.index, inputs.file], () => {
    selection.value = null;
    hovered.value = null;
    chosenParty.value = null;
  });
  const nodeOf = (id: string | null | undefined) => nodes.value.find((n) => n.id === id) ?? null;
  /** The provision in the side pane: the chosen one, else the one pointed at, else the decision. */
  const shown = computed(() => nodeOf(selection.value?.node) ?? nodeOf(hovered.value) ?? root.value);
  const chosen = computed(() => (selection.value?.fact ? asked.value.get(selection.value.fact) ?? null : null));

  function select(node: string, field: string | null = null, fact: Fact | null = null) {
    selection.value = { node, field, fact: fact?.id ?? null };
  }
  const labelOf = (id: string) => {
    const n = nodeOf(id);
    return n ? `${corpus.displayName(n.lawId)}, artikel ${n.article.number}` : id;
  };

  return {
    root, nodes, placed, asked, facts, question, isRead, isUsed,
    notes, parties, authority, colorOf,
    partyFor: (fact: Fact) => parties.value.find((p) => p.id === partyOf(fact)) ?? null,
    crucialOf: (fact: Fact) => crucialOf(notes.value, fact),
    identifies: (fact: Fact) => identifies(facts.value, fact),
    setCrucial, addProposal, removeProposal, setValue,
    effects, measuring,
    selection, hovered, onlyParty, shown, chosen, select,
    clear: () => { selection.value = null; },
    lawName: (id: string) => corpus.displayName(id), labelOf,
  };
}

export type ScenarioTree = ReturnType<typeof useScenarioTree>;
