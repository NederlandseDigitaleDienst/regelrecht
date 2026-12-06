// Bytes, hex, base64 and SHA-256. WebCrypto (crypto.subtle) only, no dependencies;
// runs unchanged in Node and in modern browsers.

const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });

/** UTF-8 bytes of a string. */
export function utf8(str) {
  return encoder.encode(str);
}

/** String from UTF-8 bytes; throws on invalid UTF-8. */
export function fromUtf8(bytes) {
  return decoder.decode(bytes);
}

/** Bytes as lowercase hex. */
export function toHex(bytes) {
  let s = '';
  for (const b of bytes) s += b.toString(16).padStart(2, '0');
  return s;
}

/** Hex (case-insensitive) to bytes; throws on invalid input. */
export function fromHex(str) {
  if (typeof str !== 'string' || str.length % 2 !== 0 || !/^[0-9a-fA-F]*$/.test(str)) {
    throw new TypeError('invalid hex string');
  }
  const out = new Uint8Array(str.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(str.slice(2 * i, 2 * i + 2), 16);
  return out;
}

const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
const B64_INDEX = new Map([...B64].map((c, i) => [c, i]));

/** Standard base64 (RFC 4648 §4, padded). */
export function toBase64(bytes) {
  let s = '';
  let i = 0;
  for (; i + 2 < bytes.length; i += 3) {
    const n = (bytes[i] << 16) | (bytes[i + 1] << 8) | bytes[i + 2];
    s += B64[n >> 18] + B64[(n >> 12) & 63] + B64[(n >> 6) & 63] + B64[n & 63];
  }
  const rest = bytes.length - i;
  if (rest === 1) {
    const n = bytes[i] << 16;
    s += B64[n >> 18] + B64[(n >> 12) & 63] + '==';
  } else if (rest === 2) {
    const n = (bytes[i] << 16) | (bytes[i + 1] << 8);
    s += B64[n >> 18] + B64[(n >> 12) & 63] + B64[(n >> 6) & 63] + '=';
  }
  return s;
}

/** Base64 to bytes; strict: throws on invalid characters or length. */
export function fromBase64(str) {
  if (typeof str !== 'string' || str.length % 4 !== 0) throw new TypeError('invalid base64');
  const pad = str.endsWith('==') ? 2 : str.endsWith('=') ? 1 : 0;
  const out = new Uint8Array((str.length / 4) * 3 - pad);
  let o = 0;
  for (let i = 0; i < str.length; i += 4) {
    let n = 0;
    for (let j = 0; j < 4; j++) {
      const c = str[i + j];
      const isPad = c === '=' && i + 4 === str.length && j >= 4 - pad;
      const v = isPad ? 0 : B64_INDEX.get(c);
      if (v === undefined) throw new TypeError('invalid base64');
      n = (n << 6) | v;
    }
    if (o < out.length) out[o++] = (n >> 16) & 255;
    if (o < out.length) out[o++] = (n >> 8) & 255;
    if (o < out.length) out[o++] = n & 255;
  }
  return out;
}

/** Concatenate byte arrays. */
export function concat(...parts) {
  const out = new Uint8Array(parts.reduce((n, d) => n + d.length, 0));
  let o = 0;
  for (const d of parts) {
    out.set(d, o);
    o += d.length;
  }
  return out;
}

/** Byte equality. Not constant-time: nothing compared here is secret. */
export function bytesEqual(a, b) {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (a[i] !== b[i]) return false;
  return true;
}

function asBytes(bytesOrString) {
  return typeof bytesOrString === 'string' ? utf8(bytesOrString) : bytesOrString;
}

/** SHA-256 as bytes. */
export async function sha256(bytesOrString) {
  return new Uint8Array(await crypto.subtle.digest('SHA-256', asBytes(bytesOrString)));
}

/** SHA-256 as lowercase hex. A string is UTF-8 encoded first. */
export async function sha256Hex(bytesOrString) {
  return toHex(await sha256(bytesOrString));
}

/** Random serial number (hex). */
export function randomHex(byteCount = 8) {
  return toHex(crypto.getRandomValues(new Uint8Array(byteCount)));
}
