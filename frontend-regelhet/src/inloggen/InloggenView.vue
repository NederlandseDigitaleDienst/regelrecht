<script setup lang="ts">
// Logging in. In test mode the server offers a test login: pick an account (a
// citizen with a made-up number, an employee of a cell, the admin). The
// screen says it is a test setup, because anyone who reaches it can pick any
// account. After the login it goes back to the screen of the link that
// brought someone here, within the build's own sides.
import { computed, onMounted, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { foutTekst } from '../gedeeld/http';
import { laadIk, startpagina } from '../gedeeld/ik';
import { ALLE_KANTEN, terugNaar } from '../gedeeld/terug';
import { inloggenApi } from './api';
import type { Persona } from './api';
import { personaIcoon, personaKleur, personaNaam, personaRol, personaUitleg } from './personen';

/** The screens a link may lead back to after the login: the build's own sides. */
const props = withDefaults(defineProps<{ naar?: readonly string[] }>(), { naar: () => ALLE_KANTEN });
const route = useRoute();
const router = useRouter();
/** The screen of a link that brought someone here, to go back to after the login. */
const terug = computed(() => terugNaar(route.query.terug, props.naar, ''));
const personen = ref<Persona[]>([]);
const geladen = ref(false);
const fout = ref('');
/** Why the last attempt to log in failed, shown in a dialog over the screen. */
const waarom = ref('');
const mislukt = ref(false);

onMounted(async () => {
  try {
    personen.value = await inloggenApi.testpersonen();
    geladen.value = true;
  } catch (e) {
    // No accounts, no way in: the screen says so and sends nobody anywhere.
    fout.value = foutTekst(e);
  }
});

async function kies(p: Persona) {
  mislukt.value = false;
  try {
    // A citizen logs in as the simulated DigiD does it: by number and name.
    if (p.soort === 'burger' && p.identiteit) await inloggenApi.digid(p.identiteit, p.naam ?? personaNaam(p));
    else await inloggenApi.testlogin(p, personaNaam(p));
    // Who is in now, for the router; then back to the link's screen. The
    // router sends an account of the other side to its own start.
    const wie = await laadIk(true);
    await router.push(terug.value || startpagina(wie));
  } catch (e) {
    waarom.value = foutTekst(e);
    mislukt.value = true;
  }
}
</script>

<template>
  <nldd-page landmarks="page" sticky-header accessible-label="Inloggen">
    <nldd-top-title-bar slot="header" text="Inloggen" collapse-anchor="inloggen-titel"></nldd-top-title-bar>
    <nldd-simple-section>
      <nldd-title id="inloggen-titel" size="display-3"><h3>Inloggen</h3></nldd-title>
      <nldd-spacer size="16"></nldd-spacer>
      <nldd-container>
        <template v-if="geladen">
          <nldd-text>
            <p>Kies een account om mee in te loggen. In deze testomgeving logt u in zonder wachtwoord; dat kan alleen in de testmodus. Elk account is verzonnen.</p>
          </nldd-text>
          <nldd-spacer size="16"></nldd-spacer>
          <nldd-list appearance="simple" accessible-label="Testaccounts">
            <nldd-list-item v-for="p in personen" :key="p.sub" button @click="kies(p)">
              <nldd-cell>
                <nldd-avatar size="40" :name="p.naam" :icon="personaIcoon(p)" decorative></nldd-avatar>
              </nldd-cell>
              <nldd-spacer-cell size="12"></nldd-spacer-cell>
              <nldd-text-cell :supporting-text="personaUitleg(p)">
                <p>{{ personaNaam(p) }} <nldd-tag :text="personaRol(p)" :color="personaKleur(p)" size="sm"></nldd-tag></p>
              </nldd-text-cell>
              <nldd-icon-cell icon="chevron-right" color="secondary"></nldd-icon-cell>
            </nldd-list-item>
          </nldd-list>
        </template>
        <template v-if="fout">
          <nldd-spacer size="16"></nldd-spacer>
          <nldd-inline-dialog icon="warning" icon-color="critical" text="Inloggen lukt niet" :supporting-text="fout"></nldd-inline-dialog>
        </template>
      </nldd-container>
    </nldd-simple-section>
  </nldd-page>

  <Teleport to="body">
    <nldd-modal-dialog
      variant="alert"
      :open="mislukt || undefined"
      text="Inloggen lukt niet"
      :supporting-text="waarom"
      @close="mislukt = false"
    >
      <nldd-button slot="actions" appearance="primary" text="Sluit" @click="mislukt = false"></nldd-button>
    </nldd-modal-dialog>
  </Teleport>
</template>
