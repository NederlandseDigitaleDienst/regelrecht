// The notes beside a submission: only those about it, with who wrote each and
// when, and a new one kept without touching the chronicle.
import { flushPromises, mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Notitie } from '../gedeeld/types';
import Notities from './Notities.vue';

const bewaard: Notitie[] = [];
const notitieSchrijven = vi.fn(async (over: string, tekst: string): Promise<Notitie> => ({
  nummer: 9,
  over,
  soort: 'notitie',
  tekst: tekst.trim(),
  auteur: 'B. Medewerker',
  eigen: true,
  geschreven: '2026-10-14T09:30:00Z',
  dag: '2026-10-14',
}));
vi.mock('./api', () => ({
  backofficeApi: {
    notities: async () => bewaard,
    notitieSchrijven: (over: string, tekst: string) => notitieSchrijven(over, tekst),
  },
}));

const notitie = (n: Partial<Notitie>): Notitie => ({
  nummer: 1,
  over: 'a',
  soort: 'notitie',
  tekst: 'Gebeld',
  auteur: 'A. Medewerker',
  eigen: false,
  geschreven: '2026-10-13T08:00:00Z',
  dag: '2026-10-13',
  ...n,
});

describe('Notities', () => {
  beforeEach(() => {
    bewaard.splice(0);
    notitieSchrijven.mockClear();
  });

  it('shows the notes about this submission only, with who wrote each and on which day', async () => {
    bewaard.push(notitie({}), notitie({ nummer: 2, over: 'b', tekst: 'Elders' }), notitie({ nummer: 3, soort: 'anders', tekst: 'Geen notitie' }));
    const w = mount(Notities, { props: { over: 'a' } });
    await flushPromises();
    const rijen = w.findAll('nldd-list[accessible-label="Notities"] nldd-text-cell');
    expect(rijen.map((r) => r.attributes('text'))).toEqual(['Gebeld']);
    expect(rijen[0]?.attributes('supporting-text')).toMatch(/^A\. Medewerker · 13 oktober 2026, \d\d:\d\d$/);
  });

  it('says there is none yet, and keeps a new one beside the submission', async () => {
    const w = mount(Notities, { props: { over: 'a' } });
    await flushPromises();
    expect(w.text()).toContain('Nog geen notities bij deze aanvraag.');
    const knop = w.find('nldd-button[text="Notitie bewaren"]');
    expect(knop.attributes('disabled')).toBeDefined();
    w.find('nldd-multi-line-text-field').element.dispatchEvent(new CustomEvent('input', { detail: { value: ' Adres nagevraagd ' } }));
    await flushPromises();
    expect(w.find('nldd-button[text="Notitie bewaren"]').attributes('disabled')).toBeUndefined();
    await w.find('nldd-button[text="Notitie bewaren"]').trigger('click');
    await flushPromises();
    expect(notitieSchrijven).toHaveBeenCalledWith('a', ' Adres nagevraagd ');
    const rij = w.find('nldd-list[accessible-label="Notities"] nldd-text-cell');
    expect(rij.attributes('text')).toBe('Adres nagevraagd');
    // Written by the account that reads it.
    expect(rij.attributes('supporting-text')).toMatch(/^U · 14 oktober 2026/);
    expect(w.find('nldd-multi-line-text-field').attributes('value')).toBe('');
  });

  it('says so when a note is not kept, and keeps what was typed', async () => {
    notitieSchrijven.mockRejectedValueOnce(new Error('a note holds 1 to 4000 characters'));
    const w = mount(Notities, { props: { over: 'a' } });
    await flushPromises();
    w.find('nldd-multi-line-text-field').element.dispatchEvent(new CustomEvent('input', { detail: { value: 'x' } }));
    await flushPromises();
    await w.find('nldd-button[text="Notitie bewaren"]').trigger('click');
    await flushPromises();
    expect(w.find('nldd-inline-dialog').attributes('text')).toBe('De notitie is niet bewaard');
    expect(w.find('nldd-multi-line-text-field').attributes('value')).toBe('x');
  });
});
