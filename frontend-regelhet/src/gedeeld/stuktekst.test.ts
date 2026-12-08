// A text of the UI spec in the place of a value on a record, with the values
// of the record and the articles it names in it.
import { mount } from '@vue/test-utils';
import { beforeEach, describe, expect, it } from 'vitest';
import Gegevens from './Gegevens.vue';
import { grondRij, platteTekst, stukTekst, veldSjabloon } from './stuktekst';
import { zetWetlinks } from './wetlinks';

const link = (artikel: string) => `https://editor.example/regeling_x/${artikel}`;

describe('stukTekst', () => {
  beforeEach(() => zetWetlinks([{ law: 'regeling_x', url: 'https://editor.example/{law}/{article}', surfaces: ['backoffice'] }], 'backoffice'));

  it('puts the values of the record and the articles in the text, an article as a link where the UI spec links its regelwerk', () => {
    expect(stukTekst('Bijdrage over {tijdvak}', { tijdvak: 2027 })).toEqual(['Bijdrage over 2027']);
    expect(stukTekst('{regeling_x#3} jo. {regeling_x#5|5}, {regeling_x#6|6} en {regeling_x#7|artikel 7}')).toEqual([
      { naam: 'Regeling x artikel 3', link: link('3') },
      ' jo. ',
      { naam: '5', link: link('5') },
      ', ',
      { naam: '6', link: link('6') },
      ' en ',
      { naam: 'artikel 7', link: link('7') },
    ]);
    // A regelwerk without a link on this side is named in words.
    expect(stukTekst('Volgens {andere_regeling#2|artikel 2} en {regeling_x#3|3}.')).toEqual(['Volgens artikel 2 en ', { naam: '3', link: link('3') }, '.']);
    expect(platteTekst(stukTekst('{regeling_x#3|artikel 3} jo. {regeling_x#5|5}')!)).toBe('artikel 3 jo. 5');
  });

  it('gives nothing without a text, or while a field it names has no value', () => {
    expect(stukTekst(undefined, {})).toBeUndefined();
    expect(stukTekst('Bijdrage over {tijdvak}', {})).toBeUndefined();
    expect(stukTekst('Bijdrage over {tijdvak}', { tijdvak: ' ' })).toBeUndefined();
  });

  it('takes the text of the form of the record over the field\'s own', () => {
    const teksten = { gevraagd: { record: { text: 'Bijdrage', on_form: { 'regeling_x#4': 'Aanvulling' } } }, ander: { label: 'Ander' } };
    expect(veldSjabloon('gevraagd', teksten, 'regeling_x#3')).toBe('Bijdrage');
    expect(veldSjabloon('gevraagd', teksten, 'regeling_x#4')).toBe('Aanvulling');
    expect(veldSjabloon('gevraagd', teksten)).toBe('Bijdrage');
    expect(veldSjabloon('ander', teksten, 'regeling_x#4')).toBeUndefined();
  });

  it('names what a record rests on by the text of its form, or else by its article, as before', () => {
    const vormen = { grondslag: { 'regeling_x#3': '{regeling_x#3|Artikel 3} jo. {regeling_x#5|5}' } };
    expect(grondRij('regeling_x#3', vormen)).toEqual({
      naam: 'grondslag',
      label: 'Op grond van',
      waarde: 'Artikel 3 jo. 5',
      stukken: [{ naam: 'Artikel 3', link: link('3') }, ' jo. ', { naam: '5', link: link('5') }],
    });
    // Another form of the same case has no text of its own.
    expect(grondRij('regeling_x#4', vormen)).toEqual({ naam: 'grondslag', label: 'Op grond van', waarde: 'Regeling x artikel 4' });
    expect(grondRij('regeling_x#3', null).stukken).toBeUndefined();
  });
});

describe('Gegevens with a text of the UI spec on a record', () => {
  beforeEach(() => zetWetlinks([{ law: 'regeling_x', url: 'https://editor.example/{law}/{article}', surfaces: ['backoffice'] }], 'backoffice'));

  const teksten = {
    gevraagd: { label: 'Gevraagd besluit', names_article: true, record: { summary: true, text: 'Bijdrage over {tijdvak} ({regeling_x#3|artikel 3})', on_form: { 'regeling_x#4': 'Aanvulling over {tijdvak}' } } },
    tijdvak: { label: 'Tijdvak' },
  };
  const teken = (props: Record<string, unknown> = {}) =>
    mount(Gegevens, { props: { waarden: { gevraagd: 'regeling_x#9', tijdvak: 2027 }, teksten, label: 'Gegevens', ...props } });
  const rij = (w: ReturnType<typeof teken>, label: string) => w.findAll('nldd-list-item').find((r) => r.find('nldd-text-cell').attributes('text') === label)!;

  it('shows the text in the place of the value, with its article as a link', () => {
    const w = teken({ formulier: 'regeling_x#3' });
    const cel = rij(w, 'Gevraagd besluit').find('nldd-text-cell[data-stuktekst]');
    expect(cel.text()).toBe('Bijdrage over 2027 (artikel 3)');
    expect(cel.find('a').attributes('href')).toBe(link('3'));
    expect(cel.find('a').text()).toBe('artikel 3');
    // Every other field shows its value, as before.
    expect(rij(w, 'Tijdvak').find('nldd-text-cell[data-stuktekst]').exists()).toBe(false);
    expect(rij(w, 'Tijdvak').findAll('nldd-text-cell')[1]!.attributes('text')).toBe('2027');
  });

  it('shows the text of the form of the record, where the UI spec gives that form its own', () => {
    const w = teken({ formulier: 'regeling_x#4' });
    expect(rij(w, 'Gevraagd besluit').find('nldd-text-cell[data-stuktekst]').text()).toBe('Aanvulling over 2027');
  });

  it('shows the value as before without a text, or while a field the text names has no value', () => {
    const zonder = teken({ teksten: { ...teksten, gevraagd: { label: 'Gevraagd besluit', names_article: true } } });
    expect(zonder.find('nldd-text-cell[data-stuktekst]').exists()).toBe(false);
    expect(rij(zonder, 'Gevraagd besluit').text()).toContain('Regeling x artikel 9');
    const leeg = teken({ waarden: { gevraagd: 'regeling_x#9' } });
    expect(leeg.find('nldd-text-cell[data-stuktekst]').exists()).toBe(false);
  });

  it('shows the ground of the record as the row of the article brings it, each article a link', () => {
    const w = teken({ bij: [grondRij('regeling_x#3', { grondslag: { 'regeling_x#3': '{regeling_x#3|Artikel 3} jo. {regeling_x#5|5}, {regeling_x#6|6} en {regeling_x#7|7}' } })] });
    const cel = rij(w, 'Op grond van').find('nldd-text-cell[data-stuktekst]');
    expect(cel.text()).toBe('Artikel 3 jo. 5, 6 en 7');
    expect(cel.findAll('a').map((a) => a.attributes('href'))).toEqual(['3', '5', '6', '7'].map(link));
    // Without the key: the name of the article, as before.
    const voorheen = teken({ bij: [grondRij('regeling_x#3', {})] });
    expect(rij(voorheen, 'Op grond van').find('nldd-text-cell[data-stuktekst]').exists()).toBe(false);
  });
});
