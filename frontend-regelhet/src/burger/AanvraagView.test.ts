// After submitting, the sheet says the application is in and offers two ways
// on: open it in the dossier, or start another on an empty form.
import { flushPromises, mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import type { Casus, Gram, Indieningsvorm } from '../gedeeld/types';
import { burgerRoutes } from './routes';

const casus: Casus = {
  id: 'voorbeeld',
  cel: 'gemeente',
  cel_naam: 'gemeente Voorbeeld',
  artikel: 'wet#1',
  besluit: 'wet#1',
  uitkomst: 'verleend',
  andere_cellen: [],
  indieningen: [{ artikel: 'wet#1', besluit: 'wet#1', cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', soort: 'AANVRAAG' }],
  vandaag: '2026-10-13',
};
const vorm: Indieningsvorm = {
  soort: 'AANVRAAG',
  basis: 'wet#1',
  besluit: 'wet#1',
  cel: 'gemeente',
  velden: [{ naam: 'reden', type: 'string', mag_leeg: true, basis: 'wet#1' }],
  systeem: {},
  verborgen: [],
};
const nieuw: Gram = { id: 'n', kind: 'AANVRAAG', basis: 'wet#1', recorded_on: '2026-10-13', recording_actor: 'gemeente' };

/** What a test adds to the case and the forms, such as a title and the UI spec's opening sentence. */
let casusErbij: Partial<Casus> = {};
let vormenErbij: Record<string, unknown> = {};
const dossier = vi.fn<() => Gram[]>();
const indienen = vi.fn(async () => nieuw);
vi.mock('./api', () => ({
  burgerApi: {
    casus: async () => ({ ...casus, ...casusErbij }),
    formulier: async () => ({ indieningen: { 'wet#1': vorm }, besluiten: {}, teksten: {}, ...vormenErbij }),
    ik: async () => null,
    dossier: async () => ({ grammen: dossier(), stand: { rollen: { n: 'indiening' }, herroepen: {}, antwoorden: { n: { soort: 'open' } } }, vervolg: [] }),
    tijdlijn: async () => null,
    indienen: (...a: unknown[]) => indienen(...(a as [])),
  },
}));

async function dienIn(pad = '/burger#nieuwe-aanvraag') {
  const router = createRouter({ history: createMemoryHistory(), routes: burgerRoutes });
  await router.push(pad);
  const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
  await flushPromises();
  await w.find('form').trigger('submit');
  await flushPromises();
  return { w, router };
}
const knop = (w: Awaited<ReturnType<typeof dienIn>>['w'], tekst: string) =>
  w.findAll('nldd-inline-dialog nldd-button').find((b) => b.attributes('text') === tekst)!;

describe('AanvraagView', () => {
  beforeEach(() => {
    dossier.mockReset().mockReturnValue([]);
    indienen.mockClear();
    casusErbij = {};
    vormenErbij = {};
  });

  it('says the application is in, and the dossier beside it loads it', async () => {
    const { w } = await dienIn();
    expect(indienen).toHaveBeenCalledTimes(1);
    const dialoog = w.find('nldd-inline-dialog[variant="success"]');
    expect(dialoog.attributes('text')).toBe('Aanvraag ingediend');
    // The day of submission, as recorded, is named here and not on the form before it.
    expect(dialoog.attributes('supporting-text')).toBe(
      'Ingediend bij gemeente Voorbeeld op 13 oktober 2026. Dat is de dagtekening van uw aanvraag. ' +
        'Het besluit verschijnt in uw dossier zodra een medewerker klaar is.',
    );
    expect(w.find('form').exists()).toBe(false);
    // Loaded when the dossier and the sheet opened, and again after submitting.
    expect(dossier.mock.calls.length).toBeGreaterThanOrEqual(3);
  });

  it('opens what was submitted in the dossier, which closes the sheet', async () => {
    const { w, router } = await dienIn();
    await knop(w, 'Bekijk aanvraag').trigger('click');
    await flushPromises();
    expect(router.currentRoute.value.path).toBe('/burger/dossier/n');
    expect(router.currentRoute.value.hash).toBe('');
  });

  it('starts another application on an empty form, under the case\'s own article', async () => {
    const { w, router } = await dienIn('/burger?artikel=wet%231&op=x#nieuwe-aanvraag');
    await knop(w, 'Doe nog een aanvraag').trigger('click');
    await flushPromises();
    expect(router.currentRoute.value.hash).toBe('#nieuwe-aanvraag');
    expect(router.currentRoute.value.query).toEqual({});
    expect(w.find('nldd-inline-dialog[variant="success"]').exists()).toBe(false);
    expect(w.find('form').exists()).toBe(true);
    expect(w.text()).not.toContain('Dagtekening');
  });

  it('groups the values the law asks for per article, each with who fills it', async () => {
    const router = createRouter({ history: createMemoryHistory(), routes: burgerRoutes });
    await router.push('/burger#aanvraag-wetten');
    const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
    await flushPromises();
    const koppen = w.findAll('nldd-title[heading-level="3"]');
    expect(koppen).toHaveLength(1);
    expect(koppen[0]?.attributes('text')).toBe('Wet artikel 1');
    expect(w.findAll('nldd-rich-text li').map((li) => li.text())).toEqual([expect.stringMatching(/: u vult dit zelf in\.$/)]);
  });

  async function opening(): Promise<string> {
    const router = createRouter({ history: createMemoryHistory(), routes: burgerRoutes });
    await router.push('/burger#nieuwe-aanvraag');
    const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
    await flushPromises();
    return w.find('nldd-text p').text();
  }

  it('opens with what the case is and whom it is asked from', async () => {
    casusErbij = { titel: 'Voorbeeldvergunning' };
    expect(await opening()).toMatch(/^U vraagt een voorbeeldvergunning aan bij gemeente Voorbeeld\. Hieronder/);
  });

  it('opens with the sentence of the UI spec, with the values of the form in it', async () => {
    casusErbij = { titel: 'Voorbeeldvergunning' };
    vormenErbij = { aanhef: 'U vraagt een vergunning aan voor {reden}.' };
    // The field has no value yet: the case's own sentence stands until it has.
    expect(await opening()).toMatch(/^U vraagt een voorbeeldvergunning aan/);
    // A prefill gives it a value from the start, as a source would give the year applied for.
    vormenErbij = {
      indieningen: { 'wet#1': { ...vorm, voorgevuld: { reden: { waarde: 2028 } } } },
      aanhef: 'U vraagt een vergunning aan voor {reden}.',
    };
    expect(await opening()).toMatch(/^U vraagt een vergunning aan voor 2028\. Hieronder/);
    vormenErbij = { aanhef: 'U vraagt een vergunning aan bij de gemeente.' };
    expect(await opening()).toMatch(/^U vraagt een vergunning aan bij de gemeente\. Hieronder/);
  });

  it('shows a field on its condition only, and does not send it while it does not show', async () => {
    const metVoorwaarde = (voorgevuld: Indieningsvorm['voorgevuld']) => ({
      indieningen: {
        'wet#1': {
          ...vorm,
          velden: [...vorm.velden, { naam: 'andere_rekening', type: 'boolean', basis: 'wet#1' }, { naam: 'tenaamstelling', type: 'string', mag_leeg: true, basis: 'wet#1' }],
          voorgevuld,
        },
      },
      teksten: { tenaamstelling: { label: 'Naam bij de rekening' } },
      verplicht: ['tenaamstelling'],
      voorwaarden: { tenaamstelling: { field: 'andere_rekening', equals: true } },
    });
    vormenErbij = metVoorwaarde({});
    const { w } = await dienIn();
    // Off the form, it asks nothing and stops nothing: the application goes in without it.
    expect(indienen).toHaveBeenCalledTimes(1);
    expect((indienen.mock.calls[0] as unknown[])[0]).toMatchObject({ velden: { andere_rekening: false } });
    expect(((indienen.mock.calls[0] as unknown[])[0] as { velden: object }).velden).not.toHaveProperty('tenaamstelling');
    w.unmount();
    const formulier = async () => {
      const router = createRouter({ history: createMemoryHistory(), routes: burgerRoutes });
      await router.push('/burger#nieuwe-aanvraag');
      const v = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
      await flushPromises();
      return v.html();
    };
    expect(await formulier()).not.toContain('Naam bij de rekening');
    // With the value its condition names, it stands on the form.
    vormenErbij = metVoorwaarde({ andere_rekening: { waarde: true } });
    expect(await formulier()).toContain('Naam bij de rekening');
  });
});
