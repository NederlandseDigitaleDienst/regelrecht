import { describe, expect, it } from 'vitest';
import { generateKeyPair } from './keys.js';
import { createDemoCa, issueCertificate, verifyCertificate } from './pki.js';
import { SUBJECT } from './fixtures.js';

async function setup(overrides = {}) {
  const ca = await createDemoCa('Demo-CA Openbaar Bestuur (fictief)');
  const key = await generateKeyPair();
  const certificate = await issueCertificate(ca, {
    subject: SUBJECT,
    publicKeyHex: key.publicKeyHex,
    validFrom: '2025-01-01',
    validUntil: '2027-12-31',
    ...overrides,
  });
  return { ca, certificate };
}

describe('certificates', () => {
  it('accepts a certificate from the trusted CA within its validity', async () => {
    const { ca, certificate } = await setup();
    expect(certificate.fictief).toBe(true);
    expect(certificate.tbs.onderwerp.scope).toEqual({ gemeente_code: 'GM9999' });
    const r = await verifyCertificate(certificate, ca.certificate, '2026-03-01T10:00:00Z', { requiredUsage: 'vaststellen' });
    expect(r).toEqual({ valid: true, reasons: [] });
    // a bare end date covers the whole day
    expect((await verifyCertificate(certificate, ca.certificate, '2027-12-31T23:00:00Z')).valid).toBe(true);
  });

  it('rejects an expired or not yet valid certificate', async () => {
    const { ca, certificate } = await setup();
    const late = await verifyCertificate(certificate, ca.certificate, '2028-01-01T00:00:01Z');
    expect(late.valid).toBe(false);
    expect(late.reasons.join(' ')).toMatch(/niet geldig/);
    expect((await verifyCertificate(certificate, ca.certificate, '2024-12-31T12:00:00Z')).valid).toBe(false);
  });

  it('rejects a certificate from another CA', async () => {
    const { certificate } = await setup();
    const other = await createDemoCa('Demo-CA Openbaar Bestuur (fictief)');
    const r = await verifyCertificate(certificate, other.certificate, '2026-03-01T10:00:00Z');
    expect(r.valid).toBe(false);
    expect(r.reasons.join(' ')).toMatch(/handtekening op het certificaat/);
  });

  it('rejects a certificate without the required usage', async () => {
    const { ca, certificate } = await setup({ usage: ['ondertekenen-brieven'] });
    expect((await verifyCertificate(certificate, ca.certificate, '2026-03-01T10:00:00Z')).valid).toBe(true);
    const r = await verifyCertificate(certificate, ca.certificate, '2026-03-01T10:00:00Z', { requiredUsage: 'vaststellen' });
    expect(r.valid).toBe(false);
    expect(r.reasons).toEqual(["Het certificaat staat het gebruik 'vaststellen' niet toe."]);
  });

  it('rejects a certificate whose contents were changed after issuing', async () => {
    const { ca, certificate } = await setup();
    const changed = { ...certificate, tbs: { ...certificate.tbs, geldigTot: '2099-12-31' } };
    expect((await verifyCertificate(changed, ca.certificate, '2026-03-01T10:00:00Z')).valid).toBe(false);
  });
});
