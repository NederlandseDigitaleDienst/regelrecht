// Moments as milliseconds, for comparing validity periods.

const DATE_ONLY = /^\d{4}-\d{2}-\d{2}$/;
const DAY_MS = 24 * 60 * 60 * 1000;

/**
 * Milliseconds since the epoch of an ISO 8601 date or date-time; NaN when unreadable.
 * A bare date counts as the start of that day (UTC), or its end with `endOfDay`, so a
 * certificate "valid until 2030-12-31" covers that whole day.
 */
export function instant(iso, { endOfDay = false } = {}) {
  if (typeof iso !== 'string') return NaN;
  const ms = Date.parse(iso);
  if (endOfDay && DATE_ONLY.test(iso)) return ms + DAY_MS - 1;
  return ms;
}

/** Is `momentIso` within [fromIso, untilIso]? */
export function within(momentIso, fromIso, untilIso) {
  const m = instant(momentIso);
  return m >= instant(fromIso) && m <= instant(untilIso, { endOfDay: true });
}
