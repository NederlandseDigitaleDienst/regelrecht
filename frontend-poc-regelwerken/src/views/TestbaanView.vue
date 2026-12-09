<script setup>
// The test track. Every package of regelwerken drives rounds: each round loads a pinned
// bouwstand into a fresh engine in this browser, drives all scenarios of that round, and
// counts what they did not reach. Only a closed round without red scenarios and without
// open blind spots can go to the keuring. Everything on this screen is computed here, on
// the real engine; nothing is read from a stated outcome.
import { computed, ref } from 'vue';
import { route, go } from '../winkel/route.js';
import { store, bySlug, driveRoundOf } from '../winkel/store.js';
import { KIND, OCCASION, greenCount, trackStatus } from '../testbaan/words.js';
import { date, json, plural, shortHash } from '../winkel/format.js';
import FindingsList from '../components/FindingsList.vue';
import { countsOf } from '../testbaan/findings.js';
import ReadSheet from '../components/ReadSheet.vue';

const v = computed(() => (route.slug ? bySlug(route.slug) : null));
const rounds = computed(() => (v.value ? (store.rounds[v.value.slug] ?? []) : []));
const newestFirst = computed(() => [...rounds.value].reverse());

function lastOf(pkg) {
  return store.rounds[pkg.slug]?.at(-1) ?? null;
}

function summaryOf(pkg) {
  const last = lastOf(pkg);
  if (!last) return 'Nog geen ronde gereden';
  const c = countsOf(last.findings);
  const spots = c.gat ? plural(c.gat, 'blinde vlek', 'blinde vlekken') : 'geen blinde vlekken';
  const questions = c.vraag ? ` · ${plural(c.vraag, 'rechtsvraag', 'rechtsvragen')}` : '';
  return `Ronde ${last.round.nummer} · ${greenCount(last)} · ${spots}${questions}`;
}

/** What changed since the round before: other bytes for a regelwerk, scenarios added. */
function changes(r) {
  const i = rounds.value.indexOf(r);
  if (i <= 0) return [];
  const before = new Map(rounds.value[i - 1].manifest.regelwerken.map((x) => [x.name, x.regulation_hash]));
  const out = [];
  for (const x of r.manifest.regelwerken) {
    if (before.get(x.name) !== x.regulation_hash) out.push(`Nieuwe bouwstand van ${x.name.replace(/^regelwerk:/, '')}`);
  }
  const added = r.scenarios.filter((s) => s.round === r.round.nummer);
  if (added.length) out.push(`${plural(added.length, 'scenario', "scenario's")} erbij: ${added.map((s) => s.name).join('; ')}`);
  return out;
}

function roundBadge(r) {
  if (!r.green) return { color: 'critical', text: 'Rood' };
  const c = countsOf(r.findings);
  if (c.fout) return { color: 'critical', text: 'Groen, met fouten' };
  if (c.gat) return { color: 'warning', text: 'Groen, met blinde vlekken' };
  if (c.vraag) return { color: 'success', text: 'Groen en gedekt, met rechtsvragen' };
  return { color: 'success', text: 'Groen en gedekt' };
}

function scenarioSupporting(s) {
  if (s.ok) return s.feature;
  return `${s.failedStep}: ${s.error}`;
}

// Driving a round again, in this browser, on a fresh engine. The scenarios come in one by
// one, so it reads as a lap rather than a reload.
const driving = ref(null); // round number being driven
const shown = ref(0);
const STEP_MS = 180;
async function driveAgain(r) {
  driving.value = r.round.nummer;
  shown.value = 0;
  const fresh = await driveRoundOf(v.value, r.round.nummer);
  for (let i = 1; i <= fresh.scenarios.length; i++) {
    shown.value = i;
    await new Promise((res) => setTimeout(res, STEP_MS));
  }
  const list = store.rounds[v.value.slug];
  list[list.indexOf(r)] = fresh;
  driving.value = null;
  lastDrive.value = { nummer: r.round.nummer, same: fresh.digest === r.digest };
}
const lastDrive = ref(null);

function visibleScenarios(r) {
  return driving.value === r.round.nummer ? r.scenarios.slice(0, shown.value) : r.scenarios;
}

const manifestOpen = ref(null);
</script>

<template>
  <!-- Overview: every package and where it stands -->
  <nldd-page v-if="!v" landmarks="page" sticky-header>
    <nldd-top-title-bar slot="header" text="Testbaan" collapse-anchor="testbaan-titel"></nldd-top-title-bar>
    <nldd-simple-section>
      <nldd-title
        id="testbaan-titel"
        slot="header"
        text="Testbaan"
        supporting-text="Regelwerken rijden hier rondes. Elke ronde laadt een vastgepinde bouwstand in de echte engine, in je browser, en rijdt alle scenario's. Wat geen scenario raakt, licht op als blinde vlek. Alleen een ronde die groen is en gedekt, kan nu naar de keuring."
        heading-level="1"
      ></nldd-title>
      <nldd-list appearance="box-base" accessible-label="Pakketten op de testbaan">
        <nldd-list-item v-for="pkg in store.vaststellingen" :key="pkg.slug" :href="`#/testbaan/${pkg.slug}`">
          <nldd-text-cell :overline="pkg.uitvoerder.naam" :text="pkg.titel" :supporting-text="summaryOf(pkg)"></nldd-text-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-cell hide-below="md">
            <nldd-badge :color="trackStatus(pkg, lastOf(pkg)).color" :text="trackStatus(pkg, lastOf(pkg)).text"></nldd-badge>
          </nldd-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-icon-cell size="20" color="secondary" icon="chevron-right"></nldd-icon-cell>
        </nldd-list-item>
      </nldd-list>
    </nldd-simple-section>
  </nldd-page>

  <!-- One package: its rounds, newest first -->
  <nldd-page v-else landmarks="page" sticky-header>
    <nldd-top-title-bar
      slot="header"
      :text="v.titel"
      back-text="Testbaan"
      collapse-anchor="ronde-titel"
      @back="go('/testbaan')"
    ></nldd-top-title-bar>

    <nldd-simple-section>
      <nldd-title
        id="ronde-titel"
        slot="header"
        :overline="`Testbaan · ${v.uitvoerder.naam}`"
        :text="v.titel"
        :supporting-text="`${plural(rounds.length, 'ronde', 'rondes')}. ${trackStatus(v, rounds.at(-1)).text}.`"
        heading-level="1"
      ></nldd-title>
      <nldd-container v-if="trackStatus(v, rounds.at(-1)).id === 'keurbaar'" layout="wrap" gap="8">
        <nldd-button appearance="primary" text="Naar de keuring" @click="go(`/vaststellen/${v.slug}`)"></nldd-button>
      </nldd-container>
      <nldd-inline-dialog
        v-if="lastDrive"
        :variant="lastDrive.same ? 'success' : 'alert'"
        :text="lastDrive.same ? `Ronde ${lastDrive.nummer} opnieuw gereden: hetzelfde manifest` : `Ronde ${lastDrive.nummer} opnieuw gereden: een ander manifest`"
        :supporting-text="
          lastDrive.same
            ? 'Dezelfde bytes, dezelfde scenario\'s en dezelfde engine geven dezelfde uitkomst, tot op de hash van het manifest.'
            : 'De uitkomst verschilt van de eerdere rit. Dat hoort niet: zoek uit wat er veranderde.'
        "
      ></nldd-inline-dialog>
    </nldd-simple-section>

    <nldd-simple-section v-for="r in newestFirst" :key="r.round.nummer" :data-highlight="`ronde-${r.round.nummer}`">
      <nldd-title
        slot="header"
        :overline="[r.round.datum ? date(r.round.datum) : '', OCCASION[r.round.aanleiding] ?? r.round.aanleiding ?? ''].filter(Boolean).join(' · ')"
        :text="`Ronde ${r.round.nummer}`"
        :supporting-text="r.round.notitie ?? ''"
        heading-level="2"
      ></nldd-title>
      <nldd-container layout="wrap" gap="8">
        <nldd-badge :color="roundBadge(r).color" :text="roundBadge(r).text"></nldd-badge>
        <nldd-tag :text="greenCount(r)"></nldd-tag>
        <nldd-tag :text="`${r.coverage.totals.articlesReached} van ${r.coverage.totals.articlesReachable} rekenende artikelen geraakt`"></nldd-tag>
        <nldd-tag :text="`${r.coverage.totals.outputsChecked} van ${r.coverage.totals.outputs} uitkomsten getoetst`"></nldd-tag>
      </nldd-container>

      <template v-if="changes(r).length">
        <nldd-spacer size="12"></nldd-spacer>
        <nldd-admonition variant="accent" text="Anders dan de ronde ervoor">
          <nldd-rich-text>
            <ul>
              <li v-for="c in changes(r)" :key="c">{{ c }}</li>
            </ul>
          </nldd-rich-text>
        </nldd-admonition>
      </template>

      <nldd-spacer size="16"></nldd-spacer>
      <nldd-title text="Scenario's" heading-level="3"></nldd-title>
      <nldd-spacer size="8"></nldd-spacer>
      <nldd-list appearance="box-base" accessible-label="Scenario's" :data-highlight="`scenarios-${r.round.nummer}`">
        <nldd-list-item v-for="s in visibleScenarios(r)" :key="`${s.feature}-${s.name}`">
          <nldd-icon-cell
            :icon="s.ok ? 'check-mark-circle' : 'dismiss-circle'"
            :color="s.ok ? 'success' : 'critical'"
            vertical-alignment="top"
          ></nldd-icon-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-text-cell
            :overline="[KIND[s.kind] ?? 'Scenario', s.round > 1 ? `sinds ronde ${s.round}` : ''].filter(Boolean).join(' · ')"
            :text="s.name"
            :supporting-text="scenarioSupporting(s)"
            :color="s.ok ? 'content' : 'critical'"
          ></nldd-text-cell>
        </nldd-list-item>
      </nldd-list>

      <template v-if="r.findings.length">
        <nldd-spacer size="16"></nldd-spacer>
        <nldd-title
          text="Bevindingen"
          supporting-text="Alles wat deze ronde vond, ook als alles groen is. Een fout houdt de keuring tegen. Een blinde vlek is een gat: dek het met een scenario, of leg het vast met een reden. Een rechtsvraag beantwoordt een jurist; ze gaat mee in wat wordt ondertekend."
          heading-level="3"
        ></nldd-title>
        <nldd-spacer size="8"></nldd-spacer>
        <FindingsList :findings="r.findings" :data-highlight="`bevindingen-${r.round.nummer}`"></FindingsList>
      </template>

      <template v-if="r.coverage.beschikkingen?.length">
        <nldd-spacer size="16"></nldd-spacer>
        <nldd-title
          text="Hoe de beschikkingen tot stand komen"
          supporting-text="Op aanvraag als een aanvraag, bezwaar of beroep in de regelwerken erom vraagt. Anders zonder aanvraag."
          heading-level="3"
        ></nldd-title>
        <nldd-spacer size="8"></nldd-spacer>
        <nldd-list appearance="box-base" accessible-label="Hoe de beschikkingen tot stand komen">
          <nldd-list-item v-for="(b, i) in r.coverage.beschikkingen" :key="`b${i}`">
            <nldd-icon-cell icon="info" color="secondary" vertical-alignment="top"></nldd-icon-cell>
            <nldd-spacer-cell size="12"></nldd-spacer-cell>
            <nldd-text-cell
              :overline="`${b.law}, artikel ${b.article}`"
              :text="b.what"
              :supporting-text="b.requestedBy.length ? `Op aanvraag: ${b.requestedBy.join(', ')}` : 'Zonder aanvraag'"
            ></nldd-text-cell>
          </nldd-list-item>
        </nldd-list>
      </template>

      <template v-if="r.coverage.accepted.withoutLogic.length || r.coverage.accepted.markings.length">
        <nldd-spacer size="16"></nldd-spacer>
        <nldd-title
          text="Vastgelegde keuzes"
          supporting-text="Bewust niet gedekt, met een reden. Die reden reist mee in het manifest en dus in wat de keurmeester ondertekent."
          heading-level="3"
        ></nldd-title>
        <nldd-spacer size="8"></nldd-spacer>
        <nldd-list appearance="box-base" accessible-label="Vastgelegde keuzes">
          <nldd-list-item v-for="(a, i) in r.coverage.accepted.withoutLogic" :key="`z${i}`">
            <nldd-icon-cell icon="info" color="secondary" vertical-alignment="top"></nldd-icon-cell>
            <nldd-spacer-cell size="12"></nldd-spacer-cell>
            <nldd-text-cell :overline="`Bewust zonder logica · ${a.regelwerk}, artikel ${a.artikel}`" :text="a.reden"></nldd-text-cell>
          </nldd-list-item>
          <nldd-list-item v-for="(m, i) in r.coverage.accepted.markings" :key="`m${i}`">
            <nldd-icon-cell icon="info" color="secondary" vertical-alignment="top"></nldd-icon-cell>
            <nldd-spacer-cell size="12"></nldd-spacer-cell>
            <nldd-text-cell :overline="`Aanvaarde markering · ${m.regelwerk}, artikel ${m.artikel}`" :text="m.behandeling"></nldd-text-cell>
          </nldd-list-item>
        </nldd-list>
      </template>

      <template v-if="r.relations">
        <nldd-spacer size="16"></nldd-spacer>
        <nldd-title
          text="Rechtsverhoudingen"
          :supporting-text="`Afgeleid uit de regelwerken via het profiel, en vergeleken met wat in de tekst is gelezen (${r.relations.manifest.geannoteerd_door.join('; ') || 'nog niets gelezen'}). Een vraag is voor een jurist, geen fout in de regels.`"
          heading-level="3"
        ></nldd-title>
        <nldd-spacer size="8"></nldd-spacer>
        <nldd-container layout="wrap" gap="8">
          <nldd-tag :text="`${r.relations.derived.length} afgeleid uit het model`"></nldd-tag>
          <nldd-tag :text="`${r.relations.matched.length} bevestigd door de tekst`"></nldd-tag>
          <nldd-tag :text="`${r.relations.findings.length} ${r.relations.findings.length === 1 ? 'bevinding' : 'bevindingen'}`"></nldd-tag>
          <nldd-tag :text="`${r.relations.readings.length} ${r.relations.readings.length === 1 ? 'lezing' : 'lezingen'} uit de Aanwijzingen`"></nldd-tag>
        </nldd-container>
        <template v-if="r.relations.readings.length">
          <nldd-spacer size="8"></nldd-spacer>
          <nldd-list appearance="box-base" accessible-label="Lezingen uit de Aanwijzingen voor de regelgeving">
            <nldd-list-item v-for="(x, i) in r.relations.readings" :key="i">
              <nldd-icon-cell :icon="x.zekerheid === 'onbeslist' ? 'question' : 'info'" :color="x.zekerheid === 'onbeslist' ? 'accent' : 'secondary'" vertical-alignment="top"></nldd-icon-cell>
              <nldd-spacer-cell size="12"></nldd-spacer-cell>
              <nldd-text-cell
                :overline="`${x.positie ?? 'onbeslist'} · aanwijzing ${x.bron} · ${x.regelwerk}, artikel ${x.artikel}`"
                :text="x.zin"
                :supporting-text="x.zekerheid === 'onbeslist' ? 'Een losse &quot;kan&quot;: bevoegdheid, vrijheid of alleen een mogelijkheid. Dat beslist een jurist, niet de grammatica.' : `Vaste formule; houder: ${x.houder}`"
              ></nldd-text-cell>
            </nldd-list-item>
          </nldd-list>
        </template>
      </template>

      <nldd-spacer size="16"></nldd-spacer>
      <nldd-container layout="wrap" gap="8">
        <nldd-button
          appearance="secondary"
          :text="driving === r.round.nummer ? 'Rijdt…' : 'Rij deze ronde opnieuw'"
          @click="driving === null && driveAgain(r)"
        ></nldd-button>
        <nldd-button appearance="secondary" :text="`Rondemanifest ${shortHash(r.digest)}`" @click="manifestOpen = r"></nldd-button>
      </nldd-container>
    </nldd-simple-section>

    <ReadSheet
      :open="!!manifestOpen"
      :title="manifestOpen ? `Rondemanifest, ronde ${manifestOpen.round.nummer}` : ''"
      :supporting-text="manifestOpen ? `SHA-256 over de canonieke vorm (JCS): ${manifestOpen.digest}. Deze hash ondertekent de keurmeester.` : ''"
      @close="manifestOpen = null"
    >
      <nldd-code-viewer v-if="manifestOpen" language="json" max-height="560px" wrap>{{ json(manifestOpen.manifest) }}</nldd-code-viewer>
    </ReadSheet>
  </nldd-page>
</template>
