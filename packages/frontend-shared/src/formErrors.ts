// What a form does once the app, not the browser, refused a submission.
//
// The browser judges what it can on submit: a required field left empty stops
// the form, and nldd-form marks that control `invalid` and moves focus to the
// first one. What only the app can judge, such as the check digits of an IBAN
// or a judgement a decision cannot do without, it names on the control in
// `unmet`, with an nldd-validation-item of that id under it. This marks every
// such control invalid and moves focus to the first invalid control, so a
// refusal of the app looks and sounds like one of the browser.
//
// The mark is set again on every refusal, also on a control whose `unmet`
// did not change: nldd-form takes `invalid` off a control as soon as the
// browser finds its value acceptable, which a value the app refuses can be.

/** A control that names a requirement it does not meet: `unmet` holds the id of at least one. */
const namesUnmet = (el: Element) => (el.getAttribute('unmet') ?? '').trim() !== '';

/**
 * Marks each control in `form` that names an unmet requirement as invalid,
 * and moves focus to the first invalid control in document order. Returns
 * that control, or null when the form holds none.
 */
export function focusFirstError(form: ParentNode | null | undefined): HTMLElement | null {
  if (!form) return null;
  for (const el of form.querySelectorAll('[unmet]')) {
    if (namesUnmet(el)) el.setAttribute('invalid', '');
  }
  const first = form.querySelector<HTMLElement>('[invalid]');
  first?.focus();
  return first;
}
