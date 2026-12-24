/** How the tree view words values, fields and effects. */
import { formatValue, humanize } from '../../utils/outputFormat';
import type { Party } from './parties';
import type { Effect } from './sensitivity';
import type { ProposalKind } from './annotations';

const EURO = new Intl.NumberFormat('nl-NL', { style: 'currency', currency: 'EUR' });
const NUMBER = new Intl.NumberFormat('nl-NL', { maximumFractionDigits: 10 });

/** `heeft_recht_op_zorgtoeslag` → `Heeft recht op zorgtoeslag`. */
export function fieldLabel(name: string): string {
  const words = humanize(name).replace(/\bbsn\b/g, 'BSN');
  return words.charAt(0).toUpperCase() + words.slice(1);
}

/**
 * `bsn_toeslagpartner` → `Toeslagpartner`: the role without the key it holds.
 * Without a role, what the rulework says of the key, and else the key.
 */
export function partyName({ role, keyField, description }: Pick<Party, 'role' | 'keyField' | 'description'>): string {
  const words = role && `_${role.name}_`.replace(`_${keyField}_`, '_').replace(/^_+|_+$/g, '');
  if (role) return fieldLabel(words || role.name);
  return description || fieldLabel(keyField);
}

/**
 * A value for reading: the engine's own, or the text a scenario states it in.
 * Without a unit in the law, a number stays a plain number.
 */
export function showValue(value: unknown, { type, unit }: { type: string | null; unit: string | null }): string {
  if (value === '') return 'niet opgegeven';
  if (value === 'null') return 'geen';
  if (value === 'true' || value === 'false') return value === 'true' ? 'ja' : 'nee';
  const numeric = type === 'number' || type === 'amount';
  const number = typeof value === 'number' ? value : numeric && typeof value === 'string' ? Number(value) : NaN;
  if (Number.isNaN(number)) return formatValue(value);
  if (unit === 'eurocent') return EURO.format(number / 100);
  return unit === 'euro' ? EURO.format(number) : NUMBER.format(number);
}

export const EFFECTS: Record<Effect, { text: string; color: 'critical' | 'warning' | 'neutral'; explanation: string }> = {
  flips: { text: 'Keert beslissing om', color: 'critical', explanation: 'Een andere waarde keert de beslissing om.' },
  decides: { text: 'Nodig voor uitkomst', color: 'warning', explanation: 'Van deze waarde hangt af of de engine een uitkomst kan bepalen.' },
  changes: { text: 'Wijzigt uitkomst', color: 'warning', explanation: 'Een andere waarde wijzigt een uitkomst. Hieronder staat welke, en waarin.' },
  none: { text: 'Geen effect gezien', color: 'neutral', explanation: 'Geen van de geprobeerde waarden veranderde iets. Dat is geen bewijs dat het gegeven er nooit toe doet.' },
  error: { text: 'Niet te berekenen', color: 'neutral', explanation: 'Met de geprobeerde waarden kon de engine niet rekenen.' },
  untried: { text: 'Niet geprobeerd', color: 'neutral', explanation: 'Er was geen andere waarde om te proberen.' },
};

export const NOT_NEEDED = 'Niet nodig in dit scenario';
export const NOT_ASKED = 'Geen bepaling vraagt dit';

export const PROPOSALS: Record<ProposalKind, string> = {
  ontbreekt: 'Ontbreekt',
  anders: 'Zou anders moeten',
  overbodig: 'Overbodig',
};
