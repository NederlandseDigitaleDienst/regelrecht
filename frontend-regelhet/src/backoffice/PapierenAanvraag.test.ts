// An application that came in on paper, entered by an employee on behalf of
// the applicant: who applies and the day it was received above the form, the
// applicant's own form under it without a prefill, and what the system fills
// as it will be on paper.
import { flushPromises, mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { Casus, Gram, Indieningsvorm, Vormen } from '../gedeeld/types';
import type { PapierenAanvraag as Aanvraag } from './api';
import PapierenAanvraag from './PapierenAanvraag.vue';
import { inlogvelden, opPapier, overTeTypen, OVERTYPEN, vormOpPapier } from './papier';

const casus: Casus = {
  id: 'voorbeeld',
  cel: 'gemeente',
  cel_naam: 'gemeente Voorbeeld',
  artikel: 'wet#1',
  besluit: 'wet#1',
  andere_cellen: [],
  indieningen: [{ artikel: 'wet#1', besluit: 'wet#1', cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', soort: 'AANVRAAG' }],
  vandaag: '2026-10-13',
};
const vorm: Indieningsvorm = {
  soort: 'AANVRAAG',
  basis: 'wet#1',
  besluit: 'wet#1',
  cel: 'gemeente',
  velden: [
    { naam: 'vereniging', type: 'string', basis: 'wet#1' },
    { naam: 'nummer_aanvrager', type: 'string', basis: 'wet#1' },
    { naam: 'naam_aanvrager', type: 'string', basis: 'wet#1' },
    { naam: 'dagtekening', type: 'date', basis: 'wet#1' },
    { naam: 'kanaal', type: 'string', basis: 'wet#1' },
    { naam: 'middel', type: 'string', mag_leeg: true, basis: 'wet#1' },
  ],
  systeem: {
    nummer_aanvrager: { soort: 'inloggen' },
    naam_aanvrager: { soort: 'inloggen', inlog: 'naam' },
    dagtekening: { soort: 'datum', waarde: '2026-10-13' },
    kanaal: { soort: 'waarde', waarde: 'digitaal' },
    middel: { soort: 'inlogmiddel', waarde: null },
  },
  // A prefill is for whoever logged in; on paper there is none.
  voorgevuld: { vereniging: { waarde: 'Vereniging Zuid' } },
};
const vormen: Vormen = {
  indieningen: { 'wet#1': vorm },
  besluiten: {},
  eigen: { cel: 'gemeente', cel_naam: 'gemeente Voorbeeld', handelingen: [] },
  andere_cellen: [],
  teksten: { nummer_aanvrager: { label: 'Nummer van de vereniging' }, naam_aanvrager: { label: 'Naam' }, vereniging: { label: 'Naam van de vereniging' } },
};
const invoer = { kanaal: { veld: 'kanaal', waarde: 'papier' } };
const nieuw: Gram = { id: 'p', kind: 'AANVRAAG', basis: 'wet#1', recorded_on: '2026-10-12', recording_actor: 'gemeente' };

const papierenAanvraag = vi.fn(async (_a: Aanvraag, _sleutel: string): Promise<Gram> => nieuw);
vi.mock('./api', () => ({
  backofficeApi: { papierenAanvraag: (a: Aanvraag, sleutel: string) => papierenAanvraag(a, sleutel) },
}));

function toon(met: Vormen = vormen, hoe: NonNullable<Vormen['papieren_invoer']> = invoer) {
  return mount(PapierenAanvraag, { props: { open: true, casus, vormen: met, invoer: hoe }, global: { stubs: { teleport: true } } });
}
type Scherm = ReturnType<typeof toon>;
/** Type `tekst` into the field labelled `label`. */
async function typ(w: Scherm, label: string, tekst: string) {
  const veld = w.findAll('nldd-form-field').find((f) => f.attributes('label') === label);
  const invoer = veld?.find('nldd-text-field, nldd-date-field');
  if (!invoer?.exists()) throw new Error(`no field ${label}`);
  invoer.element.dispatchEvent(new CustomEvent(invoer.element.tagName === 'NLDD-DATE-FIELD' ? 'change' : 'input', { detail: { value: tekst } }));
  await flushPromises();
}
const labels = (w: Scherm) => w.findAll('nldd-form-field').map((f) => f.attributes('label'));
/** What the list of what is known says, per field: its value and the line under it. */
const bekend = (w: Scherm) =>
  w.findAll('nldd-list[accessible-label="Wat al bekend is"] nldd-list-item').map((r) => {
    const [naam, waarde] = r.findAll('nldd-text-cell');
    return [naam?.attributes('text'), waarde?.attributes('text'), naam?.attributes('supporting-text')];
  });

describe('PapierenAanvraag', () => {
  beforeEach(() => papierenAanvraag.mockClear());

  it('asks who applies and when it was received above the applicant\'s own form, without a prefill', async () => {
    const w = toon();
    await flushPromises();
    expect(w.find('nldd-top-title-bar').attributes('text')).toBe('Aanvraag op papier invoeren');
    // The number as the form names it, the name, the day of receipt; then the form's question.
    expect(labels(w)).toEqual(['Nummer van de vereniging', 'Naam', 'Ontvangen op', 'Naam van de vereniging']);
    const ontvangen = w.findAll('nldd-form-field').find((f) => f.attributes('label') === 'Ontvangen op')!;
    expect(ontvangen.find('nldd-date-field').attributes('value')).toBe('2026-10-13');
    expect(w.find('nldd-form-field[label="Naam van de vereniging"] nldd-text-field').attributes('value') ?? '').toBe('');

    await typ(w, 'Nummer van de vereniging', '90123456');
    await typ(w, 'Naam', 'B. Jansen');
    await typ(w, 'Ontvangen op', '2026-10-12');
    expect(bekend(w)).toEqual([
      ['Nummer van de vereniging', '90123456', 'Van de aanvraag op papier, hierboven.'],
      ['Naam', 'B. Jansen', 'Van de aanvraag op papier, hierboven.'],
      ['Dagtekening', '12 oktober 2026', 'De dag waarop de aanvraag op papier binnenkwam.'],
      ['Kanaal', 'papier', 'Deze aanvraag kwam op papier binnen.'],
      ['Middel', '', 'Geen: op papier logt niemand in.'],
    ]);
  });

  it('sends what the employee gave and the form holds, and nothing the system fills', async () => {
    const w = toon();
    await flushPromises();
    await typ(w, 'Nummer van de vereniging', ' 90123456 ');
    await typ(w, 'Naam', 'B. Jansen');
    await typ(w, 'Ontvangen op', '2026-10-12');
    await typ(w, 'Naam van de vereniging', 'Vereniging Noord');
    await w.find('form').trigger('submit');
    await flushPromises();
    expect(papierenAanvraag).toHaveBeenCalledTimes(1);
    expect(papierenAanvraag.mock.calls[0]?.[0]).toEqual({
      aanvrager: '90123456',
      naam: 'B. Jansen',
      ontvangen: '2026-10-12',
      velden: { vereniging: 'Vereniging Noord' },
    });
    expect(w.emitted('ingevoerd')).toEqual([[nieuw]]);
  });

  it('refuses a day of receipt after today, and shows what the server refuses', async () => {
    const w = toon();
    await flushPromises();
    await typ(w, 'Nummer van de vereniging', '90123456');
    await typ(w, 'Ontvangen op', '2026-10-14');
    await w.find('form').trigger('submit');
    await flushPromises();
    expect(papierenAanvraag).not.toHaveBeenCalled();
    expect(w.find('nldd-inline-dialog').attributes('text')).toBe('De aanvraag is niet ingevoerd');

    papierenAanvraag.mockRejectedValueOnce(new Error('Een KvK-nummer bestaat uit acht cijfers.'));
    await typ(w, 'Ontvangen op', '2026-10-13');
    await w.find('form').trigger('submit');
    await flushPromises();
    expect(w.find('nldd-inline-dialog').attributes('supporting-text')).toContain('acht cijfers');
    expect(w.emitted('ingevoerd')).toBeUndefined();
  });
});

describe('the shape of a field on paper (format)', () => {
  beforeEach(() => papierenAanvraag.mockClear());

  it('says what is wrong under the field and does not send it, and sends a value of the shape as a record holds it', async () => {
    const metVorm: Vormen = {
      ...vormen,
      indieningen: { 'wet#1': { ...vorm, velden: [...vorm.velden, { naam: 'rekening', type: 'string', mag_leeg: true, basis: 'wet#1' }] } },
      teksten: { ...vormen.teksten, rekening: { label: 'Rekeningnummer' } },
      veldvorm: { rekening: 'iban' },
    };
    const w = toon(metVorm);
    await flushPromises();
    await typ(w, 'Nummer van de vereniging', '90123456');
    await typ(w, 'Naam van de vereniging', 'Vereniging Noord');
    await typ(w, 'Rekeningnummer', 'NL91 ABNA 0417');
    await w.find('form').trigger('submit');
    await flushPromises();
    expect(papierenAanvraag).not.toHaveBeenCalled();
    const rekening = () => w.findAll('nldd-form-field').find((f) => f.attributes('label') === 'Rekeningnummer')!;
    expect(rekening().find('nldd-text-field').attributes('invalid')).toBeDefined();
    expect(rekening().find('nldd-validation-item').text()).toBe('Een IBAN uit NL heeft 18 tekens, dit zijn er 12');

    await typ(w, 'Rekeningnummer', 'nl91 abna 0417 1643 00');
    expect(rekening().find('nldd-validation-item').exists()).toBe(false);
    await w.find('form').trigger('submit');
    await flushPromises();
    expect(papierenAanvraag.mock.calls[0]?.[0].velden).toEqual({ vereniging: 'Vereniging Noord', rekening: 'NL91ABNA0417164300' });
  });
});

describe('a field the employee types over from the paper form (typed)', () => {
  // A field the system derives on the screen and hides there, and one it shows; the paper form holds both as written.
  const metBron: Indieningsvorm = {
    ...vorm,
    velden: [...vorm.velden, { naam: 'zetel', type: 'string', basis: 'wet#1' }, { naam: 'jaar', type: 'number', basis: 'wet#1' }],
    systeem: { ...vorm.systeem, zetel: { soort: 'bron', bron: 'wet#2#zetel', waarde: null }, jaar: { soort: 'bron', bron: 'wet#2#jaar', waarde: null } },
    verborgen: ['zetel'],
  };
  const metBronnen: Vormen = {
    ...vormen,
    indieningen: { 'wet#1': metBron },
    teksten: { ...vormen.teksten, zetel: { label: 'Zetel', help: 'De plaats van vestiging.' }, jaar: { label: 'Jaar van oprichting' } },
  };
  const typed = { ...invoer, overtypt: ['zetel', 'jaar'] };

  beforeEach(() => papierenAanvraag.mockClear());

  it('is an optional input under the label of the field, with what happens when it stays empty', async () => {
    const w = toon(metBronnen, typed);
    await flushPromises();
    expect(labels(w)).toEqual(['Nummer van de vereniging', 'Naam', 'Ontvangen op', 'Naam van de vereniging', 'Zetel', 'Jaar van oprichting']);
    const zetel = w.findAllComponents({ name: 'VeldInvoer' }).find((v) => v.props('label') === 'Zetel')!;
    expect(zetel.props('help')).toBe(`De plaats van vestiging. ${OVERTYPEN}`);
    expect(zetel.props('verplicht')).toBeFalsy();
    expect(zetel.find('[required]').exists()).toBe(false);
    // No longer among what the system fills on paper.
    expect(bekend(w).map(([naam]) => naam)).toEqual(['Nummer van de vereniging', 'Naam', 'Dagtekening', 'Kanaal', 'Middel']);
    // Without the key the form is as before: the system fills both, and hides one.
    expect(labels(toon(metBronnen))).toEqual(['Nummer van de vereniging', 'Naam', 'Ontvangen op', 'Naam van de vereniging']);
  });

  it('sends what the employee typed, and leaves an empty one to the system', async () => {
    const w = toon(metBronnen, typed);
    await flushPromises();
    await typ(w, 'Nummer van de vereniging', '90123456');
    await typ(w, 'Naam van de vereniging', 'Vereniging Noord');
    await typ(w, 'Zetel', 'Voorbeeldstad');
    await w.find('form').trigger('submit');
    await flushPromises();
    expect(papierenAanvraag.mock.calls[0]?.[0].velden).toEqual({ vereniging: 'Vereniging Noord', zetel: 'Voorbeeldstad' });
  });

  it('is only a field the system fills otherwise: not the channel, not what the login fills, not a question', () => {
    const alles = { ...invoer, overtypt: ['zetel', 'kanaal', 'nummer_aanvrager', 'naam_aanvrager', 'vereniging', 'onbekend'] };
    expect(overTeTypen(metBron, alles)).toEqual(['zetel']);
    const op = vormOpPapier(metBron, alles);
    expect(op.systeem?.zetel).toBeUndefined();
    expect(op.verborgen).toEqual([]);
    expect(op.velden.find((v) => v.naam === 'zetel')?.mag_leeg).toBe(true);
    // The channel stays the system's, with its value for paper.
    expect(op.systeem?.kanaal).toEqual({ soort: 'waarde', waarde: 'papier' });
    expect(overTeTypen(metBron, invoer)).toEqual([]);
  });
});

describe('a form on paper', () => {
  it('finds the fields the login fills, and leaves the prefill and the channel to the system', () => {
    expect(inlogvelden(vorm)).toEqual({ nummer: 'nummer_aanvrager', naam: 'naam_aanvrager' });
    const op = vormOpPapier(vorm, invoer);
    expect(op.voorgevuld).toBeUndefined();
    expect(op.systeem?.kanaal).toEqual({ soort: 'waarde', waarde: 'papier' });
    // Without a channel's field the form stays as it is.
    expect(vormOpPapier(vorm, {}).systeem?.kanaal).toEqual({ soort: 'waarde', waarde: 'digitaal' });
    const veld = { veld: { naam: 'vereniging', type: 'string' }, label: 'Vereniging', help: '', groep: '' };
    expect(opPapier(veld, vorm, invoer, { aanvrager: '1', naam: '', ontvangen: '2026-10-12' })).toBe(veld);
  });
});
