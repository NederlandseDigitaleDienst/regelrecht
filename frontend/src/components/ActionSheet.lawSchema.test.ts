// The action sheet hands the open law's `$schema` to the operation settings,
// which decide from it whether PERCENTAGE_OF may be offered.
import { describe, it, expect, beforeAll, afterEach } from 'vitest';
import { mount, flushPromises, enableAutoUnmount } from '@vue/test-utils';

import ActionSheet from './ActionSheet.vue';
import OperationSettings from './OperationSettings.vue';
import { testingPinia } from '../test-utils/testingPinia';

const plugins = () => [testingPinia({ initialState: { featureFlags: { flags: { 'panel.regelrijm': false } } } })];

const ACTION = { output: 'hoogte', operation: 'MULTIPLY', values: ['$a', 2] };
const ARTICLE = { number: '2', machine_readable: { execution: { actions: [ACTION] } } };
const V090 = 'https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v0.9.0/schema/v0.9.0/schema.json';

beforeAll(() => {
  // happy-dom does not know nldd-sheet's show() and hide().
  const proto = HTMLElement.prototype as HTMLElement & { show?: () => void; hide?: () => void };
  proto.show ??= () => {};
  proto.hide ??= () => {};
});

enableAutoUnmount(afterEach);

async function lawSchemaPassed(law: Record<string, unknown> | null) {
  const wrapper = mount(ActionSheet, { props: { action: ACTION, article: ARTICLE, law, editable: true }, global: { plugins: plugins() } });
  await flushPromises();
  return wrapper.findComponent(OperationSettings).props('lawSchema');
}

describe('ActionSheet law schema', () => {
  it('passes the law $schema to the operation settings', async () => {
    expect(await lawSchemaPassed({ $id: 'x', $schema: V090 })).toBe(V090);
  });

  it('passes null without a law or a string $schema', async () => {
    expect(await lawSchemaPassed(null)).toBeNull();
    expect(await lawSchemaPassed({ $id: 'x', $schema: 7 })).toBeNull();
  });
});
