import { describe, it, expect } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';
import EndedLawDialog from './EndedLawDialog.vue';
import type { LawValidity } from '../composables/lawValidity';

const ENDED: LawValidity = { status: 'ended', last_day: '2017-12-31' };

function mountDialog() {
  const wrapper = mount(EndedLawDialog);
  const { confirm } = wrapper.vm as unknown as {
    confirm(name: string, validity: LawValidity): Promise<boolean>;
  };
  const body = () => wrapper.get('nldd-modal-dialog').attributes('supporting-text');
  const answer = (text: string) => wrapper.get(`nldd-button[text="${text}"]`).trigger('click');
  return { wrapper, confirm, body, answer };
}

describe('EndedLawDialog', () => {
  it('asks two questions one after the other, each with its own answer', async () => {
    const { confirm, body, answer } = mountDialog();
    const answers = Promise.all([confirm('Wet A', ENDED), confirm('Wet B', ENDED)]);
    await flushPromises();
    expect(body()).toContain('Wet A gold');

    await answer('Annuleer');
    await flushPromises();
    expect(body()).toContain('Wet B gold');
    await answer('Toch toevoegen');

    expect(await answers).toEqual([false, true]);
  });

  it('answers no when it goes away with questions open', async () => {
    const { wrapper, confirm } = mountDialog();
    const answers = Promise.all([confirm('Wet A', ENDED), confirm('Wet B', ENDED)]);
    await flushPromises();
    wrapper.unmount();
    expect(await answers).toEqual([false, false]);
  });
});
