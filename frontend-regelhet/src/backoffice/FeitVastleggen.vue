<script setup lang="ts">
// The sheet in which a fact is recorded: the fields the article that requires
// it lists, as the UI spec names them, and one call to record it. The work
// queue records a fact of the executor with it, the admin panel one of an
// external party; the caller passes the call (`vastleggen`). A fact the law
// requires for an earlier record (`open_work`), such as handing out a card
// that was granted or the advice the executor asks of the GGD, carries that
// record (`verwijst_naar`). The values the fact takes from that record
// (`given`) show read-only, and the server takes them from the record. A
// field the UI spec has the system fill shows read-only with the value the
// server records; the sheet sends neither. The articles the
// fields rest on stand on a page of their own in the sheet (`herkomst`), per
// article, with who fills each field; its address is the sheet's with
// `herkomst` (vastlegadres.ts), so the back button leads back to the form.
// A fact without such a record asks which decision it is about, where the
// caller gives any (`besluiten`): a hook on the act may read that decision,
// and the timeline of the application finds the record by it. The cell does
// not demand one, so "Geen besluit" is an answer, but one the employee gives.
import { computed, ref, useId, watch } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import BesluitKeuze from '@regelrecht/frontend-shared/components/chronolex/BesluitKeuze.vue';
import FormShell from '@regelrecht/frontend-shared/components/FormShell.vue';
import { kleineLetter, zonderLeeg } from '@regelrecht/frontend-shared/chronolex/waarden';
import { artikelVan, beginwaarden, geordend, schermveld } from '../gedeeld/formulier';
import type { Formulierveld, Schermveld } from '../gedeeld/formulier';
import { foutTekst, nieuweSleutel } from '../gedeeld/http';
import SpecFormulier from '../gedeeld/SpecFormulier.vue';
import type { Gram, Handeling, Vormen } from '../gedeeld/types';
import type { Vastlegging } from './api';
import { feitNaam } from './feit';
import { leesVastlegHash, vastlegHash } from './vastlegadres';

const props = defineProps<{
  /**
   * The fact to record and the cell that records it, the record it is about
   * if any, and the sheet's title if not the fact's name; none closes the
   * sheet. With `verwijst_naar`, `gegeven` holds what the fact takes from
   * that record.
   */
  keuze: {
    cel: string;
    handeling: Handeling;
    verwijst_naar?: string;
    titel?: string;
    gegeven?: Record<string, unknown>;
  } | null;
  teksten?: Vormen['teksten'];
  /** The order of the UI spec, for the fields of the fact. */
  volgorde?: string[];
  /** The decisions a fact without a record of its own can be about, in words. */
  besluiten?: { id: string; tekst: string }[];
  vastleggen: (v: Vastlegging, sleutel: string) => Promise<Gram>;
}>();
const emit = defineEmits<{ sluit: []; vastgelegd: [naam: string] }>();

const waarden = ref<Record<string, unknown>>({});
/** The answer that the fact is about no decision. */
const GEEN = 'geen';
/** The decision the employee chose, `GEEN`, or '' while there is no answer yet. */
const besluit = ref('');
const vraagtBesluit = computed(() => !props.keuze?.verwijst_naar && !!props.besluiten?.length);
const melding = ref('');
const bezig = ref(false);
let sleutel = nieuweSleutel();
const systeem = computed(() => props.keuze?.handeling.systeem ?? {});
/** The values the fact takes from the record it is required for. */
const gegeven = computed(() => props.keuze?.gegeven ?? {});
// The server leaves the given fields out of `velden`; a field in both shows once, as given.
const alle = computed(() =>
  (props.keuze?.handeling.velden ?? []).filter((v) => !(v.naam in gegeven.value)).map((v) => schermveld(v, props.teksten)),
);
/** The fields the employee fills. */
const velden = computed(() => alle.value.filter((v) => !(v.veld.naam in systeem.value)));
/**
 * Every field of the fact for the form, and the values it takes from its
 * record; one the system fills or the record gives carries its value and
 * where it comes from (`systeem`), and shows read-only.
 */
// One flat list without group headings: the groups of the UI spec are those
// of the applicant's form ("Uw persoonsgegevens"), which an employee reads as
// about themselves.
const formvelden = computed<Formulierveld[]>(() => [
  // A given field rests on the article that requires the fact (`<regelwerk>#<article>#<name>`).
  ...Object.entries(gegeven.value).map(([naam, waarde]): Formulierveld => ({
    ...schermveld({ naam, type: null, basis: props.keuze ? artikelVan(props.keuze.handeling.feit) : undefined }, props.teksten),
    groep: '',
    systeem: { waarde, herkomst: 'Uit het stuk waarvoor de wet dit vraagt.' },
  })),
  ...alle.value.map((s: Schermveld) => {
    const v = { ...s, groep: '' };
    const naam = v.veld.naam;
    const hoe = systeem.value[naam];
    // A fact is recorded whole: the server refuses one without a value the
    // law does not let be empty, so the form asks for it before it goes. Not
    // a checkbox: unchecked is a value too.
    if (!hoe) return !v.veld.mag_leeg && v.veld.type !== 'boolean' ? { ...v, verplicht: true } : v;
    return {
      ...v,
      systeem: {
        waarde: hoe.waarde,
        herkomst: hoe.soort === 'datum' ? 'De dag van vastleggen, volgens de klok van het systeem.' : 'Vult het systeem in.',
      },
    };
  }),
]);
/** The fields per article they rest on, in the order of the form and of the first field of each, with who fills each. */
const herkomstPerArtikel = computed(() => {
  const per = new Map<string, { naam: string; tekst: string }[]>();
  for (const v of geordend(formvelden.value, props.volgorde).flatMap((g) => g.velden)) {
    const artikel = v.veld.basis || 'Zonder artikel';
    const bij = per.get(artikel) ?? [];
    per.set(artikel, bij);
    const wie = v.systeem ? kleineLetter(v.systeem.herkomst) : 'u vult dit in.';
    bij.push({ naam: v.veld.naam, tekst: `${v.label}: ${wie}` });
  }
  return [...per].map(([artikel, gegevens]) => ({ artikel, gegevens }));
});
const route = useRoute();
const router = useRouter();
const adres = computed(() =>
  props.keuze ? { cel: props.keuze.cel, feit: props.keuze.handeling.feit, bij: props.keuze.verwijst_naar } : null,
);
const HERKOMST = computed(() => (adres.value ? vastlegHash(adres.value, true) : ''));
const HERKOMST_TITEL = 'Waar deze gegevens vandaan komen';
const knop = 'Leg vast';
const pagina = computed<'formulier' | 'herkomst'>(() => (leesVastlegHash(route.hash)?.herkomst ? 'herkomst' : 'formulier'));
const naar = (herkomst: boolean) => {
  if (adres.value) void router.push({ path: route.path, query: route.query, hash: vastlegHash(adres.value, herkomst) });
};
const titelId = `${useId()}-titel`;
const titel = computed(() => (props.keuze ? (props.keuze.titel ?? `${feitNaam(props.keuze.handeling.feit)} vastleggen`) : ''));

// Each fact the sheet opens on starts from an empty form and a new key; the
// same fact, found again after the screen reloads, keeps what was typed.
watch(
  () => (adres.value ? vastlegHash(adres.value) : ''),
  () => {
    waarden.value = beginwaarden(velden.value);
    besluit.value = '';
    melding.value = '';
    sleutel = nieuweSleutel();
  },
);

async function opslaan() {
  if (!props.keuze) return;
  melding.value = '';
  bezig.value = true;
  try {
    const { cel, handeling } = props.keuze;
    const verwijst_naar = props.keuze.verwijst_naar ?? (vraagtBesluit.value && besluit.value !== GEEN ? besluit.value : undefined);
    const velden = zonderLeeg(waarden.value);
    for (const naam of [...Object.keys(systeem.value), ...Object.keys(gegeven.value)]) delete velden[naam];
    await props.vastleggen({ cel, feit: handeling.feit, velden, ...(verwijst_naar ? { verwijst_naar } : {}) }, sleutel);
    emit('vastgelegd', feitNaam(handeling.feit));
  } catch (e) {
    melding.value = foutTekst(e);
  } finally {
    bezig.value = false;
  }
}
</script>

<template>
  <Teleport to="body">
    <nldd-sheet width="720px" :open="keuze ? true : undefined" @close="emit('sluit')">
      <nldd-page :key="`${titel}-${pagina}`" sticky-header>
        <nldd-top-title-bar
          slot="header"
          heading-level="2"
          :text="pagina === 'herkomst' ? HERKOMST_TITEL : titel"
          :back-text="pagina === 'herkomst' ? titel : ''"
          dismiss-text="Annuleer"
          :collapse-anchor="keuze ? titelId : undefined"
          @back="naar(false)"
        ></nldd-top-title-bar>
        <nldd-simple-section v-if="keuze && pagina === 'herkomst'">
          <nldd-container>
            <nldd-title :id="titelId" size="display-2" heading-level="2" :text="HERKOMST_TITEL"></nldd-title>
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-text>
              <p>Elk gegeven komt uit de wet. Hieronder staat per artikel welke gegevens het vraagt, en wie elk gegeven invult.</p>
            </nldd-text>
            <template v-for="a in herkomstPerArtikel" :key="a.artikel">
              <nldd-spacer size="24"></nldd-spacer>
              <nldd-title heading-level="3" size="display-6" :text="a.artikel"></nldd-title>
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-rich-text>
                <ul>
                  <li v-for="g in a.gegevens" :key="g.naam">{{ g.tekst }}</li>
                </ul>
              </nldd-rich-text>
            </template>
          </nldd-container>
        </nldd-simple-section>
        <nldd-simple-section v-else-if="keuze">
          <nldd-container>
            <nldd-title :id="titelId" size="display-2" heading-level="2" :text="titel"></nldd-title>
            <nldd-spacer size="24"></nldd-spacer>
            <template v-if="$slots.default">
              <slot></slot>
              <nldd-spacer size="16"></nldd-spacer>
            </template>
            <nldd-text>
              <p>
                Hieronder staan de
                <nldd-link><a :href="HERKOMST" @click.prevent="naar(true)">gegevens die de wet hiervoor vraagt</a></nldd-link>.
              </p>
            </nldd-text>
            <nldd-spacer size="16"></nldd-spacer>
            <FormShell :submit-text="knop" :busy="bezig" @submit="opslaan">
              <BesluitKeuze
                v-if="vraagtBesluit"
                v-model="besluit"
                label="Bij besluit"
                supporting-label="Het besluit waar deze vastlegging over gaat"
                leeg="Kies een besluit"
                verplicht
                :besluiten="[...(besluiten ?? []), { id: GEEN, tekst: 'Geen besluit' }]"
              />
              <SpecFormulier :velden="formvelden" :waarden="waarden" :volgorde="volgorde" :artikelen="false" @zet="(n, v) => (waarden[n] = v)" />
              <nldd-inline-dialog v-if="melding" icon="warning" icon-color="critical" text="Niet vastgelegd" :supporting-text="melding"></nldd-inline-dialog>
            </FormShell>
          </nldd-container>
        </nldd-simple-section>
      </nldd-page>
    </nldd-sheet>
  </Teleport>
</template>
