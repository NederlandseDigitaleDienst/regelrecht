<script setup>
// A sheet for reading (NLDD pattern "lezen in een sheet"). It lives in the document root
// and stays mounted; `open` drives it, and `close` (Esc, a click beside it, the close
// button) sets the caller's state back.
defineProps({
  open: Boolean,
  title: { type: String, required: true },
  supportingText: { type: String, default: '' },
  width: { type: String, default: '640px' },
});
const emit = defineEmits(['close']);
const anchorId = `sheet-title-${Math.random().toString(36).slice(2, 10)}`;
</script>

<template>
  <Teleport to="body">
    <nldd-sheet placement="right" :width="width" :open="open || undefined" @close="emit('close')">
      <nldd-page sticky-header>
        <nldd-top-title-bar
          slot="header"
          :text="title"
          dismiss-text="Sluit"
          :collapse-anchor="anchorId"
        ></nldd-top-title-bar>
        <nldd-simple-section>
          <nldd-title
            :id="anchorId"
            slot="header"
            size="display-3"
            :text="title"
            :supporting-text="supportingText || undefined"
            heading-level="2"
          ></nldd-title>
          <slot />
        </nldd-simple-section>
      </nldd-page>
    </nldd-sheet>
  </Teleport>
</template>
