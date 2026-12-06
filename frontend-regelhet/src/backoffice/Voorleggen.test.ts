// Putting a submission before the decider and sending it back: two notes
// beside it, never a decision and never a record of the chronicle.
import { flushPromises, mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Notitie } from '../gedeeld/types';
import Voorleggen from './Voorleggen.vue';

const bewaard: Notitie[] = [];
const notitieSchrijven = vi.fn(
  async (over: string, tekst: string, soort?: string): Promise<Notitie> => ({
    nummer: bewaard.length + 10,
    over,
    soort: soort ?? 'notitie',
    tekst: tekst.trim(),
    auteur: 'B. Beslisser',
    eigen: true,
    geschreven: '2026-10-15T10:00:00Z',
    dag: '2026-10-15',
  }),
);
vi.mock('./api', () => ({
  backofficeApi: {
    notities: async () => bewaard,
    notitieSchrijven: (over: string, tekst: string, soort?: string) => notitieSchrijven(over, tekst, soort),
  },
}));

const voorgelegd: Notitie = {
  nummer: 1,
  over: 'a',
  soort: 'voorgelegd',
  tekst: 'Toekennen; gegevens kloppen.',
  auteur: 'A. Behandelaar',
  eigen: false,
  geschreven: '2026-10-14T09:00:00Z',
  dag: '2026-10-14',
};
const knop = (w: ReturnType<typeof mount>, tekst: string) => w.find(`nldd-button[text="${tekst}"]`);
const typ = async (w: ReturnType<typeof mount>, tekst: string) => {
  w.find('nldd-multi-line-text-field').element.dispatchEvent(new CustomEvent('input', { detail: { value: tekst } }));
  await flushPromises();
};

describe('Voorleggen', () => {
  beforeEach(() => {
    bewaard.splice(0);
    notitieSchrijven.mockClear();
  });

  it('lets an employee put a submission before the decider, with advice', async () => {
    const w = mount(Voorleggen, { props: { over: 'a', beslist: false } });
    await flushPromises();
    await typ(w, 'Toekennen.');
    await knop(w, 'Voorleggen aan beslisser').trigger('click');
    await flushPromises();
    expect(notitieSchrijven).toHaveBeenCalledWith('a', 'Toekennen.', 'voorgelegd');
    expect(w.emitted('gewijzigd')).toHaveLength(1);
    const banner = w.find('nldd-banner');
    expect(banner.attributes('text')).toBe('Voorgelegd aan de beslisser');
    expect(banner.attributes('supporting-text')).toBe('Door u op 15 oktober 2026. Advies: Toekennen.');
    // Only a decider sends back.
    expect(knop(w, 'Terug naar behandelaar').exists()).toBe(false);
  });

  it('lets a decider send it back, only with a reason, and then it is to put before the decider again', async () => {
    bewaard.push(voorgelegd);
    const w = mount(Voorleggen, { props: { over: 'a', beslist: true } });
    await flushPromises();
    expect(w.find('nldd-banner').attributes('supporting-text')).toBe('Door A. Behandelaar op 14 oktober 2026. Advies: Toekennen; gegevens kloppen.');
    await knop(w, 'Terug naar behandelaar').trigger('click');
    expect(knop(w, 'Terugsturen').attributes('disabled')).toBeDefined();
    await typ(w, 'De motivering ontbreekt.');
    expect(knop(w, 'Terugsturen').attributes('disabled')).toBeUndefined();
    await knop(w, 'Terugsturen').trigger('click');
    await flushPromises();
    expect(notitieSchrijven).toHaveBeenCalledWith('a', 'De motivering ontbreekt.', 'teruggestuurd');
    const banner = w.find('nldd-banner');
    expect(banner.attributes('text')).toBe('Teruggestuurd door de beslisser');
    expect(banner.attributes('supporting-text')).toBe('Door u op 15 oktober 2026: De motivering ontbreekt.');
    expect(knop(w, 'Voorleggen aan beslisser').exists()).toBe(true);
  });

  it('tells a decider that the submission is in the sample, and that they put it forward themself', async () => {
    bewaard.push({ ...voorgelegd, eigen: true });
    const w = mount(Voorleggen, { props: { over: 'a', beslist: true, steekproef: 100 } });
    await flushPromises();
    expect(w.text()).toContain('Deze aanvraag valt in de steekproef.');
    expect(w.text()).toContain('U legde deze aanvraag zelf voor.');
    const zonder = mount(Voorleggen, { props: { over: 'a', beslist: true } });
    await flushPromises();
    expect(zonder.text()).not.toContain('steekproef');
  });
});
