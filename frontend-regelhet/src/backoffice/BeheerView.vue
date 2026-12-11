<script setup lang="ts">
// The admin panel: per external party of the case (the GGD that advises, the
// court that decides on an appeal) what the process allows of it now, which
// the admin enters on its behalf. Nobody works for such a party in this
// server; until there is a real link with it, this is how its acts come in.
// The panel shows of a party only what an input needs
// (`GET /api/backoffice/beheer/partijen`): the facts the law requires of it
// and nobody recorded yet (`open_work`), such as the advice the municipality
// asks of the GGD on an application, the submissions that wait for its
// decision and its decisions not sent yet, never its chronicle. A fact the
// law requires is recorded from its row: the row says for whom it is, the
// values it takes from the record it is required for come with it, and once
// recorded it leaves the list. The other facts a party records and the
// decision forms come from the forms of the process (`GET /api/formulier`),
// as everywhere in the back office. Laid out as the chronicle: the parties in
// the sidebar with how much waits for each, the chosen party's work in the
// main pane beside it. A row of open work opens the sheet that records it; a
// submission being decided takes the main pane (BehandelenPaneel.vue).
//
// A cell that runs on a server of its own (`gekoppeld`) stands in the
// sidebar too, marked as linked. Its employees work in their own system,
// so the panel enters nothing for it and points to that system
// (`voorkant`) when the server knows where it is.
import { computed, onMounted, ref } from 'vue';
import { useRouter } from 'vue-router';
import { hoofdletter } from '@regelrecht/frontend-shared/chronolex/waarden';
import { longDate } from '../gedeeld/datum';
import InfoKnop from '../gedeeld/InfoKnop.vue';
import { foutTekst, nieuweSleutel } from '../gedeeld/http';
import { artikelNaam, celNaam, omschrijving } from '../gedeeld/keten';
import { useMenuactie } from '../gedeeld/schil';
import type { Gram, Handeling, OpenWork } from '../gedeeld/types';
import { beheerApi } from './api';
import BehandelenPaneel from './BehandelenPaneel.vue';
import { feitNaam, vastlegNaam } from './feit';
import { usePartijen, voorWie } from './partij';
import FeitVastleggen from './FeitVastleggen.vue';
import { isFeit, useVastlegKeuze } from './vastlegadres';
import { useBackoffice } from './useBackoffice';

const props = defineProps<{ cel?: string; id?: string }>();
const router = useRouter();
const { casus, vormen, wie, kronieken, fout, laden, laad } = useBackoffice();
const { panel, laadAlles } = usePartijen(() => laad(), fout);
onMounted(laadAlles);

/** Per external party: what waits for it, and the facts it records on its own. */
const partijen = computed(() =>
  (panel.value?.partijen ?? []).map((p) => ({
    ...p,
    handelingen: vormen.value?.andere_cellen.find((c) => c.cel === p.cel)?.handelingen ?? [],
  })),
);

const gekozen = computed(() => partijen.value.find((p) => p.cel === props.cel));

/** The cells with a server of their own, which the panel only points to. The server never lists such a cell among `partijen`, so a `cel` names one entry. */
const gekoppeld = computed(() => panel.value?.gekoppeld ?? []);
/** Every party, in the sidebar, with how many things wait for it; a linked cell says it is linked instead. */
const lijst = computed(() => [
  ...partijen.value.map((p) => ({
    cel: p.cel,
    cel_naam: p.cel_naam,
    stand: String((p.open_work ?? []).length + p.open.length + p.toe_te_zenden.length),
  })),
  ...gekoppeld.value.map((g) => ({ cel: g.cel, cel_naam: g.cel_naam, stand: 'Gekoppeld' })),
]);
/** The party chosen in the sidebar, whose work the main pane shows. */
const partij = computed(() => lijst.value.find((l) => l.cel === props.cel));
/** The chosen party, with what the admin enters for it. */
const hier = computed(() => partijen.value.find((p) => p.cel === props.cel));
/** The chosen cell, when it runs on a server of its own. */
const elders = computed(() => gekoppeld.value.find((g) => g.cel === props.cel));
// The back button of a submission leads to its party, that of a party to the list of parties.
function terug() {
  if (props.id && props.cel) void router.push({ name: 'beheer', params: { cel: props.cel } });
  else void router.push('/backoffice/beheer');
}

type Keuze = { cel: string; handeling: Handeling; verwijst_naar?: string; gegeven?: Record<string, unknown> };
/** The sheet that records the open work `w` of the party `cel`, for the record it is required for. */
const keuzeVan = (cel: string, w: OpenWork): Keuze => ({ cel, handeling: w, verwijst_naar: w.record, gegeven: w.given });
// The fact the sheet records, by the address: for a party, a fact the law requires for a record, or one on its own.
const { keuze, kies, sluit } = useVastlegKeuze<Keuze>((a) => {
  const p = partijen.value.find((p) => p.cel === a.cel);
  if (!p) return null;
  if (a.bij) {
    const w = p.open_work?.find((w) => w.record === a.bij && isFeit(w, a));
    return w ? keuzeVan(a.cel, w) : null;
  }
  const h = p.handelingen.find((h) => isFeit(h, a));
  return h ? { cel: a.cel, handeling: h } : null;
});
/** What was done, shown with the party it was done for. */
const gedaan = ref<{ cel: string; tekst: string } | null>(null);

// What the admin records for a party on its own, in the bar's Vastleggen
// menu under the party's name; a fact the law requires for a record starts
// at its row, in the panel.
useMenuactie(() => ({
  tekst: 'Vastleggen',
  icoon: 'add',
  opties: partijen.value.flatMap((p) =>
    p.handelingen.map((h) => ({ tekst: vastlegNaam(h.feit), groep: hoofdletter(p.cel_naam), kies: () => kies({ cel: p.cel, handeling: h }) })),
  ),
}));

/** What the info button beside a party says: how its work is entered here. */
function overPartij(p: { cel_naam: string; open_work: unknown[] | null; handelingen: unknown[] }): string {
  return [
    p.open_work?.length ? 'Kies wat de wet van haar vraagt om het vast te leggen.' : '',
    p.handelingen.length ? `Wat ${p.cel_naam} verder doet, legt u vast via Vastleggen in de balk.` : '',
  ]
    .filter(Boolean)
    .join(' ');
}

// Recorded from the bar's menu for another party, the panel turns to that party.
async function vastgelegd(naam: string) {
  const cel = keuze.value?.cel;
  if (cel && cel !== props.cel) await router.push({ name: 'beheer', params: { cel } });
  else sluit();
  gedaan.value = cel ? { cel, tekst: `${naam} is vastgelegd` } : null;
  await laadAlles();
}

/** For whom a row of open work is, and who asked for it. */
function openWerkRegel(w: OpenWork): string {
  const wie = Object.keys(w.given).length ? `Voor ${voorWie(w.given, vormen.value?.teksten)}` : '';
  const van = w.from && casus.value ? `gevraagd door ${celNaam(w.from, casus.value)}` : '';
  return [wie, van].filter(Boolean).join(' · ');
}

const melding = ref<{ cel: string; tekst: string } | null>(null);
const bezig = ref('');
// One key per decision until its copy is sent, so a retry after a lost answer
// sends nothing twice.
const sleutels = new Map<string, string>();
async function toezenden(cel: string, besluit: Gram) {
  bezig.value = besluit.id;
  melding.value = null;
  try {
    const sleutel = sleutels.get(besluit.id) ?? nieuweSleutel();
    sleutels.set(besluit.id, sleutel);
    await beheerApi.toezenden(besluit.id, sleutel);
    sleutels.delete(besluit.id);
    gedaan.value = { cel, tekst: 'Het afschrift is toegezonden' };
    await laadAlles();
  } catch (e) {
    melding.value = { cel, tekst: foutTekst(e) };
  } finally {
    bezig.value = '';
  }
}
</script>

<template>
  <nldd-navigation-split-view @back="terug">
    <nldd-page slot="primary-sidebar" sticky-header accessible-label="Beheerpaneel">
        <nldd-top-title-bar slot="header" text="Beheerpaneel" heading-level="3" collapse-anchor="beheer-titel"></nldd-top-title-bar>
        <nldd-simple-section width="full">
          <nldd-title id="beheer-titel" size="display-3">
            <h3>Beheerpaneel</h3>
            <InfoKnop
              label="Over het beheerpaneel"
              tekst="Wat een externe partij in het proces doet, voert u hier namens haar in. De kroniek legt vast dat het via het beheerpaneel binnenkwam, en door welk account."
            />
          </nldd-title>
          <nldd-spacer size="16"></nldd-spacer>
          <nldd-activity-indicator v-if="laden || (!panel && !fout)" text="Het beheerpaneel laden" show-text></nldd-activity-indicator>
          <nldd-inline-dialog v-else-if="fout" icon="warning" icon-color="critical" text="Het beheerpaneel laadt niet" :supporting-text="fout"></nldd-inline-dialog>
          <nldd-inline-dialog v-else-if="lijst.length === 0" text="Deze casus kent geen externe partijen"></nldd-inline-dialog>
          <nldd-list v-else appearance="simple" accessible-label="Partijen">
            <nldd-list-item
              v-for="l in lijst"
              :key="l.cel"
              size="md"
              button
              :current="l.cel === cel || undefined"
              @click="router.push({ name: 'beheer', params: { cel: l.cel } })"
            >
              <nldd-text-cell :text="hoofdletter(l.cel_naam)"></nldd-text-cell>
              <nldd-spacer-cell size="8"></nldd-spacer-cell>
              <nldd-text-cell :text="l.stand" color="secondary" width="fit-content" horizontal-alignment="right"></nldd-text-cell>
              <nldd-spacer-cell size="2"></nldd-spacer-cell>
              <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
            </nldd-list-item>
          </nldd-list>
        </nldd-simple-section>
      </nldd-page>

    <div slot="main" :empty="cel ? undefined : true">
      <BehandelenPaneel
        v-if="cel && id && casus"
        :key="id"
        :cel="cel"
        :id="id"
        :casus="casus"
        :vormen="vormen"
        :wie="wie"
        :kronieken="kronieken"
        namens
        :open="gekozen?.open ?? []"
        :terug="partij ? hoofdletter(partij.cel_naam) : undefined"
        @besloten="laadAlles"
      />
      <nldd-page v-else-if="partij && casus" landmarks="page" sticky-header :accessible-label="hoofdletter(partij.cel_naam)">
        <nldd-top-title-bar slot="header" :text="hoofdletter(partij.cel_naam)" back-text="Beheerpaneel" collapse-anchor="partij-titel"></nldd-top-title-bar>
        <nldd-simple-section>
          <nldd-title id="partij-titel" size="display-3">
            <h3>{{ hoofdletter(partij.cel_naam) }}</h3>
            <InfoKnop v-if="hier && overPartij(hier)" :label="`Over ${partij.cel_naam}`" :tekst="overPartij(hier)" />
          </nldd-title>
          <nldd-spacer size="16"></nldd-spacer>
          <template v-if="gedaan && gedaan.cel === cel">
            <nldd-banner variant="success" :text="gedaan.tekst"></nldd-banner>
            <nldd-spacer size="16"></nldd-spacer>
          </template>
          <template v-if="melding && melding.cel === cel">
            <nldd-inline-dialog icon="warning" icon-color="critical" text="Dat lukt niet" :supporting-text="melding.tekst"></nldd-inline-dialog>
            <nldd-spacer size="16"></nldd-spacer>
          </template>
          <template v-if="elders">
            <nldd-inline-dialog
              icon="info"
              heading-level="4"
              :text="`${hoofdletter(elders.cel_naam)} is gekoppeld`"
              :supporting-text="`${hoofdletter(elders.cel_naam)} werkt in een eigen systeem. Wat het proces van haar vraagt, ziet zij daar, en wat zij vastlegt vraagt deze server bij haar op. U voert hier niets voor haar in.`"
            ></nldd-inline-dialog>
            <template v-if="elders.voorkant">
              <nldd-spacer size="16"></nldd-spacer>
              <nldd-button-group orientation="horizontal">
                <nldd-button
                  appearance="secondary"
                  end-icon="external-link"
                  :text="`Naar het systeem van ${elders.cel_naam}`"
                  :href="elders.voorkant"
                  target="_blank"
                ></nldd-button>
              </nldd-button-group>
            </template>
          </template>
          <template v-if="hier">
            <nldd-list v-if="hier.open_work?.length" appearance="simple" :accessible-label="`Wat de wet van ${hier.cel_naam} vraagt`">
              <nldd-list-item
                v-for="w in hier.open_work"
                :key="`${w.record} ${w.feit}`"
                size="md"
                button
                @click="kies(keuzeVan(hier.cel, w))"
              >
                <nldd-text-cell
                  :text="feitNaam(w.feit)"
                  :supporting-text="openWerkRegel(w)"
                ></nldd-text-cell>
                <nldd-spacer-cell size="8"></nldd-spacer-cell>
                <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
              </nldd-list-item>
            </nldd-list>
            <nldd-list v-if="hier.open.length" appearance="simple" :accessible-label="`Wat wacht op ${hier.cel_naam}`">
              <nldd-list-item
                v-for="{ stuk: g } in hier.open"
                :key="g.id"
                size="md"
                button
                @click="router.push({ name: 'beheer-behandelen', params: { cel: hier.cel, id: g.id } })"
              >
                <nldd-text-cell :text="omschrijving(g, casus, 'indiening')" :supporting-text="`Ontvangen ${longDate(g.recorded_on)} · onder ${artikelNaam(g.basis)}`"></nldd-text-cell>
                <nldd-spacer-cell size="8"></nldd-spacer-cell>
                <nldd-icon-cell size="20"><nldd-icon icon="chevron-right"></nldd-icon></nldd-icon-cell>
              </nldd-list-item>
            </nldd-list>
            <nldd-list v-if="hier.toe_te_zenden.length" appearance="simple" :accessible-label="`Besluiten van ${hier.cel_naam} die nog niet zijn toegezonden`">
              <nldd-list-item v-for="g in hier.toe_te_zenden" :key="g.id" size="md">
                <nldd-text-cell :text="omschrijving(g, casus, 'besluit')" :supporting-text="`Genomen ${longDate(g.recorded_on)} · nog niet toegezonden`"></nldd-text-cell>
                <nldd-cell>
                  <nldd-button
                    appearance="secondary"
                    size="sm"
                    start-icon="send"
                    text="Afschrift toezenden"
                    :loading="bezig === g.id || undefined"
                    @click="toezenden(hier.cel, g)"
                  ></nldd-button>
                </nldd-cell>
              </nldd-list-item>
            </nldd-list>
            <nldd-inline-dialog
              v-if="hier.open_work === null"
              heading-level="4"
              :text="`Wat de wet van ${hier.cel_naam} vraagt, staat hier niet`"
              supporting-text="Een cel van deze casus draait op een eigen server. Deze server rekent daarom alleen uit wat de wet van zijn eigen cel vraagt."
            ></nldd-inline-dialog>
            <nldd-inline-dialog
              v-else-if="!hier.open_work.length && !hier.open.length && !hier.toe_te_zenden.length"
              heading-level="4"
              :text="`Op dit moment vraagt het proces niets van ${hier.cel_naam}`"
            ></nldd-inline-dialog>
          </template>
        </nldd-simple-section>
      </nldd-page>
      <nldd-page v-else landmarks="page">
        <nldd-simple-section v-if="lijst.length">
          <nldd-inline-dialog text="Kies een partij" supporting-text="Wat op haar wacht, opent hier."></nldd-inline-dialog>
        </nldd-simple-section>
      </nldd-page>
    </div>
  </nldd-navigation-split-view>

  <FeitVastleggen
    :keuze="keuze"
    :teksten="vormen?.teksten"
    :volgorde="vormen?.volgorde"
    :vastleggen="beheerApi.vastleggen"
    @sluit="sluit"
    @vastgelegd="vastgelegd"
  >
    <nldd-banner
      v-if="keuze"
      variant="neutral"
      :text="`U legt dit vast namens ${partijen.find((p) => p.cel === keuze?.cel)?.cel_naam ?? keuze.cel}`"
    ></nldd-banner>
  </FeitVastleggen>
</template>
