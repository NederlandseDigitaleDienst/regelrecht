// The form a screen draws from the law and the UI spec. The nldd-* elements
// are not defined in this test, so it reads the attributes Vue sets on them.
import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import { aanvraagformulier } from './formulier';
import { artikelNaam } from './keten';
import SpecFormulier from './SpecFormulier.vue';
import type { Indieningsvorm } from './types';

const vorm: Indieningsvorm = {
  soort: 'AANVRAAG',
  basis: 'voorbeeldwet#3',
  besluit: 'voorbeeldwet#3',
  cel: 'voorbeeldcel',
  velden: [
    { naam: 'nummer_aanvrager', type: 'string', mag_leeg: false, basis: 'voorbeeldwet#3' },
    { naam: 'wil_een_vergunning', type: 'boolean', mag_leeg: false, basis: 'voorbeeldwet#3' },
    { naam: 'ondertekend', type: 'boolean', mag_leeg: true, basis: 'algemene_wet#4:2' },
    { naam: 'geheim', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#3' },
    { naam: 'dagtekening', type: 'date', mag_leeg: true, basis: 'algemene_wet#4:2' },
  ],
  systeem: { nummer_aanvrager: {} },
  verborgen: ['geheim'],
};

function teken(teksten = {}) {
  const { invullen } = aanvraagformulier(vorm, teksten, '999990019');
  return mount(SpecFormulier, { props: { velden: invullen, waarden: {} } });
}

/** The heading of a form section: the text of the title in its header slot. */
const kopVan = (sectie: { element: Element } | Element) =>
  ('element' in sectie ? sectie.element : sectie).querySelector(':scope > nldd-title[slot="header"]')?.getAttribute('text') ?? undefined;

describe('SpecFormulier', () => {
  it('draws a field per question of the law, by its type, without what the system fills or the spec hides', () => {
    const w = teken();
    expect(w.findAll('nldd-checkbox-field').map((e) => e.attributes('label'))).toEqual(['Wil een vergunning']);
    // A yes or no that may stay empty asks ja, nee or nothing.
    const keuze = w.findAll('nldd-form-field').map((e) => e.attributes('label')).filter(Boolean);
    expect(keuze).toEqual(['Ondertekend', 'Dagtekening']);
    // Three choices stand side by side, not in a dropdown.
    expect(w.find('nldd-dropdown').exists()).toBe(false);
    expect(w.findAll('nldd-radio-button-group nldd-radio-button-field').map((o) => o.attributes('label'))).toEqual(['Niet opgegeven', 'Ja', 'Nee']);
    expect(w.find('nldd-radio-button-field[checked]').attributes('value')).toBe('leeg');
    expect(w.findAll('nldd-date-field')).toHaveLength(1);
    expect(w.html()).not.toContain('Nummer aanvrager');
    expect(w.html()).not.toContain('Geheim');
  });

  it('asks a yes or no as one checkbox where the UI spec says so (widget), with its help under it and unchecked', () => {
    const w = teken({ ondertekend: { widget: 'checkbox', label: 'Ik onderteken', help: 'Zo verklaart u het.' } });
    // The answer the law lets be empty is a checkbox now, not ja, nee or nothing.
    expect(w.find('nldd-radio-button-group').exists()).toBe(false);
    const vakjes = w.findAll('nldd-checkbox-field');
    expect(vakjes.map((e) => e.attributes('label'))).toEqual(['Wil een vergunning', 'Ik onderteken']);
    expect(vakjes[1]!.attributes('checked')).toBe('false');
    expect(vakjes[1]!.element.closest('nldd-form-field')?.querySelector('[slot="help-text"]')?.textContent).toContain('Zo verklaart u het.');
  });

  it('asks a yes or no as a question with yes and no where the UI spec says so (choice), with neither chosen', () => {
    const w = teken({ ondertekend: { widget: 'choice', label: 'Ondertekent u?' }, wil_een_vergunning: { widget: 'choice', label: 'Wilt u een vergunning?' } });
    expect(w.find('nldd-checkbox-field').exists()).toBe(false);
    // Also where the law lets the answer be empty: left unanswered, it is.
    for (const groep of w.findAll('nldd-radio-button-group')) {
      expect(groep.findAll('nldd-radio-button-field').map((o) => o.attributes('label'))).toEqual(['Ja', 'Nee']);
    }
    expect(w.findAll('nldd-radio-button-group')).toHaveLength(2);
    expect(w.find('nldd-radio-button-field[checked]').exists()).toBe(false);
  });

  it('requires a checkbox the UI spec requires: the browser does not submit it unchecked', () => {
    const { invullen } = aanvraagformulier(vorm, { wil_een_vergunning: { label: 'Ik verklaar' } }, '999990019', [], {}, ['wil_een_vergunning']);
    const w = mount(SpecFormulier, { props: { velden: invullen, waarden: {} } });
    const vakje = w.findAll('nldd-checkbox-field').find((e) => e.attributes('label') === 'Ik verklaar')!;
    expect(vakje.attributes('required')).toBeDefined();
    expect(vakje.element.closest('nldd-form-field')?.querySelector('nldd-validation-list')).not.toBeNull();
  });

  it('names the answers of a judgement as the UI spec words them, and else yes and no', () => {
    const { invullen } = aanvraagformulier(vorm, { ondertekend: { when_true: 'Ondertekend', when_false: 'Niet ondertekend' } }, '999990019');
    const w = mount(SpecFormulier, { props: { velden: invullen, waarden: {}, oordeel: true } });
    const keuzes = (label: string) =>
      w
        .findAll('nldd-form-field')
        .find((f) => f.attributes('label') === label)!
        .findAll('nldd-radio-button-field')
        .map((o) => o.attributes('label'));
    expect(keuzes('Ondertekend')).toEqual(['Niet beoordeeld', 'Ondertekend', 'Niet ondertekend']);
    expect(keuzes('Wil een vergunning')).toEqual(['Niet beoordeeld', 'Ja', 'Nee']);
  });

  it('takes the label and help the UI spec gives a field', () => {
    const w = teken({ dagtekening: { label: 'Datum van uw aanvraag', help: 'De dag waarop u ondertekent.' } });
    const veld = w.findAll('nldd-form-field').find((e) => e.attributes('label') === 'Datum van uw aanvraag');
    expect(veld?.find('[slot="help-text"]').text()).toBe(
      `De dag waarop u ondertekent. Volgens ${artikelNaam('algemene_wet#4:2')}.`,
    );
  });

  it('orders and groups the fields as the UI spec says, each group once, in a form section under its heading', () => {
    const { invullen } = aanvraagformulier(vorm, {
      ondertekend: { group: 'Over deze aanvraag' },
      dagtekening: { group: 'Over deze aanvraag' },
      wil_een_vergunning: { group: 'Uw aanvraag' },
    }, null);
    const w = mount(SpecFormulier, {
      props: { velden: invullen, waarden: {}, volgorde: ['dagtekening', 'wil_een_vergunning', 'ondertekend'] },
    });
    // A group is an nldd-form-section with its heading in the header slot, one
    // level below the heading the form stands under. No loose title.
    expect(w.findAll('nldd-form-section').map(kopVan)).toEqual(['Over deze aanvraag', 'Uw aanvraag']);
    expect(w.findAll('nldd-form-section > nldd-title').map((t) => t.attributes('heading-level'))).toEqual(['3', '3']);
    expect(w.findAll('nldd-title:not([slot="header"])')).toHaveLength(0);
    const inSectie = (label: string) =>
      kopVan(w.findAll('nldd-form-field, nldd-checkbox-field').find((e) => e.attributes('label') === label)!.element.closest('nldd-form-section')!);
    expect(inSectie('Dagtekening')).toBe('Over deze aanvraag');
    expect(inSectie('Wil een vergunning')).toBe('Uw aanvraag');
    // A table in a group heads one level below the group.
    const niveau = (naam: string) => w.findAllComponents({ name: 'SpecVeld' }).find((c) => c.props('veld').veld.naam === naam)?.props('headingLevel');
    expect(niveau('dagtekening')).toBe(4);
    const labels = w.findAll('nldd-form-field, nldd-checkbox-field').map((e) => e.attributes('label')).filter(Boolean);
    expect(labels).toEqual(['Dagtekening', 'Ondertekend', 'Wil een vergunning']);
  });

  it('shows what is already filled apart, under the questions, as a list of what is known, not as inputs', () => {
    const { groepen } = aanvraagformulier(vorm, {
      nummer_aanvrager: { group: 'Over u', help: 'Uw nummer.' },
      wil_een_vergunning: { group: 'Over u' },
    }, '999990019');
    const w = mount(SpecFormulier, { props: { velden: groepen.flatMap((g) => g.velden), waarden: {}, volgorde: ['nummer_aanvrager', 'wil_een_vergunning'] } });
    // The question keeps its group; what is known gets a heading of its own, and its list the heading of the group.
    // The fields without a group stand in a section without a heading.
    expect(w.findAll('nldd-form-section').map(kopVan)).toEqual(['Over u', undefined]);
    expect(w.findAll('nldd-title:not([slot="header"])').map((t) => t.attributes('text'))).toEqual(['Wat al bekend is', 'Over u']);
    // The list stands after the questions, although the UI spec names the field first.
    const lijst = w.find('nldd-list');
    expect(lijst.element.compareDocumentPosition(w.find('nldd-checkbox-field').element) & Node.DOCUMENT_POSITION_PRECEDING).toBeTruthy();
    expect(lijst.attributes('accessible-label')).toBe('Over u');
    const [naam, waarde] = lijst.findAll('nldd-text-cell');
    expect(naam!.attributes('text')).toBe('Nummer aanvrager');
    expect(naam!.attributes('supporting-text')).toBe(
      `Uw nummer. Volgens ${artikelNaam('voorbeeldwet#3')}. Uit de inlog van de aanvrager.`,
    );
    // The value itself stands on the right of its row.
    expect(waarde!.attributes('text')).toBe('999990019');
    expect(waarde!.attributes('horizontal-alignment')).toBe('right');
    expect(w.find('nldd-text-field').exists()).toBe(false);
    // Without a caption the list follows its heading; with one, the caption stands between.
    expect(w.find('nldd-container nldd-text:not([slot="help-text"])').exists()).toBe(false);
    const metKop = mount(SpecFormulier, {
      props: { velden: groepen.flatMap((g) => g.velden), waarden: {}, bekendKop: 'Al bekend' },
    });
    expect(metKop.html()).toContain('<p>Al bekend</p>');
    // A field filled already is never sent up as a change.
    expect(w.emitted('zet')).toBeUndefined();
  });

  it('puts the help of a checkbox and the article under it, in a field without a second label', () => {
    const w = teken({ wil_een_vergunning: { help: 'Zet dit aan als u er een wilt.' } });
    const vinkje = w.find('nldd-checkbox-field');
    expect(vinkje.attributes('label')).toBe('Wil een vergunning');
    // A rendered checkbox always has a parent: the test mounts it inside the form.
    const veld = vinkje.element.parentElement!;
    expect(veld.tagName.toLowerCase()).toBe('nldd-form-field');
    expect(veld.getAttribute('label')).toBeNull();
    expect(veld.querySelector('[slot="help-text"]')?.textContent).toBe(
      `Zet dit aan als u er een wilt. Volgens ${artikelNaam('voorbeeldwet#3')}.`,
    );
  });

  it('makes one question of a heading whose every field is a bare checkbox, with the article under the group', () => {
    const beide: Indieningsvorm = {
      ...vorm,
      velden: [
        { naam: 'als_bestuurder', type: 'boolean', mag_leeg: false, basis: 'voorbeeldwet#3' },
        { naam: 'als_passagier', type: 'boolean', mag_leeg: false, basis: 'voorbeeldwet#3' },
      ],
      systeem: {},
      verborgen: [],
    };
    const { invullen } = aanvraagformulier(beide, {
      als_bestuurder: { group: 'Uw aanvraag' },
      als_passagier: { group: 'Uw aanvraag' },
    }, null);
    const w = mount(SpecFormulier, { props: { velden: invullen, waarden: {} } });
    const groep = w.find('nldd-checkbox-group');
    expect(groep.exists()).toBe(true);
    expect(groep.findAll('nldd-checkbox-field')).toHaveLength(2);
    // The heading becomes the caption of the field around the group, and the
    // article stands under the group instead of under each box.
    const veld = groep.element.parentElement!;
    expect(veld.tagName.toLowerCase()).toBe('nldd-form-field');
    expect(veld.getAttribute('label')).toBe('Uw aanvraag');
    expect(veld.querySelector('[slot="help-text"]')?.textContent).toBe(`Volgens ${artikelNaam('voorbeeldwet#3')}.`);
    expect(w.findAll('nldd-title')).toHaveLength(0);
  });

  it('leaves the article out where a screen of its own holds it', () => {
    const { invullen } = aanvraagformulier(vorm, { dagtekening: { help: 'De dag waarop u ondertekent.' } }, null);
    const w = mount(SpecFormulier, { props: { velden: invullen, waarden: {}, artikelen: false } });
    const veld = w.findAll('nldd-form-field').find((e) => e.attributes('label') === 'Dagtekening');
    // The help the UI spec gives stays; only the article goes.
    expect(veld?.find('[slot="help-text"]').text()).toBe('De dag waarop u ondertekent.');
    expect(w.html()).not.toContain('Volgens');
  });

  it('drops the optional badge of a field the UI spec requires, and has the browser refuse it empty', () => {
    const { invullen } = aanvraagformulier(vorm, {}, null, [], {}, ['dagtekening']);
    const w = mount(SpecFormulier, { props: { velden: invullen, waarden: {} } });
    const veld = w.findAll('nldd-form-field').find((e) => e.attributes('label') === 'Dagtekening')!;
    expect(veld.attributes()).not.toHaveProperty('optional');
    expect(veld.find('nldd-date-field').attributes()).toHaveProperty('required');
    // The list says what is wrong once the form refuses it; it has no rule of its own.
    expect(veld.find('nldd-validation-list').exists()).toBe(true);
    // A field the UI spec leaves alone keeps what the law says of it.
    const los = teken().findAll('nldd-form-field').find((e) => e.attributes('label') === 'Dagtekening')!;
    expect(los.attributes()).toHaveProperty('optional');
    expect(los.find('nldd-validation-list').exists()).toBe(false);
  });

  it('makes a text field a box of the lines the UI spec gives it, and sends what is typed', async () => {
    const metToelichting = { ...vorm, velden: [...vorm.velden, { naam: 'toelichting', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#3' }] };
    const { invullen } = aanvraagformulier(metToelichting, { toelichting: { lines: 4 } }, '999990019');
    const w = mount(SpecFormulier, { props: { velden: invullen, waarden: {} } });
    const vak = w.find('nldd-multi-line-text-field');
    expect(vak.attributes('rows')).toBe('4');
    expect(w.findAll('nldd-multi-line-text-field')).toHaveLength(1);
    await vak.trigger('input', { detail: { value: 'Twee zinnen. Of meer.' } });
    expect(w.emitted('zet')).toEqual([['toelichting', 'Twee zinnen. Of meer.']]);
  });

  it('sends a change of a field up by its name', async () => {
    const w = teken();
    await w.find('nldd-radio-button-field[value="ja"]').trigger('change', { detail: { checked: true, value: 'ja' } });
    expect(w.emitted('zet')).toEqual([['ondertekend', true]]);
  });

  it('shows the message of a check under its field, under the last part of a field asked in parts, and under what is known', () => {
    const metAdres: Indieningsvorm = {
      ...vorm,
      velden: [...vorm.velden, { naam: 'adres', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#3' }],
      voorgevuld: { geheim: { waarde: 'x' } },
    };
    const delen = { adres: [{ naam: 'straat' }, { naam: 'plaats' }] };
    const { groepen } = aanvraagformulier({ ...metAdres, verborgen: [] }, {}, '999990019', [], delen);
    const meldingen = {
      adres: { toon: 'warning' as const, tekst: 'Dit adres kennen we niet.' },
      dagtekening: { toon: 'success' as const, tekst: 'Op tijd.' },
      geheim: { toon: 'info' as const, tekst: 'Bekend.' },
    };
    const w = mount(SpecFormulier, { props: { velden: groepen.flatMap((g) => g.velden), waarden: {}, meldingen } });
    const banners = w.findAll('nldd-banner');
    expect(banners.map((b) => [b.attributes('data-veld'), b.attributes('variant'), b.attributes('text')])).toEqual([
      ['dagtekening', 'success', 'Op tijd.'],
      ['adres', 'warning', 'Dit adres kennen we niet.'],
      ['geheim', 'neutral', 'Bekend.'],
    ]);
    // Once, under the last part of the address.
    const html = w.html();
    expect(html.indexOf('Dit adres kennen we niet.')).toBeGreaterThan(html.lastIndexOf('label="Plaats"'));
    expect(html.indexOf('Bekend.')).toBeGreaterThan(html.indexOf('Wat al bekend is'));
    // Without messages, no banner, as before.
    expect(teken().findAll('nldd-banner')).toHaveLength(0);
  });

  describe('what is already known', () => {
    // A made-up form with a question and four prefills of a register, two in a group.
    const metVoorinvulling: Indieningsvorm = {
      ...vorm,
      velden: [
        ...vorm.velden,
        { naam: 'lidnummer', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#3' },
        { naam: 'vereniging', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#3' },
        { naam: 'plaats', type: 'string', mag_leeg: true, basis: 'voorbeeldwet#3' },
      ],
      voorgevuld: { lidnummer: { waarde: 'L-1' }, vereniging: { waarde: 'Club Y' }, plaats: { waarde: 'Ergens' } },
    };
    const teksten = { lidnummer: { group: 'Lidmaatschap', label: 'Lidnummer' }, vereniging: { group: 'Lidmaatschap', label: 'Vereniging' }, plaats: { label: 'Plaats' } };
    const teken = (props: Record<string, unknown> = {}) => {
      const { groepen } = aanvraagformulier(metVoorinvulling, teksten, '999990019');
      return mount(SpecFormulier, { props: { velden: groepen.flatMap((g) => g.velden), waarden: {}, ...props } });
    };
    const knoppen = (w: ReturnType<typeof teken>) => w.findAll('nldd-button[text="Aanpassen"]').map((b) => b.attributes('accessible-label'));

    it('shows a list per group, under the questions, each prefill with its own button, as before', () => {
      const w = teken();
      expect(w.findAll('nldd-list').map((l) => l.attributes('accessible-label'))).toEqual(['Wat al bekend is', 'Lidmaatschap']);
      expect(knoppen(w)).toEqual(['Plaats aanpassen', 'Lidnummer aanpassen', 'Vereniging aanpassen']);
      const lijst = w.find('nldd-list');
      expect(lijst.element.compareDocumentPosition(w.find('nldd-checkbox-field').element) & Node.DOCUMENT_POSITION_PRECEDING).toBeTruthy();
    });

    it('puts what is known above the questions with known_first', () => {
      const w = teken({ bekendEerst: true });
      const lijst = w.find('nldd-list');
      expect(lijst.element.compareDocumentPosition(w.find('nldd-checkbox-field').element) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    });

    it('opens a set changed together with one button, and shows the message of a check under its list', async () => {
      const w = teken({ samen: { lidnummer: ['vereniging', 'plaats'] }, meldingen: { vereniging: { toon: 'warning', tekst: 'Onbekende club.' } } });
      expect(w.findAll('nldd-list')).toHaveLength(2);
      const set = w.findAll('nldd-list')[1]!;
      expect(set.findAll('nldd-list-item').map((r) => r.attributes('data-veld'))).toEqual(['lidnummer', 'vereniging', 'plaats']);
      expect(knoppen(w)).toEqual(['Lidnummer, Vereniging, Plaats aanpassen']);
      await w.find('nldd-button[text="Aanpassen"]').trigger('click');
      expect(w.emitted('bewerk')).toEqual([['lidnummer'], ['vereniging'], ['plaats']]);
      // The message stands under the list of its field.
      const html = w.html();
      expect(html.indexOf('Onbekende club.')).toBeGreaterThan(html.indexOf('data-veld="plaats"'));
    });
  });
});
