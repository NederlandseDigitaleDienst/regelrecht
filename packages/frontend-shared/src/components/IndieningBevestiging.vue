<script setup lang="ts">
// The page after a submission, as the design system's confirmation pattern
// draws it in its extended form: the outcome as the page's h1 with the success
// icon above it, the reference under it, a list of what happens now and who
// does it, and one secondary way on. The focus goes to the heading once the
// page shows, so a screen reader hears at once that it worked; the page title
// is the app's to set, as each app names its pages its own way.
// What happens now is the caller's: each app reads it from what its server or
// cell says is open, never from a step of a particular law. While it loads
// (`stappen` null) the list shows that; when it fails, why.
// Shared by RegelHet and the chronolexografie poc.
import { computed, onMounted, onUnmounted, ref } from 'vue';
import { opHetSpoor } from '../stappen';
import type { BevestigingStap } from '../stappen';

const props = withDefaults(
  defineProps<{
    /** What happened, such as "We hebben uw aanvraag ontvangen": the h1 of the page. */
    kop: string;
    /** The reference and what else to know about the submission, directly under the heading. */
    tekst: string;
    stappen: BevestigingStap[] | null;
    /** Why what happens now did not load. */
    stappenFout?: string;
    /** The one way on: a navigation, so with `href` where the app has one. */
    actie: { tekst: string; href?: string };
    kopVervolg?: string;
  }>(),
  { stappenFout: '', kopVervolg: 'Wat er nu gebeurt' },
);
const emit = defineEmits<{ actie: [] }>();

const rijen = computed(() => opHetSpoor(props.stappen ?? []));
const kopElement = ref<HTMLElement | null>(null);
/** How long the heading waits for the page to settle before it gives up taking the focus. */
const FOCUS_WACHTTIJD_MS = 1000;
// The heading can take the focus only once it is drawn: a custom element
// around it may not have its slot in place yet. And a sheet that closed for
// this page keeps the focus on its button until its animation ends, then
// drops it on the body. So check on each frame for a while, and take the
// focus whenever nothing has it; focus someone put elsewhere stays there.
// Once the reader clicks or types, the page is theirs and the check stops.
onMounted(() => {
  const tot = performance.now() + FOCUS_WACHTTIJD_MS;
  let gebruikt = false;
  const stop = () => (gebruikt = true);
  document.addEventListener('pointerdown', stop, { capture: true, once: true });
  document.addEventListener('keydown', stop, { capture: true, once: true });
  onUnmounted(() => {
    document.removeEventListener('pointerdown', stop, { capture: true });
    document.removeEventListener('keydown', stop, { capture: true });
  });
  const probeer = () => {
    const kop = kopElement.value;
    if (gebruikt || !kop?.isConnected) return;
    const actief = document.activeElement;
    if (!actief || actief === document.body) kop.focus({ preventScroll: true });
    if (performance.now() < tot) requestAnimationFrame(probeer);
  };
  probeer();
});

/** A click on the way on: the app navigates itself, without reloading the page. */
function volg(e: Event) {
  if (props.actie.href) e.preventDefault();
  emit('actie');
}
</script>

<template>
  <nldd-icon icon="success" color="success" size="48"></nldd-icon>
  <nldd-spacer size="8"></nldd-spacer>
  <nldd-title size="display-3">
    <h1 ref="kopElement" tabindex="-1">{{ kop }}</h1>
  </nldd-title>
  <nldd-spacer size="8"></nldd-spacer>
  <nldd-text :text="tekst"></nldd-text>

  <nldd-spacer size="32"></nldd-spacer>
  <nldd-title :text="kopVervolg" heading-level="2" size="display-5"></nldd-title>
  <nldd-spacer size="12"></nldd-spacer>
  <nldd-inline-dialog
    v-if="stappenFout"
    icon="warning"
    icon-color="critical"
    horizontal-alignment="left"
    text="Niet te zeggen wat er nu gebeurt"
    :supporting-text="stappenFout"
  ></nldd-inline-dialog>
  <nldd-activity-indicator v-else-if="!stappen" :text="kopVervolg" show-text></nldd-activity-indicator>
  <nldd-list v-else dividers="never" :accessible-label="kopVervolg">
    <nldd-list-item v-for="(r, i) in rijen" :key="i">
      <nldd-step-cell
        :status="r.status"
        size="md"
        :position="r.positie"
        :icon="r.gedaan ? 'check-mark' : undefined"
        :text="r.gedaan ? undefined : String(i + 1)"
      ></nldd-step-cell>
      <nldd-spacer-cell size="12"></nldd-spacer-cell>
      <nldd-text-cell :text="r.tekst" :supporting-text="r.toelichting"></nldd-text-cell>
    </nldd-list-item>
  </nldd-list>

  <nldd-spacer size="32"></nldd-spacer>
  <nldd-button-group>
    <nldd-button appearance="secondary" :href="actie.href" :text="actie.tekst" @click="volg"></nldd-button>
  </nldd-button-group>
</template>
