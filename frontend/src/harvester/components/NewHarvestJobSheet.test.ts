import { afterEach, describe, expect, it, vi } from 'vitest';
import { flushPromises, mount } from '@vue/test-utils';

const apiFetch = vi.fn();
vi.mock('@regelrecht/frontend-shared', () => ({ apiFetch: (...a: unknown[]) => apiFetch(...a) }));

const { default: NewHarvestJobSheet } = await import('./NewHarvestJobSheet.vue');

function open() {
  apiFetch.mockImplementation(async () => new Response('{}', { status: 201 }));
  return mount(NewHarvestJobSheet, { global: { stubs: { teleport: true } } });
}

async function submit(wrapper: ReturnType<typeof open>) {
  wrapper.find('nldd-text-field').element.value = 'BWBR0000001';
  await wrapper.find('nldd-button[text="Add and add another"]').trigger('click');
  await flushPromises();
  return JSON.parse(apiFetch.mock.lastCall?.[1].body);
}

describe('NewHarvestJobSheet', () => {
  afterEach(() => {
    apiFetch.mockReset();
  });

  it('asks for the law alone by default', async () => {
    expect(await submit(open())).toEqual({ law_id: 'BWBR0000001', include_references: false });
  });

  it('asks for the referenced laws when checked, for that one job', async () => {
    const wrapper = open();
    wrapper.find('nldd-checkbox-field').element.dispatchEvent(new CustomEvent('change', { detail: { checked: true } }));

    expect(await submit(wrapper)).toEqual({ law_id: 'BWBR0000001', include_references: true });
    expect(await submit(wrapper)).toEqual({ law_id: 'BWBR0000001', include_references: false });
  });
});
