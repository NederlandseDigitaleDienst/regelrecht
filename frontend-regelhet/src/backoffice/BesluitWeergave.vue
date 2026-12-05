<script setup lang="ts">
// One decision as the back office shows it, before it is taken and after,
// in short: whether it grants what was asked (`toegewezen`, from the
// caller), what came out in the order, groups and labels of the UI spec,
// the article it is taken under, and folded away what it rests on, per open
// term with its article and per answer of a cell, and the full chain. Both
// open from a link in one sentence, each in a bottom sheet of its own, so the
// article the decision is taken under stays in view and a long list does
// not push the button down. A preview (`voorlopig`) is titled as such, and
// comes without why: its pane computes that only on request (`waarom`
// emitted, `waaromTeVragen`), as it takes the decision again with the
// engine's whole trace. BehandelenPaneel.vue shows the
// preview and the decision taken with this one view, so what the decider
// sees before the button is what the button records.
//
// The message that makes a decision known (gedeeld/Bericht.vue) is no part
// of it. Once taken, the decision has the button that sends that message
// (BerichtVerzenden.vue), and a link that opens it in a sheet for whoever
// wants to read it first.
import { computed, ref } from 'vue';
import Bericht from '../gedeeld/Bericht.vue';
import BerichtVerzenden from './BerichtVerzenden.vue';
import { templateVoor } from '../gedeeld/bericht';
import { verzendingenVan } from '../gedeeld/verzending';
import { heeftGronden } from '../gedeeld/waarom';
import Gegevens from '../gedeeld/Gegevens.vue';
import { uitkomstTag } from '../gedeeld/keten';
import { grondRij } from '../gedeeld/stuktekst';
import type { Casus, Gram, Vormen, Waarom } from '../gedeeld/types';
import VolledigeKeten from '../gedeeld/VolledigeKeten.vue';
import WaaromLijst from '../gedeeld/WaaromLijst.vue';

const props = withDefaults(defineProps<{
  besluit: Pick<Gram, 'outputs' | 'recording_actor' | 'basis'>;
  waarom?: Waarom | null;
  casus: Casus;
  vormen: Vormen | null;
  celNaam: (cel: string) => string;
  /** A preview: what the decision would come to, not recorded. */
  voorlopig?: boolean;
  /** Whether it grants the application; undefined when it decides no application, such as an objection. */
  toegewezen?: boolean;
  /** Heading level of the decision's title and of what it rests on. */
  niveau?: number;
  /** The records the pane has, to find the submission the decision answers for the message. */
  grammen?: Gram[];
  /** A preview without why whose pane can compute it now: then a link asks for it. */
  waaromTeVragen?: boolean;
  /** Whether why is being computed or fetched. */
  waaromLaadt?: boolean;
  /** Why computing or fetching why failed, in words for the screen; for a decision taken its message cannot go without it. */
  waaromFout?: string;
  /** Whether the account may send the message of the decision: a handler or more. */
  verzenden?: boolean;
  /**
   * The view stands in a sheet that opens no second one (`decision_flow:
   * direct`): why and the full chain fold open in place, under "Waarom", and
   * a preview computes why when that is opened.
   */
  inklapbaar?: boolean;
}>(), { niveau: 4, toegewezen: undefined, waaromFout: '', verzenden: false, inklapbaar: false });

const emit = defineEmits<{ verzonden: []; waarom: [] }>();
/** The decision as a whole record, once taken: then its message can be sent. */
const uitkomst = computed(() => uitkomstTag(props.toegewezen));
const gram = computed(() => (!props.voorlopig && 'id' in props.besluit ? (props.besluit as Gram) : null));
/** The last fact of sending of this decision: then the message is the one that went, frozen. */
const verzonden = computed(() => (gram.value ? (verzendingenVan(gram.value.id, props.grammen ?? [], props.vormen?.berichten).at(-1) ?? null) : null));
/** Whether the decision has a message to show: one sent, or a kind of message on the template for it. */
const heeftBrief = computed(() => !!gram.value && (!!verzonden.value || !!templateVoor(gram.value, 'besluit', props.vormen?.berichten)));
/** Whether the sheet with what the decision rests on is open. */
const rust = ref(false);
/** Whether the decision rests on any open term or answer: else the list says so in a sentence, with nothing to fold. */
const gegrond = computed(() => !!props.waarom && heeftGronden(props.waarom));
/** Whether "Waarom" is folded open, where it folds in place (`inklapbaar`). */
const waaromOpen = ref(false);
/** Opening "Waarom" on a preview without why asks its pane to compute it. */
function waaromGewisseld(e: Event) {
  waaromOpen.value = (e.target as HTMLDetailsElement).open;
  if (waaromOpen.value && !props.waarom && props.waaromTeVragen && !props.waaromLaadt) emit('waarom');
}
/** Whether the sheet with the message is open. */
const brief = ref(false);
</script>

<template>
  <nldd-container>
    <nldd-title :heading-level="niveau" size="display-5" :text="voorlopig ? 'Voorvertoning van het besluit' : 'Het besluit'">
      <nldd-tag
        v-if="uitkomst"
        slot="end"
        :text="uitkomst.tekst"
        :color="uitkomst.kleur"
      ></nldd-tag>
    </nldd-title>
    <nldd-spacer size="8"></nldd-spacer>
    <Gegevens
      :waarden="besluit.outputs"
      :teksten="vormen?.teksten"
      :volgorde="vormen?.volgorde"
      :bij="[grondRij(besluit.basis, vormen, besluit.outputs)]"
      :formulier="besluit.basis"
      :label="voorlopig ? 'Uitkomst van de voorvertoning' : 'Uitkomst van het besluit'"
    />
    <template v-if="inklapbaar">
      <template v-if="waarom || (voorlopig && (waaromTeVragen || waaromLaadt || waaromFout))">
        <nldd-spacer size="16"></nldd-spacer>
        <details data-waarom :open="waaromOpen" @toggle="waaromGewisseld">
          <summary><nldd-text><span>Waarom</span></nldd-text></summary>
          <nldd-spacer size="8"></nldd-spacer>
          <template v-if="waarom">
            <WaaromLijst :waarom="waarom" :teksten="vormen?.teksten" :cel-naam="celNaam" :beslisser="celNaam(besluit.recording_actor)" />
            <template v-if="waarom.keten">
              <nldd-spacer size="16"></nldd-spacer>
              <VolledigeKeten :keten="waarom.keten" :casus="casus" :teksten="vormen?.teksten" inklapbaar />
            </template>
          </template>
          <nldd-activity-indicator v-else-if="waaromLaadt" text="De onderbouwing wordt berekend" show-text></nldd-activity-indicator>
          <nldd-banner v-else-if="waaromFout" variant="warning" text="De onderbouwing lukt niet" :supporting-text="waaromFout"></nldd-banner>
          <nldd-text v-else-if="waaromTeVragen">
            <p>
              <nldd-link><a href="#waarop-het-besluit-rust" @click.prevent="emit('waarom')">Bereken de onderbouwing</a></nldd-link>
              bij de uitkomst zoals die nu is.
            </p>
          </nldd-text>
          <nldd-text v-else color="secondary"><p>De uitkomst wordt bijgewerkt.</p></nldd-text>
        </details>
      </template>
    </template>
    <template v-else-if="waarom">
      <nldd-spacer size="24"></nldd-spacer>
      <nldd-title :heading-level="niveau" size="display-5" text="Waarop het besluit rust"></nldd-title>
      <nldd-spacer size="8"></nldd-spacer>
      <template v-if="gegrond">
        <nldd-text>
          <p>
            Op welk artikel elk open begrip rust en wat andere partijen antwoordden, staat in de
            <nldd-link><a href="#waarop-het-besluit-rust" @click.prevent="rust = true">onderbouwing</a></nldd-link>.
          </p>
        </nldd-text>
        <Teleport to="body">
          <nldd-sheet placement="bottom" accessible-label="Onderbouwing" :open="rust || undefined" @close="rust = false">
            <nldd-page>
              <nldd-top-title-bar slot="header" heading-level="2" text="Onderbouwing" dismiss-text="Sluit"></nldd-top-title-bar>
              <nldd-simple-section>
                <WaaromLijst :waarom="waarom" :teksten="vormen?.teksten" :cel-naam="celNaam" :beslisser="celNaam(besluit.recording_actor)" />
              </nldd-simple-section>
            </nldd-page>
          </nldd-sheet>
        </Teleport>
      </template>
      <WaaromLijst v-else :waarom="waarom" :teksten="vormen?.teksten" :cel-naam="celNaam" :beslisser="celNaam(besluit.recording_actor)" />
      <template v-if="waarom.keten">
        <nldd-spacer size="16"></nldd-spacer>
        <VolledigeKeten :keten="waarom.keten" :casus="casus" :teksten="vormen?.teksten" />
      </template>
    </template>
    <template v-else-if="(voorlopig && waaromTeVragen) || waaromLaadt || waaromFout">
      <nldd-spacer size="24"></nldd-spacer>
      <nldd-title :heading-level="niveau" size="display-5" text="Waarop het besluit rust"></nldd-title>
      <nldd-spacer size="8"></nldd-spacer>
      <nldd-activity-indicator v-if="waaromLaadt" text="De onderbouwing wordt berekend" show-text></nldd-activity-indicator>
      <template v-else>
        <nldd-banner v-if="waaromFout" variant="warning" text="De onderbouwing lukt niet" :supporting-text="waaromFout"></nldd-banner>
        <nldd-spacer v-if="waaromFout" size="8"></nldd-spacer>
        <nldd-text v-if="voorlopig && waaromTeVragen">
          <p>
            De voorvertoning rekent alleen de uitkomst uit.
            <nldd-link><a href="#waarop-het-besluit-rust" @click.prevent="emit('waarom')">Bereken de onderbouwing</a></nldd-link>
            als u wilt zien waarop het besluit rust.
          </p>
        </nldd-text>
      </template>
    </template>
    <template v-if="gram && vormen?.berichten">
      <nldd-spacer size="24"></nldd-spacer>
      <BerichtVerzenden
        :gram="gram"
        :grammen="grammen ?? []"
        :vormen="vormen"
        :waarom="waarom"
        :waarom-laadt="waaromLaadt"
        :cel-naam="celNaam"
        :mag="verzenden"
        @verzonden="emit('verzonden')"
      />
      <template v-if="heeftBrief">
        <nldd-spacer size="8"></nldd-spacer>
        <nldd-text>
          <p><nldd-link><a href="#brief" @click.prevent="brief = true">Toon brief</a></nldd-link></p>
        </nldd-text>
        <Teleport to="body">
          <nldd-sheet width="720px" accessible-label="Brief" :open="brief || undefined" @close="brief = false">
            <nldd-page>
              <nldd-top-title-bar slot="header" heading-level="2" text="Brief" dismiss-text="Sluit"></nldd-top-title-bar>
              <nldd-simple-section>
                <Bericht
                  v-if="brief"
                  :gram="gram"
                  rol="besluit"
                  :vormen="vormen"
                  :grammen="grammen"
                  :waarom="waarom"
                  :afzender="celNaam(gram.recording_actor)"
                  :verzonden="verzonden"
                  weergave="medewerker"
                />
              </nldd-simple-section>
            </nldd-page>
          </nldd-sheet>
        </Teleport>
      </template>
    </template>
  </nldd-container>
</template>
