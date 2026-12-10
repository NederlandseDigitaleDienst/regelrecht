<script setup lang="ts">
// An invulhulp, one screen at a time, in the order of the UI spec (`assist`).
// A screen that executes an article asks its parameters; "Bereken" has the
// kern execute it in this browser and shows every output. A field a later
// screen binds to that output (`fill: {from}`) takes it from there, shown as
// known with where it comes from. A screen that is the form of a submission
// shows the case's own application form, with the bound fields as prefills
// the user may change, as RegelHet shows a prefill. Nothing is recorded or
// sent: the last screen says so.
//
// The form is RegelHet's (SpecFormulier.vue and formulier.ts in
// frontend-regelhet), used here as it stands, so a yes-or-no the law
// requires starts at no, as on RegelHet's own forms.
//
// The source may hold more cases, each with its UI spec, and a UI spec more
// invulhulpen. With more than one, the page first lists them all by their
// title and opening, and the user chooses one; with one, it opens at once.
import { computed, onMounted, ref, watch } from 'vue';
import SpecFormulier from 'regelrecht-frontend-regelhet/src/gedeeld/SpecFormulier.vue';
import TekstCel from 'regelrecht-frontend-regelhet/src/gedeeld/TekstCel.vue';
import type { Vormen } from 'regelrecht-frontend-regelhet/src/gedeeld/types';
import { artikelVelden, beginVan, indieningsformulier, indieningsvorm, invoer, invulfouten, schermArtikel, uitkomstrijen } from './invulhulp';
import type { Uitkomsten } from './invulhulp';
import { laadKern } from './kern';
import type { Kern, Keuze } from './kern';

const props = withDefaults(defineProps<{ laad?: () => Promise<Kern> }>(), { laad: laadKern });

const kern = ref<Kern | null>(null);
/** The invulhulp chosen, with its case and the forms of that case. */
const keuze = ref<Keuze | null>(null);
const vormen = computed<Vormen | null>(() => keuze.value?.vormen ?? null);
const hulp = computed(() => keuze.value?.hulp ?? null);
const fout = ref('');
const laden = ref(true);
/** The screen shown, by its place in the invulhulp. */
const stap = ref(0);
/** Per screen, what its form holds. */
const waarden = ref<Record<string, Record<string, unknown>>>({});
/** Per article a screen executed, what its outputs came to. */
const uitkomsten = ref<Uitkomsten>({});
/** Why executing the article of a screen failed, if it did. */
const rekenfout = ref('');
/** The prefilled fields of a submission screen the user chose to change. */
const bewerkt = ref<Set<string>>(new Set());

onMounted(async () => {
  try {
    const k = await props.laad();
    kern.value = k;
    if (k.keuzes.length === 1) kies(k.keuzes[0] ?? null);
    if (!k.keuzes.length) fout.value = 'De UI-beschrijving van deze bron heeft geen invulhulp.';
  } catch (e) {
    fout.value = e instanceof Error ? e.message : String(e);
  } finally {
    laden.value = false;
  }
});

const scherm = computed(() => hulp.value?.schermen[stap.value]);
const teksten = computed(() => vormen.value?.teksten ?? {});
const veldvorm = computed(() => vormen.value?.veldvorm ?? {});
/** What the form holds against a field, once someone tried to compute it. */
const fouten = ref<Record<string, string>>({});
const laatste = computed(() => !!hulp.value && stap.value === hulp.value.schermen.length - 1);

/** The form of the submission, on a submission screen. */
const vorm = computed(() => (scherm.value ? indieningsvorm(scherm.value, vormen.value, uitkomsten.value) : undefined));
const indiening = computed(() => (vorm.value ? indieningsformulier(vorm.value, vormen.value, bewerkt.value) : undefined));

/** The fields of the screen as SpecFormulier shows them. */
const velden = computed(() => {
  const s = scherm.value;
  if (!s) return [];
  if (s.indiening) return (indiening.value?.formulier.groepen ?? []).flatMap((g) => g.velden);
  return artikelVelden(s, teksten.value, uitkomsten.value, veldvorm.value);
});

/** What the current screen's form holds. */
const nu = computed(() => (scherm.value ? (waarden.value[scherm.value.id] ?? {}) : {}));

// A screen starts with what the law requires of a yes or no, or with the
// prefills of a submission, the first time it shows.
function begin() {
  const s = scherm.value;
  if (!s || waarden.value[s.id]) return;
  waarden.value[s.id] = s.indiening ? { ...(indiening.value?.begin ?? {}) } : beginVan(velden.value);
}
watch(scherm, begin, { immediate: true });

/** The outputs of the screen, once its article was executed. */
const rijen = computed(() => {
  const s = scherm.value;
  if (!s?.artikel || !uitkomsten.value[s.artikel]) return [];
  return uitkomstrijen(s, teksten.value, uitkomsten.value, veldvorm.value);
});
/** Whether the screen may be left forward: an article screen once it has its outputs. */
const verder = computed(() => !!scherm.value && (!scherm.value.artikel || !!uitkomsten.value[scherm.value.artikel]));

function zet(naam: string, waarde: unknown) {
  const s = scherm.value;
  if (!s) return;
  waarden.value[s.id] = { ...nu.value, [naam]: waarde };
  if (fouten.value[naam]) fouten.value = invulfouten(velden.value, waarden.value[s.id] ?? {}, veldvorm.value);
  // An answer changed: what this screen and every later one gave is not
  // about this form any more.
  if (s.artikel) vergeetVanaf(stap.value);
}

/** Forget the outputs of the screen at `i` and of every screen after it. */
function vergeetVanaf(i: number) {
  const weg = new Set(hulp.value?.schermen.slice(i).map((x) => x.artikel));
  uitkomsten.value = Object.fromEntries(Object.entries(uitkomsten.value).filter(([a]) => !weg.has(a)));
}

function bereken() {
  const s = scherm.value;
  if (!s?.artikel || !kern.value) return;
  rekenfout.value = '';
  fouten.value = invulfouten(velden.value, nu.value, veldvorm.value);
  if (Object.keys(fouten.value).length) return;
  try {
    const uit = kern.value.invullen(keuze.value?.casus ?? '', s.artikel, invoer(velden.value, nu.value, veldvorm.value));
    vergeetVanaf(stap.value + 1);
    uitkomsten.value = { ...uitkomsten.value, [s.artikel]: uit };
    // A later screen starts anew from these outputs.
    const later = new Set(hulp.value?.schermen.slice(stap.value + 1).map((x) => x.id));
    waarden.value = Object.fromEntries(Object.entries(waarden.value).filter(([id]) => !later.has(id)));
    bewerkt.value = new Set();
  } catch (e) {
    rekenfout.value = e instanceof Error ? e.message : String(e);
  }
}

function naar(i: number) {
  rekenfout.value = '';
  fouten.value = {};
  stap.value = i;
}

/** Open the invulhulp `k`, or the list to choose from with `null`, from its first screen. */
function kies(k: Keuze | null) {
  keuze.value = k;
  opnieuw();
}

function opnieuw() {
  fouten.value = {};
  waarden.value = {};
  uitkomsten.value = {};
  bewerkt.value = new Set();
  naar(0);
  // On the first screen already, the screen does not change, so the watch above does not run.
  begin();
}
</script>

<template>
  <nldd-shell>
    <nldd-bar-split-view>
      <nldd-container slot="title-bar" padding="8">
        <nldd-toolbar accessible-label="Invulhulp">
          <nldd-toolbar-title
            slot="start"
            max-width="640px"
            :text="hulp?.titel ?? 'Invulhulp'"
            supporting-text="Een invulhulp uit de UI-beschrijving. Er wordt niets bewaard."
          ></nldd-toolbar-title>
        </nldd-toolbar>
      </nldd-container>
      <nldd-page slot="main">
        <nldd-simple-section>
          <nldd-container>
            <nldd-activity-indicator v-if="laden"></nldd-activity-indicator>
            <nldd-inline-dialog v-else-if="fout" icon="warning" icon-color="critical" text="De invulhulp laadt niet" :supporting-text="fout"></nldd-inline-dialog>
            <template v-else-if="!keuze && kern">
              <nldd-title heading-level="2" size="display-3" text="Kies een invulhulp"></nldd-title>
              <nldd-spacer size="16"></nldd-spacer>
              <nldd-list appearance="box-base" accessible-label="Invulhulpen">
                <nldd-list-item v-for="k in kern.keuzes" :key="`${k.casus}/${k.hulp.id}`" :data-keuze="`${k.casus}/${k.hulp.id}`">
                  <TekstCel :text="k.hulp.titel ?? k.hulp.id" :supporting-text="k.hulp.aanhef" />
                  <nldd-spacer-cell size="16"></nldd-spacer-cell>
                  <nldd-cell width="fit-content">
                    <nldd-button appearance="primary" text="Begin" @click="kies(k)"></nldd-button>
                  </nldd-cell>
                </nldd-list-item>
              </nldd-list>
            </template>
            <template v-else-if="hulp && scherm">
              <nldd-step-bar accessible-label="Stappen van de invulhulp">
                <nldd-step-bar-item
                  v-for="(s, i) in hulp.schermen"
                  :key="s.id"
                  :text="s.titel ?? s.id"
                  :status="i === stap ? 'current' : undefined"
                ></nldd-step-bar-item>
              </nldd-step-bar>
              <nldd-spacer size="24"></nldd-spacer>
              <template v-if="stap === 0 && hulp.aanhef">
                <nldd-text><p>{{ hulp.aanhef }}</p></nldd-text>
                <nldd-spacer size="16"></nldd-spacer>
              </template>
              <nldd-title heading-level="2" size="display-3" :text="scherm.titel ?? scherm.id" data-scherm :data-artikel="schermArtikel(scherm)"></nldd-title>
              <template v-if="scherm.help">
                <nldd-spacer size="8"></nldd-spacer>
                <nldd-text><p>{{ scherm.help }}</p></nldd-text>
              </template>
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-inline-dialog
                v-if="scherm.fout"
                icon="warning"
                icon-color="critical"
                text="Dit scherm kan niet worden getoond"
                :supporting-text="scherm.fout"
              ></nldd-inline-dialog>
              <nldd-form v-else>
                <form @submit.prevent="bereken">
                  <SpecFormulier
                    :velden="velden"
                    :waarden="nu"
                    :artikelen="false"
                    :volgorde="vormen?.volgorde"
                    :fouten="fouten"
                    bekend-kop="Dit volgt uit wat u eerder invulde."
                    @zet="zet"
                    @bewerk="(n) => (bewerkt = new Set([...bewerkt, n]))"
                  />
                  <nldd-form-actions v-if="scherm.artikel">
                    <nldd-button-group orientation="horizontal">
                      <nldd-button appearance="primary" type="submit" text="Bereken"></nldd-button>
                    </nldd-button-group>
                  </nldd-form-actions>
                </form>
              </nldd-form>
              <template v-if="rekenfout">
                <nldd-spacer size="16"></nldd-spacer>
                <nldd-inline-dialog icon="warning" icon-color="critical" text="Er is niets berekend" :supporting-text="rekenfout"></nldd-inline-dialog>
              </template>
              <template v-if="rijen.length">
                <nldd-spacer size="24"></nldd-spacer>
                <nldd-title heading-level="3" size="display-6" text="Uitkomst"></nldd-title>
                <nldd-spacer size="8"></nldd-spacer>
                <nldd-list appearance="box-base" accessible-label="Uitkomst">
                  <nldd-list-item v-for="r in rijen" :key="r.naam" :data-uitkomst="r.naam">
                    <TekstCel :text="r.label" :supporting-text="r.fout" />
                    <nldd-spacer-cell size="16"></nldd-spacer-cell>
                    <TekstCel :text="r.tekst" width="fit-content" horizontal-alignment="right" data-waarde />
                  </nldd-list-item>
                </nldd-list>
              </template>
              <template v-if="laatste && verder">
                <nldd-spacer size="24"></nldd-spacer>
                <nldd-inline-dialog
                  icon="info"
                  heading-level="3"
                  text="Klaar"
                  supporting-text="Dit is wat de invulhulp voor u heeft uitgezocht. Er is niets bewaard of verstuurd."
                  data-klaar
                ></nldd-inline-dialog>
              </template>
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-button-group orientation="horizontal">
                <nldd-button v-if="stap > 0" appearance="secondary" text="Vorige stap" data-vorige @click="naar(stap - 1)"></nldd-button>
                <nldd-button
                  v-if="!laatste"
                  appearance="primary"
                  text="Volgende stap"
                  :disabled="!verder || undefined"
                  data-volgende
                  @click="naar(stap + 1)"
                ></nldd-button>
                <nldd-button v-else appearance="secondary" text="Opnieuw beginnen" data-opnieuw @click="opnieuw"></nldd-button>
                <nldd-button
                  v-if="(kern?.keuzes.length ?? 0) > 1"
                  appearance="secondary"
                  text="Andere invulhulp"
                  data-andere
                  @click="kies(null)"
                ></nldd-button>
              </nldd-button-group>
            </template>
          </nldd-container>
        </nldd-simple-section>
      </nldd-page>
    </nldd-bar-split-view>
  </nldd-shell>
</template>
