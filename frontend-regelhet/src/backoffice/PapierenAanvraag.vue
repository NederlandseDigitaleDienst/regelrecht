<script setup lang="ts">
// The sheet in which an employee enters an application that came in on paper,
// on behalf of the applicant (`paper_intake` in the UI spec, papier.ts). At the
// top what the login gives otherwise: the number that identifies the applicant,
// as the form names it, and their name where the form fills one from the
// login; then the day the application was received, today to start with. A
// letter counts on the day it was received, so the application counts from
// that day, which lies not after today by the clock of the case. Under it the
// same form the applicant fills on the screen, without a prefill, and with the
// fields the UI spec lets the employee type over from the paper form (`typed`)
// as inputs: optional, since the system fills what is left empty. A field
// the UI spec gives a shape (`format`, gedeeld/vorm.ts) says what is wrong
// under it on submit, as on the applicant's screen. The server
// checks it as it checks one from the screen
// (`POST /api/backoffice/indieningen`); once recorded, the work queue opens it.
import { computed, ref, watch } from 'vue';
import { aanvraagformulier, aanvraagVelden, beginwaarden, schermveld, zichtbaar } from '../gedeeld/formulier';
import type { Formulierveld } from '../gedeeld/formulier';
import { foutTekst, nieuweSleutel } from '../gedeeld/http';
import SpecFormulier from '../gedeeld/SpecFormulier.vue';
import type { Casus, Gram, Vormen } from '../gedeeld/types';
import { inVorm, vormfouten } from '../gedeeld/vorm';
import { backofficeApi } from './api';
import { inlogvelden, opPapier, overgetypt, overTeTypen, vormOpPapier } from './papier';
import type { PapierenInvoer } from './papier';

const props = defineProps<{ open: boolean; casus: Casus; vormen: Vormen; invoer: PapierenInvoer }>();
const emit = defineEmits<{ sluit: []; ingevoerd: [aanvraag: Gram] }>();

/** The keys of what the employee gives beside the form: no field of a law has a dot in its name. */
const AANVRAGER = 'papier.aanvrager';
const NAAM = 'papier.naam';
const ONTVANGEN = 'papier.ontvangen';

const vormVanCasus = computed(() => props.vormen.indieningen[props.casus.artikel]);
const vorm = computed(() => (vormVanCasus.value ? vormOpPapier(vormVanCasus.value, props.invoer) : undefined));
const login = computed(() => inlogvelden(vormVanCasus.value));

const gegevens = ref<Record<string, unknown>>({});
const waarden = ref<Record<string, unknown>>({});
const melding = ref('');
const bezig = ref(false);
// One key per filled-in form: a click sent twice records one application.
let sleutel = nieuweSleutel();

const tekst = (naam: string) => {
  const w = gegevens.value[naam];
  return typeof w === 'string' ? w : '';
};
const papier = computed(() => ({ aanvrager: tekst(AANVRAGER), naam: tekst(NAAM), ontvangen: tekst(ONTVANGEN) }));

/** What the login gives otherwise, and the day of receipt: asked above the form, named as the form names them. */
const kop = computed((): Formulierveld[] => {
  const teksten = props.vormen.teksten;
  const veldVan = (naam: string | undefined) => vormVanCasus.value?.velden.find((v) => v.naam === naam);
  const nummer = veldVan(login.value.nummer);
  const naam = veldVan(login.value.naam);
  const velden: Formulierveld[] = [
    {
      veld: { naam: AANVRAGER, type: 'string', mag_leeg: false },
      label: nummer ? schermveld(nummer, teksten).label : 'Nummer van de aanvrager',
      help: 'Zoals het op de aanvraag staat: dit nummer wijst de aanvrager aan, zoals de inlog dat anders doet.',
      groep: '',
      verplicht: true,
    },
  ];
  if (naam) {
    velden.push({
      veld: { naam: NAAM, type: 'string', mag_leeg: true },
      label: schermveld(naam, teksten).label,
      help: 'Zoals het op de aanvraag staat.',
      groep: '',
    });
  }
  velden.push({
    veld: { naam: ONTVANGEN, type: 'date', mag_leeg: false },
    label: 'Ontvangen op',
    help: 'De dag waarop de aanvraag op papier binnenkwam. Zij telt vanaf die dag; die ligt niet na vandaag.',
    groep: '',
    verplicht: true,
  });
  return velden;
});

const formulier = computed(() =>
  vorm.value
    ? aanvraagformulier(
        vorm.value,
        props.vormen.teksten,
        papier.value.aanvrager.trim() || null,
        props.vormen.volgorde,
        props.vormen.delen,
        props.vormen.verplicht,
      )
    : null,
);
/** The fields of the form, as the applicant sees them, with what the system fills as it will be on paper. */
const velden = computed(() => {
  const v = vorm.value;
  if (!v) return [];
  return (formulier.value?.groepen ?? [])
    .flatMap((g) => g.velden)
    .filter((f) => zichtbaar(f.deel?.veld ?? f.veld.naam, props.vormen.voorwaarden, waarden.value))
    .map((f) => overgetypt(opPapier(f, v, props.invoer, papier.value), getypt.value));
});
/** The fields the employee types over from the paper form, which the system fills otherwise (`typed`). */
const getypt = computed(() => (vormVanCasus.value ? overTeTypen(vormVanCasus.value, props.invoer) : []));

/** The fields of the application as the sheet would send them now. */
const teVersturen = () => (vorm.value ? aanvraagVelden(vorm.value, waarden.value, props.vormen.delen, props.vormen.voorwaarden) : {});
/** Whether the employee tried to submit; from then on a field says what is wrong with its shape (`format`). */
const beoordeeld = ref(false);
const vormFouten = computed(() => (beoordeeld.value ? vormfouten(props.vormen.veldvorm, teVersturen()) : {}));

/** An empty form, with today as the day of receipt and a key of its own. */
function begin() {
  melding.value = '';
  beoordeeld.value = false;
  sleutel = nieuweSleutel();
  gegevens.value = { [ONTVANGEN]: props.casus.vandaag };
  waarden.value = formulier.value ? beginwaarden(formulier.value.invullen) : {};
}
watch(
  () => props.open,
  (open) => open && begin(),
  { immediate: true },
);

async function opslaan() {
  if (!vorm.value) return;
  melding.value = '';
  const { aanvrager, naam, ontvangen } = papier.value;
  if (ontvangen > props.casus.vandaag) {
    melding.value = 'De dag van ontvangst ligt na vandaag. Een aanvraag telt vanaf de dag waarop zij binnenkwam.';
    return;
  }
  beoordeeld.value = true;
  if (Object.keys(vormFouten.value).length) return;
  bezig.value = true;
  try {
    const aanvraag = await backofficeApi.papierenAanvraag(
      {
        aanvrager: aanvrager.trim(),
        ...(login.value.naam && naam.trim() ? { naam: naam.trim() } : {}),
        ontvangen,
        velden: inVorm(props.vormen.veldvorm, teVersturen()),
      },
      sleutel,
    );
    sleutel = nieuweSleutel();
    emit('ingevoerd', aanvraag);
  } catch (e) {
    melding.value = foutTekst(e);
  } finally {
    bezig.value = false;
  }
}
</script>

<template>
  <Teleport to="body">
    <nldd-sheet width="720px" :open="open || undefined" @close="emit('sluit')">
      <nldd-page sticky-header>
        <nldd-top-title-bar
          slot="header"
          heading-level="2"
          text="Aanvraag op papier invoeren"
          dismiss-text="Annuleer"
          collapse-anchor="papier-titel"
        ></nldd-top-title-bar>
        <nldd-simple-section>
          <nldd-container>
            <nldd-title id="papier-titel" size="display-2" heading-level="2" text="Aanvraag op papier invoeren"></nldd-title>
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-text>
              <p>
                Neem de aanvraag over zoals zij op papier binnenkwam, namens de aanvrager. Het formulier is hetzelfde als dat
                van de aanvrager. De aanvraag telt vanaf de dag van ontvangst.
              </p>
            </nldd-text>
            <nldd-spacer size="24"></nldd-spacer>
            <nldd-inline-dialog
              v-if="!vorm"
              icon="warning"
              icon-color="critical"
              text="Het formulier laadt niet"
              supporting-text="De casus heeft geen formulier voor de aanvraag."
            ></nldd-inline-dialog>
            <!-- The browser judges the fields on submit: a required field that is empty stops it, and nldd-form marks it. -->
            <nldd-form v-else>
              <form @submit.prevent="opslaan">
                <SpecFormulier :velden="kop" :waarden="gegevens" :artikelen="false" @zet="(n, v) => (gegevens[n] = v)" />
                <nldd-spacer size="24"></nldd-spacer>
                <SpecFormulier
                  :velden="velden"
                  :waarden="waarden"
                  :artikelen="false"
                  bekend-kop="Dit vult het systeem in bij een aanvraag op papier."
                  :tabellen="vormen.tabellen"
                  :fouten="vormFouten"
                  @zet="(n, v) => (waarden[n] = v)"
                />
                <template v-if="melding">
                  <nldd-spacer size="16"></nldd-spacer>
                  <nldd-inline-dialog icon="warning" icon-color="critical" text="De aanvraag is niet ingevoerd" :supporting-text="melding"></nldd-inline-dialog>
                </template>
                <nldd-form-actions>
                  <nldd-button-group orientation="vertical">
                    <nldd-button appearance="primary" type="submit" text="Voer aanvraag in" :loading="bezig || undefined"></nldd-button>
                  </nldd-button-group>
                </nldd-form-actions>
              </form>
            </nldd-form>
          </nldd-container>
        </nldd-simple-section>
      </nldd-page>
    </nldd-sheet>
  </Teleport>
</template>
