<script setup>
// The application shell (NLDD pattern "applicatie"): one main toolbar with the three
// sections of the store, a status bar that says this is an exploration with fictional
// signatures, and the screen for the current route.
import { computed, ref } from 'vue';
import { route, sections, go } from './winkel/route.js';
import { store, ACTING_FOR } from './winkel/store.js';
import StoreView from './views/StoreView.vue';
import PublishedView from './views/PublishedView.vue';
import InboxView from './views/InboxView.vue';
import EstablishView from './views/EstablishView.vue';
import LogView from './views/LogView.vue';
import TestbaanView from './views/TestbaanView.vue';
import VerkenningView from './views/VerkenningView.vue';
import ReadSheet from './components/ReadSheet.vue';
import AboutDemo from './components/AboutDemo.vue';
import PresentationDeck from './presentation/PresentationDeck.vue';
import { usePresentation, startFromAddress } from './presentation/usePresentation.js';
import { onMounted } from 'vue';

const presentation = usePresentation();
onMounted(startFromAddress);

const screen = computed(() => {
  if (route.section === 'vaststellen') return route.slug ? EstablishView : InboxView;
  if (route.section === 'log') return LogView;
  if (route.section === 'testbaan') return TestbaanView;
  if (route.section === 'verkenning') return VerkenningView;
  return route.slug ? PublishedView : StoreView;
});

const waiting = computed(
  () =>
    store.vaststellingen.filter((v) => v.uitvoerder.id === ACTING_FOR && v.status !== 'gepubliceerd')
      .length,
);

const actingFor = computed(() => store.vaststellingen.find((v) => v.uitvoerder.id === ACTING_FOR));

const aboutOpen = ref(false);
</script>

<template>
  <nldd-shell>
    <nldd-bar-split-view>
      <nldd-status-bar
        slot="status"
        variant="warning"
        button
        text="Verkenning: fictieve regelwerken, een demo-CA en nagebootste tijdstempels. Niets hier is een geldige ondertekening."
        @click="aboutOpen = true"
      ></nldd-status-bar>

      <nldd-container slot="toolbar-top" above="md" padding="8">
        <nldd-toolbar accessible-label="RR Regelwerk aan de winkel">
          <nldd-toolbar-item slot="start" priority="3">
            <nldd-tab-bar navigation accessible-label="Secties">
              <nldd-tab-bar-item
                v-for="s in sections"
                :key="s.id"
                :href="`#/${s.id}`"
                :text="s.id === 'vaststellen' && waiting ? `${s.text} (${waiting})` : s.text"
                :current="route.section === s.id || undefined"
              ></nldd-tab-bar-item>
            </nldd-tab-bar>
            <nldd-menu-group slot="overflow" text="Secties">
              <nldd-menu-item
                v-for="s in sections"
                :key="s.id"
                type="radio"
                :text="s.text"
                :selected="route.section === s.id || undefined"
                @select="go(`/${s.id}`)"
              ></nldd-menu-item>
            </nldd-menu-group>
          </nldd-toolbar-item>
          <nldd-toolbar-item slot="end" priority="1">
            <nldd-icon-button icon="account" text="Account" expandable>
              <nldd-menu slot="popup" placement="bottom-end">
                <nldd-identity
                  slot="header"
                  :text="actingFor?.ondertekenaar.functie"
                  :supporting-text="actingFor?.bevoegd_gezag.naam"
                ></nldd-identity>
                <nldd-menu-item icon="info" text="Over deze demo" @select="aboutOpen = true"></nldd-menu-item>
                <nldd-menu-item icon="presentation" text="Presentatie starten (Shift+P)" @select="presentation.start(0)"></nldd-menu-item>
              </nldd-menu>
            </nldd-icon-button>
            <nldd-menu-group slot="overflow" text="Account">
              <nldd-menu-item icon="info" text="Over deze demo" @select="aboutOpen = true"></nldd-menu-item>
              <nldd-menu-item icon="presentation" text="Presentatie starten" @select="presentation.start(0)"></nldd-menu-item>
            </nldd-menu-group>
          </nldd-toolbar-item>
        </nldd-toolbar>
      </nldd-container>

      <!-- The page goes straight into the bar split view. A navigation split view here
           (with only a main pane) made the shell pick nested scrolling, which needs a
           definite height on every ancestor; without one it clipped the whole app. -->
      <component :is="screen" :key="route.path" slot="main" />

      <nldd-container slot="toolbar-bottom" only="sm" padding="8">
        <nldd-toolbar size="lg" accessible-label="RR Regelwerk aan de winkel">
          <nldd-toolbar-item slot="start">
            <nldd-tab-bar navigation accessible-label="Secties">
              <nldd-tab-bar-item
                v-for="s in sections"
                :key="s.id"
                :icon="s.icon"
                :href="`#/${s.id}`"
                :text="s.text"
                :current="route.section === s.id || undefined"
              ></nldd-tab-bar-item>
            </nldd-tab-bar>
            <nldd-menu-group slot="overflow" text="Secties">
              <nldd-menu-item
                v-for="s in sections"
                :key="s.id"
                type="radio"
                :text="s.text"
                :selected="route.section === s.id || undefined"
                @select="go(`/${s.id}`)"
              ></nldd-menu-item>
            </nldd-menu-group>
          </nldd-toolbar-item>
        </nldd-toolbar>
      </nldd-container>
    </nldd-bar-split-view>
  </nldd-shell>

  <PresentationDeck />

  <ReadSheet :open="aboutOpen" title="Over deze demo" @close="aboutOpen = false">
    <AboutDemo />
  </ReadSheet>
</template>
