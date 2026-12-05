<script setup lang="ts">
import { computed, onActivated, onMounted } from 'vue';
import { comparisonSlides, COMPARISON_PAGE } from '../comparison/slides';
import { useComparisonRun } from '../comparison/useComparisonRun';
import { useI18n } from '../i18n/index.js';
import { usePresentation } from '../presentation/usePresentation';

// The Vergelijking tab plays the comparison slides: the deck's own overlay
// (PresentationDeck.vue), fed a second list of slides as a detour. This page is
// what remains when those slides are closed on this route: a way to start
// again, at any slide, and the link to the page the slides follow.
//
// The tab only shows while the feature LANGUAGE_COMPARISON is on (App.vue).

const p = usePresentation();
const { t } = useI18n();
const { load } = useComparisonRun();
const slides = computed(() => comparisonSlides(t));

function start(i = 0) {
  // The runtimes load while the first slides are told, so Run answers at once.
  load();
  p.startDetour(slides.value, i);
}
function startOnArrival() {
  if (!p.inDetour.value) start(0);
}
onMounted(startOnArrival);
onActivated(startOnArrival);
</script>

<template>
  <nldd-page>
    <nldd-simple-section width="720px">
      <nldd-title slot="header" size="display-2">
        <p slot="overline">{{ t('vgl.page.overline') }}</p>
        <h1>{{ t('vgl.page.title') }}</h1>
        <p slot="supporting-text">{{ t('vgl.page.subtitle') }}</p>
        <nldd-button slot="end" appearance="primary" start-icon="play" :text="t('vgl.page.start')" @click="start(0)"></nldd-button>
      </nldd-title>
      <nldd-rich-text spacing="tight">
        <p>
          {{ t('vgl.page.docs') }}
          <a :href="COMPARISON_PAGE" target="_blank" rel="noopener noreferrer">{{ COMPARISON_PAGE.replace('https://', '') }}</a>
        </p>
      </nldd-rich-text>
      <nldd-spacer size="16"></nldd-spacer>
      <nldd-title size="display-4">
        <h2>{{ t('home.presentation.slides.label') }}</h2>
        <p slot="supporting-text">{{ t('vgl.page.slides.hint') }}</p>
      </nldd-title>
      <nldd-list appearance="box-base" :accessible-label="t('home.presentation.slides.label')">
        <nldd-list-item v-for="(s, i) in slides" :key="i" size="sm" button @click="start(i)">
          <nldd-text-cell size="sm" color="secondary" width="fit-content" min-width="32px" :text="String(i + 1)"></nldd-text-cell>
          <nldd-text-cell size="sm" :text="s.title ?? s.lines?.[0]?.replaceAll('**', '') ?? ''" :supporting-text="s.overline"></nldd-text-cell>
        </nldd-list-item>
      </nldd-list>
    </nldd-simple-section>
  </nldd-page>
</template>
