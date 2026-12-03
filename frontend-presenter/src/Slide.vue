<script setup>
import { computed } from 'vue';
import EditableBlock from './EditableBlock.vue';
import { bodyBlocks, splitFrontmatter } from './lib/slideDoc.js';
import { cardSet, groupCards } from './lib/cards.js';

// One slide file, rendered like the demo deck's slide kinds
// (frontend-demo/src/presentation/PresentationDeck.vue):
//   title      # Titel, first paragraph is the subtitle, presenter + affiliation
//   statement  every paragraph is one big line
//   section    # Titel + plain lines
//   closing    same as section
//   kaarten    # Titel + a row of cards, one per ## heading (see lib/cards.js)
//   stappen    the same, with arrows between the cards
//   tijdlijn   columns from `kolommen:`; each --- row has a card per column, a row
//              with one card spans all columns, a card `## -` is an empty cell
//   content    # Titel + any markdown (the default)

const props = defineProps({
  src: { type: String, required: true },
  deckMeta: { type: Object, default: () => ({}) },
  editing: { type: Boolean, default: false },
});
const emit = defineEmits(['replace', 'append', 'meta']);

const fm = computed(() => splitFrontmatter(props.src).fm);
const kind = computed(() => fm.value.kind ?? 'content');
const all = computed(() => bodyBlocks(props.src));

const titleBlock = computed(() => {
  const first = all.value[0];
  return first?.token.type === 'heading' && first.token.depth === 1 ? first : null;
});
const rest = computed(() => all.value.slice(titleBlock.value ? 1 : 0));
// On a title slide the first paragraph under the title is the subtitle.
const subtitleBlock = computed(() => (kind.value === 'title' && rest.value[0]?.token.type === 'paragraph' ? rest.value[0] : null));
const bodyAfterSubtitle = computed(() => rest.value.slice(subtitleBlock.value ? 1 : 0));

// Cards: numbered across all rows, so `kern: 3` means the third card on the slide.
const cards = computed(() => {
  const kern = cardSet(fm.value.kern);
  const zacht = cardSet(fm.value.zacht);
  const zwart = cardSet(fm.value.zwart);
  let n = 0;
  return groupCards(rest.value).map((row) => ({
    lead: row.lead,
    cards: row.cards.map((c) => ({ ...c, n: ++n, kern: kern.has(n), zacht: zacht.has(n), zwart: zwart.has(n) })),
  }));
});
// `nummers: true` counts from 1; `nummers: 0` (any whole number) starts there.
// `kern` and `zacht` keep counting card positions from 1, whatever is shown.
const kolommen = computed(() => (Array.isArray(fm.value.kolommen) ? fm.value.kolommen.map(String) : []));
const isLeeg = (c) => c.heading.token.text.trim() === '-';
const numbered = computed(() => fm.value.nummers === true || Number.isInteger(fm.value.nummers));
const firstNumber = computed(() => (Number.isInteger(fm.value.nummers) ? fm.value.nummers : 1));

const today = new Date().toLocaleDateString('nl-NL', { day: 'numeric', month: 'long', year: 'numeric' });
const dateLine = computed(() => fm.value.date ?? props.deckMeta.date ?? today);

// Blocks are keyed by position, not by offset: a save that changes the length
// of one block must not remount (and close) an edit open in a later one.
function replace(block, text) {
  emit('replace', block, text);
}
function savePresenter(e) {
  const v = e.target?.value ?? '';
  if (v !== (props.deckMeta.presenter ?? '')) emit('meta', 'presenter', v);
}
function saveAffiliation(e) {
  const v = e.target?.value ?? '';
  if (v !== (props.deckMeta.affiliation ?? '')) emit('meta', 'affiliation', v);
}
</script>

<template>
  <div class="content" :class="`kind-${kind}`">
    <div class="content-main">
      <!-- Title slide -->
      <template v-if="kind === 'title'">
        <span class="overline">{{ dateLine }}</span>
        <h1 v-if="titleBlock" class="title title-hero">
          <EditableBlock :block="titleBlock" :editing="editing" inline @commit="replace(titleBlock, $event)" />
        </h1>
        <p v-if="subtitleBlock" class="lead lead-hero">
          <EditableBlock :block="subtitleBlock" :editing="editing" inline @commit="replace(subtitleBlock, $event)" />
        </p>
        <div class="md">
          <EditableBlock v-for="(b, j) in bodyAfterSubtitle" :key="j" :block="b" :editing="editing" @commit="replace(b, $event)" />
        </div>
        <div class="title-meta">
          <input class="presenter" :value="deckMeta.presenter ?? ''" placeholder="Naam presentator" aria-label="Naam presentator" @change="savePresenter" />
          <span v-if="fm.footer" class="affiliation">{{ fm.footer }}</span>
          <input v-else class="presenter affiliation" :value="deckMeta.affiliation ?? ''" placeholder="Organisatie" aria-label="Organisatie" @change="saveAffiliation" />
        </div>
      </template>

      <!-- Statement slide: a few big lines, one per paragraph -->
      <template v-else-if="kind === 'statement'">
        <span v-if="fm.overline" class="overline">{{ fm.overline }}</span>
        <div class="title statement" role="heading" aria-level="1">
          <EditableBlock v-for="(b, j) in all" :key="j" class="statement-line" :block="b" :editing="editing" inline @commit="replace(b, $event)" />
        </div>
      </template>

      <!-- Section / closing: a big title with a few plain lines -->
      <template v-else-if="kind === 'section' || kind === 'closing'">
        <span v-if="fm.overline" class="overline">{{ fm.overline }}</span>
        <h1 v-if="titleBlock" class="title title-hero">
          <EditableBlock :block="titleBlock" :editing="editing" inline @commit="replace(titleBlock, $event)" />
        </h1>
        <div class="md md-plain">
          <EditableBlock v-for="(b, j) in rest" :key="j" :block="b" :editing="editing" @commit="replace(b, $event)" />
        </div>
      </template>

      <!-- Cards: a row of cards per --- -->
      <template v-else-if="kind === 'kaarten' || kind === 'stappen'">
        <span v-if="fm.overline" class="overline">{{ fm.overline }}</span>
        <h1 v-if="titleBlock" class="title">
          <EditableBlock :block="titleBlock" :editing="editing" inline @commit="replace(titleBlock, $event)" />
        </h1>
        <div class="kaarten" :class="{ stappen: kind === 'stappen', kader: !!fm.kader }">
          <span v-if="fm.kader" class="kader-label">{{ fm.kader }}</span>
          <div v-for="(row, r) in cards" :key="r" :class="row.lead.length && row.cards.length ? 'kaarten-groep' : 'kaarten-los'">
          <div v-if="row.lead.length" :class="row.cards.length ? 'kaarten-groep-label' : 'md'">
            <EditableBlock v-for="(b, j) in row.lead" :key="j" :block="b" :editing="editing" @commit="replace(b, $event)" />
          </div>
          <div v-if="row.cards.length" class="kaarten-rij" :class="{ klein: r > 0 }">
            <div v-for="c in row.cards" :key="c.n" class="kaart" :class="{ kern: c.kern, zacht: c.zacht, zwart: c.zwart }">
              <span v-if="numbered" class="kaart-nr" aria-hidden="true">{{ c.n - 1 + firstNumber }}</span>
              <span v-if="c.label" class="kaart-label">
                <EditableBlock :block="c.label" :editing="editing" inline @commit="replace(c.label, $event)" />
              </span>
              <h2 class="kaart-kop">
                <EditableBlock :block="c.heading" :editing="editing" inline @commit="replace(c.heading, $event)" />
              </h2>
              <div class="kaart-tekst">
                <EditableBlock v-for="(b, j) in c.body" :key="j" :block="b" :editing="editing" @commit="replace(b, $event)" />
              </div>
            </div>
          </div>
          </div>
        </div>
      </template>

      <!-- Timeline: column headers, then rows of cards; one card spans all columns -->
      <template v-else-if="kind === 'tijdlijn'">
        <span v-if="fm.overline" class="overline">{{ fm.overline }}</span>
        <h1 v-if="titleBlock" class="title">
          <EditableBlock :block="titleBlock" :editing="editing" inline @commit="replace(titleBlock, $event)" />
        </h1>
        <div class="tijdlijn" :style="{ '--kolommen': Math.max(kolommen.length, 1) }">
          <span v-for="(k, i) in kolommen" :key="`k${i}`" class="tijdlijn-kop">{{ k }}</span>
          <template v-for="(row, r) in cards" :key="r">
            <div v-for="b in row.lead" :key="`l${r}`" class="tijdlijn-breed md">
              <EditableBlock :block="b" :editing="editing" @commit="replace(b, $event)" />
            </div>
            <template v-for="c in row.cards" :key="c.n">
              <div v-if="isLeeg(c)" class="tijdlijn-leeg" :class="{ 'tijdlijn-breed': row.cards.length === 1 }" aria-hidden="true"></div>
              <div v-else class="kaart" :class="{ kern: c.kern, zacht: c.zacht, zwart: c.zwart, 'tijdlijn-breed': row.cards.length === 1 }">
                <span v-if="c.label" class="kaart-label">
                  <EditableBlock :block="c.label" :editing="editing" inline @commit="replace(c.label, $event)" />
                </span>
                <h2 class="kaart-kop">
                  <EditableBlock :block="c.heading" :editing="editing" inline @commit="replace(c.heading, $event)" />
                </h2>
                <div class="kaart-tekst">
                  <EditableBlock v-for="(b, j) in c.body" :key="j" :block="b" :editing="editing" @commit="replace(b, $event)" />
                </div>
              </div>
            </template>
          </template>
        </div>
      </template>

      <!-- Content slide: title + markdown -->
      <template v-else>
        <span v-if="fm.overline" class="overline">{{ fm.overline }}</span>
        <h1 v-if="titleBlock" class="title">
          <EditableBlock :block="titleBlock" :editing="editing" inline @commit="replace(titleBlock, $event)" />
        </h1>
        <div class="md">
          <EditableBlock v-for="(b, j) in rest" :key="j" :block="b" :editing="editing" @commit="replace(b, $event)" />
        </div>
      </template>

      <nldd-button
        v-if="editing"
        class="add-block"
        variant="inherit-tinted"
        size="sm"
        start-icon="add"
        text="Blok toevoegen"
        @click="emit('append')"
      ></nldd-button>
    </div>
    <div v-if="fm.note" class="content-foot">
      <p class="note">{{ fm.note }}</p>
    </div>
  </div>
</template>
