<script setup>
import { computed } from 'vue';
import { machine, mens, KORT } from '../lib/wet.js';

// Het uitvoerbare deel van een artikel in de vier keuzes van de werkwijze:
// binding (invoer uit een ander artikel), open term, markering en model
// (parameters, uitvoer, berekening).
const props = defineProps({ artikel: { type: Object, required: true } });
const m = computed(() => machine(props.artikel));

function bron(i) {
  const s = i.source ?? {};
  const wet = s.regulation ? KORT[s.regulation] ?? s.regulation : 'dit regelwerk';
  return `${wet} → ${mens(s.output)}`;
}
function wieBeslist(t) {
  if (t.decided_per_case_by) return { soort: 'per geval', wie: t.decided_per_case_by };
  if (t.delegated_to) return { soort: t.delegation_type ? `gedelegeerd (${t.delegation_type})` : 'gedelegeerd', wie: t.delegated_to };
  return { soort: 'open', wie: '' };
}
</script>

<template>
  <div v-if="m" class="machine">
    <p v-if="m.bevoegd" class="muted">Bevoegd gezag: {{ typeof m.bevoegd === 'string' ? m.bevoegd : m.bevoegd.name ?? JSON.stringify(m.bevoegd) }}</p>

    <section v-if="m.invoer.length">
      <h4><span class="chip accent">binding</span> Invoer uit een ander artikel</h4>
      <ul>
        <li v-for="i in m.invoer" :key="i.name"><span class="mono">{{ i.name }}</span> ← {{ bron(i) }}<span v-if="i.description" class="muted"> · {{ i.description }}</span></li>
      </ul>
    </section>

    <section v-if="m.openTermen.length">
      <h4><span class="chip let">open term</span> Wat de wet aan een ander overlaat</h4>
      <ul>
        <li v-for="t in m.openTermen" :key="t.id">
          <span class="mono">{{ t.id }}</span>
          <span class="chip">{{ wieBeslist(t).soort }}</span>
          <div class="muted">{{ wieBeslist(t).wie }}<template v-if="t.description"> · {{ t.description }}</template></div>
        </li>
      </ul>
    </section>

    <section v-if="m.markeringen.length">
      <h4><span class="chip nee">markering</span> Wat (nog) niet in het format past</h4>
      <ul>
        <li v-for="(k, i) in m.markeringen" :key="i">
          <strong>{{ k.about }}</strong>
          <span class="chip" :class="k.accepted ? 'ok' : 'let'">{{ k.accepted ? 'geaccepteerd' : 'niet geaccepteerd' }}</span>
          <div class="muted">{{ k.reason }}</div>
          <div v-if="k.resolved_by" class="muted"><em>Wat het zou oplossen:</em> {{ k.resolved_by }}</div>
        </li>
      </ul>
    </section>

    <section v-if="m.parameters.length">
      <h4><span class="chip">model</span> Gegevens uit de opgave</h4>
      <ul>
        <li v-for="p in m.parameters" :key="p.name"><span class="mono">{{ p.name }}</span> <span class="muted">({{ p.type }})</span><div class="muted">{{ p.description }}</div></li>
      </ul>
    </section>

    <section v-if="m.uitvoer.length">
      <h4><span class="chip ok">uitvoer</span> Wat het artikel oplevert</h4>
      <ul>
        <li v-for="o in m.uitvoer" :key="o.name"><span class="mono">{{ o.name }}</span> <span class="muted">({{ o.type }})</span><div class="muted">{{ o.description }}</div></li>
      </ul>
    </section>
  </div>
  <p v-else class="muted">Dit artikel is niet uitvoerbaar gemaakt; het staat alleen als tekst in het corpus.</p>
</template>

<style scoped>
.machine h4 { margin: 16px 0 6px; font-size: 0.95em; }
.machine ul { margin: 0; padding-left: 18px; }
.machine li { margin-bottom: 6px; }
</style>
