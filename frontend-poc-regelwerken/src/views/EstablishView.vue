<script setup>
// The handshake. The bestuurder sees the analysis, the regelwerken and, before anything is
// signed, exactly what they will sign. Establishing is irreversible (the signature goes into
// an append-only public log), so it asks once, with the way out as the primary choice
// (NLDD pattern "onomkeerbare actie"). Then each layer of the attestation comes into being
// on screen, with the question it answers.
import { computed, ref, watch } from 'vue';
import { route, go } from '../winkel/route.js';
import { bySlug, decisionFor, filesFor, establish, lastRound } from '../winkel/store.js';
import { greenCount, roundBlockers } from '../testbaan/words.js';
import { layers } from '../winkel/layers.js';
import { date, plural, json, shortHash } from '../winkel/format.js';
import { buildManifest, buildStatement } from '../lib/attestation/index.js';
import RegelwerkList from '../components/RegelwerkList.vue';
import FindingsList from '../components/FindingsList.vue';
import { countsOf } from '../testbaan/findings.js';

const v = computed(() => bySlug(route.slug));

const today = new Date().toISOString().slice(0, 10);
const decisionDate = ref(today);
const reference = ref('B&W-2026-0517');
const referenceInvalid = ref(false);

const last = computed(() => (v.value ? lastRound(v.value) : null));
const openQuestions = computed(() => (last.value ? countsOf(last.value.findings).vraag : 0));
/** The state of the last round, by the weight of what it found. */
const badge = computed(() => {
  const r = last.value;
  if (!r) return { color: 'neutral', text: '' };
  const c = countsOf(r.findings);
  if (!r.green) return { color: 'critical', text: 'Rood' };
  if (c.fout) return { color: 'critical', text: 'Groen, met fouten' };
  if (c.gat) return { color: 'warning', text: 'Groen, met blinde vlekken' };
  if (c.vraag) return { color: 'success', text: 'Groen en gedekt, met rechtsvragen' };
  return { color: 'success', text: 'Groen en gedekt' };
});

const blockers = computed(() => {
  if (!v.value) return [];
  // First what the test track computed, then what the analysis states.
  const found = v.value.status === 'gepubliceerd' ? [] : [...roundBlockers(last.value)];
  for (const b of v.value.analyse?.bevindingen ?? []) {
    if (b.status === 'open' && b.ernst === 'hoog') found.push(`Bevinding ${b.id} met ernst hoog staat nog open.`);
  }
  if (v.value.status === 'in-analyse') found.push('De analyse loopt nog.');
  for (const c of v.value.analyse?.controles ?? []) {
    if (FAILED.has(c.uitkomst)) found.push(`De controle "${c.naam}" is mislukt.`);
  }
  if (decisionDate.value > today) found.push('De datum van het besluit ligt in de toekomst.');
  for (const m of v.value.analyse?.markeringen ?? []) {
    if (!m.aanvaard) found.push(`De markering in ${m.regelwerk}, artikel ${m.artikel}, is nog niet aanvaard.`);
  }
  return found;
});
const showBlockers = ref(false);

// What will be signed, computed the same way the signing does, so the preview is the
// statement and not a description of it.
const preview = ref(null);
async function updatePreview() {
  if (!v.value) return;
  const files = filesFor(v.value);
  const decision = decisionFor(v.value, { datum: decisionDate.value, kenmerk: reference.value });
  const { manifest, digest } = await buildManifest(files);
  preview.value = buildStatement({
    vaststelling: { slug: v.value.slug, titel: v.value.titel },
    manifest,
    manifestDigest: digest,
    besluit: decision,
    round: last.value ? { manifest: last.value.manifest, digest: last.value.digest } : null,
  });
}
watch([v, decisionDate, reference], updatePreview, { immediate: true });

const confirmOpen = ref(false);
function requestEstablish() {
  referenceInvalid.value = !reference.value.trim();
  if (referenceInvalid.value) return;
  if (blockers.value.length) {
    showBlockers.value = true;
    return;
  }
  confirmOpen.value = true;
}

const progress = ref([]); // step events received so far
const running = ref(false);
const done = ref(false);

const PAUSE_MS = 700;
const pause = () => new Promise((r) => setTimeout(r, PAUSE_MS));

async function confirm() {
  confirmOpen.value = false;
  running.value = true;
  progress.value = [];
  for await (const event of establish(v.value, { datum: decisionDate.value, kenmerk: reference.value })) {
    progress.value = [...progress.value, event];
    await pause();
  }
  running.value = false;
  done.value = true;
}

function stepStatus(index) {
  if (index < progress.value.length) return 'past';
  if (running.value && index === progress.value.length) return 'current';
  return 'future';
}

function position(index) {
  if (index === 0) return 'first';
  if (index === layers.length - 1) return 'last';
  return 'between';
}

function summary(event) {
  const r = event?.result;
  if (!r) return '';
  if (typeof r === 'string') return r;
  if (r.ronde !== undefined) return `Ronde ${r.ronde}: ${r.green} van ${r.scenarios} scenario's groen, ${r.blindSpots} blinde vlekken open`;
  if (r.digest) return shortHash(r.digest);
  if (r.sha256) return shortHash(r.sha256);
  if (r.logEntry?.index !== undefined) return `Vermelding ${r.logEntry.index} in het log`;
  return '';
}

const OUTCOME = {
  geslaagd: { icon: 'check-mark-circle', color: 'success' },
  'met-bevindingen': { icon: 'warning', color: 'warning' },
  gefaald: { icon: 'dismiss-circle', color: 'critical' },
  mislukt: { icon: 'dismiss-circle', color: 'critical' },
};
// Outcomes that block establishing; the corpus writes `mislukt`, older text `gefaald`.
const FAILED = new Set(['gefaald', 'mislukt']);
const SEVERITY = { laag: 'neutral', midden: 'warning', hoog: 'critical' };

function onDate(e) {
  decisionDate.value = e.detail?.value ?? e.target?.value ?? decisionDate.value;
}
function onReference(e) {
  reference.value = e.detail?.value ?? e.target?.value ?? '';
  if (reference.value.trim()) referenceInvalid.value = false;
}
</script>

<template>
  <nldd-page v-if="v" landmarks="page" sticky-header>
    <nldd-top-title-bar
      slot="header"
      :text="v.titel"
      back-text="Keuring"
      collapse-anchor="vaststelling-titel"
      @back="go('/vaststellen')"
    ></nldd-top-title-bar>

    <nldd-simple-section>
      <nldd-title
        id="vaststelling-titel"
        slot="header"
        :overline="`Ter keuring · ${v.uitvoerder.naam}`"
        :text="v.titel"
        :supporting-text="v.samenvatting"
        heading-level="1"
      ></nldd-title>
      <nldd-container layout="wrap" gap="8">
        <nldd-tag :text="v.domein"></nldd-tag>
        <nldd-tag
          v-for="g in v.grondslag"
          :key="`${g.wet}-${g.artikel}`"
          :text="`${g.wet}, artikel ${g.artikel}`"
        ></nldd-tag>
      </nldd-container>
      <template v-if="v.gebaseerd_op">
        <nldd-spacer size="16"></nldd-spacer>
        <nldd-admonition variant="accent" text="Hergebruik">
          <nldd-text
            :text="`Gebaseerd op een regelwerk dat al in de winkel staat. Eigen keuzes: ${(v.gebaseerd_op.wijzigingen ?? []).join('; ')}.`"
          ></nldd-text>
        </nldd-admonition>
      </template>
    </nldd-simple-section>

    <nldd-simple-section data-highlight="nagerekend">
      <nldd-title
        slot="header"
        text="Wat de testbaan heeft nagerekend"
        :supporting-text="
          last
            ? `Ronde ${last.round.nummer}${last.round.datum ? ` van ${date(last.round.datum)}` : ''}, gereden op de engine in je browser toen je de demo opende. Dit is wat je keurt: de hash van dit rondemanifest staat in wat je ondertekent.`
            : 'Er is nog geen ronde gereden.'
        "
        heading-level="2"
      ></nldd-title>
      <template v-if="last">
        <nldd-container layout="wrap" gap="8">
          <nldd-badge :color="badge.color" :text="badge.text"></nldd-badge>
          <nldd-tag :text="greenCount(last)"></nldd-tag>
          <nldd-tag :text="`${last.coverage.totals.outputsChecked} van ${last.coverage.totals.outputs} uitkomsten getoetst`"></nldd-tag>
          <nldd-tag :text="`${last.coverage.accepted.withoutLogic.length + last.coverage.accepted.markings.length} vastgelegde keuzes`"></nldd-tag>
        </nldd-container>
        <template v-if="last.findings.length">
          <nldd-spacer size="8"></nldd-spacer>
          <FindingsList :findings="last.findings" label="Bevindingen van de laatste ronde"></FindingsList>
          <template v-if="openQuestions">
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-inline-dialog
              variant="alert"
              :text="`${openQuestions} open ${openQuestions === 1 ? 'rechtsvraag' : 'rechtsvragen'}`"
              supporting-text="Een rechtsvraag houdt de keuring niet tegen. Ze gaat open mee in wat je ondertekent, zodat iedereen ziet dat ze nog beantwoord moet worden."
            ></nldd-inline-dialog>
          </template>
        </template>
        <nldd-spacer size="8"></nldd-spacer>
        <nldd-button appearance="secondary" text="Bekijk de rondes op de testbaan" @click="go(`/testbaan/${v.slug}`)"></nldd-button>
      </template>
    </nldd-simple-section>

    <nldd-simple-section>
      <nldd-title
        slot="header"
        text="Wat de analist verklaart"
        :supporting-text="`Uitgevoerd door ${v.analyse.uitgevoerd_door}, afgerond op ${date(v.analyse.afgerond_op)}. Dit is een verklaring: de testbaan rekent het niet na.`"
        heading-level="2"
      ></nldd-title>
      <nldd-text :text="v.analyse.conclusie"></nldd-text>
      <nldd-spacer size="16"></nldd-spacer>
      <nldd-list appearance="box-base" accessible-label="Controles">
        <nldd-list-item v-for="c in v.analyse.controles" :key="c.naam">
          <nldd-icon-cell
            :icon="OUTCOME[c.uitkomst]?.icon ?? 'info'"
            :color="OUTCOME[c.uitkomst]?.color ?? 'secondary'"
            vertical-alignment="top"
          ></nldd-icon-cell>
          <nldd-spacer-cell size="12"></nldd-spacer-cell>
          <nldd-text-cell :text="c.naam" :supporting-text="c.toelichting"></nldd-text-cell>
        </nldd-list-item>
      </nldd-list>

      <template v-if="v.analyse.bevindingen?.length">
        <nldd-spacer size="24"></nldd-spacer>
        <nldd-title text="Bevindingen" heading-level="3"></nldd-title>
        <nldd-spacer size="8"></nldd-spacer>
        <nldd-list appearance="box-base" accessible-label="Bevindingen">
          <nldd-list-item v-for="b in v.analyse.bevindingen" :key="b.id">
            <nldd-text-cell :overline="b.id" :text="b.tekst"></nldd-text-cell>
            <nldd-spacer-cell size="12"></nldd-spacer-cell>
            <nldd-cell>
              <nldd-badge :color="SEVERITY[b.ernst] ?? 'neutral'" :text="`${b.ernst} · ${b.status}`"></nldd-badge>
            </nldd-cell>
          </nldd-list-item>
        </nldd-list>
      </template>

      <template v-if="v.analyse.markeringen?.length">
        <nldd-spacer size="24"></nldd-spacer>
        <nldd-title
          text="Markeringen"
          supporting-text="Plekken waar de vertaling bewust niet sluitend is, omdat de wet een oordeel vraagt. Wie vaststelt, aanvaardt deze gaten uitdrukkelijk: ze staan in wat je ondertekent."
          heading-level="3"
        ></nldd-title>
        <nldd-spacer size="8"></nldd-spacer>
        <nldd-list appearance="box-base" accessible-label="Markeringen">
          <nldd-list-item v-for="m in v.analyse.markeringen" :key="`${m.regelwerk}-${m.artikel}`">
            <nldd-text-cell
              :overline="`${m.regelwerk}, artikel ${m.artikel}`"
              :text="m.omschrijving"
              :supporting-text="m.behandeling"
            ></nldd-text-cell>
            <nldd-spacer-cell size="12"></nldd-spacer-cell>
            <nldd-cell>
              <nldd-badge
                :color="m.aanvaard ? 'success' : 'warning'"
                :text="m.aanvaard ? 'Aanvaard' : 'Niet aanvaard'"
              ></nldd-badge>
            </nldd-cell>
          </nldd-list-item>
        </nldd-list>
      </template>
    </nldd-simple-section>

    <nldd-simple-section>
      <nldd-title
        slot="header"
        text="Regelwerken die je vaststelt"
        :supporting-text="`${plural(v.files.length, 'regelwerk', 'regelwerken')}. Je stelt de regelwerken vast: de uitleg die ${v.bevoegd_gezag.naam} bij de uitvoering hanteert. De regelingen zelf blijven besluiten van wie ze vaststelde.`"
        heading-level="2"
      ></nldd-title>
      <RegelwerkList :files="v.files" />
    </nldd-simple-section>

    <template v-if="v.status !== 'gepubliceerd' || progress.length">
      <nldd-simple-section v-if="!progress.length">
        <nldd-title slot="header" text="Besluit" heading-level="2"></nldd-title>
        <nldd-form>
          <nldd-form-field label="Datum van het besluit">
            <nldd-date-field :value="decisionDate" @change="onDate"></nldd-date-field>
          </nldd-form-field>
          <nldd-form-field label="Kenmerk van het besluit">
            <nldd-text-field
              :value="reference"
              width="240px"
              required
              :invalid="referenceInvalid || undefined"
              @input="onReference"
            ></nldd-text-field>
            <nldd-validation-list>
              <nldd-validation-item id="kenmerk-verplicht" required>Het besluit heeft een kenmerk</nldd-validation-item>
            </nldd-validation-list>
          </nldd-form-field>
        </nldd-form>
        <nldd-spacer size="16"></nldd-spacer>
        <nldd-identity
          :text="v.ondertekenaar.functie"
          :supporting-text="`Ondertekent namens ${v.bevoegd_gezag.naam}`"
        ></nldd-identity>
      </nldd-simple-section>

      <nldd-simple-section v-if="!progress.length">
        <nldd-title
          slot="header"
          text="Wat je ondertekent"
          supporting-text="Dit is de verklaring zelf, precies zoals ze ondertekend wordt: de regelwerken met hun vingerafdruk als onderwerp, en je besluit als inhoud."
          heading-level="2"
        ></nldd-title>
        <nldd-code-viewer v-if="preview" language="json" max-height="480px" wrap>{{ json(preview) }}</nldd-code-viewer>
      </nldd-simple-section>

      <nldd-simple-section v-if="!progress.length">
        <nldd-box background="accent-tinted">
          <nldd-container padding="16">
            <nldd-title text="Vaststellen en publiceren" heading-level="2" size="display-5"></nldd-title>
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-rich-text>
              <p>
                Je ondertekent de verklaring hierboven met de sleutel van {{ v.bevoegd_gezag.naam }}. De
                ondertekening komt in het openbare transparantielog en is daarna niet meer weg te halen. Een
                fout herstel je met een nieuw besluit dat dit besluit intrekt.
              </p>
            </nldd-rich-text>
            <template v-if="showBlockers && blockers.length">
              <nldd-spacer size="8"></nldd-spacer>
              <nldd-banner
                variant="critical"
                text="Dit kun je nog niet vaststellen"
                supporting-text="De analyse is niet af. Wat er nog moet gebeuren:"
              >
                <nldd-rich-text>
                  <ul>
                    <li v-for="b in blockers" :key="b">{{ b }}</li>
                  </ul>
                </nldd-rich-text>
              </nldd-banner>
            </template>
            <nldd-spacer size="8"></nldd-spacer>
            <nldd-button appearance="primary" text="Stel vast en onderteken" data-highlight="onderteken" @click="requestEstablish"></nldd-button>
          </nldd-container>
        </nldd-box>
      </nldd-simple-section>

      <nldd-simple-section v-if="progress.length">
        <nldd-title
          slot="header"
          text="Ondertekening"
          supporting-text="Elke laag beantwoordt één vraag die een ander later stelt."
          heading-level="2"
        ></nldd-title>
        <nldd-list accessible-label="Ondertekening">
          <nldd-list-item v-for="(l, i) in layers" :key="l.step">
            <nldd-step-cell :status="stepStatus(i)" :position="position(i)" size="md" :text="String(i + 1)"></nldd-step-cell>
            <nldd-spacer-cell size="12"></nldd-spacer-cell>
            <nldd-text-cell
              :overline="l.title"
              :text="l.question"
              :supporting-text="i < progress.length ? summary(progress[i]) : ''"
              :color="i < progress.length ? 'content' : 'secondary'"
            ></nldd-text-cell>
          </nldd-list-item>
        </nldd-list>
        <template v-if="done">
          <nldd-spacer size="16"></nldd-spacer>
          <nldd-inline-dialog
            variant="success"
            text="Vastgesteld en gepubliceerd"
            :supporting-text="`${v.titel} staat nu in de winkel. Iedereen kan nagaan dat het is vastgesteld door ${v.bevoegd_gezag.naam}.`"
          >
            <nldd-button slot="actions" appearance="primary" text="Bekijk in de winkel" :href="`#/winkel/${v.slug}`"></nldd-button>
          </nldd-inline-dialog>
        </template>
      </nldd-simple-section>
    </template>

    <nldd-simple-section v-else>
      <nldd-inline-dialog
        variant="success"
        text="Al vastgesteld"
        :supporting-text="`Vastgesteld op ${date(v.vaststelling.datum)}, kenmerk ${v.vaststelling.kenmerk}.`"
      >
        <nldd-button slot="actions" appearance="primary" text="Bekijk in de winkel" :href="`#/winkel/${v.slug}`"></nldd-button>
      </nldd-inline-dialog>
    </nldd-simple-section>

    <nldd-modal-dialog
      :open="confirmOpen || undefined"
      :text="`Stel '${v.titel}' vast?`"
      :supporting-text="`Je ondertekent ${plural(v.files.length, 'regelwerk', 'regelwerken')} namens ${v.bevoegd_gezag.naam}. De ondertekening komt in het openbare log en kan niet ongedaan worden gemaakt.`"
      @close="confirmOpen = false"
    >
      <nldd-button slot="actions" appearance="primary" text="Nog niet vaststellen" @click="confirmOpen = false"></nldd-button>
      <nldd-button slot="actions" appearance="secondary" text="Stel vast en onderteken" @click="confirm"></nldd-button>
    </nldd-modal-dialog>
  </nldd-page>
</template>
