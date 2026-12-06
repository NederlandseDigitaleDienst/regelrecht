// JSON Canonicalization Scheme (RFC 8785).
// Answers: which exact bytes does a signature over a JSON value cover? Two parties that
// canonicalize the same value get the same bytes, regardless of key order or whitespace.

const LONE_SURROGATE = /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/;

function string(s) {
  // RFC 8785 §3.2.2.2: I-JSON forbids lone surrogates.
  if (LONE_SURROGATE.test(s)) throw new TypeError('JCS: string contains a lone surrogate');
  // ECMAScript JSON.stringify escapes exactly as RFC 8785 prescribes:
  // only " \ and U+0000..U+001F, with \b \t \n \f \r short forms and lowercase \u00xx.
  return JSON.stringify(s);
}

function number(n) {
  if (!Number.isFinite(n)) throw new TypeError('JCS: NaN and Infinity are not JSON');
  // RFC 8785 §3.2.2.3 is the ECMAScript Number serialization; JSON.stringify(-0) is "0".
  return JSON.stringify(n);
}

/**
 * Canonical JSON text of a value: strings, numbers, booleans, null, arrays and plain
 * objects. Object keys are sorted by UTF-16 code units (the default JS string order).
 * Object properties whose value is undefined are left out, like JSON.stringify does.
 */
export function jcs(value) {
  if (value === null) return 'null';
  switch (typeof value) {
    case 'string':
      return string(value);
    case 'number':
      return number(value);
    case 'boolean':
      return value ? 'true' : 'false';
    case 'object':
      break;
    default:
      throw new TypeError(`JCS: unsupported type ${typeof value}`);
  }
  if (Array.isArray(value)) {
    return '[' + value.map((v) => {
      if (v === undefined) throw new TypeError('JCS: undefined in array');
      return jcs(v);
    }).join(',') + ']';
  }
  const proto = Object.getPrototypeOf(value);
  if (proto !== Object.prototype && proto !== null) {
    throw new TypeError('JCS: only plain objects are supported');
  }
  const keys = Object.keys(value).filter((k) => value[k] !== undefined).sort();
  return '{' + keys.map((k) => string(k) + ':' + jcs(value[k])).join(',') + '}';
}
