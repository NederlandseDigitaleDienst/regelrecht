import { describe, expect, it } from 'vitest';
import { fromBase64, fromUtf8, toBase64, utf8 } from './bytes.js';
import { pae, signDsse, verifyDsse } from './dsse.js';
import { generateKeyPair } from './keys.js';

describe('pae', () => {
  it('matches the example in the DSSE protocol spec', () => {
    const bytes = pae('http://example.com/HelloWorld', utf8('hello world'));
    expect(fromUtf8(bytes)).toBe('DSSEv1 29 http://example.com/HelloWorld 11 hello world');
  });

  it('counts bytes, not characters', () => {
    expect(fromUtf8(pae('t', utf8('€')))).toBe('DSSEv1 1 t 3 €');
  });
});

describe('DSSE', () => {
  const statement = { _type: 'https://in-toto.io/Statement/v1', subject: [], predicate: { a: 1 } };

  it('round-trips a signed statement', async () => {
    const key = await generateKeyPair();
    expect(key.keyid).toMatch(/^sha256:[0-9a-f]{16}$/);
    const envelope = await signDsse(statement, key);
    expect(envelope.payloadType).toBe('application/vnd.in-toto+json');
    expect(envelope.signatures[0].keyid).toBe(key.keyid);
    const { valid, statement: back } = await verifyDsse(envelope, key.publicKeyHex);
    expect(valid).toBe(true);
    expect(back).toEqual(statement);
  });

  it('fails on a tampered payload, a swapped payload type or another key', async () => {
    const key = await generateKeyPair();
    const envelope = await signDsse(statement, key);
    const tampered = { ...envelope, payload: toBase64(utf8(fromUtf8(fromBase64(envelope.payload)).replace('"a":1', '"a":2'))) };
    expect((await verifyDsse(tampered, key.publicKeyHex)).valid).toBe(false);
    expect((await verifyDsse(tampered, key.publicKeyHex)).statement.predicate.a).toBe(2);
    expect((await verifyDsse({ ...envelope, payloadType: 'text/plain' }, key.publicKeyHex)).valid).toBe(false);
    expect((await verifyDsse(envelope, (await generateKeyPair()).publicKeyHex)).valid).toBe(false);
    expect((await verifyDsse({ ...envelope, payload: '!!' }, key.publicKeyHex)).valid).toBe(false);
  });
});
