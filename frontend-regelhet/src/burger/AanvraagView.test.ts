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

  describe('a prefill the applicant confirms (confirm_prefill)', () => {
    const metRekening = (extra: Record<string, unknown> = {}) => ({
      indieningen: {
        'wet#1': {
          ...vorm,
          velden: [
            ...vorm.velden,
            { naam: 'iban', type: 'string', mag_leeg: true, basis: 'wet#1' },
            { naam: 'tenaamstelling', type: 'string', mag_leeg: true, basis: 'wet#1' },
            { naam: 'rekening_bevestigd', type: 'boolean', mag_leeg: true, basis: 'wet#1' },
          ],
          verborgen: ['rekening_bevestigd'],
          voorgevuld: { iban: { waarde: 'NL00TEST0123456789', bron: 'beleid#8#iban' }, tenaamstelling: { waarde: 'Vereniging X' } },
        },
      },
      teksten: { iban: { label: 'Rekeningnummer' }, tenaamstelling: { label: 'Tenaamstelling' } },
      bevestig_voorinvulling: {
        iban: { label: 'Deze rekening klopt nog: {iban}, t.n.v. {tenaamstelling}', help: 'Klopt zij niet, vul dan de nieuwe in.', with: ['tenaamstelling'], as: 'rekening_bevestigd' },
      },
      ...extra,
    });
    async function open() {
      const router = createRouter({ history: createMemoryHistory(), routes: burgerRoutes });
      await router.push('/burger#nieuwe-aanvraag');
      const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
      await flushPromises();
      return w;
    }
    const vakje = (w: Awaited<ReturnType<typeof open>>) => w.findAll('nldd-checkbox-field').find((c) => c.attributes('label')?.startsWith('Deze rekening'))!;
    const invoer = (w: Awaited<ReturnType<typeof open>>) => w.findAll('nldd-form-field').map((f) => f.attributes('label')).filter(Boolean);

    it('shows the prefilled value in an unchecked checkbox, with the inputs empty and required until it is checked', async () => {
      vormenErbij = metRekening();
      const w = await open();
      expect(vakje(w).attributes('label')).toBe('Deze rekening klopt nog: NL00TEST0123456789, t.n.v. Vereniging X');
      expect(vakje(w).attributes('checked')).toBe('false');
      // Not stil prefilled: nothing of it among what is already known.
      expect(w.html()).not.toContain('Aanpassen');
      expect(invoer(w)).toEqual(expect.arrayContaining(['Rekeningnummer', 'Tenaamstelling']));
      const iban = w.findAll('nldd-form-field').find((f) => f.attributes('label') === 'Rekeningnummer')!;
      expect(iban.find('nldd-text-field').attributes('required')).toBeDefined();
      expect(iban.find('nldd-text-field').attributes('value')).toBe('');
      // Checked: the inputs go, and the submission carries the prefill and the confirmation.
      w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', 'rekening_bevestigd', true);
      await flushPromises();
      expect(invoer(w)).not.toContain('Rekeningnummer');
      await w.find('form').trigger('submit');
      await flushPromises();
      expect((indienen.mock.calls[0] as unknown[])[0]).toMatchObject({
        velden: { iban: 'NL00TEST0123456789', tenaamstelling: 'Vereniging X', rekening_bevestigd: true },
      });
    });

    it('sends what the applicant typed, and the confirmation as no, when it stays unchecked', async () => {
      vormenErbij = metRekening();
      const w = await open();
      w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', 'iban', 'NL00TEST9999999999');
      await flushPromises();
      await w.find('form').trigger('submit');
      await flushPromises();
      const velden = ((indienen.mock.calls[0] as unknown[])[0] as { velden: Record<string, unknown> }).velden;
      expect(velden).toMatchObject({ iban: 'NL00TEST9999999999', rekening_bevestigd: false });
      expect(velden).not.toHaveProperty('tenaamstelling');
    });

    it('keeps a confirmation the law has no field for out of the submission', async () => {
      vormenErbij = metRekening();
      const spec = (vormenErbij.bevestig_voorinvulling as Record<string, Record<string, unknown>>).iban!;
      delete spec.as;
      const w = await open();
      w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', 'iban.bevestigd', true);
      await flushPromises();
      await w.find('form').trigger('submit');
      await flushPromises();
      const velden = ((indienen.mock.calls[0] as unknown[])[0] as { velden: Record<string, unknown> }).velden;
      expect(velden).toEqual({ iban: 'NL00TEST0123456789', tenaamstelling: 'Vereniging X' });
    });

    it('shows a prefill as known, to change in a sheet, without the key, as before', async () => {
      vormenErbij = metRekening({ bevestig_voorinvulling: undefined });
      const w = await open();
      expect(w.findAll('nldd-checkbox-field').some((c) => c.attributes('label')?.startsWith('Deze rekening'))).toBe(false);
      expect(w.html()).toContain('Aanpassen');
    });
  });
});
