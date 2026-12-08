<script setup lang="ts">
import { computed, onMounted, onUnmounted, reactive, ref } from 'vue';
import QrCode from '../components/QrCode.vue';
import { intlLocale } from '../data/format';
import { DEFAULT_LOCALE, useI18n } from '../i18n/index.js';
import { LAYER_CODE, LAYER_ORDER, LAYER_RUNS, LAYER_TOTALS, type RunnableKey } from '../../../docs/src/comparison/layer-sources';
import type { Step } from '../../../docs/src/comparison/layer-runners';
import { ADDED, enrichment, growth, INTRODUCED, LANGUAGES, NAMES, OPEN, STAGES, SITE, STATUTE, type ComparisonContent } from './slides';
import { useComparisonRun, type Outcome } from './useComparisonRun';

// The body of a comparison slide. The deck renders the overline, the title and
// the lead itself (they are plain slide fields); this component adds what is
// particular to the kind: statute text, code in three columns, the live
// answers, the tally.

const props = defineProps<{ content: ComparisonContent }>();
const { t, locale } = useI18n();
const { outcomes, revealed, load, reveal, runEdited } = useComparisonRun();

const LANGS = LANGUAGES;
// Names of languages, not words: the same in every dictionary.

// i18n-ok: no text is chosen here. The statute is Dutch in every language; in
// Dutch it stands alone, elsewhere the reader's own words come first.
const dutch = computed(() => locale.value === DEFAULT_LOCALE);

/** The quotes whose Dutch text is shown under the translation. */
const original = reactive(new Set<number>());
function toggleOriginal(i: number) {
  if (original.has(i)) original.delete(i);
  else original.add(i);
}

const step = computed(() => (props.content.type === 'law' || props.content.type === 'code' ? props.content.step : null));
const code = computed(() => (step.value ? LAYER_CODE[step.value] : null));
/** A step in which no language changed anything outside its file shows two files per column, and has no room for a sentence under each. */
const tight = computed(() => !!code.value && LANGS.every((l) => code.value![l].outside.kind === 'none'));
/** One language on its own (`only`): its code, large and editable, without the tags. */
const only = computed(() => (props.content.type === 'code' ? props.content.only : undefined));
const columns = computed(() => (only.value ? [only.value] : LANGS));
/*
 * A slide of one language shows its own run and does not reveal the step: the
 * slide with all three still waits for its own Run.
 */
const soloShown = ref(false);
const shown = computed(() => !!step.value && (only.value ? soloShown.value : revealed.has(step.value)));

// A new formatter per call: one made at module level would keep the language it was made in.
const euro = (n: number) => new Intl.NumberFormat(intlLocale(), { style: 'currency', currency: 'EUR' }).format(n);

/** What a runtime answered in one run, in the reader's language. */
function answer(s: Step | undefined): { text: string; words?: string } {
  if (!s) return { text: t('vgl.run.nothing') };
  const z = s.zorgtoeslag;
  if ('error' in z) return { text: t('vgl.run.refuses'), words: z.error };
  const weeks = (n: number | undefined) => (n === undefined ? t('vgl.run.no_period') : t('vgl.run.weeks', { n }));
  const v = s.verblijfsvergunning;
  if (v) {
    return { text: t('vgl.run.two', { allowance: weeks(z.weeks), permit: 'error' in v ? t('vgl.run.refuses') : weeks(v.weeks) }) };
  }
  const amount = z.amount === undefined ? t('vgl.run.no_amount') : t('vgl.run.amount', { amount: euro(z.amount) });
  return { text: z.weeks === undefined ? amount : t('vgl.run.amount_weeks', { amount, weeks: weeks(z.weeks) }) };
}

/*
 * On a slide of one language the code is editable. `drafts` holds what the
 * presenter typed, per file; `edited` the run on it, which replaces the shared
 * run for this slide only. Both go when the slide does.
 */
// Vue sets `value` on every render of an element, changed or not, so the
// editor is bound to the draft: bound to `f.code` it snapped back to the
// original as soon as anything on the slide redrew.
const drafts = reactive<Record<string, string>>({});
const edited = ref<Outcome | 'computing' | null>(null);
const edits = computed(() => {
  if (!only.value || !code.value) return [];
  return code.value[only.value].files.flatMap((f) => {
    const to = drafts[f.file];
    return to !== undefined && to !== f.code ? [{ from: f.code, to }] : [];
  });
});

function onEdit(file: string, e: Event) {
  const value = (e as CustomEvent<{ value?: string }>).detail?.value ?? (e.target as HTMLTextAreaElement | null)?.value;
  if (typeof value === 'string') drafts[file] = value;
}

/** Run the step: the shared run, or this language on the edited code. */
async function run() {
  if (!step.value) return;
  const lang = only.value;
  if (lang) {
    load();
    soloShown.value = true;
  } else {
    reveal(step.value);
  }
  if (!lang || !edits.value.length) {
    edited.value = null;
    return;
  }
  edited.value = 'computing';
  edited.value = await runEdited(lang, edits.value);
}

/** Per language the lines under its column: one per run of the step. */
const answers = computed(() => {
  if (!step.value) return null;
  const runs = LAYER_RUNS[step.value];
  return Object.fromEntries(
    LANGS.map((lang) => {
      const mine = lang === only.value ? edited.value : null;
      const o = mine === 'computing' ? undefined : (mine ?? outcomes[lang]);
      if (!o) return [lang, { state: 'computing' as const, lines: [] }];
      if ('failed' in o) return [lang, { state: 'failed' as const, lines: [], error: o.failed }];
      return [
        lang,
        {
          state: 'done' as const,
          lines: runs.map((r) => ({ label: r.label ? t(`vgl.run.label.${r.label}`) : '', ...answer(o.steps[r.index]) })),
        },
      ];
    }),
  ) as Record<RunnableKey, { state: 'computing' | 'failed' | 'done'; lines: { label: string; text: string; words?: string }[]; error?: string }>;
});

/** All three answered, and in the same words. */
const agree = computed(() => {
  const a = answers.value;
  if (!a || LANGS.some((l) => a[l].state !== 'done')) return false;
  const told = (l: RunnableKey) => a[l].lines.map((x) => `${x.label}${x.text}`).join('|');
  return LANGS.every((l) => told(l) === told('regelrecht'));
});

/** Typing in a field: the editors keep their text in a shadow root, so look along the composed path. */
function typing(e: Event): boolean {
  return e.composedPath().some((n) => (n as Element).matches?.('input, textarea, select, [contenteditable]'));
}

function onKey(e: KeyboardEvent) {
  if (props.content.type !== 'code' || !step.value) return;
  if (e.key !== 'r' && e.key !== 'R') return;
  if (e.metaKey || e.ctrlKey || e.altKey) return;
  if (typing(e)) return;
  void run();
}

/** A slide of one language runs by itself, a second after it comes up. */
const AUTO_RUN_MS = 1000;
let timer: ReturnType<typeof setTimeout> | undefined;
onMounted(() => {
  window.addEventListener('keydown', onKey);
  if (only.value && step.value) timer = setTimeout(() => void run(), AUTO_RUN_MS);
});
onUnmounted(() => {
  window.removeEventListener('keydown', onKey);
  clearTimeout(timer);
});

/** The tag under a column: what the step asked outside the regulation's own file. */
function outsideTag(lang: RunnableKey): string {
  if (!step.value) return '';
  const o = LAYER_CODE[step.value][lang].outside;
  if (o.kind === 'edit') return t('vgl.outside.edit', { n: o.lines });
  if (o.kind === 'caller') return t('vgl.outside.caller');
  return t('vgl.outside.none');
}

/** The cell of the tally: the same words as the tag on the step's slide. */
function tallyCell(key: (typeof LAYER_ORDER)[number], lang: RunnableKey): string {
  const o = LAYER_CODE[key][lang].outside;
  if (o.kind === 'edit') return t('vgl.outside.edit', { n: o.lines });
  if (o.kind === 'caller') return t('vgl.outside.caller');
  return t('vgl.outside.none');
}
function total(lang: RunnableKey): string {
  const n = LAYER_TOTALS[lang];
  if (n.edits) return t('vgl.tally.total.edits', { lines: n.lines, files: n.edits });
  if (n.caller) return t('vgl.tally.total.caller', { n: n.caller });
  return t('vgl.tally.total.none');
}
</script>

<template>
  <!-- One article as harvested and as enriched -->
  <div v-if="content.type === 'enrich'" class="cmp-columns cmp-columns--two">
    <section class="cmp-column">
      <h2 class="cmp-heading">{{ t('vgl.enrich.harvested') }}</h2>
      <nldd-code-viewer class="cmp-code" appearance="box-tinted" language="yaml" wrap no-copy>{{ enrichment().harvested }}</nldd-code-viewer>
      <p class="cmp-note">{{ t('vgl.enrich.harvested.note') }}</p>
    </section>
    <section class="cmp-column">
      <h2 class="cmp-heading">{{ t('vgl.enrich.enriched') }}</h2>
      <nldd-code-viewer class="cmp-code" appearance="box-tinted" language="yaml" wrap no-copy>{{ enrichment().enriched }}</nldd-code-viewer>
      <p class="cmp-note">{{ t('vgl.enrich.enriched.note') }}</p>
    </section>
  </div>

  <!-- A gap the language marked, and the construct that closed it -->
  <div v-else-if="content.type === 'growth'" class="cmp-columns cmp-columns--two">
    <section class="cmp-column">
      <h2 class="cmp-heading">{{ t('vgl.growth.before') }}</h2>
      <nldd-code-viewer class="cmp-code" appearance="box-tinted" language="yaml" wrap no-copy>{{ growth(t).before }}</nldd-code-viewer>
      <p class="cmp-note">{{ t('vgl.growth.before.note') }}</p>
    </section>
    <section class="cmp-column">
      <h2 class="cmp-heading">{{ t('vgl.growth.after') }}</h2>
      <nldd-code-viewer class="cmp-code" appearance="box-tinted" language="yaml" wrap no-copy>{{ growth(t).after }}</nldd-code-viewer>
      <p class="cmp-note">{{ t('vgl.growth.after.note') }}</p>
    </section>
  </div>

  <!-- What laws made us add, and what we think is still missing -->
  <div v-else-if="content.type === 'features'" class="cmp-columns cmp-columns--features">
    <section class="cmp-column">
      <h2 class="cmp-heading">{{ t('vgl.features.added') }}</h2>
      <ul class="cmp-list">
        <li v-for="f in ADDED" :key="f.key">
          <code class="cmp-construct">{{ f.construct }}</code>
          <span>{{ t(`vgl.features.added.${f.key}`) }}</span>
          <span class="cmp-rfc">{{ f.rfc }}</span>
        </li>
      </ul>
    </section>
    <section class="cmp-column">
      <h2 class="cmp-heading">{{ t('vgl.features.open') }}</h2>
      <ul class="cmp-list cmp-list--plain">
        <li v-for="f in OPEN" :key="f.key">
          <span>{{ t(`vgl.features.open.${f.key}`) }}</span>
          <span class="cmp-rfc">{{ f.rfc }}</span>
        </li>
      </ul>
    </section>
  </div>

  <!-- How a rulework is made: a language model per stage, a gate after each -->
  <ol v-else-if="content.type === 'method'" class="cmp-case cmp-method">
    <li v-for="stage in STAGES" :key="stage">
      <strong>{{ t(`vgl.method.${stage}.name`) }}</strong>
      <span>{{ t(`vgl.method.${stage}.does`) }}</span>
      <span class="cmp-gate">
        <span class="cmp-gate-label">{{ t('vgl.method.gate') }}</span>
        {{ t(`vgl.method.${stage}.gate`) }}
      </span>
    </li>
  </ol>

  <!-- The three ways the regulations connect, one row per step -->
  <ol v-else-if="content.type === 'case'" class="cmp-case">
    <li v-for="step in LAYER_ORDER" :key="step">
      <strong>{{ t(`vgl.concept.${step}`) }}</strong>
      <span>{{ t(`vgl.case.${step}.does`) }}</span>
    </li>
  </ol>

  <!-- What the statute says -->
  <div v-else-if="content.type === 'law' && step" class="cmp-law">
    <figure v-for="(q, i) in STATUTE[step]" :key="i" class="cmp-quote">
      <template v-if="dutch">
        <blockquote lang="nl">{{ q.text }}</blockquote>
      </template>
      <template v-else>
        <blockquote>{{ t(`vgl.law.${step}.${i}.gloss`) }}</blockquote>
        <p v-if="original.has(i)" :id="`cmp-original-${i}`" class="cmp-original">
          <span>{{ t('vgl.law.original') }}</span> <span lang="nl">{{ q.text }}</span>
        </p>
      </template>
      <figcaption>
        <a :href="q.url" target="_blank" rel="noopener noreferrer">{{ t(`vgl.law.${step}.${i}.cite`) }}</a>
        <!-- The Dutch text is there on a click, so the slide reads in the audience's language first. -->
        <nldd-button
          v-if="!dutch"
          appearance="content-tinted"
          size="xs"
          :text="t('vgl.law.show_original')"
          :expanded="original.has(i)"
          @click="toggleOriginal(i)"
        ></nldd-button>
      </figcaption>
    </figure>
  </div>

  <!-- The step in three languages, and what the runtimes answer -->
  <div v-else-if="content.type === 'code' && step && code" class="cmp-step">
    <div class="cmp-columns" :class="only ? 'cmp-columns--one' : 'cmp-columns--three'">
      <section v-for="lang in columns" :key="lang" class="cmp-column">
        <h2 v-if="!only" class="cmp-heading">{{ NAMES[lang] }}</h2>
        <div class="cmp-files">
          <div v-for="f in code[lang].files" :key="f.file" class="cmp-file">
            <span class="cmp-filename">{{ f.file }}</span>
            <!-- Alone, the whole passage, editable; it runs with the full files around it. -->
            <nldd-code-editor
              v-if="only"
              class="cmp-code"
              :language="f.grammar"
              :value="drafts[f.file] ?? f.code"
              :accessible-label="f.file"
              wrap
              @input="onEdit(f.file, $event)"
            ></nldd-code-editor>
            <!-- `brief` where the whole passage does not fit a slide; the docs page shows all of it. -->
            <nldd-code-viewer v-else class="cmp-code" appearance="box-tinted" :language="f.grammar" wrap no-copy>{{ f.brief ?? f.code }}</nldd-code-viewer>
          </div>
          <!-- Alone, the answers and the button go under the first file, which is the short one, beside the second. -->
          <div v-if="only && answers" class="cmp-solo">
            <div class="cmp-answer" :class="{ 'cmp-answer--waiting': !shown }" aria-live="polite">
          <template v-if="!shown"></template>
          <span v-else-if="answers[lang].state === 'computing'">{{ t('vgl.run.computing') }}</span>
          <span v-else-if="answers[lang].state === 'failed'">{{ t('vgl.run.failed', { error: answers[lang].error }) }}</span>
          <template v-else>
            <p v-for="(line, i) in answers[lang].lines" :key="i">
              <span v-if="line.label" class="cmp-answer-label">{{ line.label }}</span>
              <strong>{{ line.text }}</strong>
              <code v-if="line.words" class="cmp-words">{{ line.words }}</code>
            </p>
          </template>
            </div>
            <div class="cmp-run">
              <nldd-button appearance="content-tinted" start-icon="play" :text="t(edits.length ? 'vgl.run.button_edit' : 'vgl.run.button')" @click="run()"></nldd-button>
              <span v-if="shown" class="cmp-run-hint">{{ t('vgl.run.edit_hint') }}</span>
            </div>
          </div>
        </div>
        <!-- In the first step every file is new, so there is nothing outside it to change yet: no tag. -->
        <div v-if="!only && step !== INTRODUCED" class="cmp-outside" :class="`cmp-outside--${code[lang].outside.kind}`">
          <span class="cmp-tag">{{ outsideTag(lang) }}</span>
          <!-- Where nothing changed the tag says it all, and the slide needs the height for code. -->
          <span v-if="code[lang].outside.kind !== 'none' || !tight" class="cmp-says">{{ t(`vgl.code.${step}.${lang}`) }}</span>
          <nldd-code-viewer v-if="code[lang].outside.code && code[lang].outside.kind !== 'none'" class="cmp-code" appearance="box-tinted" :language="code[lang].outside.grammar ?? ''" wrap no-copy>{{ code[lang].outside.code }}</nldd-code-viewer>
        </div>
        <div v-if="answers && !only" class="cmp-answer" :class="{ 'cmp-answer--waiting': !shown }" aria-live="polite">
          <template v-if="!shown"></template>
          <span v-else-if="answers[lang].state === 'computing'">{{ t('vgl.run.computing') }}</span>
          <span v-else-if="answers[lang].state === 'failed'">{{ t('vgl.run.failed', { error: answers[lang].error }) }}</span>
          <template v-else>
            <p v-for="(line, i) in answers[lang].lines" :key="i">
              <span v-if="line.label" class="cmp-answer-label">{{ line.label }}</span>
              <strong>{{ line.text }}</strong>
              <code v-if="line.words" class="cmp-words">{{ line.words }}</code>
            </p>
          </template>
        </div>
      </section>
    </div>
    <div v-if="!only" class="cmp-run">
      <nldd-button v-if="!shown" appearance="content-tinted" start-icon="play" :text="t('vgl.run.button')" @click="run()"></nldd-button>
      <span v-if="shown && agree" class="cmp-agree">{{ t('vgl.run.agree') }}</span>
      <span v-else-if="shown" class="cmp-run-hint">{{ t('vgl.run.live') }}</span>
    </div>
  </div>

  <!-- What the three steps came to -->
  <div v-else-if="content.type === 'tally'" class="cmp-tally">
    <table>
      <thead>
        <tr>
          <th scope="col">{{ t('vgl.tally.step') }}</th>
          <th v-for="lang in LANGS" :key="lang" scope="col">{{ NAMES[lang] }}</th>
        </tr>
      </thead>
      <tbody>
        <tr v-for="key in LAYER_ORDER" :key="key">
          <th scope="row">{{ t(`vgl.tally.adds.${key}`) }}</th>
          <td v-for="lang in LANGS" :key="lang" :class="`cmp-cell--${LAYER_CODE[key][lang].outside.kind}`">{{ tallyCell(key, lang) }}</td>
        </tr>
        <tr class="cmp-total">
          <th scope="row">{{ t('vgl.tally.total') }}</th>
          <td v-for="lang in LANGS" :key="lang">
            <strong>{{ total(lang) }}</strong>
            <span>{{ t(`vgl.tally.gives.${lang}`) }}</span>
          </td>
        </tr>
      </tbody>
    </table>
    <p class="cmp-note">{{ t('vgl.tally.legalruleml') }}</p>
  </div>

  <!-- The close of the whole talk, the demo and the comparison both -->
  <div v-else-if="content.type === 'invite'" class="cmp-invite">
    <QrCode class="cmp-qr" :value="SITE" :accessible-label="t('vgl.invite.qr')" />
    <div class="cmp-invite-text">
      <ul class="cmp-list cmp-list--plain">
        <li v-for="n in 3" :key="n">{{ t(`vgl.invite.line.${n}`) }}</li>
      </ul>
      <a class="cmp-link" :href="SITE" target="_blank" rel="noopener noreferrer">{{ SITE.replace('https://', '') }}</a>
    </div>
  </div>
</template>

<style scoped>
/* Custom CSS on purpose, like the deck this renders in (PresentationDeck.vue):
 * the design system has no presentation component, and a slide sizes its text
 * by the width of the stage (`--slide-unit`), which no component reads. The
 * colours are the deck's inks (`--ink-*`), derived from design-system tokens
 * there. Listed in frontend-demo/README.md under "Eigen CSS". */
.cmp-columns {
  display: grid;
  gap: calc(1.6 * var(--slide-unit));
  align-items: start;
  min-height: 0;
}
.cmp-columns--two {
  grid-template-columns: repeat(2, minmax(0, 1fr));
}
.cmp-columns--three {
  grid-template-columns: repeat(3, minmax(0, 1fr));
}
.cmp-columns--features {
  grid-template-columns: minmax(0, 3fr) minmax(0, 2fr);
}
.cmp-column {
  display: flex;
  flex-direction: column;
  gap: calc(0.7 * var(--slide-unit));
  min-width: 0;
}
/* The three columns of a step share their rows (subgrid): heading, files,
   what changed outside the file, the answer. So the tags stand on one line
   and the answers on another, however long each language's code is. */
.cmp-columns--three {
  grid-template-rows: auto auto auto auto;
  row-gap: calc(0.5 * var(--slide-unit));
}
.cmp-columns--three .cmp-column {
  display: grid;
  grid-row: span 4;
  grid-template-rows: subgrid;
  gap: 0;
  row-gap: inherit;
}
.cmp-files {
  display: flex;
  flex-direction: column;
  gap: calc(0.7 * var(--slide-unit));
  min-width: 0;
}
.cmp-heading {
  margin: 0;
  font-size: max(0.85rem, calc(1.9 * var(--slide-unit)));
  font-weight: 700;
  color: var(--ink);
  padding-bottom: calc(0.4 * var(--slide-unit));
  border-bottom: 2px solid var(--ink-35);
}
.cmp-file {
  display: flex;
  flex-direction: column;
  gap: calc(0.25 * var(--slide-unit));
  min-width: 0;
}
.cmp-filename {
  font-family: ui-monospace, 'SF Mono', Menlo, Consolas, monospace;
  font-size: max(0.62rem, calc(0.95 * var(--slide-unit)));
  color: var(--ink-72);
}
/*
 * The code viewer keeps its own surface and colours; only its size follows the
 * slide. It sets its font and padding from two design-system tokens inside its
 * shadow root, so a font-size on the element does nothing: the tokens are
 * redefined here, for this element only.
 */
.cmp-code {
  --primitives-font-monospace-sm-regular-snug: var(--primitives-font-weight-body-regular) max(0.6rem, calc(0.95 * var(--slide-unit))) / 1.3
    var(--primitives-font-family-monospace);
  --primitives-space-16: calc(0.6 * var(--slide-unit));
  min-width: 0;
}
/*
 * One language on its own: its files side by side, over the whole slide. The
 * editors draw their focus ring outside their box; the padding keeps it on the
 * slide instead of clipped at its edge.
 */
.cmp-columns--one .cmp-files {
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: calc(1.6 * var(--slide-unit));
  align-items: start;
  padding: 6px;
}
/* The second file runs down the right; the answers and the button fill the left under the first. */
.cmp-columns--one .cmp-file:nth-child(2) {
  grid-column: 2;
  grid-row: 1 / span 2;
}
/* Room for the two answers before they come, so the slide does not move when they do. */
.cmp-solo .cmp-answer {
  min-height: calc(6.8 * var(--slide-unit));
}
.cmp-solo {
  grid-column: 1;
  grid-row: 2;
  display: flex;
  flex-direction: column;
  gap: calc(0.8 * var(--slide-unit));
  min-width: 0;
}
.cmp-note {
  margin: 0;
  font-size: max(0.7rem, calc(1.35 * var(--slide-unit)));
  line-height: 1.4;
  color: var(--ink-85);
  text-wrap: pretty;
}
/* Two columns leave room for code a back row can read. */
.cmp-columns--one .cmp-code,
.cmp-columns--two .cmp-code {
  --primitives-font-monospace-sm-regular-snug: var(--primitives-font-weight-body-regular) max(0.7rem, calc(1.3 * var(--slide-unit))) / 1.35
    var(--primitives-font-family-monospace);
  --primitives-space-16: calc(0.9 * var(--slide-unit));
}
.cmp-outside {
  display: flex;
  flex-direction: column;
  gap: calc(0.35 * var(--slide-unit));
}
.cmp-tag {
  align-self: flex-start;
  font-size: max(0.66rem, calc(1.15 * var(--slide-unit)));
  font-weight: 700;
  padding: 0.15em 0.6em;
  border-radius: 999px;
  border: 1.5px solid var(--ink-55);
  color: var(--ink);
}
/* A change outside the file is the point of the slide: its tag is filled. */
.cmp-outside--edit .cmp-tag,
.cmp-outside--caller .cmp-tag {
  background: var(--ink);
  border-color: var(--ink);
  color: var(--primitives-color-lintblauw-750);
}
.cmp-says {
  font-size: max(0.68rem, calc(1.2 * var(--slide-unit)));
  line-height: 1.35;
  color: var(--ink-85);
  text-wrap: pretty;
}
.cmp-answer {
  padding-top: calc(0.5 * var(--slide-unit));
  border-top: 2px solid var(--primitives-color-donkergeel-200);
  font-size: max(0.72rem, calc(1.35 * var(--slide-unit)));
  line-height: 1.35;
  display: flex;
  flex-direction: column;
  gap: calc(0.3 * var(--slide-unit));
}
/* Before Run: the row is there, so pressing it moves nothing, but it shows nothing. */
.cmp-answer--waiting {
  visibility: hidden;
  min-height: 1.9em;
}
.cmp-answer p {
  margin: 0;
  display: flex;
  flex-wrap: wrap;
  gap: 0 0.5em;
  align-items: baseline;
}
.cmp-answer-label {
  color: var(--ink-72);
}
.cmp-words {
  flex-basis: 100%;
  font-family: ui-monospace, 'SF Mono', Menlo, Consolas, monospace;
  font-size: 0.72em;
  color: var(--ink-72);
  overflow-wrap: anywhere;
  /* A runtime's own error can run to a paragraph; the slide shows how it starts. */
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  overflow: hidden;
}
.cmp-step {
  display: flex;
  flex-direction: column;
  gap: calc(0.6 * var(--slide-unit));
  min-height: 0;
}
.cmp-run {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  min-height: 2.5rem;
  font-size: max(0.75rem, calc(1.35 * var(--slide-unit)));
}
.cmp-agree {
  font-weight: 700;
  color: var(--primitives-color-donkergeel-200);
}
.cmp-run-hint {
  color: var(--ink-72);
}

.cmp-list {
  margin: 0;
  padding: 0;
  list-style: none;
  display: flex;
  flex-direction: column;
  gap: calc(0.85 * var(--slide-unit));
  font-size: max(0.75rem, calc(1.5 * var(--slide-unit)));
  line-height: 1.35;
}
.cmp-list li {
  display: grid;
  grid-template-columns: minmax(0, 15em) minmax(0, 1fr) auto;
  gap: 0 1em;
  align-items: baseline;
}
.cmp-list--plain li {
  grid-template-columns: minmax(0, 1fr) auto;
}
.cmp-construct {
  font-family: ui-monospace, 'SF Mono', Menlo, Consolas, monospace;
  font-size: 0.9em;
  font-weight: 700;
  color: var(--primitives-color-donkergeel-200);
}
.cmp-rfc {
  font-size: 0.8em;
  color: var(--ink-55);
  font-variant-numeric: tabular-nums;
  white-space: nowrap;
}

.cmp-case {
  margin: 0;
  padding: 0;
  list-style: none;
  counter-reset: regulation;
  display: grid;
  grid-template-columns: repeat(4, minmax(0, 1fr));
  gap: calc(1.4 * var(--slide-unit));
  font-size: max(0.75rem, calc(1.5 * var(--slide-unit)));
  line-height: 1.35;
}
.cmp-case li {
  counter-increment: regulation;
  display: flex;
  flex-direction: column;
  gap: calc(0.5 * var(--slide-unit));
  padding-top: calc(0.8 * var(--slide-unit));
  border-top: 2px solid var(--ink-35);
  color: var(--ink-85);
}
.cmp-case li::before {
  content: counter(regulation);
  font-family: 'RijksoverheidSerif', Georgia, serif;
  font-size: 2.2em;
  font-weight: 700;
  line-height: 1;
  color: var(--primitives-color-donkergeel-200);
}
.cmp-case strong {
  color: var(--ink);
  font-size: 1.1em;
}
/*
 * The method: the four columns share their rows (number, name, what it does,
 * gate), so the gates line up however long the text above them runs.
 */
.cmp-method {
  row-gap: calc(0.5 * var(--slide-unit));
}
.cmp-method li {
  display: grid;
  grid-row: span 4;
  grid-template-rows: subgrid;
  align-content: start;
}
/* What a stage has to pass, set apart from what it does. */
.cmp-gate {
  margin-top: calc(0.4 * var(--slide-unit));
  padding-top: calc(0.6 * var(--slide-unit));
  border-top: 1px solid var(--ink-35);
  display: flex;
  flex-direction: column;
  gap: 0.15em;
  color: var(--ink);
}
.cmp-gate-label {
  font-size: 0.72em;
  font-weight: 600;
  letter-spacing: 0.06em;
  text-transform: uppercase;
  color: var(--primitives-color-donkergeel-200);
}

.cmp-law {
  display: flex;
  flex-direction: column;
  gap: calc(2 * var(--slide-unit));
}
.cmp-quote {
  margin: 0;
  padding-left: calc(1.6 * var(--slide-unit));
  border-left: 4px solid var(--primitives-color-donkergeel-200);
  display: flex;
  flex-direction: column;
  gap: calc(0.6 * var(--slide-unit));
}
.cmp-quote blockquote {
  margin: 0;
  font-family: 'RijksoverheidSerif', Georgia, serif;
  font-size: max(1rem, calc(2.7 * var(--slide-unit)));
  line-height: 1.3;
  text-wrap: pretty;
}
.cmp-original {
  margin: 0;
  font-size: max(0.7rem, calc(1.3 * var(--slide-unit)));
  line-height: 1.4;
  color: var(--ink-72);
}
.cmp-quote figcaption {
  font-size: max(0.7rem, calc(1.3 * var(--slide-unit)));
  color: var(--ink-72);
  display: flex;
  align-items: center;
  gap: calc(1 * var(--slide-unit));
}
.cmp-quote a,
.cmp-link {
  color: inherit;
  text-decoration: underline;
  text-underline-offset: 3px;
}

.cmp-tally {
  display: flex;
  flex-direction: column;
  gap: calc(1.2 * var(--slide-unit));
}
.cmp-tally table {
  width: 100%;
  border-collapse: collapse;
  table-layout: fixed;
  font-size: max(0.72rem, calc(1.45 * var(--slide-unit)));
  line-height: 1.35;
}
.cmp-tally th,
.cmp-tally td {
  text-align: left;
  vertical-align: top;
  padding: calc(0.7 * var(--slide-unit)) calc(0.9 * var(--slide-unit));
  border-bottom: 1px solid var(--ink-18);
}
.cmp-tally thead th {
  font-size: 1.1em;
  border-bottom: 2px solid var(--ink-35);
}
.cmp-tally th[scope='row'] {
  font-weight: 600;
  color: var(--ink-85);
}
.cmp-tally td {
  color: var(--ink-72);
}
.cmp-tally .cmp-cell--edit,
.cmp-tally .cmp-cell--caller {
  color: var(--ink);
  font-weight: 700;
}
.cmp-total td {
  color: var(--ink);
  border-bottom: 0;
}
.cmp-total strong {
  display: block;
  color: var(--primitives-color-donkergeel-200);
  margin-bottom: 0.3em;
}
.cmp-total span {
  display: block;
  font-size: 0.82em;
  color: var(--ink-85);
  text-wrap: pretty;
}

.cmp-invite {
  display: flex;
  align-items: center;
  gap: calc(3 * var(--slide-unit));
}
.cmp-qr {
  flex: 0 0 auto;
  width: calc(17 * var(--slide-unit));
  min-width: 9rem;
  /* A QR code needs dark on light to scan; the deck is the other way round. */
  background: var(--ink);
  color: var(--primitives-color-lintblauw-750);
  border-radius: 0.5rem;
}
.cmp-invite-text {
  display: flex;
  flex-direction: column;
  gap: calc(1.4 * var(--slide-unit));
  font-size: max(0.85rem, calc(1.2 * var(--slide-unit)));
}
.cmp-invite .cmp-list {
  font-size: max(0.9rem, calc(2.2 * var(--slide-unit)));
}
.cmp-invite .cmp-list li {
  display: block;
}
.cmp-link {
  font-size: max(0.85rem, calc(1.7 * var(--slide-unit)));
  font-weight: 600;
}

@media (max-width: 900px) {
  .cmp-columns--two,
  .cmp-columns--three,
  .cmp-columns--features,
  .cmp-case {
    grid-template-columns: minmax(0, 1fr);
  }
  .cmp-invite {
    flex-direction: column;
    align-items: flex-start;
  }
}
</style>
