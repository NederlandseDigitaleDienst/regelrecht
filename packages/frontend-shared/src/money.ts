// Which declarations are money, decided the same way on every schema version
// (RFC-055, "Amounts"). Money is the type `amount`, counted in eurocents.
// Since schema v0.9.0 an amount declares no unit; an older version may still
// write `unit: eurocent` on it (accepted and ignored), and reads `eurocent`
// on a `number` as an amount. A file on an older schema may also write
// `euro`, which keeps its value in whole euros.

/** How a money value is counted: in eurocents or, on an older schema, in euros. */
export type MoneyUnit = 'eurocent' | 'euro';

/**
 * The money unit of a declaration with this `type` and `type_spec.unit`, or
 * null when it is not money. The type alone makes an amount money; without
 * it (a trace step, a definition with no type) the unit decides.
 */
export function moneyUnit(type: unknown, unit: unknown): MoneyUnit | null {
  if (type === 'amount') return unit === 'euro' ? 'euro' : 'eurocent';
  if (unit === 'eurocent' || unit === 'euro') return unit;
  return null;
}
