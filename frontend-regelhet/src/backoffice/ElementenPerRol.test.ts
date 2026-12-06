// The elements of the UI spec beside a submission in the back office: a field
// that holds a list of records is a table, as on a recorded submission
// (Gegevens.vue), never JSON in a row. The nldd-* elements are not defined in
// this test, so it reads the attributes Vue sets on them.
import { mount } from '@vue/test-utils';
import { describe, expect, it } from 'vitest';
import ElementenPerRol from './ElementenPerRol.vue';

const elementen = [{ id: 'UI6', element: 'oordelen', rol: 'behandelaar', velden: [{ naam: 'naam' }, { naam: 'zetels' }, { naam: 'bedrag' }] }];
const waarden = { naam: 'Voorbeeldvereniging', zetels: [{ gebied: 'Wilgendaal', aantal_zetels: 3 }] };

function teken(props: Record<string, unknown> = {}) {
  return mount(ElementenPerRol, {
    props: { elementen, niveau: 'beslisser', waarden, teksten: { zetels: { label: 'Zetels per orgaan' } }, ...props },
  });
}

const regels = (w: ReturnType<typeof teken>) =>
  w.find('nldd-list').findAll('nldd-list-item').map((r) => r.findAll('nldd-text-cell').map((c) => c.attributes('text')));

describe('ElementenPerRol', () => {
  it('shows a field with a list of records as a table under the list, never as JSON in a row', () => {
    const w = teken();
    expect(regels(w)).toEqual([
      ['Naam', 'Voorbeeldvereniging'],
      ['Bedrag', 'Nog niet bekend'],
    ]);
    expect(w.html()).not.toContain('{"');
    const cellen = w.find('nldd-table').findAll('nldd-text-cell').map((c) => c.attributes('text'));
    expect(cellen).toEqual(['Gebied', 'Aantal zetels', 'Wilgendaal', '3']);
  });

  it('takes the columns and their headings from the table the UI spec gives the field', () => {
    const w = teken({ tabellen: [{ naam: 'T', veld: 'zetels', kolommen: [{ name: 'aantal_zetels', label: 'Zetels' }] }] });
    expect(w.find('nldd-table').findAll('nldd-text-cell').map((c) => c.attributes('text'))).toEqual(['Zetels', '3']);
  });
});
