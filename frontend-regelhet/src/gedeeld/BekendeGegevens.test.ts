// What a form already knows: a row whose value and button are cells of their
// own with a fixed room between them, the button never narrower than itself
// and a long value breaking within its own cell; and a yes or a no in the
// words of the UI spec. A test cannot measure a layout, so it holds the row
// to the structure that keeps the two apart. The names are made up.
import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import BekendeGegevens from './BekendeGegevens.vue';
import type { Formulierveld } from './formulier';

const veld = (naam: string, waarde: unknown, meer: Partial<Formulierveld> = {}, aanpasbaar = true): Formulierveld => ({
  veld: { naam, type: typeof waarde === 'boolean' ? 'boolean' : 'string', basis: 'voorbeeldwet#3' },
  label: naam,
  help: '',
  groep: '',
  systeem: { waarde, herkomst: 'Uit het register.', aanpasbaar },
  ...meer,
});
const ADRES = 'secretaris-van-de-vereniging@een-lang-voorbeelddomein.example';
const teken = (velden: Formulierveld[], samen: Record<string, string[]> = {}) => mount(BekendeGegevens, { props: { velden, samen, artikelen: false } });
const rij = (w: ReturnType<typeof teken>, naam: string) => w.find(`nldd-list-item[data-veld="${naam}"]`);
/** The cells of a row, by what they are, in the order they stand. */
const cellen = (r: ReturnType<typeof rij>) =>
  Array.from(r.element.children).map((c) => (c.hasAttribute('data-waarde') ? 'waarde' : c.hasAttribute('data-tussen') ? 'tussen' : c.hasAttribute('data-knop') ? 'knop' : c.tagName.toLowerCase()));

describe('what a form already knows', () => {
  it('keeps the value and the button apart: cells of their own with a fixed room between them', () => {
    const w = teken([veld('email', ADRES), veld('vast', 'Voorbeeldstad', {}, false)]);
    const r = rij(w, 'email');
    // The label, room, the value, room, the button: each a child of the row.
    expect(cellen(r)).toEqual(['nldd-text-cell', 'nldd-spacer-cell', 'waarde', 'tussen', 'knop']);
    const tussen = r.find('[data-tussen]');
    expect(tussen.element.tagName.toLowerCase()).toBe('nldd-spacer-cell');
    expect(Number(tussen.attributes('size'))).toBeGreaterThanOrEqual(12);
    expect(Number(tussen.attributes('size'))).toBeLessThanOrEqual(16);
    // The button does not shrink; the value may, and then breaks within its own cell.
    const knop = r.find('[data-knop]');
    expect(knop.attributes('style')).toMatch(/flex-shrink:\s*0/);
    expect(knop.attributes('style')).toMatch(/flex-grow:\s*0/);
    expect(knop.find('nldd-button').attributes('text')).toBe('Aanpassen');
    const waarde = r.find('[data-waarde]');
    expect(waarde.attributes('text')).toBe(ADRES);
    expect(waarde.attributes('style')).toMatch(/min-width:\s*8ch/);
    expect(waarde.attributes('style')).toMatch(/flex-shrink:\s*1/);
    // No margin on one side stands in for the room.
    for (const c of [knop, waarde]) expect(c.attributes('style')).not.toMatch(/margin/);
    // A value nobody changes has no button, and so no room for one.
    expect(cellen(rij(w, 'vast'))).toEqual(['nldd-text-cell', 'nldd-spacer-cell', 'waarde']);
  });

  it('gives every row of a set changed together the same room, with the one button on its first row', () => {
    const w = teken([veld('naam', 'Anna Voorbeeld'), veld('iban', 'NL00 VOOR 0000 0000 00'), veld('los', 'x')], { naam: ['iban'] });
    expect(cellen(rij(w, 'naam'))).toEqual(['nldd-text-cell', 'nldd-spacer-cell', 'waarde', 'tussen', 'knop']);
    expect(cellen(rij(w, 'iban'))).toEqual(['nldd-text-cell', 'nldd-spacer-cell', 'waarde', 'tussen', 'knop']);
    expect(rij(w, 'naam').findAll('nldd-button')).toHaveLength(1);
    // The row under it keeps the room of the button, so the values stay in line.
    expect(rij(w, 'iban').findAll('nldd-button')).toHaveLength(0);
    expect(rij(w, 'iban').find('[data-tussen]').attributes('size')).toBe(rij(w, 'naam').find('[data-tussen]').attributes('size'));
  });

  it('says a yes or a no in the words of the UI spec for the field, or else with a capital', () => {
    const w = teken([
      veld('akkoord', true),
      veld('ingetrokken', false),
      veld('onderzoek', true, { ja: 'Onderzoek achterwege', nee: 'Onderzoek nodig' }),
      veld('machtiging', false, { ja: 'Gemachtigd', nee: 'Niet gemachtigd' }),
    ]);
    const tekst = (naam: string) => rij(w, naam).find('[data-waarde]').attributes('text');
    expect(tekst('akkoord')).toBe('Ja');
    expect(tekst('ingetrokken')).toBe('Nee');
    expect(tekst('onderzoek')).toBe('Onderzoek achterwege');
    expect(tekst('machtiging')).toBe('Niet gemachtigd');
  });
});
