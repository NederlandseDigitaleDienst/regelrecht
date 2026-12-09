// Which declarations are money, decided the same way on every schema version
// (RFC-055, "Amounts"). Money is the type `amount`, counted in eurocents.
// Since schema v0.9.0 an amount declares no unit; an older version may still
// write `unit: eurocent` on it (accepted and ignored), and reads `eurocent`
// on a `number` as an amount. A file on an older schema may also write
// `euro`, which keeps its value in whole euros. An older schema also lets an
// amount carry a unit that is not money (`percentage`, say); the engine trace
// reports that unit as written, so such an amount is not read as money here.

/** How a money value is counted: in eurocents or, on an older schema, in euros. */
export type MoneyUnit = 'eurocent' | 'euro';

/**
 * The money unit of a declaration with this `type` and `type_spec.unit`, or
 * null when it is not money. An amount without a unit is money in eurocents;
 * an amount whose unit is set and is not a money unit is not money. Without
 * the type (a trace step, a definition with no type) the unit decides.
 */
export function moneyUnit(type: unknown, unit: unknown): MoneyUnit | null {
  if (unit === 'eurocent' || unit === 'euro') return unit;
  if (type === 'amount' && (unit === undefined || unit === null || unit === '')) return 'eurocent';
  return null;
}
