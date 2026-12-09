import { flushPromises, mount } from '@vue/test-utils';
import { describe, expect, it, vi } from 'vitest';
import App from './App.vue';
import { HULP, VORMEN } from './fixture.test-data';
import type { Kern, Keuze } from './kern';
import type { Invulhulp } from './invulhulp';

/** A choice of the fixture's case: the invulhulp `hulp` with the fixture's forms. */
const keuze = (hulp: Invulhulp = HULP, casus = 'voorbeeld'): Keuze => ({ casus, vormen: VORMEN, hulp });

/** A kern that answers from the fixture, and remembers what it was asked to execute. */
function nepKern() {
  const invullen = vi.fn((_casus: string, _artikel: string, velden: Record<string, unknown>) => ({
    komt_in_aanmerking: { waarde: velden.kan_lopen === false },
    reden: { waarde: 'omdat' },
  }));
  const kern: Kern = { keuzes: [keuze()], invullen };
  return { kern, invullen };
}

async function open() {
  const { kern, invullen } = nepKern();
  const w = mount(App, { props: { laad: async () => kern } });
  await flushPromises();
  return { w, invullen };
}

const klik = async (w: Awaited<ReturnType<typeof open>>['w'], sel: string) => {
  w.find(sel).element.dispatchEvent(new Event('click'));
  await flushPromises();
};

describe('the invulhulp', () => {
  it('shows the first screen of the UI spec, with its steps', async () => {
    const { w } = await open();
    expect(w.findAll('nldd-step-bar-item').map((i) => i.attributes('text'))).toEqual(['Uw situatie', 'Uw aanvraag']);
    expect(w.find('[data-scherm]').attributes('data-artikel')).toBe('voorbeeldregeling#1');
    expect(w.find('[data-volgende]').attributes('disabled')).toBeDefined();
  });

  it('executes the article and shows its outputs, then binds one into the next screen', async () => {
    const { w, invullen } = await open();
    await w.find('form').trigger('submit');
    expect(invullen).toHaveBeenCalledWith('voorbeeld', 'voorbeeldregeling#1', { kan_lopen: false });
    expect(w.find('[data-uitkomst="komt_in_aanmerking"] [data-waarde]').attributes('text')).toBe('U komt in aanmerking');

    await klik(w, '[data-volgende]');
    expect(w.find('[data-scherm]').attributes('data-artikel')).toBe('voorbeeldwet#2');
    // The bound field is known, from the earlier screen, and may be changed.
    const kaart = w.findAll('nldd-list-item').find((i) => i.html().includes('Ik vraag een kaart aan'));
    expect(kaart?.find('nldd-text-cell[supporting-text^="Vooringevuld uit"]').exists()).toBe(true);
    expect(kaart?.html()).toContain('Ja');
    expect(w.find('[data-klaar]').exists()).toBe(true);
  });

  it('forgets the outputs once an answer changes', async () => {
    const { w } = await open();
    await w.find('form').trigger('submit');
    expect(w.find('[data-uitkomst]').exists()).toBe(true);
    const vinkje = w.findComponent({ name: 'SpecVeld' });
    vinkje.vm.$emit('update:modelValue', true);
    await flushPromises();
    expect(w.find('[data-uitkomst]').exists()).toBe(false);
  });

  it('forgets what a later screen gave once an earlier one is computed anew', async () => {
    // Two article screens, the second bound to the first.
    const tweede = { ...HULP.schermen[1]!, indiening: undefined, artikel: 'voorbeeldwet#3', uitvoer: [{ naam: 'reden', type: 'string' }] };
    const hulp = { ...HULP, schermen: [HULP.schermen[0]!, tweede] };
    const invullen = vi.fn(() => ({ komt_in_aanmerking: { waarde: true }, reden: { waarde: 'omdat' } }));
    const w = mount(App, { props: { laad: async () => ({ keuzes: [keuze(hulp)], invullen }) } });
    await flushPromises();
    await w.find('form').trigger('submit');
    await klik(w, '[data-volgende]');
    await w.find('form').trigger('submit');
    expect(w.find('[data-uitkomst="reden"]').exists()).toBe(true);
    await klik(w, '[data-vorige]');
    await w.find('form').trigger('submit');
    await klik(w, '[data-volgende]');
    expect(w.find('[data-uitkomst="reden"]').exists()).toBe(false);
  });

  it('lets the user choose among more invulhulpen, and executes in the case of the one chosen', async () => {
    const ander = { ...HULP, id: 'ANDER', titel: 'Een andere invulhulp' };
    const invullen = vi.fn(() => ({ komt_in_aanmerking: { waarde: true }, reden: { waarde: 'omdat' } }));
    const w = mount(App, { props: { laad: async () => ({ keuzes: [keuze(), keuze(ander, 'tweede')], invullen }) } });
    await flushPromises();
    expect(w.find('[data-scherm]').exists()).toBe(false);
    expect(w.findAll('[data-keuze]').map((k) => k.attributes('data-keuze'))).toEqual(['voorbeeld/HULP', 'tweede/ANDER']);
    await klik(w, '[data-keuze="tweede/ANDER"] nldd-button');
    expect(w.find('nldd-toolbar-title').attributes('text')).toBe('Een andere invulhulp');
    await w.find('form').trigger('submit');
    expect(invullen).toHaveBeenCalledWith('tweede', 'voorbeeldregeling#1', { kan_lopen: false });
    await klik(w, '[data-volgende]');
    await klik(w, '[data-andere]');
    expect(w.findAll('[data-keuze]')).toHaveLength(2);
  });

  it('says why when it does not load', async () => {
    const w = mount(App, { props: { laad: async () => Promise.reject(new Error('geen wasm')) } });
    await flushPromises();
    expect(w.find('nldd-inline-dialog').attributes('supporting-text')).toBe('geen wasm');
  });
});
