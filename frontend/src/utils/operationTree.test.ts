import { describe, it, expect } from 'vitest';
import { buildOperationTree, describeSubtitle, schemaVersionAtLeast } from './operationTree';

// The canonical "eerste dag van de kalendermaand volgende op": truncate first,
// add afterwards, so the day-clamping of DATE_ADD never comes into play.
const firstOfNextMonth = {
  output: 'ingangsdatum',
  value: {
    operation: 'DATE_ADD',
    date: {
      operation: 'START_OF',
      date: '$wijzigingsdatum',
      in: 'month',
    },
    months: 1,
  },
};

describe('operationTree', () => {
  describe('buildOperationTree', () => {
    it('walks into the date operand, so a nested date operation is visible', () => {
      const tree = buildOperationTree(firstOfNextMonth);

      expect(tree.map(n => n.operation)).toEqual(['DATE_ADD', 'START_OF']);
      expect(tree[1]?.number).toBe('1.1');
    });

    it('keeps walking the operands it already walked', () => {
      const tree = buildOperationTree({
        output: 'in_tijdvak',
        value: {
          operation: 'AND',
          conditions: [
            { operation: 'LESS_THAN_OR_EQUAL', subject: '$begin', value: '$peildatum' },
            { operation: 'LESS_THAN_OR_EQUAL', subject: '$peildatum', value: '$einde' },
          ],
        },
      });

      expect(tree).toHaveLength(3);
    });

    it('walks into the columns of a RECORD', () => {
      const tree = buildOperationTree({
        output: 'rij',
        value: {
          operation: 'RECORD',
          fields: { naam: '$naam', som: { operation: 'ADD', values: ['$a', 1] } },
        },
      });

      expect(tree.map(n => n.operation)).toEqual(['RECORD', 'ADD']);
    });

    it('walks into both operands of PERCENTAGE_OF', () => {
      const tree = buildOperationTree({
        output: 'bijdrage',
        value: {
          operation: 'PERCENTAGE_OF',
          percentage: { operation: 'MIN', values: ['$a', '$b'] },
          of: { operation: 'SUBTRACT', values: ['$inkomen', '$drempel'] },
        },
      });

      expect(tree.map(n => n.operation)).toEqual(['PERCENTAGE_OF', 'MIN', 'SUBTRACT']);
    });
  });

  describe('describeSubtitle', () => {
    it('reads PERCENTAGE_OF as a percentage of a base', () => {
      expect(describeSubtitle({ operation: 'PERCENTAGE_OF', percentage: '$standaardpremie_percentage', of: '$inkomen' }))
        .toBe('$standaardpremie_percentage procent van $inkomen');
    });

    it('names the columns of a RECORD', () => {
      expect(describeSubtitle({ operation: 'RECORD', fields: { naam: '$n', aantal: 1 } }))
        .toBe('rij met naam, aantal');
    });

    it('names the component DATE_PART reads', () => {
      expect(describeSubtitle({ operation: 'DATE_PART', date: '$peildatum', in: 'year' }))
        .toBe('jaar uit $peildatum');
      expect(describeSubtitle({ operation: 'DATE_PART', date: '$wijzigingsdatum', in: 'day' }))
        .toBe('dagnummer uit $wijzigingsdatum');
    });

    it('names the unit START_OF truncates to', () => {
      expect(describeSubtitle({ operation: 'START_OF', date: '$peildatum', in: 'month' }))
        .toBe('begin van de maand van $peildatum');
    });

    it('reads the operand of DATE_ADD out of its date field', () => {
      // A variable, not a literal: `years` is a field describeSubtitle does not read.
      const dateAdd = { operation: 'DATE_ADD', date: '$geboortedatum', years: 18 };
      expect(describeSubtitle(dateAdd))
        .toBe('$geboortedatum + offset');
    });
  });
});

describe('schemaVersionAtLeast', () => {
  const url = (v: string) =>
    `https://raw.githubusercontent.com/NederlandseDigitaleDienst/regelrecht/refs/tags/schema-v${v}/schema/v${v}/schema.json`;

  it('compares the version in the URL numerically', () => {
    expect(schemaVersionAtLeast(url('0.9.0'), [0, 9, 0])).toBe(true);
    expect(schemaVersionAtLeast(url('0.9.1'), [0, 9, 0])).toBe(true);
    expect(schemaVersionAtLeast(url('0.10.0'), [0, 9, 0])).toBe(true);
    expect(schemaVersionAtLeast(url('1.0.0'), [0, 9, 0])).toBe(true);
    expect(schemaVersionAtLeast(url('0.8.25'), [0, 9, 0])).toBe(false);
    expect(schemaVersionAtLeast(url('0.5.0'), [0, 9, 0])).toBe(false);
  });

  it('treats a missing or unrecognised URL as older', () => {
    expect(schemaVersionAtLeast(null, [0, 9, 0])).toBe(false);
    expect(schemaVersionAtLeast(undefined, [0, 9, 0])).toBe(false);
    expect(schemaVersionAtLeast('https://example.org/schema.json', [0, 9, 0])).toBe(false);
  });
});
