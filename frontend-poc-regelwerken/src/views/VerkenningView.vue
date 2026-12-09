<script setup>
// Where validation and attestation go next: the three layers of coverage, as a note to
// discuss (src/verkenning/drie-lagen.md). Rendered from markdown into nldd-rich-text, one
// section per heading, so the presentation can point at each.
import { note } from '../verkenning/sections.js';
</script>

<template>
  <nldd-page landmarks="page" sticky-header>
    <nldd-top-title-bar slot="header" text="Verkenning" collapse-anchor="verkenning-titel"></nldd-top-title-bar>
    <nldd-simple-section>
      <nldd-title
        id="verkenning-titel"
        slot="header"
        text="Drie lagen van dekking"
        :supporting-text="note.lead"
        heading-level="1"
      ></nldd-title>
    </nldd-simple-section>
    <nldd-simple-section v-for="s in note.sections" :key="s.anchor" :data-highlight="s.anchor">
      <nldd-title slot="header" :text="s.heading" heading-level="2"></nldd-title>
      <nldd-rich-text v-html="s.html"></nldd-rich-text>
    </nldd-simple-section>
  </nldd-page>
</template>
