import { describe, expect, it } from 'vitest';
import { utf8 } from './bytes.js';
import { createTimestampAuthority, timestamp, verifyTimestamp } from './timestamp.js';

describe('timestamp', () => {
  it('stamps bytes at a given time and verifies', async () => {
    const tsa = await createTimestampAuthority('Test-TSA (fictief)');
    const token = await timestamp(tsa, utf8('handtekening'), '2025-12-15T09:30:00Z');
    expect(token.genTime).toBe('2025-12-15T09:30:00Z');
    expect(token.messageImprint.algoritme).toBe('SHA-256');
    expect(await verifyTimestamp(token, utf8('handtekening'), tsa.publicKeyHex)).toEqual({
      valid: true,
      genTime: '2025-12-15T09:30:00Z',
      reasons: [],
    });
  });

  it('fails for other bytes, a moved time or another TSA', async () => {
    const tsa = await createTimestampAuthority('Test-TSA (fictief)');
    const token = await timestamp(tsa, utf8('handtekening'), '2025-12-15T09:30:00Z');
    expect((await verifyTimestamp(token, utf8('andere'), tsa.publicKeyHex)).valid).toBe(false);
    expect((await verifyTimestamp({ ...token, genTime: '2024-01-01T00:00:00Z' }, utf8('handtekening'), tsa.publicKeyHex)).valid).toBe(false);
    const other = await createTimestampAuthority('Test-TSA (fictief)');
    expect((await verifyTimestamp(token, utf8('handtekening'), other.publicKeyHex)).valid).toBe(false);
    expect((await verifyTimestamp(null, utf8('handtekening'), tsa.publicKeyHex)).valid).toBe(false);
  });
});
