import { describe, expect, it } from 'vitest';
import { fromBase64, fromUtf8, toBase64, utf8 } from './bytes.js';
import { generateKeyPair } from './keys.js';
import { issueCertificate } from './pki.js';
import { createDemoInfrastructure, sign, signStepwise } from './sign.js';
import { verifyBundle } from './verify.js';
import { exampleBesluit, exampleFiles, SUBJECT, VASTSTELLING } from './fixtures.js';

const SIGNED_AT = '2025-12-15T09:30:00Z';

async function setup({ subject = SUBJECT, validUntil = '2027-12-31', usage } = {}) {
  const infra = await createDemoInfrastructure();
  const key = await generateKeyPair();
  const certificate = await issueCertificate(infra.ca, {
    subject,
    publicKeyHex: key.publicKeyHex,
    validFrom: '2025-01-01',
    validUntil,
    ...(usage ? { usage } : {}),
  });
  const files = exampleFiles();
  const args = {
    vaststelling: VASTSTELLING,
    files,
    besluit: exampleBesluit(),
    key,
    certificate,
    tsa: infra.tsa,
    log: infra.log,
    timeIso: SIGNED_AT,
  };
  return { infra, key, certificate, files, args };
}

function status(result) {
  return Object.fromEntries(result.questions.map((q) => [q.id, q.ok]));
}

const ALL_GREEN = { content: true, statement: true, authority: true, time: true, public: true };

describe('signStepwise', () => {
  it('yields the layers in order and returns the bundle', async () => {
    const { args } = await setup();
    const steps = [];
    const it = signStepwise(args);
    let next = await it.next();
    while (!next.done) {
      steps.push(next.value);
      next = await it.next();
    }
    expect(steps.map((s) => s.step)).toEqual(['digests', 'manifest', 'statement', 'signature', 'certificate', 'timestamp', 'log']);
    for (const s of steps) {
      expect(typeof s.title).toBe('string');
      expect(s.question).toMatch(/\?$/);
    }
    expect(steps[3].result.hybrid).toMatchObject({ algorithm: 'ML-DSA-65', present: false });
    const bundle = next.value;
    expect(Object.keys(bundle)).toEqual(
      expect.arrayContaining(['vaststelling', 'manifest', 'envelope', 'certificate', 'timestamp', 'logEntry', 'hybrid']),
    );
    expect(bundle.vaststelling).toEqual({ slug: VASTSTELLING.slug });
    expect(bundle.logEntry.entry.soort).toBe('vaststelling');
    expect(bundle.timestamp.genTime).toBe(SIGNED_AT);
  });
});

describe('verifyBundle', () => {
  it('answers all five questions with yes for an untouched bundle', async () => {
    const { infra, args, files } = await setup();
    const bundle = await sign(args);
    const result = await verifyBundle({ files, bundle, trust: infra.trust, log: infra.log });
    expect(status(result)).toEqual(ALL_GREEN);
    expect(result.authentic).toBe(true);
    expect(result.questions.map((q) => q.question)).toEqual([
      'Is dit precies wat is vastgesteld?',
      'Wie heeft wat verklaard?',
      'Was de ondertekenaar bevoegd?',
      'Wanneer is het ondertekend?',
      'Staat het openbaar vastgelegd?',
    ]);
    const byId = Object.fromEntries(result.questions.map((q) => [q.id, q]));
    expect(byId.statement.answer).toContain('Testgemeente');
    expect(byId.statement.answer).toContain('TEST-2025-0001');
    expect(byId.authority.answer).toContain('geen bevoegdheid');
    expect(byId.public.details.find((d) => d.label === 'Consistentiebewijs').value).toMatch(/niet gecontroleerd/);
    for (const q of result.questions) for (const d of q.details) expect(typeof d.value).toBe('string');
  });

  it('still verifies without the live log, and after later log entries', async () => {
    const { infra, args, files } = await setup();
    const bundle = await sign(args);
    await infra.log.append({ soort: 'vaststelling', subject: [] });
    await infra.log.append({ soort: 'intrekking', subject: [] });
    expect(status(await verifyBundle({ files, bundle, trust: infra.trust }))).toEqual(ALL_GREEN);
    expect(status(await verifyBundle({ files, bundle, trust: infra.trust, log: infra.log }))).toEqual(ALL_GREEN);
  });

  it('turns only content red when one character in one file changes, and names that regelwerk', async () => {
    const { infra, args, files } = await setup();
    const bundle = await sign(args);
    const changed = files.map((f, i) => (i === 1 ? { ...f, content: f.content.replace('110', '111') } : f));
    const result = await verifyBundle({ files: changed, bundle, trust: infra.trust, log: infra.log });
    expect(status(result)).toEqual({ ...ALL_GREEN, content: false });
    expect(result.authentic).toBe(false);
    const content = result.questions[0];
    expect(content.answer).toContain('regelwerk:test_verordening_voorbeeld@2026-01-01');
    expect(content.answer).not.toContain('@2025-01-01');
  });

  it('names a regelwerk that is missing or was not established', async () => {
    const { infra, args, files } = await setup();
    const bundle = await sign(args);
    const missing = await verifyBundle({ files: files.slice(0, 2), bundle, trust: infra.trust });
    expect(status(missing)).toEqual({ ...ALL_GREEN, content: false });
    expect(missing.questions[0].answer).toContain('regelwerk:test_beleidsregel_voorbeeld@2025-07-01');
    expect(missing.questions[0].answer).toContain('ontbreekt');

    const extraFile = { ...files[2], id: 'test_extra_voorbeeld', path: 'test_extra_voorbeeld/2025-07-01.yaml' };
    const extra = await verifyBundle({ files: [...files, extraFile], bundle, trust: infra.trust });
    expect(status(extra)).toEqual({ ...ALL_GREEN, content: false });
    expect(extra.questions[0].answer).toContain('regelwerk:test_extra_voorbeeld@2025-07-01');
    expect(extra.questions[0].answer).toContain('niet vastgesteld');
  });

  it('turns authority red for a certificate of another body', async () => {
    const other = { ...SUBJECT, organisatie: 'College van Andergemeente (fictief)', oin: '00000001000000000888' };
    const { infra, args, files } = await setup({ subject: other });
    const bundle = await sign(args);
    const result = await verifyBundle({ files, bundle, trust: infra.trust, log: infra.log });
    expect(status(result)).toEqual({ ...ALL_GREEN, authority: false });
    expect(result.questions[2].answer).toContain('00000001000000000888');
  });

  it('turns authority red for a certificate covering another municipality', async () => {
    const elsewhere = { ...SUBJECT, scope: { gemeente_code: 'GM8888' } };
    const { infra, args, files } = await setup({ subject: elsewhere });
    const bundle = await sign(args);
    const result = await verifyBundle({ files, bundle, trust: infra.trust });
    expect(status(result)).toEqual({ ...ALL_GREEN, authority: false });
    expect(result.questions[2].answer).toContain('GM8888');
  });

  it('turns authority red for a regelwerk of another municipality', async () => {
    const { infra, args, files } = await setup();
    const bundle = await sign(args);
    const outside = files.map((f, i) => (i === 0 ? { ...f, scope: { gemeente_code: 'GM7777' } } : f));
    const result = await verifyBundle({ files: outside, bundle, trust: infra.trust });
    expect(status(result)).toEqual({ ...ALL_GREEN, authority: false });
    expect(result.questions[2].answer).toContain('regelwerk:test_verordening_voorbeeld@2025-01-01');
  });

  it('turns authority red when the certificate does not allow vaststellen', async () => {
    const { infra, args, files } = await setup({ usage: ['ondertekenen-brieven'] });
    const bundle = await sign(args);
    const result = await verifyBundle({ files, bundle, trust: infra.trust });
    expect(status(result)).toEqual({ ...ALL_GREEN, authority: false });
    expect(result.questions[2].answer).toContain('vaststellen');
  });

  it('turns authority red for a certificate from an untrusted CA', async () => {
    const { args, files } = await setup();
    const bundle = await sign(args);
    const stranger = await createDemoInfrastructure();
    const trust = { ...stranger.trust, tsaPublicKeyHex: args.tsa.publicKeyHex, logPublicKeyHex: args.log.publicKeyHex };
    expect(status(await verifyBundle({ files, bundle, trust }))).toEqual({ ...ALL_GREEN, authority: false });
  });

  it('turns authority and time red when the certificate had expired at signing', async () => {
    const { infra, args, files } = await setup({ validUntil: '2025-06-30' });
    const bundle = await sign(args);
    const result = await verifyBundle({ files, bundle, trust: infra.trust });
    expect(status(result)).toEqual({ ...ALL_GREEN, authority: false, time: false });
  });

  it('turns statement red when the statement was changed after signing', async () => {
    const { infra, args, files } = await setup();
    const bundle = await sign(args);
    const text = fromUtf8(fromBase64(bundle.envelope.payload)).replace('TEST-2025-0001', 'TEST-2025-0002');
    const forged = { ...bundle, envelope: { ...bundle.envelope, payload: toBase64(utf8(text)) } };
    const result = await verifyBundle({ files, bundle: forged, trust: infra.trust, log: infra.log });
    expect(status(result).statement).toBe(false);
    expect(status(result).content).toBe(true);
    // the log recorded the original envelope
    expect(status(result).public).toBe(false);
  });

  it('turns time red for a timestamp moved after the fact or from another TSA', async () => {
    const { infra, args, files } = await setup();
    const bundle = await sign(args);
    const moved = { ...bundle, timestamp: { ...bundle.timestamp, genTime: '2025-11-01T00:00:00Z' } };
    const r1 = await verifyBundle({ files, bundle: moved, trust: infra.trust });
    expect(status(r1).time).toBe(false);
    const r2 = await verifyBundle({ files, bundle, trust: { ...infra.trust, tsaPublicKeyHex: (await generateKeyPair()).publicKeyHex } });
    // Authority is judged at the proven time, so an unproven time takes it down too.
    expect(status(r2)).toEqual({ ...ALL_GREEN, time: false, authority: false });
  });

  it('rejects a second signature, so an old timestamp cannot vouch for a new one', async () => {
    const { infra, args, files, key } = await setup();
    const bundle = await sign(args);
    const extra = { keyid: key.keyid, sig: bundle.envelope.signatures[0].sig };
    const doubled = { ...bundle, envelope: { ...bundle.envelope, signatures: [bundle.envelope.signatures[0], extra] } };
    const result = await verifyBundle({ files, bundle: doubled, trust: infra.trust });
    expect(status(result).statement).toBe(false);
    expect(status(result).time).toBe(false);
  });

  it('turns authority red when the certificate names another body or function under the same OIN', async () => {
    const council = { ...SUBJECT, organisatie: 'Gemeenteraad van Testgemeente (fictief)' };
    const s1 = await setup({ subject: council });
    const r1 = await verifyBundle({ files: s1.files, bundle: await sign(s1.args), trust: s1.infra.trust });
    expect(status(r1)).toEqual({ ...ALL_GREEN, authority: false });

    const alderman = { ...SUBJECT, functie: 'wethouder' };
    const s2 = await setup({ subject: alderman });
    const r2 = await verifyBundle({ files: s2.files, bundle: await sign(s2.args), trust: s2.infra.trust });
    expect(status(r2)).toEqual({ ...ALL_GREEN, authority: false });
    expect(r2.questions[2].answer).toContain('wethouder');
  });

  it('turns authority red for a regelwerk without an area under a certificate with one', async () => {
    const { infra, args } = await setup();
    const unscoped = args.files.map((f, i) => (i === 0 ? { ...f, scope: {} } : f));
    const bundle = await sign({ ...args, files: unscoped });
    const result = await verifyBundle({ files: unscoped, bundle, trust: infra.trust });
    expect(status(result)).toEqual({ ...ALL_GREEN, authority: false });
  });

  it('does not judge an expired certificate at a genTime moved back into its validity', async () => {
    const { infra, args, files } = await setup({ validUntil: '2025-06-30' });
    const bundle = await sign(args);
    const moved = { ...bundle, timestamp: { ...bundle.timestamp, genTime: '2025-03-01T00:00:00Z' } };
    const result = await verifyBundle({ files, bundle: moved, trust: infra.trust });
    expect(status(result).authority).toBe(false);
    expect(status(result).time).toBe(false);
  });

  it('takes the name to show from the signed statement', async () => {
    const { infra, args, files } = await setup();
    const result = await verifyBundle({ files, bundle: await sign(args), trust: infra.trust });
    expect(result.declaredBy).toBe(SUBJECT.organisatie);
  });

  it('turns public red for a broken proof, a foreign log key or a rewritten log', async () => {
    const { infra, args, files } = await setup();
    const bundle = await sign(args);
    await infra.log.append({ soort: 'vaststelling', subject: [] });
    const broken = { ...bundle, logEntry: { ...bundle.logEntry, proof: ['00'.repeat(32)] } };
    expect(status(await verifyBundle({ files, bundle: broken, trust: infra.trust }))).toEqual({ ...ALL_GREEN, public: false });

    const foreign = { ...infra.trust, logPublicKeyHex: (await generateKeyPair()).publicKeyHex };
    expect(status(await verifyBundle({ files, bundle, trust: foreign }))).toEqual({ ...ALL_GREEN, public: false });

    // a log that shows another entry at this index (the same key, so a split view)
    const { TransparencyLog } = await import('./transparency-log.js');
    const rewritten = new TransparencyLog(infra.log.name, infra.log.key);
    await rewritten.append({ soort: 'vaststelling', subject: [] });
    const result = await verifyBundle({ files, bundle, trust: infra.trust, log: rewritten });
    expect(status(result)).toEqual({ ...ALL_GREEN, public: false });
  });

  it('does not throw on a malformed bundle', async () => {
    const { infra, files } = await setup();
    const result = await verifyBundle({ files, bundle: { envelope: { payload: '!!', signatures: [] } }, trust: infra.trust });
    expect(result.authentic).toBe(false);
    expect(result.questions).toHaveLength(5);
    for (const q of result.questions) expect(q.answer).toMatch(/^Nee/);
  });
});
