<script setup lang="ts">
// The frame of a form, as the form pattern of the NLDD design system builds
// it (design.digitaledienst.overheid.nl/patronen/form/): the fields in an
// nldd-form, the one action under them in nldd-form-actions, in a button
// group also when it is one button. Shared by RegelHet and the
// chronolexografie poc, so every form of theirs behaves alike.
//
// The browser judges the fields first: a required field left empty stops the
// form, and nldd-form marks it and moves focus to it. Only once it accepts
// them does `onSubmit` run. What the app refuses itself, it names on the
// control in `unmet`, with an nldd-validation-item of that id under it; once
// `onSubmit` is done (a promise it returns is awaited, so a refusal of the
// server counts too) the shell marks those controls invalid and moves focus
// to the first (formErrors.ts). The shell only sets that mark; a control
// binds `invalid` to the same error as well, so the mark goes once the error
// does (VeldInvoer.vue does both).
//
// The button is never disabled. A form that waits for the server shows it
// loading, which blocks a second click; a form that cannot go yet says why at
// the field, after the click.
//
// The fields go in the default slot. A message about the submission as a
// whole, such as a refusal of the server, goes at the end of it, above the
// button.
import { nextTick, ref } from 'vue';
import { focusFirstError } from '../formErrors';

const props = withDefaults(
  defineProps<{
    /** What the button does ("Dien aanvraag in"). Without it the form has no button. */
    submitText?: string;
    /** The button's appearance: a destructive action, or a form that is not the main one of its screen. */
    submitAppearance?: 'primary' | 'secondary' | 'destructive';
    /** An icon before the text of the button. */
    submitIcon?: string;
    /** Whether the submission waits for the server: the button shows it, and a second click does nothing. */
    busy?: boolean;
    /** Where the labels stand, for every field and the actions at once. */
    labelAlignment?: 'top' | 'left' | 'right';
    /** Runs once the browser accepted the fields; declared as a prop so the shell can await what it returns. */
    onSubmit?: () => unknown;
  }>(),
  { submitText: '', submitAppearance: 'primary', submitIcon: '', busy: false, labelAlignment: undefined, onSubmit: undefined },
);

const form = ref<HTMLFormElement | null>(null);

async function submit() {
  if (props.busy) return;
  await props.onSubmit?.();
  await nextTick();
  focusFirstError(form.value);
}
</script>

<template>
  <nldd-form :label-alignment="labelAlignment">
    <form ref="form" @submit.prevent="submit">
      <slot></slot>
      <nldd-form-actions v-if="submitText">
        <nldd-button-group>
          <nldd-button
            type="submit"
            :appearance="submitAppearance"
            :start-icon="submitIcon || undefined"
            :text="submitText"
            :loading="busy || undefined"
          ></nldd-button>
        </nldd-button-group>
      </nldd-form-actions>
    </form>
  </nldd-form>
</template>
