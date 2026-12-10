// The frame of every form (FormShell.vue in frontend-shared) and the errors
// its fields name (VeldInvoer.vue). Tested here: the shared package runs its
// tests without the Vue compiler. The nldd-* elements are not defined in this
// test, so it reads the attributes Vue and the shell set on them.
import FormShell from '@regelrecht/frontend-shared/components/FormShell.vue';
import VeldInvoer from '@regelrecht/frontend-shared/components/chronolex/VeldInvoer.vue';
import { mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import { defineComponent, h, ref } from 'vue';
import { submit, submitButton } from '../testondersteuning/formulier';

describe('FormShell', () => {
  it('puts the fields in an nldd-form and its one action in nldd-form-actions, in a button group', () => {
    const w = mount(FormShell, { props: { submitText: 'Dien aanvraag in' }, slots: { default: '<nldd-text-field></nldd-text-field>' }, attachTo: document.body });
    expect(w.find('nldd-form > form > nldd-text-field').exists()).toBe(true);
    const knop = submitButton(w, 'Dien aanvraag in');
    expect(knop.element.closest('nldd-form-actions > nldd-button-group')).not.toBeNull();
    expect(knop.attributes('appearance')).toBe('primary');
    // Never switched off: busy is shown as loading, which blocks a second click.
    expect(knop.attributes('disabled')).toBeUndefined();
    w.unmount();
  });

  it('has no button without a text, and shows a busy one loading', async () => {
    const w = mount(FormShell, { props: { submitText: '' } });
    expect(w.find('nldd-form-actions').exists()).toBe(false);
    await w.setProps({ submitText: 'Leg vast', busy: true });
    expect(submitButton(w, 'Leg vast').attributes('loading')).toBeDefined();
  });

  it('runs the submit handler once the form is submitted, and not again while busy', async () => {
    const onSubmit = vi.fn();
    const w = mount(FormShell, { props: { submitText: 'Leg vast', onSubmit } });
    await submit(w, 'Leg vast');
    expect(onSubmit).toHaveBeenCalledOnce();
    await w.setProps({ busy: true });
    await submit(w, 'Leg vast');
    expect(onSubmit).toHaveBeenCalledOnce();
  });

  it('marks what the handler refused invalid and moves focus to the first field that is wrong', async () => {
    // A form of two inputs whose handler names an error on the second, as an app does for an IBAN.
    const Formulier = defineComponent(() => {
      const fout = ref('');
      return () =>
        h(FormShell, { submitText: 'Verstuur', onSubmit: () => (fout.value = 'iban-fout') }, () => [
          h('input', { id: 'naam' }),
          h('input', { id: 'iban', unmet: fout.value || undefined }),
        ]);
    });
    const w = mount(Formulier, { attachTo: document.body });
    await submit(w, 'Verstuur');
    expect(w.find('#iban').attributes('invalid')).toBeDefined();
    expect(w.find('#naam').attributes('invalid')).toBeUndefined();
    expect(document.activeElement?.id).toBe('iban');
    w.unmount();
  });

  it('awaits a handler that asks the server, so a refusal of the server gets the focus too', async () => {
    const Formulier = defineComponent(() => {
      const fout = ref('');
      const vraag = async () => {
        await Promise.resolve();
        fout.value = 'bsn-geweigerd';
      };
      return () => h(FormShell, { submitText: 'Inloggen', onSubmit: vraag }, () => [h('input', { id: 'bsn', unmet: fout.value || undefined })]);
    });
    const w = mount(Formulier, { attachTo: document.body });
    await submit(w, 'Inloggen');
    expect(document.activeElement?.id).toBe('bsn');
    w.unmount();
  });
});

describe('VeldInvoer: an error at every kind of field', () => {
  const teken = (type: string, fout = '') => mount(VeldInvoer, { props: { veld: { naam: 'veld', type, mag_leeg: true }, fout } });

  it.each(['string', 'date', 'number', 'boolean'])('names the error of a %s field on its control, with its text under it', (type) => {
    const w = teken(type, 'Dit klopt niet');
    const control = w.find('[unmet]');
    expect(control.exists()).toBe(true);
    expect(control.attributes('invalid')).toBeDefined();
    const item = w.find(`nldd-validation-item[id="${control.attributes('unmet')}"]`);
    expect(item.text()).toBe('Dit klopt niet');
  });

  it('names nothing while there is no error', () => {
    for (const type of ['string', 'date', 'number', 'boolean']) expect(teken(type).find('[unmet]').exists()).toBe(false);
  });

  it('holds a number field to a number, and keeps what was typed while it is none', async () => {
    const w = teken('number');
    const regel = w.find('nldd-validation-item[match]');
    expect(regel.text()).toBe('Een getal, zoals 12 of 3,5');
    const getal = new RegExp(regel.attributes('match')!);
    expect(['12', '3,5', '-4.25', ' 7 ', '30.000', '1.000,50'].every((t) => getal.test(t))).toBe(true);
    expect(['12a', '1.00,50', '1,000.50', 'twaalf'].some((t) => getal.test(t))).toBe(false);
    const veld = w.find('nldd-text-field');
    await veld.trigger('input', { detail: { value: '12a' } });
    // No number goes up, and the field keeps the text, so the rule can hold it against it.
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual([undefined]);
    expect(veld.attributes('value')).toBe('12a');
    await veld.trigger('input', { detail: { value: '3,5' } });
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual([3.5]);
  });

  it('reads a point between groups of three digits as a thousands separator, as a Dutch reader writes it', async () => {
    const w = teken('amount');
    const veld = w.find('nldd-text-field');
    await veld.trigger('input', { detail: { value: '30.000' } });
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual([30000]);
    await veld.trigger('input', { detail: { value: '1.234,56' } });
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual([1234.56]);
    await veld.trigger('input', { detail: { value: '12.50' } });
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual([12.5]);
  });

  it('shows a number from outside with a comma, so that what it shows reads back as the same number', async () => {
    const w = mount(VeldInvoer, { props: { veld: { naam: 'veld', type: 'number', mag_leeg: true }, modelValue: 2.375 } });
    const veld = w.find('nldd-text-field');
    expect(veld.attributes('value')).toBe('2,375');
    await veld.trigger('input', { detail: { value: '2,376' } });
    expect(w.emitted('update:modelValue')?.at(-1)).toEqual([2.376]);
    await w.setProps({ modelValue: 1234.5 });
    expect(w.find('nldd-text-field').attributes('value')).toBe('1234,5');
  });
});
