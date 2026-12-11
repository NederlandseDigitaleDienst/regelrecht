import { describe, expect, it } from 'vitest';
import { moneyUnit } from './money';

describe('moneyUnit', () => {
  it.each([
    ['an amount without a unit (schema v0.9.0)', 'amount', undefined, 'eurocent'],
    ['an amount with the legacy unit eurocent', 'amount', 'eurocent', 'eurocent'],
    ['an amount in euro on an older schema', 'amount', 'euro', 'euro'],
    ['a number in eurocent, read as an amount', 'number', 'eurocent', 'eurocent'],
    ['a value with only a eurocent unit', undefined, 'eurocent', 'eurocent'],
    ['a number without a unit', 'number', undefined, null],
    ['a percentage', 'number', 'percentage', null],
    ['an amount with a unit that is not money, on an older schema', 'amount', 'percentage', null],
    ['an amount with a duration unit, on an older schema', 'amount', 'years', null],
    ['nothing at all', null, null, null],
  ])('%s', (_label, type, unit, expected) => {
    expect(moneyUnit(type, unit)).toBe(expected);
  });
});
