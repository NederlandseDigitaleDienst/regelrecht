<script setup lang="ts">
// Getting in on the citizen's side in test mode: a simulated DigiD step, or,
// for a case that identifies a business by its KvK number, a simulated
// eHerkenning step. The visitor picks one of the test applicants of the
// server, or types a name and a number. The server says which number the
// case asks for (`GET /auth/simulatie`), checks it and gives the account the
// citizen's role only (packages/regelhet/src/login.rs). A case with a login
// step of its own logs in with a user name of that step and the password of
// the simulation; the step's cell records the authentication. The screen says
// plainly that this is a simulation and takes nothing of the real DigiD or
// eHerkenning: no logo, no colours, none of their wording.
import FormShell from '@regelrecht/frontend-shared/components/FormShell.vue';
import { ApiError } from '@regelrecht/frontend-shared';
import { computed, onMounted, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { foutTekst } from '../gedeeld/http';
import { inloggenApi } from './api';
import type { Persona, Simulatie } from './api';
import { BURGER, terugNaar } from '../gedeeld/terug';

const route = useRoute();
const router = useRouter();
const simulatie = ref<Simulatie | null>(null);
const aanvragers = ref<Persona[]>([]);
const gekozen = ref('');
const naam = ref('');
const nummer = ref('');
const gebruikersnaam = ref('');
const wachtwoord = ref('');
const fout = ref('');
/** A failure of the server or the network on a login attempt; apart from `fout`, so an attempt never hides a failed load. */
const mislukt = ref('');
/** Why the last attempt to log in failed, shown at the field of the form it came from until the next attempt. */
const waarom = ref('');
/** The form of the last attempt: the login step, a test applicant, or a name and number of one's own. */
const welke = ref<'stap' | 'testpersoon' | 'zelf'>('zelf');
const bezig = ref(false);

/** A BSN unless the server says otherwise; the screen of a case before this was asked always was. */
const identiteit = computed(
  () => simulatie.value?.identiteit ?? { claim: 'bsn', label: 'BSN', soort: 'bsn' as const, cijfers: 9 },
);
const bedrijf = computed(() => identiteit.value.soort === 'kvk');
const stap = computed(() => simulatie.value?.inlogstap ?? null);
const middel = computed(() => (bedrijf.value ? 'eHerkenning' : 'DigiD'));
const titel = computed(() => `Gesimuleerde ${middel.value}`);
const uitleg = computed(() => {
  if (stap.value) {
    return `Deze testomgeving neemt geen contact op met eHerkenning. ${stap.value.cel_naam} kijkt in haar register of de gebruiker voor deze dienst mag inloggen, en legt het inloggen vast. Elke testgebruiker heeft het wachtwoord ${stap.value.wachtwoord}.`;
  }
  if (bedrijf.value) {
    return `Deze testomgeving vraagt geen wachtwoord en neemt geen contact op met eHerkenning. U logt in namens een verzonnen bedrijf: kies een testbedrijf of vul zelf een naam en een ${identiteit.value.label} in.`;
  }
  return 'Deze testomgeving vraagt geen wachtwoord en neemt geen contact op met DigiD. U logt in als een verzonnen burger: kies een testpersoon of vul zelf een naam en een BSN uit de testreeks in.';
});
const wie = computed(() => (bedrijf.value ? 'testbedrijf' : 'testpersoon'));
const hulp = computed(() => {
  if (identiteit.value.soort === 'bsn') return 'Negen cijfers die beginnen met 99999 en de elfproef halen, zoals 999990032.';
  if (identiteit.value.cijfers) return `${identiteit.value.cijfers} cijfers.`;
  return 'Zonder spaties.';
});

onMounted(async () => {
  try {
    // The test applicants come first: a screen without the description of
    // the case still offers them, as a BSN login.
    aanvragers.value = (await inloggenApi.testpersonen()).filter((p) => p.soort === 'burger' && p.identiteit);
    gekozen.value = aanvragers.value[0]?.identiteit ?? '';
    const s = await inloggenApi.simulatie();
    simulatie.value = s;
    gebruikersnaam.value = s.inlogstap?.gebruikersnamen[0] ?? '';
  } catch (e) {
    fout.value = foutTekst(e);
  }
});

const testpersoon = computed(() => aanvragers.value.find((p) => p.identiteit === gekozen.value));
/** The value of a field, from the event of an nldd text field or a native control. */
const waarde = (e: Event): string => {
  const detail = (e as CustomEvent<{ value?: unknown }>).detail;
  if (detail && typeof detail === 'object' && 'value' in detail) return String(detail.value ?? '');
  return (e.target as HTMLInputElement | HTMLSelectElement | null)?.value ?? '';
};

async function binnen(vorm: 'stap' | 'testpersoon' | 'zelf', inloggen: () => Promise<unknown>) {
  welke.value = vorm;
  waarom.value = '';
  mislukt.value = '';
  bezig.value = true;
  try {
    await inloggen();
    // Back to the screen of a link that brought the applicant here, or the dossier.
    await router.push(terugNaar(route.query.terug, BURGER, '/burger'));
  } catch (e) {
    // A refusal of what was filled in (4xx) stands at the field; a failure of
    // the server or the network says nothing about that field, and stands
    // below the forms.
    if (e instanceof ApiError && e.status >= 400 && e.status < 500) waarom.value = foutTekst(e);
    else mislukt.value = foutTekst(e);
  } finally {
    bezig.value = false;
  }
}

const viaStap = () => binnen('stap', () => inloggenApi.inlogstap(gebruikersnaam.value, wachtwoord.value));
const alsTestpersoon = () => {
  const p = testpersoon.value;
  // The dropdown is required, so the browser holds back a form without a choice.
  if (!p) return;
  return binnen('testpersoon', () => inloggenApi.digid(p.identiteit ?? '', p.naam ?? p.identiteit ?? ''));
};
const zelf = () => binnen('zelf', () => inloggenApi.digid(nummer.value, naam.value));
</script>

<template>
  <nldd-page landmarks="page" sticky-header :accessible-label="titel">
    <nldd-top-title-bar slot="header" :text="titel" collapse-anchor="digid-titel"></nldd-top-title-bar>
    <nldd-simple-section>
      <nldd-title id="digid-titel" size="display-3"><h3>Inloggen met de gesimuleerde {{ middel }}</h3></nldd-title>
      <nldd-spacer size="16"></nldd-spacer>
      <nldd-container>
        <nldd-banner variant="accent" :text="`Dit is een simulatie, geen echte ${middel}`" :supporting-text="uitleg"></nldd-banner>

        <!-- Three forms, each with one button that is never switched off: a
             field left empty stops it, and a refusal of the server stands at
             the field it is about. -->
        <template v-if="stap">
          <nldd-spacer size="24"></nldd-spacer>
          <nldd-title size="display-5"><h4>Log in met een testgebruiker</h4></nldd-title>
          <nldd-spacer size="8"></nldd-spacer>
          <FormShell submit-text="Inloggen" submit-icon="login" :busy="bezig" @submit="viaStap">
            <nldd-form-field label="Gebruikersnaam">
              <nldd-dropdown accessible-label="Gebruikersnaam" required>
                <select :value="gebruikersnaam" @change="gebruikersnaam = waarde($event)">
                  <option v-for="g in stap.gebruikersnamen" :key="g" :value="g">{{ g }}</option>
                </select>
              </nldd-dropdown>
              <nldd-validation-list></nldd-validation-list>
            </nldd-form-field>
            <nldd-form-field label="Wachtwoord">
              <nldd-password-field
                :value="wachtwoord"
                required
                :unmet="waarom && welke === 'stap' ? 'digid-stap-geweigerd' : undefined"
                :invalid="(waarom && welke === 'stap') || undefined"
                @input="wachtwoord = waarde($event)"
              ></nldd-password-field>
              <nldd-validation-list>
                <nldd-validation-item v-if="waarom && welke === 'stap'" id="digid-stap-geweigerd">{{ waarom }}</nldd-validation-item>
              </nldd-validation-list>
              <nldd-form-field-help-text>In deze simulatie is het wachtwoord {{ stap.wachtwoord }}.</nldd-form-field-help-text>
            </nldd-form-field>
          </FormShell>
        </template>

        <template v-else>
          <template v-if="aanvragers.length">
            <nldd-spacer size="24"></nldd-spacer>
            <nldd-title size="display-5"><h4>Kies een {{ wie }}</h4></nldd-title>
            <nldd-spacer size="8"></nldd-spacer>
            <FormShell
              :submit-text="bedrijf ? 'Inloggen als dit testbedrijf' : 'Inloggen als deze testpersoon'"
              submit-icon="login"
              :busy="bezig"
              @submit="alsTestpersoon"
            >
              <nldd-form-field :label="bedrijf ? 'Testbedrijf' : 'Testpersoon'">
                <nldd-dropdown
                  :accessible-label="bedrijf ? 'Testbedrijf' : 'Testpersoon'"
                  required
                  :unmet="waarom && welke === 'testpersoon' ? 'digid-testpersoon-geweigerd' : undefined"
                  :invalid="(waarom && welke === 'testpersoon') || undefined"
                >
                  <select :value="gekozen" @change="gekozen = waarde($event)">
                    <option v-for="p in aanvragers" :key="p.sub" :value="p.identiteit">
                      {{ p.naam ? `${p.naam}, ` : '' }}{{ p.label ?? identiteit.label }} {{ p.identiteit }}
                    </option>
                  </select>
                </nldd-dropdown>
                <nldd-validation-list>
                  <nldd-validation-item v-if="waarom && welke === 'testpersoon'" id="digid-testpersoon-geweigerd">{{ waarom }}</nldd-validation-item>
                </nldd-validation-list>
              </nldd-form-field>
            </FormShell>
          </template>

          <nldd-spacer size="24"></nldd-spacer>
          <nldd-title size="display-5"><h4>Of vul zelf een naam en een {{ identiteit.label }} in</h4></nldd-title>
          <nldd-spacer size="8"></nldd-spacer>
          <FormShell
            submit-text="Inloggen"
            submit-icon="login"
            :submit-appearance="aanvragers.length ? 'secondary' : 'primary'"
            :busy="bezig"
            @submit="zelf"
          >
            <nldd-form-field label="Naam">
              <nldd-text-field :value="naam" autocomplete="off" required maxlength="100" @input="naam = waarde($event)"></nldd-text-field>
              <nldd-validation-list></nldd-validation-list>
            </nldd-form-field>
            <nldd-form-field :label="identiteit.label">
              <nldd-text-field
                :value="nummer"
                :keyboard="identiteit.cijfers ? 'numeric' : undefined"
                autocomplete="off"
                required
                :maxlength="identiteit.cijfers ?? 64"
                :unmet="waarom && welke === 'zelf' ? 'digid-nummer-geweigerd' : undefined"
                :invalid="(waarom && welke === 'zelf') || undefined"
                @input="nummer = waarde($event)"
              ></nldd-text-field>
              <nldd-validation-list>
                <nldd-validation-item v-if="identiteit.cijfers" id="digid-nummer-cijfers" :match="`^[0-9]{${identiteit.cijfers}}$`">{{ identiteit.cijfers }} cijfers</nldd-validation-item>
                <nldd-validation-item v-if="waarom && welke === 'zelf'" id="digid-nummer-geweigerd">{{ waarom }}</nldd-validation-item>
              </nldd-validation-list>
              <nldd-form-field-help-text>{{ hulp }}</nldd-form-field-help-text>
            </nldd-form-field>
          </FormShell>
        </template>

        <template v-if="fout">
          <nldd-spacer size="16"></nldd-spacer>
          <nldd-inline-dialog icon="warning" icon-color="critical" text="Inloggen lukt niet" :supporting-text="fout"></nldd-inline-dialog>
        </template>
        <template v-if="mislukt">
          <nldd-spacer size="16"></nldd-spacer>
          <nldd-inline-dialog icon="warning" icon-color="critical" text="Inloggen lukt nu niet" :supporting-text="mislukt"></nldd-inline-dialog>
        </template>
      </nldd-container>
    </nldd-simple-section>
  </nldd-page>

</template>
