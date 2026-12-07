<script setup>
// One published vaststelling: who established it, whether it is authentic, the regelwerken
// in it, and the technical parts the authenticity rests on. "Verander één teken" checks a
// changed copy against the same signature, to show which question then fails.
import { computed, onMounted, ref, watch } from 'vue';
import { route, go } from '../winkel/route.js';
import { store, bySlug, verify, tamperedCopy } from '../winkel/store.js';
import { date } from '../winkel/format.js';
import AuthenticityCheck from '../components/AuthenticityCheck.vue';
import RegelwerkList from '../components/RegelwerkList.vue';
import AttestationParts from '../components/AttestationParts.vue';

const v = computed(() => bySlug(route.slug));
const bundle = computed(() => (v.value ? store.bundles[v.value.slug] : null));

const tamper = ref(false);
const tampered = computed(() => (tamper.value && v.value ? tamperedCopy(v.value) : null));
const result = ref(null);

async function check() {
  if (!v.value || !bundle.value) return;
  result.value = tampered.value ? await verify(v.value, tampered.value.files) : await verify(v.value);
}
onMounted(check);
watch(tamper, check);

const basedOn = computed(() => (v.value?.gebaseerd_op ? bySlug(v.value.gebaseerd_op.slug) : null));
const reusedBy = computed(() =>
  store.vaststellingen.filter((o) => o.gebaseerd_op?.slug === v.value?.slug),
);

function onTamper(event) {
  tamper.value = event.detail?.checked ?? event.target?.checked ?? false;
}
</script>

<template>
  <nldd-page v-if="v && bundle" landmarks="page" sticky-header>
    <nldd-top-title-bar
      slot="header"
      :text="v.titel"
      back-text="Winkel"
      collapse-anchor="regelwerk-titel"
      @back="go('/winkel')"
    ></nldd-top-title-bar>

    <nldd-simple-section>
      <nldd-title
        id="regelwerk-titel"
        slot="header"
        :overline="v.uitvoerder.naam"
        :text="v.titel"
        :supporting-text="v.samenvatting"
        heading-level="1"
      ></nldd-title>
      <nldd-container layout="wrap" gap="8">
        <nldd-tag :text="v.domein"></nldd-tag>
        <nldd-tag
          v-for="g in v.grondslag"
          :key="`${g.wet}-${g.artikel}`"
          color="neutral"
          :text="`${g.wet}, artikel ${g.artikel}`"
        ></nldd-tag>
      </nldd-container>
      <nldd-spacer size="16"></nldd-spacer>
      <nldd-identity
        :text="v.bevoegd_gezag.naam"
        :supporting-text="`${v.ondertekenaar.functie} · vastgesteld op ${date(v.vaststelling.datum)} · kenmerk ${v.vaststelling.kenmerk}`"
      ></nldd-identity>
    </nldd-simple-section>

    <nldd-simple-section data-highlight="echtheid">
      <nldd-title slot="header" text="Echtheid" heading-level="2"></nldd-title>
      <nldd-banner
        v-if="result"
        :variant="result.authentic ? 'success' : 'critical'"
        :text="
          result.authentic
            ? `Echt: vastgesteld door ${result.declaredBy} en sindsdien niet gewijzigd`
            : 'Niet echt: wat je hier hebt, is niet wat er is vastgesteld'
        "
        :supporting-text="
          result.authentic
            ? 'Je browser heeft alle vijf de vragen hieronder zelf nagerekend, met de publieke sleutels van de demo-CA, de tijdstempeldienst en het log. De naam hierboven komt uit de ondertekende verklaring.'
            : 'Zie hieronder welke vraag faalt en waarom.'
        "
      ></nldd-banner>
      <nldd-spacer size="16"></nldd-spacer>
      <AuthenticityCheck :result="result" />
      <nldd-spacer size="24"></nldd-spacer>
      <nldd-switch-field
        data-highlight="verander-teken"
        label="Verander één teken in een regelwerk"
        :checked="tamper || undefined"
        accessible-description="Controleert een gewijzigde kopie tegen dezelfde handtekening. De gepubliceerde versie verandert niet."
        @change="onTamper"
      ></nldd-switch-field>
      <template v-if="tampered">
        <nldd-spacer size="16"></nldd-spacer>
        <nldd-admonition
          variant="warning"
          :text="`Je bekijkt een gewijzigde kopie: één teken in ${tampered.regelwerk}, regel ${tampered.line}`"
        >
          <nldd-code-viewer diff>{{ tampered.diff }}</nldd-code-viewer>
        </nldd-admonition>
      </template>
    </nldd-simple-section>

    <nldd-simple-section>
      <nldd-title
        slot="header"
        text="Regelwerken"
        supporting-text="De regelwerk-versies die samen zijn vastgesteld, met de vingerafdruk waarop de handtekening rust."
        heading-level="2"
      ></nldd-title>
      <RegelwerkList :files="v.files" />
    </nldd-simple-section>

    <nldd-simple-section v-if="basedOn || reusedBy.length">
      <nldd-title slot="header" text="Hergebruik" heading-level="2"></nldd-title>
      <nldd-list appearance="box-base" accessible-label="Hergebruik">
        <nldd-list-item v-if="basedOn" :href="`#/winkel/${basedOn.slug}`">
          <nldd-text-cell
            overline="Gebaseerd op"
            :text="`${basedOn.titel}, ${basedOn.uitvoerder.naam}`"
            :supporting-text="(v.gebaseerd_op.wijzigingen ?? []).join('; ')"
          ></nldd-text-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-icon-cell size="20" color="secondary" icon="chevron-right"></nldd-icon-cell>
        </nldd-list-item>
        <nldd-list-item
          v-for="o in reusedBy"
          :key="o.slug"
          :href="o.status === 'gepubliceerd' ? `#/winkel/${o.slug}` : undefined"
        >
          <nldd-text-cell
            overline="Hergebruikt door"
            :text="o.uitvoerder.naam"
            :supporting-text="o.status === 'gepubliceerd' ? 'Vastgesteld en gepubliceerd' : 'Nog niet vastgesteld'"
          ></nldd-text-cell>
        </nldd-list-item>
      </nldd-list>
      <nldd-spacer size="8"></nldd-spacer>
      <nldd-text
        size="sm"
        color="secondary"
        text="Wie een regelwerk hergebruikt, stelt het zelf vast en voert het zelf uit. De handtekening van de ander bewijst welke regels die hanteert, niet wat er voor jouw organisatie uitkomt."
      ></nldd-text>
    </nldd-simple-section>

    <nldd-simple-section>
      <nldd-title
        slot="header"
        text="Technische onderdelen"
        supporting-text="Waar de echtheid op rust. Elk onderdeel beantwoordt één vraag."
        heading-level="2"
      ></nldd-title>
      <AttestationParts :bundle="bundle" />
    </nldd-simple-section>
  </nldd-page>

  <nldd-page v-else landmarks="page">
    <nldd-simple-section>
      <nldd-inline-dialog
        icon="search"
        text="Dit regelwerk staat niet in de winkel"
        supporting-text="Misschien is het nog niet vastgesteld."
      >
        <nldd-button slot="actions" appearance="primary" text="Naar de winkel" href="#/winkel"></nldd-button>
      </nldd-inline-dialog>
    </nldd-simple-section>
  </nldd-page>
</template>
