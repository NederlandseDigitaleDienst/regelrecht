import { describe, expect, it } from 'vitest';
import { fromBase64, fromHex, sha256Hex, toBase64, toHex, utf8 } from './bytes.js';

describe('bytes', () => {
  it('hashes the FIPS 180-2 "abc" vector', async () => {
    expect(await sha256Hex('abc')).toBe('ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad');
    expect(await sha256Hex(utf8('abc'))).toBe(await sha256Hex('abc'));
  });

  it('encodes base64 as RFC 4648 §10', () => {
    const cases = { '': '', f: 'Zg==', fo: 'Zm8=', foo: 'Zm9v', foob: 'Zm9vYg==', fooba: 'Zm9vYmE=', foobar: 'Zm9vYmFy' };
    for (const [plain, b64] of Object.entries(cases)) {
      expect(toBase64(utf8(plain))).toBe(b64);
      expect(toHex(fromBase64(b64))).toBe(toHex(utf8(plain)));
    }
  });

  it('round-trips arbitrary bytes and rejects malformed input', () => {
    const all = new Uint8Array(256).map((_, i) => i);
    expect(toHex(fromBase64(toBase64(all)))).toBe(toHex(all));
    expect(toHex(fromHex(toHex(all)))).toBe(toHex(all));
    expect(() => fromBase64('Zm9v!')).toThrow();
    expect(() => fromBase64('Zg=a')).toThrow();
    expect(() => fromHex('abc')).toThrow();
  });
});
