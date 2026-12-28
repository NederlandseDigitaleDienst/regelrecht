<script setup>
import { computed, nextTick, ref, watch } from 'vue';
import { useWetten } from '../engine/useWetten.js';
import { bwbIndex, ontleedTekst } from '../lib/wet.js';

// De wettekst van één artikel, met de verwijzingen als links: naar het
// artikel in deze app als dat regelwerk geladen is, anders naar
// wetten.overheid.nl. Optioneel worden woorden gemarkeerd; de eerste plek
// schuift dan in beeld.
const props = defineProps({
  tekst: { type: String, default: '' },
  markeer: { type: Array, default: () => [] },
});
const { wetten } = useWetten();
const wortel = ref(null);
const ontleed = computed(() => ontleedTekst(props.tekst, bwbIndex(wetten.value)));

function stukken(tekst) {
  if (!props.markeer.length) return [{ tekst }];
  const re = new RegExp(`(${[...props.markeer].sort((a, b) => b.length - a.length).map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|')})`, 'gi');
  return tekst.split(re).map((t, i) => ({ tekst: t, mark: i % 2 === 1 }));
}
// Even wachten: het paneel waarin de tekst staat schuift nog open.
watch(() => [props.tekst, props.markeer.join('|')], async () => {
  if (!props.markeer.length) return;
  await nextTick();
  setTimeout(() => wortel.value?.querySelector('mark')?.scrollIntoView({ block: 'center', behavior: 'smooth' }), 350);
}, { immediate: true });
</script>

<template>
  <div ref="wortel" class="wettekst">
    <template v-for="(d, i) in ontleed.delen" :key="i">
      <router-link v-if="d.ref && d.wet && d.artikel" :to="`/regelwerken/${d.wet}/${d.artikel}`" :title="d.url">{{ d.tekst }}</router-link>
      <a v-else-if="d.ref" :href="d.url" target="_blank" rel="noopener" :title="d.url">{{ d.tekst }}</a>
      <template v-else>
        <template v-for="(s, j) in stukken(d.tekst)" :key="j"><mark v-if="s.mark">{{ s.tekst }}</mark><template v-else>{{ s.tekst }}</template></template>
      </template>
    </template>
  </div>
</template>

<style scoped>
mark { background: #ffd24d; color: #1a1200; padding: 1px 2px; border-radius: 3px; }
</style>
