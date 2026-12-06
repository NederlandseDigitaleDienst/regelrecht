<script setup>
// The regelwerk versions in a vaststelling, each with its regulation_hash: the same value
// the engine writes in an execution receipt (RFC-013), so a decision can be traced back to
// the vaststelling it ran on. A row opens the YAML itself.
import { onMounted, ref, watch } from 'vue';
import { sha256Hex } from '../lib/attestation/index.js';
import { date, shortHash } from '../winkel/format.js';
import ReadSheet from './ReadSheet.vue';

const props = defineProps({
  files: { type: Array, required: true },
});

const hashes = ref({});
const openFile = ref(null);

async function computeHashes() {
  const next = {};
  for (const f of props.files) next[f.path] = `sha256:${await sha256Hex(f.content)}`;
  hashes.value = next;
}

onMounted(computeHashes);
watch(() => props.files, computeHashes);
</script>

<template>
  <nldd-list appearance="box-base" accessible-label="Regelwerken">
    <nldd-list-item v-for="f in files" :key="f.path" button @click="openFile = f">
      <nldd-icon-cell icon="document" color="secondary"></nldd-icon-cell>
      <nldd-spacer-cell size="12"></nldd-spacer-cell>
      <nldd-text-cell
        :overline="`Versie van ${date(f.valid_from)}`"
        :text="f.name"
        :supporting-text="`${f.id} · ${shortHash(hashes[f.path])}`"
      ></nldd-text-cell>
      <nldd-spacer-cell size="12"></nldd-spacer-cell>
      <nldd-icon-cell size="20" color="secondary" icon="chevron-right"></nldd-icon-cell>
    </nldd-list-item>
  </nldd-list>

  <ReadSheet
    :open="!!openFile"
    :title="openFile?.name ?? ''"
    :supporting-text="openFile ? `${openFile.id}, versie van ${date(openFile.valid_from)}` : ''"
    width="800px"
    @close="openFile = null"
  >
    <nldd-list appearance="box-base" accessible-label="Over dit regelwerk">
      <nldd-list-item>
        <nldd-description-cell>
          <nldd-text slot="title" size="sm" color="secondary" text="regulation_hash"></nldd-text>
          <nldd-text slot="description" :text="hashes[openFile?.path] ?? ''"></nldd-text>
        </nldd-description-cell>
      </nldd-list-item>
      <nldd-list-item>
        <nldd-description-cell>
          <nldd-text slot="title" size="sm" color="secondary" text="Regeling vastgesteld door"></nldd-text>
          <nldd-text slot="description" :text="openFile?.establishedBy || 'Niet opgegeven'"></nldd-text>
        </nldd-description-cell>
      </nldd-list-item>
      <nldd-list-item v-if="openFile?.legalBasis?.length">
        <nldd-description-cell>
          <nldd-text slot="title" size="sm" color="secondary" text="Grondslag"></nldd-text>
          <nldd-text
            slot="description"
            :text="openFile.legalBasis.map((b) => `${b.law_id}, artikel ${b.article}`).join('; ')"
          ></nldd-text>
        </nldd-description-cell>
      </nldd-list-item>
      <nldd-list-item v-if="openFile?.implements?.length">
        <nldd-description-cell>
          <nldd-text slot="title" size="sm" color="secondary" text="Vult open termen in van"></nldd-text>
          <nldd-text
            slot="description"
            :text="openFile.implements.map((i) => `${i.law}, artikel ${i.article}: ${i.open_term}`).join('; ')"
          ></nldd-text>
        </nldd-description-cell>
      </nldd-list-item>
    </nldd-list>
    <nldd-spacer size="16"></nldd-spacer>
    <nldd-code-viewer v-if="openFile" language="yaml" line-numbers>{{ openFile.content }}</nldd-code-viewer>
  </ReadSheet>
</template>
