<script setup lang="ts">
// The page after the citizen submitted something, an application or an
// objection, on an address of its own (`/burger/ontvangen/<id>`): reloading
// it sends nothing again, and the browser's back button does not reopen a
// filled-in form. As the design system's confirmation pattern draws it
// (IndieningBevestiging.vue of frontend-shared): what happened as the h1, the
// reference, what happens now from the timeline the server derives
// (gedeeld/ontvangen.ts), and one way on, to the citizen's applications. The
// outcome stands in front of the page title.
import { computed, ref, watch } from 'vue';
import { useRouter } from 'vue-router';
import IndieningBevestiging from '@regelrecht/frontend-shared/components/IndieningBevestiging.vue';
import { hoofdletter } from '@regelrecht/frontend-shared/chronolex/waarden';
import { ontvangenKop, ontvangenStappen, ontvangenTekst, soortVan } from '../gedeeld/ontvangen';
import { useSchermtitel } from '../gedeeld/schil';
import type { Casus, Gram, Tijdlijn, Vormen } from '../gedeeld/types';
import { burgerApi } from './api';

const props = defineProps<{
  id: string;
  casus: Casus;
  vormen: Vormen | null;
  dossier: Gram[];
  /** The timeline of the submission, as the dossier loaded it. */
  tijdlijn: Tijdlijn | null;
  tijdlijnFout: string;
}>();
const router = useRouter();

// Only a submission the case knows: the address does not get to say that a
// decision or another record was "received".
const gram = computed(() => {
  const g = props.dossier.find((d) => d.id === props.id);
  return g && props.casus.indieningen.some((i) => i.soort === g.kind) ? g : null;
});
useSchermtitel(() => (gram.value ? `${hoofdletter(soortVan(gram.value))} ontvangen` : null));

// The last day to decide, where the UI spec names the outcome that holds it:
// the submission gives it under its own article. Without it, or when the
// server does not give it, the decision stands in the list without a day:
// the pattern names a deadline only where it can be kept.
const uiterste = ref<unknown>(undefined);
const uitersteGeladen = ref(false);
// Only the answer to the latest request counts, so a late one for an earlier
// address does not land on this one.
let uitersteVraag = 0;
watch(
  () => [props.id, props.vormen?.uiterste_datum] as const,
  async ([id, naam]) => {
    const deze = ++uitersteVraag;
    uiterste.value = undefined;
    uitersteGeladen.value = !naam;
    if (!naam) return;
    let dag: unknown;
    try {
      dag = (await burgerApi.uitkomsten(id))[naam];
    } catch {
      dag = undefined;
    }
    if (deze !== uitersteVraag) return;
    uiterste.value = dag;
    uitersteGeladen.value = true;
  },
  { immediate: true },
);

const stappen = computed(() =>
  gram.value && props.tijdlijn && uitersteGeladen.value
    ? ontvangenStappen(gram.value, props.tijdlijn, props.casus, props.vormen?.teksten, uiterste.value)
    : null,
);
const naarAanvragen = router.resolve({ name: 'dossier' }).href;
</script>

<template>
  <nldd-page landmarks="page" accessible-label="Ontvangen">
    <nldd-simple-section>
      <nldd-inline-dialog v-if="!gram" text="Dit stuk staat niet in uw dossier"></nldd-inline-dialog>
      <IndieningBevestiging
        v-else
        :kop="ontvangenKop(gram, casus)"
        :tekst="ontvangenTekst(gram)"
        :stappen="stappen"
        :stappen-fout="tijdlijnFout"
        :actie="{ tekst: 'Naar mijn aanvragen', href: naarAanvragen }"
        @actie="router.push({ name: 'dossier' })"
      />
    </nldd-simple-section>
    <nldd-page-footer slot="footer"></nldd-page-footer>
  </nldd-page>
</template>
