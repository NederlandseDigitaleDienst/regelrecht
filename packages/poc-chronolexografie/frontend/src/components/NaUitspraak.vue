<script setup>
// Opnieuw beslissen op een bezwaar na een uitspraak (RFC-053, Awb 8:72 lid
// 4). Droeg de rechter een nieuw besluit op, dan beslist het bestuursorgaan
// opnieuw op hetzelfde bezwaar, met de ontvangst van de uitspraak als
// `after` (Cell::decide_after). Het geeft zijn bevindingen opnieuw, zoals
// bij de eerste heroverweging; de aanwijzingen van de rechter dwingt de cel
// niet af, de pagina toont ze. Of het bestuursorgaan binnen de termijn van de
// rechter bleef, toont de pagina ook; de cel dwingt het niet af. Het
// formulier en de voorvertoning zijn die van een heroverweging onder
// Bestuursorgaan (OordeelKeuze.vue, Voorvertoning.vue), ook voor een begrip
// dat de cel voor dit geval niet weet (stil.js): daarover oordeelt het
// bestuursorgaan zelf. De nieuwe beslissing legt haar eigen oordelen over de
// ontvankelijkheid vast; het formulier begint met wat de vernietigde
// beslissing vastlegde, en het bestuursorgaan kan dat wijzigen.
import { reactive } from 'vue';
import { beroepApi, binnenTermijn, openOntvangsten } from '../beroep.js';
import { basisNaam } from '../logboek.js';
import { alsJson, jaNee, kort, leesbaar, state, stap, waarde, zonderLeeg } from '../state.js';
import { formulier, scenarioWaarden } from '../scenarioInvoer.js';
import { stilBegrippen } from '../stil.js';
import { eerdereOordelen, eigenOordelen } from '../oordelen.js';
import EigenOordelen from './EigenOordelen.vue';
import FormShell from '@regelrecht/frontend-shared/components/FormShell.vue';
import OordeelKeuze from '@regelrecht/frontend-shared/components/chronolex/OordeelKeuze.vue';
import StilOordeel from './StilOordeel.vue';
import Uitkomst from './Uitkomst.vue';
import Voorvertoning from './Voorvertoning.vue';
import Waarom from './Waarom.vue';

const toetsen = reactive({});
// Wat het bestuursorgaan over de ontvankelijkheid van het bezwaar oordeelt
// (Awb 7:11 met 6:11 en 8:1): de open begrippen van het artikel van de
// beslissing op bezwaar (`vormen`).
const ontvankelijkheidsOordelen = () => state.vormen?.beslissing_op_bezwaar?.bevindingen ?? [];
// De beslissing op bezwaar die de rechter vernietigde: daar verwijst de
// ontvangst van de uitspraak naar.
const vernietigd = (ontvangstId) => {
  const ontvangst = state.grammen.find((g) => g.id === ontvangstId);
  return state.grammen.find((g) => g.id === ontvangst?.refers_to);
};
// Het formulier begint met de oordelen van de vernietigde beslissing; volg
// je een scenario, dan met de waarden van de stap.
const vorm = formulier((id) => ({
  ...eerdereOordelen(vernietigd(id), ontvankelijkheidsOordelen()),
  ...(scenarioWaarden('opnieuw_beslissen') ?? {}),
}));
const opnieuw = vorm.eigen;
const beslissingen = reactive({});
const { stil, meldStil } = stilBegrippen(opnieuw);
// De begrippen die de cel bij deze beslissing niet weet en die niet al onder
// de bevindingen van het bestreden besluit staan.
const stilNa = (o) =>
  (stil[o.id] ?? []).filter((v) => !toetsen[o.id].bevindingen.some((b) => b.naam === v.naam));

// De oordelen over de ontvankelijkheid blijven bij de heroverweging staan,
// zoals bij een eerste beslissing op bezwaar: de beslissing berust op
// dezelfde oordelen als de toets.
async function toon(o) {
  const oordeel = eigenOordelen(ontvankelijkheidsOordelen(), zonderLeeg(vorm.waarden(o.id)));
  const antwoord = await stap(() => beroepApi.heroverweging(o.id, oordeel));
  if (antwoord) {
    toetsen[o.id] = { ...antwoord, ontvankelijkheid: oordeel };
    vorm.wis(o.id);
  }
}

// Wat het bestuursorgaan opnieuw vindt ('Laat staan' geeft niets), met zijn
// oordelen over de ontvankelijkheid.
const gegeven = (o) => ({
  ...zonderLeeg(vorm.waarden(o.id)),
  ...(toetsen[o.id]?.ontvankelijkheid ?? {}),
});

async function beslis(o) {
  const antwoord = await stap(() => beroepApi.opnieuwBeslissen(o.id, gegeven(o), state.datum));
  if (antwoord) {
    beslissingen[o.id] = antwoord;
    delete toetsen[o.id];
  }
}

const termijn = (o) => {
  const binnen = binnenTermijn(o, state.datum);
  if (binnen === null) return 'De rechter stelde geen termijn.';
  return binnen
    ? `Op de speeldatum binnen de termijn van de rechter (t/m ${o.fields.termijn_nieuw_besluit_einddatum}).`
    : `Op de speeldatum na de termijn van de rechter (t/m ${o.fields.termijn_nieuw_besluit_einddatum}); de cel weigert dat niet.`;
};
</script>

<template>
  <nldd-simple-section v-if="openOntvangsten().length || Object.keys(beslissingen).length">
    <nldd-title heading-level="2" slot="header" size="display-3" text="Na een uitspraak">
      <p slot="supporting-text">

          De rechter vernietigde een beslissing op bezwaar en droeg een nieuw besluit op. Het
          bestuursorgaan beslist dan opnieuw op hetzelfde bezwaar: het heroverweegt het bestreden
          besluit zoals de eerste keer, en de nieuwe beslissing noemt de ontvangst van de uitspraak.

      </p>
    </nldd-title>
    <nldd-container gap="16">
      <nldd-card v-for="o in openOntvangsten()" :key="o.id">
        <nldd-container padding="16" gap="12">
          <nldd-title heading-level="3"
            size="display-5"
            :text="`Uitspraak ontvangen op ${o.recorded_on}, over beslissing op bezwaar ${kort(o.refers_to)}`"
            :supporting-text="`${o.fields.uitspraak_strekt_tot} · ontvangen van ${o.received.from}`"
          ></nldd-title>
          <nldd-list appearance="box-base">
            <nldd-list-item v-for="(w, naam) in o.fields" :key="naam" size="sm">
              <nldd-text-cell :text="leesbaar(naam)"></nldd-text-cell>
              <nldd-text-cell width="fit-content" :text="waarde(w)"></nldd-text-cell>
            </nldd-list-item>
          </nldd-list>
          <nldd-text size="sm" color="secondary"><p>{{ termijn(o) }}</p></nldd-text>
          <template v-if="!toetsen[o.id]">
            <nldd-text size="sm" color="secondary"><p>Is het bezwaar ontvankelijk? De nieuwe beslissing legt de oordelen van het bestuursorgaan zelf vast. Ze staan hieronder zoals de vernietigde beslissing ze vastlegde; wijzig ze waar het bestuursorgaan nu anders oordeelt.</p></nldd-text>
            <FormShell submit-text="Heroverwegen" @submit="toon(o)">
              <EigenOordelen
                :velden="ontvankelijkheidsOordelen()"
                :waarden="vorm.waarden(o.id)"
                @zet="(naam, w) => vorm.zet(o.id, naam, w)"
              />
            </FormShell>
          </template>
          <template v-else>
            <nldd-container layout="grid" gap="16">
              <FormShell submit-text="Opnieuw beslissen op bezwaar" @submit="beslis(o)">
                <OordeelKeuze
                  v-for="b in toetsen[o.id].bevindingen"
                  :key="b.naam"
                  :veld="b"
                  :model-value="vorm.waarden(o.id)[b.naam]"
                  :leeg="`Laat staan (${jaNee(b.eerder)})`"
                  :toelichting="`${basisNaam(b.basis)} · eerder: ${jaNee(b.eerder)}`"
                  @update:model-value="vorm.zet(o.id, b.naam, $event)"
                />
                <StilOordeel
                  v-for="v in stilNa(o)"
                  :key="v.naam"
                  :veld="v"
                  :model-value="vorm.waarden(o.id)[v.naam]"
                  @update:model-value="vorm.zet(o.id, v.naam, $event)"
                />
              </FormShell>
              <Voorvertoning
                soort="na-uitspraak"
                :op="o.id"
                :bevindingen="gegeven(o)"
                @stil="meldStil(o.id, $event)"
              />
            </nldd-container>
          </template>
        </nldd-container>
      </nldd-card>
      <nldd-container v-for="(b, id) in beslissingen" :key="id" gap="12">
        <nldd-title heading-level="3"
          size="display-5"
          :text="`Opnieuw beslist op bezwaar ${kort(b.beslissing.refers_to)}`"
          :supporting-text="b.beslissing.outputs.bestreden_besluit_herroepen ? 'Gegrond: het besluit is herroepen, er is een nieuw besluit' : 'Ongegrond: het besluit blijft'"
        ></nldd-title>
        <nldd-code-viewer language="json" appearance="box-tinted">{{ alsJson(b.beslissing.outputs) }}</nldd-code-viewer>
        <Uitkomst
          v-if="b.nieuw_besluit"
          titel="Nieuw besluit"
          :besluit="b.nieuw_besluit"
          :waarom="b.waarom"
        />
        <Waarom v-else :waarom="b.waarom" />
      </nldd-container>
    </nldd-container>
  </nldd-simple-section>
</template>
