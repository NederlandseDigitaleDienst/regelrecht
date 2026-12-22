<script setup>
import { computed, ref } from 'vue';
import { useRoute, useRouter } from 'vue-router';
import { useWetten } from '../engine/useWetten.js';
import { artikel, KORT } from '../lib/wet.js';
import { REGELING } from '../data/regeling.js';
import ArtikelTekst from '../components/ArtikelTekst.vue';
import MachineBlok from '../components/MachineBlok.vue';
import YamlBlok from '../components/YamlBlok.vue';

// Tabblad Regelwerken: de geladen regelwerken, per artikel de geldende tekst
// naast de YAML die hem uitvoerbaar maakt. Verwijzingen naar een ander artikel
// (binding, implements, hooks) zijn gekleurd en klikbaar. De samenvatting zet
// hetzelfde in gewone taal.
const route = useRoute();
const router = useRouter();
const { wetten } = useWetten();

const wetId = computed(() => route.params.wet || REGELING.wet);
const wet = computed(() => wetten.value.find((w) => w.id === wetId.value));
// Standaard alleen de artikelen die uitvoerbaar zijn gemaakt; de rest is
// alleen tekst. Heeft een regelwerk geen uitvoerbare artikelen, dan alles.
const alleenKeten = ref(true);
const artikelen = computed(() => {
  const alle = wet.value?.doc.articles ?? [];
  const uitvoerbaar = alle.filter((a) => a.machine_readable);
  return alleenKeten.value && uitvoerbaar.length ? uitvoerbaar : alle;
});
// Waar je per regelwerk begint: zie REGELING.begin, anders het eerste artikel in de lijst.
const nr = computed(() => route.params.artikel || REGELING.begin?.[wetId.value] || artikelen.value[0]?.number);
const weergave = ref('yaml');
const art = computed(() => artikel(wet.value, nr.value));
const telling = (w) => ({ totaal: w.doc.articles.length, uitvoerbaar: w.doc.articles.filter((a) => a.machine_readable).length });

const kies = (w, a) => router.push(`/regelwerken/${w}${a ? `/${encodeURIComponent(a)}` : ''}`);
</script>

<template>
  <nldd-page>
    <nldd-simple-section width="1400px">
      <nldd-title size="2" slot="header">
        <span slot="overline">De regelwerken</span>
        <h1>Regelwerken</h1>
        <span slot="supporting-text">De geldende tekst zoals de harvester hem van wetten.overheid.nl haalde, met daarnaast de YAML die hem uitvoerbaar maakt. Gekleurde regels wijzen naar een ander artikel: klik de knop om erheen te gaan.</span>
      </nldd-title>

      <div class="drie">
        <nav>
          <nldd-list appearance="box-base" accessible-label="Regelwerken">
            <nldd-list-item v-for="w in wetten" :key="w.id" size="sm" button :current="w.id === wetId || undefined" @click="kies(w.id)">
              <nldd-text-cell size="sm" :text="w.kort" :supporting-text="`${telling(w).uitvoerbaar} van ${telling(w).totaal} artikelen uitvoerbaar · geldt vanaf ${w.valid_from}`"></nldd-text-cell>
            </nldd-list-item>
          </nldd-list>
        </nav>

        <nav class="artikelen">
          <nldd-switch-field label="Alleen uitvoerbare artikelen" :checked="alleenKeten || undefined" @change="alleenKeten = !alleenKeten"></nldd-switch-field>
          <nldd-list appearance="box-base" accessible-label="Artikelen">
            <nldd-list-item v-for="a in artikelen" :key="a.number" size="sm" button :current="String(a.number) === String(nr) || undefined" @click="kies(wetId, a.number)">
              <nldd-text-cell size="sm" :text="`Artikel ${a.number}`" :supporting-text="a.machine_readable ? 'uitvoerbaar' : 'tekst'"></nldd-text-cell>
            </nldd-list-item>
          </nldd-list>
        </nav>

        <article v-if="art">
          <nldd-title size="4">
            <h2>{{ KORT[wetId] }} artikel {{ art.number }}</h2>
            <span slot="supporting-text"><a :href="art.url" target="_blank" rel="noopener">{{ art.url }}</a></span>
          </nldd-title>
          <div class="twee">
            <nldd-box background="base">
              <div class="vak">
                <h3>Wettekst</h3>
                <ArtikelTekst :tekst="art.text" />
              </div>
            </nldd-box>
            <nldd-box background="base">
              <div class="vak">
                <div class="kopbalk">
                  <h3>Uitvoerbaar gemaakt</h3>
                  <nldd-segmented-control width="fit-content" :value="weergave" accessible-label="Weergave" @change="weergave = $event.detail?.value ?? weergave">
                    <nldd-segmented-control-item value="yaml" text="YAML"></nldd-segmented-control-item>
                    <nldd-segmented-control-item value="samenvatting" text="In gewone taal"></nldd-segmented-control-item>
                  </nldd-segmented-control>
                </div>
                <YamlBlok v-if="weergave === 'yaml'" :wetten="wetten" :wet="wet" :artikel="art" @kies="kies($event.wet, $event.nr)" />
                <MachineBlok v-else-if="art.machine_readable" :artikel="art" />
                <p v-else class="muted">Dit artikel is (nog) niet uitvoerbaar gemaakt.</p>
              </div>
            </nldd-box>
          </div>
        </article>
      </div>
    </nldd-simple-section>
  </nldd-page>
</template>

<style scoped>
.drie { display: grid; grid-template-columns: 240px 180px 1fr; gap: 16px; align-items: start; margin-top: 16px; }
.artikelen { display: flex; flex-direction: column; gap: 8px; max-height: 75vh; overflow: auto; }
.kopbalk { display: flex; align-items: center; justify-content: space-between; gap: 12px; margin-bottom: 8px; }
.kopbalk h3 { margin: 0; }
.twee { display: grid; grid-template-columns: minmax(0, 0.8fr) minmax(0, 1.2fr); gap: 16px; margin-top: 12px; }
.vak { padding: 16px; }
.vak h3 { margin: 0 0 8px; font-size: 1em; }
.klein { font-size: 0.8em; }
@media (max-width: 1100px) { .drie, .twee { grid-template-columns: 1fr; } }
</style>
