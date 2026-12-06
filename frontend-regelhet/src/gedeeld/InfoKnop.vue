<script setup lang="ts">
// The info button at the end of a screen's title: a small button that opens
// a popover with one paragraph about what the screen is. The popover is the
// button's own `popup` slot, so it needs no anchor id.
defineProps<{
  /** What the button and its popover are called, such as "Over Kroniek". */
  label: string;
  /** The paragraph the popover shows. */
  tekst: string;
}>();
</script>

<template>
  <nldd-icon-button slot="end" appearance="neutral-base" size="sm" icon="info" tooltip-timing="never" :text="label">
    <nldd-popover slot="popup" role="region" :accessible-label="label">
      <nldd-container padding="16">
        <nldd-text><p>{{ tekst }}</p></nldd-text>
      </nldd-container>
    </nldd-popover>
  </nldd-icon-button>
</template>
