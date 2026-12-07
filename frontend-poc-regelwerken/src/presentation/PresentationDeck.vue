<script setup>
// The deck, ported from the RegelRecht demo (frontend-demo/src/presentation/PresentationDeck.vue):
// a Rijkshuisstijl-blue panel, full-screen for statements, a left rail while the app runs on
// the right. Slides are data (dias.yaml); this component only knows how to render each kind.
// Simplified: one language, no recorded walkthrough, no presenter-name persistence.
import { computed, ref } from 'vue';
import { usePresentation } from './usePresentation.js';
import { bySlug } from '../winkel/store.js';

const p = usePresentation();

/** A store slide whose package is not established yet: the store has nothing to show. */
const notYetEstablished = computed(() => {
  const m = p.current.value?.route?.match(/^\/winkel\/([^/]+)$/);
  const v = m ? bySlug(m[1]) : null;
  return v && v.status !== 'gepubliceerd' ? v : null;
});

const today = new Date().toLocaleDateString('nl-NL', { day: 'numeric', month: 'long', year: 'numeric' });
const presenter = ref('');
const counter = computed(() => `${p.index.value + 1} / ${p.total.value}`);
const progress = computed(() => `${((p.index.value + 1) / p.total.value) * 100}%`);
const isLast = computed(() => p.index.value === p.total.value - 1);

/** `**bold**` in a line → <strong>, everything else escaped. */
function emphasize(line) {
  const escaped = String(line).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
  return escaped.replace(/\*\*(.+?)\*\*/g, '<strong>$1</strong>');
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="p.active.value && p.current.value"
      class="deck"
      :class="{ full: p.isFull.value }"
      role="region"
      aria-label="Presentatie"
    >
      <div class="stage">
        <div class="content">
          <div class="content-main">
            <template v-if="p.current.value.kind === 'title'">
              <span class="overline">{{ today }}</span>
              <h1 class="title title-hero">{{ p.current.value.title }}</h1>
              <p v-if="p.current.value.subtitle" class="lead lead-hero">{{ p.current.value.subtitle }}</p>
              <div class="title-meta">
                <input v-model="presenter" class="presenter" placeholder="Naam presentator" aria-label="Naam presentator" />
                <span v-if="p.current.value.footer">{{ p.current.value.footer }}</span>
              </div>
            </template>

            <template v-else-if="p.current.value.kind === 'statement'">
              <span v-if="p.current.value.overline" class="overline">{{ p.current.value.overline }}</span>
              <h1 class="title statement">
                <span
                  v-for="(line, j) in p.current.value.lines"
                  :key="j"
                  class="statement-line"
                  v-html="emphasize(line)"
                ></span>
              </h1>
            </template>

            <template v-else-if="p.current.value.kind === 'closing' || p.current.value.kind === 'section'">
              <span v-if="p.current.value.overline" class="overline">{{ p.current.value.overline }}</span>
              <h1 class="title title-hero">{{ p.current.value.title }}</h1>
              <ul v-if="p.current.value.lines?.length" class="bullets bullets-plain">
                <li v-for="(line, j) in p.current.value.lines" :key="j" v-html="emphasize(line)"></li>
              </ul>
              <a
                v-if="p.current.value.link"
                class="slide-link"
                :href="p.current.value.link.href"
                target="_blank"
                rel="noopener noreferrer"
                >{{ p.current.value.link.label }}</a
              >
            </template>

            <template v-else>
              <span v-if="p.current.value.overline" class="overline">{{ p.current.value.overline }}</span>
              <h1 class="title">{{ p.current.value.title }}</h1>
              <p v-if="p.current.value.lead" class="lead" v-html="emphasize(p.current.value.lead)"></p>
              <ul v-if="p.current.value.bullets?.length" class="bullets">
                <li v-for="(b, j) in p.current.value.bullets" :key="j" v-html="emphasize(b)"></li>
              </ul>
              <p v-if="notYetEstablished" class="lead notice">
                {{ notYetEstablished.titel }} is nog niet vastgesteld, dus de winkel heeft het nog niet. Ga
                terug naar de keuring en onderteken eerst.
              </p>
            </template>
          </div>
        </div>
      </div>

      <div class="footer">
        <div class="footer-text">
          <span class="counter" :aria-label="`Dia ${p.index.value + 1} van ${p.total.value}`">{{ counter }}</span>
          <div class="hints">
            <span class="hint">
              <nldd-keyboard-shortcut size="sm" color="content" keys="←" always-visible></nldd-keyboard-shortcut>
              <nldd-keyboard-shortcut size="sm" color="content" keys="→" always-visible></nldd-keyboard-shortcut>
              of
              <nldd-keyboard-shortcut size="sm" color="content" keys="Space" always-visible></nldd-keyboard-shortcut>
              bladeren
            </span>
            <span class="hint">
              <nldd-keyboard-shortcut size="sm" color="content" keys="Esc" always-visible></nldd-keyboard-shortcut>
              stoppen
            </span>
            <span class="hint">
              <nldd-keyboard-shortcut size="sm" color="content" keys="F" always-visible></nldd-keyboard-shortcut>
              volledig scherm
            </span>
          </div>
        </div>
        <nldd-button-bar>
          <nldd-icon-button
            appearance="content-tinted"
            icon="back"
            text="Vorige"
            tooltip-timing="never"
            :disabled="p.index.value === 0 || undefined"
            @click="p.prev()"
          ></nldd-icon-button>
          <nldd-button v-if="isLast" appearance="content-tinted" text="Sluiten" @click="p.stop()"></nldd-button>
          <nldd-icon-button
            v-else
            appearance="content-tinted"
            icon="forward"
            text="Volgende"
            tooltip-timing="never"
            @click="p.next()"
          ></nldd-icon-button>
        </nldd-button-bar>
      </div>
      <div class="progress" aria-hidden="true"><div class="progress-fill" :style="{ width: progress }"></div></div>
    </div>
  </Teleport>
</template>

<style scoped>
/* Custom CSS on purpose, as in the RegelRecht demo: the design system has no presentation
 * component. Colours come from design-system tokens; the deck is always dark blue with
 * white ink (`color-scheme: light` keeps the lintblauw scale on its dark end in both modes).
 * The typography is one ladder in steps of `--slide-unit`, a percentage of the stage width. */
.deck {
  container-type: inline-size;
  --scale: 1;
  --slide-floor: 11px;
  position: fixed;
  inset: 0 auto 0 0;
  width: 36vw;
  z-index: 80;
  display: flex;
  flex-direction: column;
  padding: 3rem 2.75rem 3rem;
  box-sizing: border-box;
  color-scheme: light;
  --ink: var(--primitives-color-coolgray-0);
  --ink-96: color-mix(in srgb, var(--ink) 96%, transparent);
  --ink-85: color-mix(in srgb, var(--ink) 85%, transparent);
  --ink-72: color-mix(in srgb, var(--ink) 72%, transparent);
  --ink-35: color-mix(in srgb, var(--ink) 35%, transparent);
  --ink-18: color-mix(in srgb, var(--ink) 18%, transparent);
  color: var(--ink);
  --context-content-color: var(--ink);
  --context-background-color: var(--primitives-color-lintblauw-750);
  background: linear-gradient(
    160deg,
    var(--primitives-color-lintblauw-750) 0%,
    var(--primitives-color-lintblauw-700) 100%
  );
  box-shadow: 4px 0 24px rgb(0 0 0 / 0.25);
  font-family: 'RijksSans', system-ui, sans-serif;
  transition:
    width 0.5s cubic-bezier(0.22, 1, 0.36, 1),
    padding 0.5s cubic-bezier(0.22, 1, 0.36, 1);
}
.deck.full {
  width: 100vw;
  padding: 2vh 0 1.5rem;
  container-type: normal;
}
.deck.full .stage {
  --scale: 1;
  --slide-floor: 0px;
  width: min(100%, 1600px);
  margin: 0 auto;
  padding: 3vh clamp(2rem, 5vw, 6rem);
  box-sizing: border-box;
}
.deck.full .footer {
  padding-inline: clamp(1.5rem, 4vw, 4rem);
}
.stage {
  --slide-unit: max(var(--slide-floor, 0px), calc(1cqw * var(--scale)));
  container-type: inline-size;
  flex: 1 1 auto;
  min-height: 0;
  display: flex;
  flex-direction: column;
}
/* A slide never scrolls: the type scales with the stage instead. */
.content {
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  min-height: 0;
  overflow: hidden;
}
.content-main {
  flex: 1 1 auto;
  display: flex;
  flex-direction: column;
  justify-content: center;
  gap: max(0.5rem, calc(1.6 * var(--slide-unit)));
}
.overline {
  font-size: max(0.72rem, calc(1.6 * var(--slide-unit)));
  font-weight: 600;
  letter-spacing: 0.02em;
  color: var(--ink-72);
}
.title {
  font-family: 'RijksoverheidSerif', Georgia, serif;
  font-weight: 700;
  font-size: max(1.2rem, calc(5.2 * var(--slide-unit)));
  line-height: 1.06;
  letter-spacing: -0.015em;
  text-wrap: balance;
  margin: 0;
  color: var(--ink);
}
.title-hero {
  font-size: max(1.6rem, calc(8.5 * var(--slide-unit)));
}
.statement {
  font-size: max(1.1rem, calc(5.2 * var(--slide-unit)));
  line-height: 1.18;
  font-weight: 400;
  letter-spacing: -0.01em;
}
.statement-line {
  display: block;
  text-wrap: balance;
}
.statement :deep(strong),
.bullets :deep(strong),
.lead :deep(strong) {
  font-weight: 700;
}
.lead {
  font-size: max(0.85rem, calc(2.6 * var(--slide-unit)));
  line-height: 1.4;
  margin: 0;
  font-weight: 500;
  text-wrap: pretty;
}
.lead-hero {
  font-family: 'RijksoverheidSerif', Georgia, serif;
  font-style: italic;
  font-weight: 400;
  font-size: max(1rem, calc(3.6 * var(--slide-unit)));
  color: color-mix(in srgb, var(--ink) 90%, transparent);
}
.bullets {
  font-size: max(0.8rem, calc(2.2 * var(--slide-unit)));
  line-height: 1.45;
  margin: 0;
  padding-left: 1.3em;
  display: flex;
  flex-direction: column;
  gap: calc(0.9 * var(--slide-unit));
  color: var(--ink-96);
  text-wrap: pretty;
}
.bullets li::marker {
  color: var(--ink-72);
}
.bullets-plain {
  list-style: none;
  padding-left: 0;
  font-size: max(0.9rem, calc(3 * var(--slide-unit)));
}
.title-meta {
  display: flex;
  flex-direction: column;
  gap: 0.35rem;
  margin-top: calc(1.5 * var(--slide-unit));
  font-size: max(0.9rem, calc(1.9 * var(--slide-unit)));
  color: var(--ink-85);
}
.presenter {
  font: inherit;
  font-weight: 600;
  color: var(--ink);
  background: transparent;
  border: 0;
  border-bottom: 1px solid var(--ink-35);
  padding: 0.1rem 0;
  width: min(24ch, 100%);
  outline: none;
}
.presenter::placeholder {
  color: color-mix(in srgb, var(--ink) 50%, transparent);
}
.presenter:focus {
  border-bottom-color: var(--ink);
}
.notice {
  padding-left: 0.75em;
  border-left: 3px solid var(--primitives-color-donkergeel-200);
}
.slide-link {
  align-self: flex-start;
  margin-top: calc(1.5 * var(--slide-unit));
  font-size: max(0.95rem, calc(2 * var(--slide-unit)));
  font-weight: 600;
  color: var(--ink);
  text-decoration: underline;
  text-underline-offset: 4px;
}
.footer {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 1rem;
  padding-top: 1rem;
}
.footer-text {
  display: flex;
  flex-direction: column;
  gap: 0.6rem;
  min-width: 0;
}
.counter {
  font-size: 0.95rem;
  font-weight: 600;
  color: var(--ink-72);
  font-variant-numeric: tabular-nums;
}
.hints {
  display: flex;
  flex-wrap: wrap;
  gap: 0.4rem 1rem;
  font-size: 0.8rem;
  color: color-mix(in srgb, var(--ink) 70%, transparent);
}
.hint {
  display: inline-flex;
  align-items: center;
  gap: 0.35rem;
}
.progress {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 3px;
  background: var(--ink-18);
}
.progress-fill {
  height: 100%;
  background: var(--primitives-color-donkergeel-200);
  transition: width 0.3s ease;
}
@media (max-width: 1024px) {
  .deck {
    width: 100vw;
  }
}
</style>
