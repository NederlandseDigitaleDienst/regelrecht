// After submitting, the sheet says the application is in and offers two ways
// on: open it in the dossier, or start another on an empty form.
import { flushPromises, mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { createMemoryHistory, createRouter } from 'vue-router';
import type { Casus, Gram, Indieningsvorm } from '../gedeeld/types';
import type { Formuliervoorbeeld } from './api';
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
/** What answers each submission of the dossier, by id. */
let antwoorden: Record<string, unknown> = {};
const indienen = vi.fn(async () => nieuw);
const systeemwaarden = vi.fn(async (_artikel: string, _velden: Record<string, unknown>): Promise<Formuliervoorbeeld> => ({ systeem: {} }));
vi.mock('./api', () => ({
  burgerApi: {
    casus: async () => ({ ...casus, ...casusErbij }),
    formulier: async () => ({ indieningen: { 'wet#1': vorm }, besluiten: {}, teksten: {}, ...vormenErbij }),
    ik: async () => null,
    dossier: async () => ({ grammen: dossier(), stand: { rollen: { n: 'indiening', e: 'indiening' }, herroepen: {}, antwoorden }, vervolg: [] }),
    tijdlijn: async () => null,
    indienen: (...a: unknown[]) => indienen(...(a as [])),
    systeemwaarden: (artikel: string, velden: Record<string, unknown>) => systeemwaarden(artikel, velden),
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
    systeemwaarden.mockReset().mockResolvedValue({ systeem: {} });
    casusErbij = {};
    vormenErbij = {};
    antwoorden = { n: { soort: 'open' } };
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

    it('starts checked with `checked`, and unchecked shows the inputs holding the prefill, to change', async () => {
      vormenErbij = metRekening();
      const spec = (vormenErbij.bevestig_voorinvulling as Record<string, Record<string, unknown>>).iban!;
      spec.checked = true;
      const w = await open();
      expect(vakje(w).attributes('checked')).toBe('true');
      expect(invoer(w)).not.toContain('Rekeningnummer');
      // Unchecked: the inputs, with what the source gave, and the field still required.
      w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', 'rekening_bevestigd', false);
      await flushPromises();
      const iban = w.findAll('nldd-form-field').find((f) => f.attributes('label') === 'Rekeningnummer')!;
      expect(iban.find('nldd-text-field').attributes('value')).toBe('NL00TEST0123456789');
      expect(iban.find('nldd-text-field').attributes('required')).toBeDefined();
      const naam = w.findAll('nldd-form-field').find((f) => f.attributes('label') === 'Tenaamstelling')!;
      expect(naam.find('nldd-text-field').attributes('value')).toBe('Vereniging X');
      w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', 'tenaamstelling', 'Vereniging Z');
      await flushPromises();
      await w.find('form').trigger('submit');
      await flushPromises();
      expect((indienen.mock.calls[0] as unknown[])[0]).toMatchObject({
        velden: { iban: 'NL00TEST0123456789', tenaamstelling: 'Vereniging Z', rekening_bevestigd: false },
      });
    });

    it('sends the prefill and the confirmation as yes when a checkbox that starts checked stays so', async () => {
      vormenErbij = metRekening();
      (vormenErbij.bevestig_voorinvulling as Record<string, Record<string, unknown>>).iban!.checked = true;
      const w = await open();
      await w.find('form').trigger('submit');
      await flushPromises();
      expect((indienen.mock.calls[0] as unknown[])[0]).toMatchObject({
        velden: { iban: 'NL00TEST0123456789', tenaamstelling: 'Vereniging X', rekening_bevestigd: true },
      });
    });

    it('asks a plain empty field without a prefill, also with `checked`', async () => {
      vormenErbij = metRekening();
      const v = (vormenErbij.indieningen as Record<string, Indieningsvorm>)['wet#1']!;
      v.voorgevuld = {};
      (vormenErbij.bevestig_voorinvulling as Record<string, Record<string, unknown>>).iban!.checked = true;
      const w = await open();
      expect(w.findAll('nldd-checkbox-field').some((c) => c.attributes('label')?.startsWith('Deze rekening'))).toBe(false);
      const iban = w.findAll('nldd-form-field').find((f) => f.attributes('label') === 'Rekeningnummer')!;
      expect(iban.find('nldd-text-field').attributes('value')).toBe('');
    });

    it('shows a prefill as known, to change in a sheet, without the key, as before', async () => {
      vormenErbij = metRekening({ bevestig_voorinvulling: undefined });
      const w = await open();
      expect(w.findAll('nldd-checkbox-field').some((c) => c.attributes('label')?.startsWith('Deze rekening'))).toBe(false);
      expect(w.html()).toContain('Aanpassen');
    });
  });

  describe('a check of a field (check)', () => {
    const metControle = () => ({
      indieningen: { 'wet#1': { ...vorm, velden: [...vorm.velden, { naam: 'lidnummer', type: 'string', mag_leeg: true, basis: 'wet#1' }] } },
      teksten: { lidnummer: { label: 'Lidnummer' } },
      controles: {
        lidnummer: {
          from: 'regeling_x#4#lidnummer_bekend',
          messages: {
            true: { tone: 'success', text: 'Lidnummer {lidnummer} is bekend.' },
            false: { tone: 'warning', text: 'Dit lidnummer kennen we niet. U kunt de aanvraag toch indienen.' },
          },
        },
      },
    });
    async function open() {
      const router = createRouter({ history: createMemoryHistory(), routes: burgerRoutes });
      await router.push('/burger#nieuwe-aanvraag');
      const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
      await flushPromises();
      return w;
    }
    /** Type in a field and wait until the form has asked the server again. */
    async function typ(w: Awaited<ReturnType<typeof open>>, naam: string, waarde: unknown) {
      w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', naam, waarde);
      await flushPromises();
      await new Promise((r) => setTimeout(r, 350));
      await flushPromises();
    }
    const banner = (w: Awaited<ReturnType<typeof open>>) => w.find('nldd-banner[data-veld="lidnummer"]');

    it('asks the rule again as the field changes, shows its message under the field, and still submits', async () => {
      vormenErbij = metControle();
      systeemwaarden.mockImplementation(async (_a, velden) => ({
        systeem: {},
        controles: { lidnummer: { bron: 'regeling_x#4#lidnummer_bekend', waarde: velden.lidnummer === 'L-1' } },
      }));
      const w = await open();
      // Nothing under an empty field.
      expect(banner(w).exists()).toBe(false);
      await typ(w, 'lidnummer', 'L-1');
      expect(systeemwaarden).toHaveBeenLastCalledWith('wet#1', { lidnummer: 'L-1' });
      expect(banner(w).attributes('variant')).toBe('success');
      expect(banner(w).attributes('text')).toBe('Lidnummer L-1 is bekend.');
      await typ(w, 'lidnummer', 'L-9');
      expect(banner(w).attributes('variant')).toBe('warning');
      // A warning stops nothing: the application goes in with the value.
      await w.find('form').trigger('submit');
      await flushPromises();
      expect(indienen).toHaveBeenCalledTimes(1);
      expect((indienen.mock.calls[0] as unknown[])[0]).toMatchObject({ velden: { lidnummer: 'L-9' } });
    });

    it('shows nothing for a value without a message, and asks nothing without a check', async () => {
      vormenErbij = metControle();
      systeemwaarden.mockResolvedValue({ systeem: {}, controles: { lidnummer: { bron: 'regeling_x#4#lidnummer_bekend', waarde: null } } });
      const w = await open();
      await typ(w, 'lidnummer', 'L-1');
      expect(banner(w).exists()).toBe(false);
      vormenErbij = { ...metControle(), controles: undefined };
      systeemwaarden.mockClear();
      const v = await open();
      await typ(v, 'lidnummer', 'L-1');
      expect(systeemwaarden).not.toHaveBeenCalled();
    });
  });

  it('opens a set of prefills changed together (edit_with) as inputs holding what was known', async () => {
    vormenErbij = {
      indieningen: {
        'wet#1': {
          ...vorm,
          velden: [...vorm.velden, { naam: 'lidnummer', type: 'string', mag_leeg: true, basis: 'wet#1' }, { naam: 'vereniging', type: 'string', mag_leeg: true, basis: 'wet#1' }],
          voorgevuld: { lidnummer: { waarde: 'L-1' }, vereniging: { waarde: 'Club Y' } },
        },
      },
      teksten: { lidnummer: { label: 'Lidnummer' }, vereniging: { label: 'Vereniging' } },
      samen_aanpassen: { lidnummer: ['vereniging'] },
      bekend_eerst: true,
    };
    const router = createRouter({ history: createMemoryHistory(), routes: burgerRoutes });
    await router.push('/burger#nieuwe-aanvraag');
    const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
    await flushPromises();
    const knoppen = w.findAll('nldd-button[text="Aanpassen"]');
    expect(knoppen).toHaveLength(1);
    // What is known stands above the question.
    const lijst = w.find('nldd-list');
    expect(lijst.element.compareDocumentPosition(w.find('nldd-form-field').element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await knoppen[0]!.trigger('click');
    await flushPromises();
    const invoer = (label: string) => w.findAll('nldd-form-field').find((f) => f.attributes('label') === label)?.find('nldd-text-field');
    expect(invoer('Lidnummer')?.attributes('value')).toBe('L-1');
    expect(invoer('Vereniging')?.attributes('value')).toBe('Club Y');
    expect(w.findAll('nldd-button[text="Aanpassen"]')).toHaveLength(0);
  });

  describe('one application at a time (single_open)', () => {
    const eerder: Gram = { id: 'e', kind: 'AANVRAAG', basis: 'wet#1', recorded_on: '2026-10-01', recording_actor: 'gemeente', fields: { tijdvak: 2027 } };
    const metTijdvak = (extra: Record<string, unknown> = {}) => ({
      indieningen: { 'wet#1': { ...vorm, velden: [...vorm.velden, { naam: 'tijdvak', type: 'number', mag_leeg: true, basis: 'wet#1' }] } },
      teksten: { tijdvak: { label: 'Tijdvak' } },
      ...extra,
    });
    async function open() {
      const router = createRouter({ history: createMemoryHistory(), routes: burgerRoutes });
      await router.push('/burger#nieuwe-aanvraag');
      const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
      await flushPromises();
      return { w, router };
    }
    const lopend = (w: Awaited<ReturnType<typeof open>>['w']) => w.find('nldd-inline-dialog[data-lopend]');

    it('shows no form but a message with the way to the application that waits', async () => {
      dossier.mockReturnValue([eerder]);
      antwoorden = { e: { soort: 'open' } };
      vormenErbij = { een_lopend: { na_besluit: 'allow' } };
      const { w, router } = await open();
      expect(w.find('form').exists()).toBe(false);
      expect(lopend(w).attributes('text')).toBe('U hebt al een lopende aanvraag');
      expect(lopend(w).attributes('supporting-text')).toBe('U hebt al een aanvraag lopen. U kunt een nieuwe aanvraag doen zodra daarop is besloten.');
      // No line about the fields of a form that is not there.
      expect(w.text()).not.toContain('Wat al bekend is, hoeft u niet in te vullen');
      await lopend(w).find('nldd-button').trigger('click');
      await flushPromises();
      expect(router.currentRoute.value.path).toBe('/burger/dossier/e');
      expect(router.currentRoute.value.hash).toBe('');
    });

    it('says it in the words of the UI spec, with the values of that application', async () => {
      dossier.mockReturnValue([eerder]);
      antwoorden = { e: { soort: 'open' } };
      vormenErbij = { een_lopend: { na_besluit: 'allow', melding: 'U hebt voor {tijdvak} al een aanvraag gedaan.' } };
      const { w } = await open();
      expect(lopend(w).attributes('supporting-text')).toBe('U hebt voor 2027 al een aanvraag gedaan.');
    });

    it('lets the applicant apply again once it is decided on, unless the UI spec refuses then too', async () => {
      dossier.mockReturnValue([eerder]);
      antwoorden = { e: { soort: 'besloten', besluit: 'b' } };
      vormenErbij = { een_lopend: { na_besluit: 'allow' } };
      const eerst = await open();
      expect(lopend(eerst.w).exists()).toBe(false);
      expect(eerst.w.find('form').exists()).toBe(true);
      eerst.w.unmount();
      vormenErbij = { een_lopend: { na_besluit: 'refuse' } };
      const { w } = await open();
      expect(w.find('form').exists()).toBe(false);
      expect(lopend(w).attributes('text')).toBe('U hebt deze aanvraag al gedaan');
    });

    it('holds only the period of that application against a new one, where the system fills the period', async () => {
      dossier.mockReturnValue([eerder]);
      antwoorden = { e: { soort: 'open' } };
      const metSysteem = (tijdvak: number) => {
        const v = metTijdvak({ een_lopend: { per: ['tijdvak'], na_besluit: 'allow' } });
        return { ...v, indieningen: { 'wet#1': { ...v.indieningen['wet#1'], systeem: { tijdvak: { soort: 'bron', bron: 'wet#2#tijdvak', waarde: tijdvak } } } } };
      };
      vormenErbij = metSysteem(2027);
      const zelfde = await open();
      expect(zelfde.w.find('form').exists()).toBe(false);
      expect(lopend(zelfde.w).exists()).toBe(true);
      zelfde.w.unmount();
      vormenErbij = metSysteem(2028);
      const { w } = await open();
      expect(lopend(w).exists()).toBe(false);
      expect(w.find('form').exists()).toBe(true);
    });

    it('keeps the form where the applicant chooses the period, without a button once the period is one applied for', async () => {
      dossier.mockReturnValue([eerder]);
      antwoorden = { e: { soort: 'open' } };
      vormenErbij = metTijdvak({ een_lopend: { per: ['tijdvak'], na_besluit: 'allow' } });
      const { w } = await open();
      // No period yet: the form asks it.
      expect(lopend(w).exists()).toBe(false);
      expect(w.find('nldd-button[type="submit"]').exists()).toBe(true);
      w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', 'tijdvak', 2027);
      await flushPromises();
      expect(lopend(w).exists()).toBe(true);
      expect(w.find('form').exists()).toBe(true);
      expect(w.find('nldd-button[type="submit"]').exists()).toBe(false);
      await w.find('form').trigger('submit');
      await flushPromises();
      expect(indienen).not.toHaveBeenCalled();
      // Another period is free.
      w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', 'tijdvak', 2028);
      await flushPromises();
      expect(lopend(w).exists()).toBe(false);
      await w.find('form').trigger('submit');
      await flushPromises();
      expect(indienen).toHaveBeenCalledTimes(1);
    });

    it('offers no other application after one, where every application counts', async () => {
      vormenErbij = { een_lopend: { na_besluit: 'allow' } };
      const { w } = await dienIn();
      expect(indienen).toHaveBeenCalledTimes(1);
      expect(knop(w, 'Bekijk aanvraag')).toBeDefined();
      expect(knop(w, 'Doe nog een aanvraag')).toBeUndefined();
    });
  });

  describe('the shape of a field (format)', () => {
    const metRekening = () => ({
      indieningen: { 'wet#1': { ...vorm, velden: [...vorm.velden, { naam: 'rekening', type: 'string', mag_leeg: true, basis: 'wet#1' }, { naam: 'contact', type: 'string', mag_leeg: true, basis: 'wet#1' }] } },
      teksten: { rekening: { label: 'Rekeningnummer' }, contact: { label: 'E-mailadres' } },
      veldvorm: { rekening: 'iban', contact: 'email' },
    });
    async function open() {
      const router = createRouter({ history: createMemoryHistory(), routes: burgerRoutes });
      await router.push('/burger#nieuwe-aanvraag');
      const w = mount({ template: '<RouterView />' }, { global: { plugins: [router], stubs: { teleport: true } } });
      await flushPromises();
      return w;
    }
    const veld = (w: Awaited<ReturnType<typeof open>>, label: string) => w.findAll('nldd-form-field').find((f) => f.attributes('label') === label)!;
    async function zet(w: Awaited<ReturnType<typeof open>>, naam: string, waarde: unknown) {
      w.findComponent({ name: 'SpecFormulier' }).vm.$emit('zet', naam, waarde);
      await flushPromises();
    }

    it('says what is wrong under the field on submit, and does not submit', async () => {
      vormenErbij = metRekening();
      const w = await open();
      await zet(w, 'rekening', 'NL91 ABNA 0417 1643 01');
      await zet(w, 'contact', 'naam@voorbeeld');
      // Nothing is held against a field while it is being typed.
      expect(veld(w, 'Rekeningnummer').find('nldd-text-field').attributes('invalid')).toBeUndefined();
      await w.find('form').trigger('submit');
      await flushPromises();
      expect(indienen).not.toHaveBeenCalled();
      const rekening = veld(w, 'Rekeningnummer');
      const fout = rekening.find('nldd-validation-list nldd-validation-item');
      expect(fout.text()).toBe('Dit IBAN klopt niet: controleer of u het goed hebt overgenomen');
      expect(rekening.find('nldd-text-field').attributes('invalid')).toBeDefined();
      expect(rekening.find('nldd-text-field').attributes('unmet')).toBe(fout.attributes('id'));
      expect(veld(w, 'E-mailadres').find('nldd-validation-item').text()).toBe('Geen geldig e-mailadres, zoals naam@voorbeeld.nl');
      // Each error stands under its field, so nothing above the button repeats it.
      expect(w.find('nldd-inline-dialog[text="De aanvraag is niet ingediend"]').exists()).toBe(false);
      // Repaired, the field is fine again, and the other still holds the form.
      await zet(w, 'rekening', 'nl91 abna 0417 1643 00');
      expect(veld(w, 'Rekeningnummer').find('nldd-text-field').attributes('invalid')).toBeUndefined();
      expect(veld(w, 'Rekeningnummer').find('nldd-validation-item').exists()).toBe(false);
      await w.find('form').trigger('submit');
      await flushPromises();
      expect(indienen).not.toHaveBeenCalled();
    });

    it('sends a value of the shape as a record holds it, and an empty field not at all', async () => {
      vormenErbij = metRekening();
      const w = await open();
      await zet(w, 'rekening', 'nl91 abna 0417 1643 00');
      await w.find('form').trigger('submit');
      await flushPromises();
      expect(indienen).toHaveBeenCalledTimes(1);
      const velden = ((indienen.mock.calls[0] as unknown[])[0] as { velden: Record<string, unknown> }).velden;
      expect(velden).toEqual({ rekening: 'NL91ABNA0417164300' });
    });

    it('says above the button what is wrong with a prefill that has no input', async () => {
      vormenErbij = metRekening();
      (vormenErbij.indieningen as Record<string, Indieningsvorm>)['wet#1']!.voorgevuld = { rekening: { waarde: 'NL00TEST0123456789' } };
      const w = await open();
      await w.find('form').trigger('submit');
      await flushPromises();
      expect(indienen).not.toHaveBeenCalled();
      expect(w.find('nldd-inline-dialog[text="De aanvraag is niet ingediend"]').attributes('supporting-text')).toMatch(/^Rekeningnummer: /);
    });
  });
});
