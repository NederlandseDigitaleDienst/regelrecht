import { describe, expect, it } from 'vitest';
import { jcs } from './jcs.js';

describe('jcs (RFC 8785)', () => {
  it('sorts keys by UTF-16 code units (RFC 8785 §3.2.3)', () => {
    const value = {
      '€': 'Euro Sign',
      '\r': 'Carriage Return',
      'דּ': 'Hebrew Letter Dalet With Dagesh',
      1: 'One',
      '😀': 'Emoji: Grinning Face',
      '\u0080': 'Control',
      'ö': 'Latin Small Letter O With Diaeresis',
    };
    // Read the order from the string itself: JSON.parse would move the integer-like key '1' to the front.
    const out = jcs(value);
    const positions = ['\r', '1', '\u0080', 'ö', '€', '😀', 'דּ'].map((k) => out.indexOf(jcs(k) + ':'));
    expect(positions.every((at) => at >= 0)).toBe(true);
    expect([...positions].sort((a, b) => a - b)).toEqual(positions);
  });

  it('sorts nested objects and keeps array order', () => {
    expect(jcs({ b: [3, 1, { z: 1, a: 2 }], a: null })).toBe('{"a":null,"b":[3,1,{"a":2,"z":1}]}');
  });

  it('escapes strings like RFC 8785 §3.2.2.2', () => {
    // The input of RFC 8785 §3.2.2.2: € $ U+000F LF A ' B " \ \ " /
    const s = '€$\u000F\u000aA\'B"\\\\"/';
    expect(jcs(s)).toBe('"€$\\u000f\\nA\'B\\"\\\\\\\\\\"/"');
    expect(jcs('\b\t\f\r\u001f')).toBe('"\\b\\t\\f\\r\\u001f"');
  });

  it('serializes numbers like ECMAScript (RFC 8785 §3.2.2.3)', () => {
    expect(jcs([333333333.33333329, 1e30, 4.5, 2e-3, 0.000000000000000000000000001, -0, 10, -7])).toBe(
      '[333333333.3333333,1e+30,4.5,0.002,1e-27,0,10,-7]',
    );
  });

  it('serializes literals and drops undefined properties', () => {
    expect(jcs({ t: true, f: false, n: null, u: undefined })).toBe('{"f":false,"n":null,"t":true}');
  });

  it('rejects what is not I-JSON', () => {
    expect(() => jcs(NaN)).toThrow();
    expect(() => jcs(Infinity)).toThrow();
    expect(() => jcs('\ud800')).toThrow();
    expect(() => jcs({ ['\udc00']: 1 })).toThrow();
    expect(() => jcs(new Date())).toThrow();
    expect(() => jcs([undefined])).toThrow();
  });
});
