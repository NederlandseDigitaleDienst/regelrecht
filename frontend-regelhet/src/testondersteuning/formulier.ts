// Pressing the button of a form (FormShell.vue) in a test. The nldd-* elements
// are not defined here, so a click on an nldd-button submits nothing; this
// finds the submit button by its text and submits the form it stands in, as
// the browser does once the fields are accepted.
import { flushPromises } from '@vue/test-utils';
import type { DOMWrapper, VueWrapper } from '@vue/test-utils';

type Wrapper = VueWrapper | DOMWrapper<Element>;

/** The submit button with text `text` in `w`; fails the test when there is none. */
export function submitButton(w: Wrapper, text: string): DOMWrapper<Element> {
  const button = w.findAll('nldd-button[type="submit"]').find((b) => b.attributes('text') === text);
  if (!button) throw new Error(`No submit button "${text}" in the form`);
  return button;
}

/** Submits the form of the submit button with text `text`, and waits until what it starts has settled. */
export async function submit(w: Wrapper, text: string): Promise<void> {
  const form = submitButton(w, text).element.closest('form');
  if (!form) throw new Error(`The button "${text}" stands in no form`);
  form.dispatchEvent(new Event('submit', { cancelable: true }));
  await flushPromises();
}
