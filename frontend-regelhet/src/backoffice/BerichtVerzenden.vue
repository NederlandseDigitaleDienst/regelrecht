<script setup lang="ts">
// Sending the message of a decision, and forwarding it: two acts in the
// chronicle of the sender (`verzending` in the message spec). Sending records
// the fact of sending with the message frozen as it stands now (its content
// and the hash of it, bericht.ts `verzendvelden`); the citizen reads it in her
// dossier from that fact, and the day it went is the day the decision was
// made known. Forwarding records the fact of forwarding; the core delivers it
// to the cell whose receipt the article names, which records it in its own
// chronicle. Nothing is overwritten: a message sent again replaces the last
// one and names it.
//
// The button is there only when there is a message to send: a template for
// the decision. It is never switched off: while the message has a violation,
// or waits for the statement of reasons, a click says so beside it. When the server refused the
// templates against the law of the case, or the decision has none, the
// screen says so instead.
import { computed } from 'vue';
import { templateVoor } from '../gedeeld/bericht';
import { verzendingenVan } from '../gedeeld/verzending';
import type { Gram, Vormen, Waarom } from '../gedeeld/types';
import { useActie } from '../gedeeld/useActie';
import { backofficeApi } from './api';
import { berichtVan, verzend } from './verzenden';

const props = withDefaults(
  defineProps<{
    gram: Gram;
    grammen: Gram[];
    vormen: Vormen | null;
    waarom?: Waarom | null;
    /** Whether why the decision came out so is still being fetched: the message waits for its statement of reasons. */
    waaromLaadt?: boolean;
    celNaam: (cel: string) => string;
    /** Whether the account may send and forward: a handler or more. Off unless the caller says so. */
    mag?: boolean;
  }>(),
  { waarom: undefined, waaromLaadt: false, mag: false },
);
const emit = defineEmits<{ verzonden: [] }>();

const spec = computed(() => props.vormen?.berichten ?? null);
const verzendingen = computed(() => verzendingenVan(props.gram.id, props.grammen, spec.value));
const laatste = computed(() => verzendingen.value.at(-1) ?? null);
const doorgestuurd = computed(() => {
  const v = spec.value?.verzending?.doorsturen;
  const l = laatste.value;
  return !!v && !!l && props.grammen.some((g) => `${g.basis}#${g.fact}` === v && g.fields?.bericht === l.id);
});
/**
 * The message as it would go now, built as the sending builds it. The decide
 * screen shows no letter, so this is where a violation of its template shows
 * before it is sent.
 */
/** The template of the decision; none when the server refused the templates or none is bound to its article. */
const template = computed(() => (spec.value ? templateVoor(props.gram, 'besluit', spec.value) : undefined));
/** Why the server refused the templates against the law of the case (`berichten::controleer`). */
const weigering = computed(() => spec.value?.weigering ?? []);
const model = computed(() => berichtVan({ gram: props.gram, grammen: props.grammen, vormen: props.vormen, waarom: props.waarom, celNaam: props.celNaam }));
const { bezig, fout, voer } = useActie();

async function verzenden() {
  const s = spec.value;
  const m = model.value;
  if (!s?.verzending || !m) return;
  // The button stays on; a message that cannot go yet says why after the click.
  // A message with a violation does not go out: the law left a value undetermined or the template has no words for it.
  if (m.schendingen.length) {
    fout.value = 'Het bericht gaat niet uit zolang het fouten heeft. Toon brief laat zien welke.';
    return;
  }
  if (props.waaromLaadt) {
    fout.value = 'Het bericht wacht nog op de onderbouwing van het besluit. Probeer het zo opnieuw.';
    return;
  }
  await voer(
    async (sleutel) => {
      await verzend(m, props.gram, props.grammen, s, sleutel, laatste.value?.id ?? null);
    },
    () => emit('verzonden'),
  );
}

async function doorsturen() {
  const v = spec.value?.verzending?.doorsturen;
  const l = laatste.value;
  if (!v || !l) return;
  await voer(
    (sleutel) => {
      const extra = Object.fromEntries(Object.keys(spec.value?.verzending?.velden ?? {}).map((k) => [k, l.fields?.[k] ?? null]));
      const velden = { ...extra, bericht: l.id, berichtsoort: l.fields?.berichtsoort, inhoud: l.fields?.inhoud, hash: l.fields?.hash };
      return backofficeApi.vastleggen({ cel: props.gram.recording_actor, feit: v, velden }, sleutel);
    },
    () => emit('verzonden'),
  );
}
</script>

<template>
  <template v-if="spec?.verzending && !laatste && weigering.length">
    <nldd-banner
      variant="critical"
      text="De berichten kunnen niet worden verzonden"
      supporting-text="De templates van de berichten kloppen niet met de wet van deze casus. Zo gaat er geen bericht uit."
    ></nldd-banner>
    <nldd-spacer size="8"></nldd-spacer>
    <nldd-list appearance="box-base" accessible-label="Waarom de templates zijn geweigerd">
      <nldd-list-item v-for="(w, i) in weigering" :key="i" size="md">
        <nldd-text-cell :text="w"></nldd-text-cell>
      </nldd-list-item>
    </nldd-list>
    <nldd-spacer size="8"></nldd-spacer>
  </template>
  <template v-else-if="spec?.verzending && !laatste && !template">
    <nldd-inline-dialog
      icon="info"
      text="Voor dit besluit is geen bericht"
      supporting-text="Geen template hoort bij het artikel van dit besluit, dus er is niets te verzenden."
    ></nldd-inline-dialog>
    <nldd-spacer size="8"></nldd-spacer>
  </template>
  <template v-else-if="spec?.verzending && !laatste && waaromLaadt">
    <nldd-activity-indicator text="Het bericht wacht op de onderbouwing van het besluit" show-text></nldd-activity-indicator>
    <nldd-spacer size="8"></nldd-spacer>
  </template>
  <template v-else-if="spec?.verzending && !laatste && model?.schendingen.length">
    <nldd-banner
      variant="critical"
      :text="`Het bericht heeft ${model.schendingen.length === 1 ? 'een fout' : `${model.schendingen.length} fouten`}`"
      supporting-text="Zo gaat het niet uit. Toon brief laat zien welke."
    ></nldd-banner>
    <nldd-spacer size="8"></nldd-spacer>
  </template>
  <nldd-container v-if="spec?.verzending && mag" gap="8" layout="row">
    <nldd-button
      v-if="!laatste && model"
      appearance="primary"
      text="Bericht verzenden"
      :loading="bezig || undefined"
      @click="verzenden"
    ></nldd-button>
    <nldd-button
      v-if="laatste && spec.verzending.doorsturen && !doorgestuurd"
      appearance="secondary"
      text="Bericht doorsturen"
      :loading="bezig || undefined"
      @click="doorsturen"
    ></nldd-button>
    <nldd-inline-dialog v-if="fout" icon="warning" icon-color="critical" :text="fout"></nldd-inline-dialog>
  </nldd-container>
</template>
