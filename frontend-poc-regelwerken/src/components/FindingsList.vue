<script setup>
// The findings of a round in one list, whatever layer found them: a fout, a gat (a blind
// spot) or a question of law. The icon and colour follow the weight; the overline says the
// weight, the kind and where.
import { BLIND_SPOT, WEIGHT } from '../testbaan/words.js';

defineProps({
  findings: { type: Array, required: true },
  label: { type: String, default: 'Bevindingen' },
});

const LAYER = { dynamisch: 'dynamisch', structureel: 'structureel', relationeel: 'relationeel' };

function overline(f) {
  const kind = BLIND_SPOT[f.kind]?.text ?? (f.kind === 'rood' ? 'Rood scenario' : f.kind);
  const where = f.law ? ` · ${f.law}${f.article ? `, artikel ${f.article}` : ''}` : '';
  return `${WEIGHT[f.weight].text} · ${LAYER[f.layer]} · ${kind}${where}`;
}

function supporting(f) {
  return BLIND_SPOT[f.kind]?.explanation ?? '';
}
</script>

<template>
  <nldd-list appearance="box-base" :accessible-label="label">
    <nldd-list-item v-for="(f, i) in findings" :key="i">
      <nldd-icon-cell :icon="WEIGHT[f.weight].icon" :color="WEIGHT[f.weight].color" vertical-alignment="top"></nldd-icon-cell>
      <nldd-spacer-cell size="12"></nldd-spacer-cell>
      <nldd-text-cell :overline="overline(f)" :text="f.text" :supporting-text="supporting(f)"></nldd-text-cell>
    </nldd-list-item>
  </nldd-list>
</template>
