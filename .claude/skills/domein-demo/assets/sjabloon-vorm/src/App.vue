<script setup>
import { computed, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { TABS } from './router.js';
import { stand } from './lib/presentatieStand.js';

// De schil: één balk met links de pill voor de presentatie en de tabbladen van
// de demo, daaronder het actieve tabblad. <keep-alive> houdt vast wat je in een
// tabblad had geopend of ingevuld als je even naar de presentatie gaat.
const route = useRoute();
const router = useRouter();

// De pill opent de presentatie op de dia waar je was, en sluit haar weer naar
// het tabblad van de demo waar je vandaan kwam.
const inPresentatie = computed(() => route.name === 'presentatie');
watch(() => route.fullPath, (pad) => { if (route.name && !inPresentatie.value) stand.terug = pad; }, { immediate: true });
const wissel = () => router.push(inPresentatie.value ? stand.terug : '/presentatie');
</script>

<template>
  <nldd-app-view background="tinted">
    <nldd-bar-split-view>
      <nldd-container slot="toolbar" padding="8" background="base">
        <nldd-toolbar size="md" label="Navigatie">
          <nldd-toolbar-item slot="start" :priority="100">
            <button type="button" class="pill" :aria-label="inPresentatie ? 'Sluit de presentatie' : 'Open de presentatie'" @click="wissel">
              <nldd-icon :icon="inPresentatie ? 'dismiss' : 'display'" size="16"></nldd-icon>
              <span>{{ inPresentatie ? 'Sluit presentatie' : 'Presentatie' }}</span>
              <span v-if="!inPresentatie && stand.aantal" class="teller">{{ stand.dia + 1 }}/{{ stand.aantal }}</span>
            </button>
          </nldd-toolbar-item>
          <nldd-toolbar-item slot="start" :priority="90">
            <nldd-tab-bar size="md" navigation accessible-label="Onderdelen van de demo">
              <nldd-tab-bar-item
                v-for="tab in TABS"
                :key="tab.name"
                :text="tab.text"
                :href="tab.path"
                :current="route.name === tab.name || undefined"
                @click.prevent="router.push(tab.path)"
              >
                <nldd-icon slot="icon" :icon="tab.icon"></nldd-icon>
              </nldd-tab-bar-item>
            </nldd-tab-bar>
          </nldd-toolbar-item>
        </nldd-toolbar>
      </nldd-container>

      <nldd-split-view-pane slot="main" has-content>
        <router-view v-slot="{ Component }">
          <keep-alive>
            <component :is="Component" />
          </keep-alive>
        </router-view>
      </nldd-split-view-pane>
    </nldd-bar-split-view>
  </nldd-app-view>
</template>

<style scoped>
/* De pill voor de presentatie: maten van een md-control, neutraal getint, volledig rond. */
.pill { display: inline-flex; align-items: center; gap: 8px; min-height: var(--semantics-controls-md-min-size, 40px); padding: 0 16px; border: 0; border-radius: var(--primitives-corner-radius-full, 999px); font: inherit; font-weight: var(--primitives-font-weight-body-medium, 500); line-height: 1.2; white-space: nowrap; cursor: pointer; background: var(--semantics-buttons-neutral-tinted-background-color, #e9ecf0); color: var(--semantics-buttons-neutral-tinted-content-color, #1b1f24); transition: background-color 0.12s; }
.pill:hover { background: var(--semantics-buttons-neutral-tinted-is-hovered-background-color, #dde1e7); }
.pill:focus-visible { outline: none; box-shadow: var(--semantics-focus-ring-box-shadow, 0 0 0 3px #7aa7e0); }
.pill .teller { padding: 2px 8px; border-radius: 999px; font-size: 0.8em; font-variant-numeric: tabular-nums; background: var(--semantics-surfaces-base-background-color, white); }
</style>
