const dateFormat = new Intl.DateTimeFormat('nl-NL', { day: 'numeric', month: 'long', year: 'numeric' });
const dateTimeFormat = new Intl.DateTimeFormat('nl-NL', {
  day: 'numeric',
  month: 'long',
  year: 'numeric',
  hour: '2-digit',
  minute: '2-digit',
});

export function date(iso) {
  if (!iso) return '';
  return dateFormat.format(new Date(iso.length === 10 ? `${iso}T12:00:00` : iso));
}

export function dateTime(iso) {
  return iso ? dateTimeFormat.format(new Date(iso)) : '';
}

// A hash is long; on screen its first characters are enough to recognise it, and the full
// value is one click away.
export function shortHash(hash) {
  if (!hash) return '';
  const hex = String(hash).replace(/^sha256:/, '');
  return `${hex.slice(0, 12)}…`;
}

export function plural(n, one, many) {
  return `${n} ${n === 1 ? one : many}`;
}

export function json(value) {
  return JSON.stringify(value, null, 2);
}
