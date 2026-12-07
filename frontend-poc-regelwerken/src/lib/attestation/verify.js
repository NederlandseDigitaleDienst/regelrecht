// Verification: five questions anyone can ask of a published vaststelling.
// Each question is answered on its own, so one broken layer turns only its own question
// red (and those that genuinely depend on it). `answer` is one Dutch sentence for the UI,
// also on failure: it says what does not hold.

import { fromBase64, sha256Hex, toHex, utf8 } from './bytes.js';
import { PAYLOAD_TYPE, readStatement, verifyDsse } from './dsse.js';
import { jcs } from './jcs.js';
import { buildManifest, digestFiles, hexFromRegulationHash, regelwerkName } from './manifest.js';
import { verifyCertificate } from './pki.js';
import { jsonSha256 } from './sign.js';
import { normalizeScope, PREDICATE_TYPE, STATEMENT_TYPE } from './statement.js';
import { within } from './time.js';
import { verifyTimestamp } from './timestamp.js';
import { leafHashOf, verifyInclusion, verifySignedTreeHead } from './transparency-log.js';

const QUESTIONS = {
  content: 'Is dit precies wat is vastgesteld?',
  statement: 'Wie heeft wat verklaard?',
  authority: 'Was de ondertekenaar bevoegd?',
  time: 'Wanneer is het ondertekend?',
  public: 'Staat het openbaar vastgelegd?',
  grounds: 'Waarop rust het?',
};

function formatMoment(iso, withTime = true) {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return String(iso);
  return new Intl.DateTimeFormat('nl-NL', {
    dateStyle: 'long',
    ...(withTime ? { timeStyle: 'short' } : {}),
    timeZone: 'Europe/Amsterdam',
  }).format(d);
}

function listNames(names) {
  if (names.length <= 1) return names.join('');
  return `${names.slice(0, -1).join(', ')} en ${names.at(-1)}`;
}

function scopeText(scope) {
  const parts = [];
  if (scope.gemeente_code) parts.push(`gemeente ${scope.gemeente_code}`);
  if (scope.waterschap_code) parts.push(`waterschap ${scope.waterschap_code}`);
  return parts.length ? parts.join(', ') : 'geen gebied vastgelegd';
}

const sameScope = (a, b) => jcs(normalizeScope(a)) === jcs(normalizeScope(b));

// --- 1. content -------------------------------------------------------------------------

async function checkContent({ files, bundle, statement }) {
  if (!statement) {
    return { ok: false, answer: 'Nee: de verklaring is onleesbaar, dus er is niets om de bestanden mee te vergelijken.', details: [] };
  }
  const computed = await digestFiles(files);
  const fromFiles = new Map(computed.map((e) => [regelwerkName(e), e]));
  const declared = new Map((statement.subject ?? []).map((s) => [s.name, s.digest?.sha256]));

  const changed = [];
  const missing = [];
  const extra = [];
  for (const [name, hex] of declared) {
    const e = fromFiles.get(name);
    if (!e) missing.push(name);
    else if (hexFromRegulationHash(e.regulation_hash) !== hex) changed.push(`${name} (${e.pad})`);
  }
  for (const name of fromFiles.keys()) if (!declared.has(name)) extra.push(name);

  const declaredManifest = statement.predicate?.manifest ?? {};
  const { digest: computedManifest } = await buildManifest(files);
  const bundledManifest = bundle.manifest ? await sha256Hex(jcs(bundle.manifest)) : null;
  const manifestOk = computedManifest === declaredManifest.sha256;

  const problems = [];
  if (changed.length) problems.push(`${listNames(changed)} ${changed.length === 1 ? 'wijkt' : 'wijken'} af van wat is vastgesteld`);
  if (missing.length) problems.push(`${listNames(missing)} ${missing.length === 1 ? 'is' : 'zijn'} vastgesteld maar ontbreekt hier`);
  if (extra.length) problems.push(`${listNames(extra)} ${extra.length === 1 ? 'staat' : 'staan'} hier maar is niet vastgesteld`);
  if (!problems.length && !manifestOk) problems.push('de regelwerken kloppen, maar het manifest (paden of schema’s) wijkt af van wat is vastgesteld');

  const ok = problems.length === 0;
  const answer = ok
    ? `Ja: alle ${computed.length} regelwerken zijn byte voor byte gelijk aan wat is vastgesteld.`
    : `Nee: ${problems.join('; ')}.`;

  const details = [
    { label: 'Regelwerken in de verklaring', value: String(declared.size) },
    { label: 'Regelwerken hier', value: String(computed.length) },
    { label: 'Manifest-hash (verklaard)', value: declaredManifest.sha256 ?? '—' },
    { label: 'Manifest-hash (berekend)', value: computedManifest },
    {
      label: 'Meegeleverd manifest',
      value: bundledManifest === declaredManifest.sha256 ? 'gelijk aan het verklaarde' : 'wijkt af van het verklaarde',
    },
    ...computed.map((e) => ({
      label: regelwerkName(e),
      value: `${e.regulation_hash}${changed.some((c) => c.startsWith(regelwerkName(e) + ' ')) ? ' (afwijkend)' : ''}`,
    })),
    ...missing.map((name) => ({ label: name, value: 'ontbreekt' })),
  ];
  return { ok, answer, details };
}

// --- 2. statement -----------------------------------------------------------------------

async function checkStatement({ bundle }) {
  const publicKeyHex = bundle.certificate?.tbs?.publicKeyHex;
  const { valid, statement } = await verifyDsse(bundle.envelope, publicKeyHex);
  const p = statement?.predicate ?? {};
  const problems = [];
  if (!valid) {
    problems.push(
      'de handtekening op de verklaring klopt niet met de sleutel uit het certificaat; de verklaring is na ondertekening gewijzigd of met een andere sleutel ondertekend',
    );
  }
  if (bundle.envelope?.payloadType !== PAYLOAD_TYPE) problems.push(`onverwacht payloadType ${bundle.envelope?.payloadType}`);
  if (statement && statement._type !== STATEMENT_TYPE) problems.push('de verklaring is geen in-toto Statement v1');
  if (statement && statement.predicateType !== PREDICATE_TYPE) problems.push(`onbekend soort verklaring ${statement.predicateType}`);
  if (!statement) problems.push('de verklaring is onleesbaar');

  const ok = problems.length === 0;
  const aantal = p.regelwerken?.length ?? 0;
  const answer = ok
    ? `Ja: ${p.bestuursorgaan?.naam} verklaart ${aantal} regelwerken vast te stellen als de machine-uitvoerbare uitleg die het bij de uitvoering hanteert (besluit ${p.besluit?.kenmerk} van ${formatMoment(p.besluit?.datum, false)}).`
    : `Nee: ${problems[0]}.`;

  const hybrid = bundle.hybrid ?? {};
  const details = [
    { label: 'Bestuursorgaan', value: `${p.bestuursorgaan?.naam ?? '—'} (OIN ${p.bestuursorgaan?.oin ?? '—'})` },
    { label: 'Ondertekenaar', value: p.ondertekenaar?.functie ?? '—' },
    { label: 'Soort besluit', value: 'vaststelling van regelwerken' },
    { label: 'Kenmerk', value: p.besluit?.kenmerk ?? '—' },
    { label: 'Datum besluit', value: p.besluit?.datum ?? '—' },
    { label: 'Verklaring', value: p.verklaring ?? '—' },
    { label: 'Aanvaarde markeringen', value: String(p.aanvaarde_markeringen?.length ?? 0) },
    { label: 'Handtekening', value: `Ed25519, sleutel ${bundle.envelope?.signatures?.[0]?.keyid ?? '—'}` },
    {
      label: `Post-quantumhandtekening (${hybrid.algorithm ?? 'ML-DSA-65'})`,
      value: hybrid.present ? 'aanwezig' : `ontbreekt: ${hybrid.reason ?? 'niet meegeleverd'}`,
    },
  ];
  return { ok, answer, details };
}

// --- 3. authority -----------------------------------------------------------------------

async function checkAuthority({ files, bundle, trust, statement }) {
  const cert = bundle.certificate;
  const subject = cert?.tbs?.onderwerp ?? {};
  // Judge the certificate at the time of signing, and only at a time that is itself proven:
  // a genTime taken from a token whose signature does not hold could be anything.
  const signature = bundle.envelope?.signatures?.length === 1 ? bundle.envelope.signatures[0].sig : null;
  const stamp = signature
    ? await verifyTimestamp(bundle.timestamp, fromBase64(signature), trust.tsaPublicKeyHex)
    : { valid: false, genTime: null };
  const moment = stamp.valid ? stamp.genTime : null;
  const problems = [];
  if (moment) {
    const { reasons } = await verifyCertificate(cert, trust.caCertificate, moment, { requiredUsage: 'vaststellen' });
    problems.push(...reasons);
  } else {
    problems.push('Het moment van ondertekenen is niet bewezen, dus of het certificaat toen geldig was ook niet.');
  }
  const organ = statement?.predicate?.bestuursorgaan;
  const signer = statement?.predicate?.ondertekenaar;

  if (!organ) {
    problems.push('De verklaring is onleesbaar, dus het bestuursorgaan is niet te vergelijken.');
  } else {
    if (subject.oin !== organ.oin || subject.organisatie !== organ.naam) {
      problems.push(`Het certificaat is van ${subject.organisatie} (OIN ${subject.oin}), de verklaring is van ${organ.naam} (OIN ${organ.oin}).`);
    }
    if (subject.functie !== signer?.functie) {
      problems.push(`Het certificaat is voor de functie ${subject.functie}, de verklaring noemt als ondertekenaar ${signer?.functie ?? 'niemand'}.`);
    }
    if (!sameScope(subject.scope, organ.scope)) {
      problems.push(`Het certificaat geldt voor ${scopeText(normalizeScope(subject.scope))}, de verklaring voor ${scopeText(normalizeScope(organ.scope))}.`);
    }
  }
  const certScope = normalizeScope(subject.scope);
  for (const f of files) {
    // Exact match: a regelwerk without an area is not 'anyone's'. It needs a certificate
    // without one, and a gemeente's certificate cannot establish it.
    const fileScope = normalizeScope(f.scope);
    if (!sameScope(fileScope, certScope)) {
      problems.push(`${regelwerkName(f)} hoort bij ${scopeText(fileScope)}, buiten het gebied van het certificaat (${scopeText(certScope)}).`);
    }
  }

  const ok = problems.length === 0;
  const answer = ok
    ? `Ja: het certificaat van ${subject.organisatie} (${subject.functie}) is uitgegeven door ${trust.caCertificate.tbs.onderwerp.organisatie} voor het vaststellen van regelwerken, en OIN, naam, functie en gebied kloppen. De handtekening geeft zelf geen bevoegdheid maar toont wie verklaart; de bevoegdheid volgt uit de grondslag van elk regelwerk.`
    : `Nee: ${problems[0].replace(/\.$/, '')}${problems.length > 1 ? ` (en nog ${problems.length - 1} bezwaar${problems.length > 2 ? 'en' : ''})` : ''}.`;

  const details = [
    { label: 'Certificaathouder', value: `${subject.organisatie ?? '—'} (OIN ${subject.oin ?? '—'})` },
    { label: 'Functie', value: subject.functie ?? '—' },
    { label: 'Gebied', value: scopeText(certScope) },
    { label: 'Uitgever', value: `${cert?.tbs?.uitgever ?? '—'} (fictieve demo-CA; in productie PKIoverheid of gekwalificeerd eIDAS)` },
    { label: 'Geldig', value: `${cert?.tbs?.geldigVan ?? '—'} tot ${cert?.tbs?.geldigTot ?? '—'}, getoetst op ${moment ?? 'een onbewezen moment'}` },
    { label: 'Gebruik', value: (cert?.tbs?.gebruik ?? []).join(', ') || '—' },
    ...(statement?.predicate?.regelwerken ?? []).map((r) => ({
      label: `Grondslag ${regelwerkName(r)}`,
      value:
        [
          (r.legal_basis ?? []).map((b) => `${b.law_id} art. ${b.article}`).join('; '),
          r.bron_vastgesteld_door ? `bron vastgesteld door ${r.bron_vastgesteld_door}` : '',
        ]
          .filter(Boolean)
          .join(' — ') || '—',
    })),
    ...problems.slice(1).map((p) => ({ label: 'Ook', value: p })),
  ];
  return { ok, answer, details };
}

// --- 4. time ----------------------------------------------------------------------------

async function checkTime({ bundle, trust }) {
  const token = bundle.timestamp;
  if (bundle.envelope?.signatures?.length !== 1) {
    return { ok: false, answer: 'Nee: de verklaring hoort precies één handtekening te dragen, en het tijdstempel hoort bij die ene.', details: [] };
  }
  const signatureBytes = fromBase64(bundle.envelope.signatures[0].sig);
  const { valid, genTime, reasons } = await verifyTimestamp(token, signatureBytes, trust.tsaPublicKeyHex);
  const problems = [...reasons];
  const tbs = bundle.certificate?.tbs ?? {};
  if (valid && !within(genTime, tbs.geldigVan, tbs.geldigTot)) {
    problems.push(`Op ${formatMoment(genTime)} was het certificaat niet geldig (geldig van ${tbs.geldigVan} tot ${tbs.geldigTot}).`);
  }
  const ok = problems.length === 0;
  const answer = ok
    ? `Op ${formatMoment(genTime)}, volgens ${token.tsa}; het certificaat was toen geldig.`
    : `Nee: ${problems[0].replace(/\.$/, '')}.`;
  const details = [
    { label: 'Tijdstempeldienst', value: token?.tsa ?? '—' },
    { label: 'Tijd', value: genTime ?? '—' },
    { label: 'Gestempeld', value: `SHA-256 van de handtekening: ${token?.messageImprint?.hash ?? '—'}` },
    { label: 'Formaat', value: token?.formaat ?? '—' },
    { label: 'Datum besluit', value: readStatement(bundle.envelope)?.predicate?.besluit?.datum ?? '—' },
  ];
  return { ok, answer, details };
}

// --- 5. public --------------------------------------------------------------------------

async function checkPublic({ bundle, trust, log, statement }) {
  const le = bundle.logEntry ?? {};
  const sth = le.signedTreeHead ?? {};
  const entry = {
    soort: 'vaststelling',
    subject: statement?.subject,
    envelopeSha256: await jsonSha256(bundle.envelope),
    certificaatSha256: await jsonSha256(bundle.certificate),
    tijdstempelSha256: await jsonSha256(bundle.timestamp),
  };
  const leafHash = toHex(await leafHashOf(utf8(jcs(entry))));
  const problems = [];

  if (leafHash !== le.leafHash) {
    const differing = ['envelopeSha256', 'certificaatSha256', 'tijdstempelSha256', 'subject']
      .filter((k) => jcs(entry[k] ?? null) !== jcs(le.entry?.[k] ?? null))
      .map((k) => ({ envelopeSha256: 'de verklaring', certificaatSha256: 'het certificaat', tijdstempelSha256: 'het tijdstempel', subject: 'de regelwerken' })[k]);
    problems.push(
      differing.length
        ? `De logvermelding hoort bij een andere versie van ${listNames(differing)}.`
        : 'De logvermelding hoort niet bij deze bundel.',
    );
  }
  if (!(await verifySignedTreeHead(sth, trust.logPublicKeyHex))) {
    problems.push('De boomkop in de bundel is niet door het vertrouwde log ondertekend.');
  }
  if (!(await verifyInclusion({ leafHash, index: le.index, treeSize: sth.grootte, proof: le.proof ?? [], rootHash: sth.wortel }))) {
    problems.push('Het inclusiebewijs past niet bij de boomkop in de bundel.');
  }

  let current = null;
  if (log) {
    current = await log.signedTreeHead();
    if (!(await verifySignedTreeHead(current, trust.logPublicKeyHex))) {
      problems.push('De actuele boomkop is niet door het vertrouwde log ondertekend.');
    } else if (!(Number.isInteger(le.index) && le.index < current.grootte)) {
      problems.push(`Het log heeft geen vermelding ${le.index}.`);
    } else {
      const proof = await log.inclusionProof(le.index, current.grootte);
      if (!(await verifyInclusion({ leafHash, index: le.index, treeSize: current.grootte, proof, rootHash: current.wortel }))) {
        problems.push(`Vermelding ${le.index} in het actuele log is een andere dan deze bundel.`);
      }
    }
  }

  const ok = problems.length === 0;
  const answer = ok
    ? `Ja: als vermelding ${le.index} in ${le.log ?? sth.log}, aantoonbaar opgenomen in de ondertekende boomkop van ${sth.grootte} vermeldingen${current ? ` en in de actuele boomkop van ${current.grootte}` : ''}.`
    : `Nee: ${problems[0].replace(/\.$/, '')}.`;
  const details = [
    { label: 'Log', value: le.log ?? sth.log ?? '—' },
    { label: 'Vermelding', value: String(le.index) },
    { label: 'Bladhash (berekend)', value: leafHash },
    { label: 'Boomkop in de bundel', value: `${sth.grootte} vermeldingen, wortel ${sth.wortel}, ${sth.tijd}` },
    { label: 'Inclusiebewijs', value: `${(le.proof ?? []).length} hashes` },
    {
      label: 'Actuele boomkop',
      value: current ? `${current.grootte} vermeldingen, wortel ${current.wortel}` : 'niet opgevraagd (geen log meegegeven)',
    },
    {
      label: 'Consistentiebewijs',
      value: 'niet gecontroleerd: dat de actuele boom de oudere boomkop voortzet (RFC 9162 §2.1.4) is in deze demo vereenvoudigd weggelaten',
    },
    ...problems.slice(1).map((p) => ({ label: 'Ook', value: p })),
  ];
  return { ok, answer, details };
}

// --- 6. grounds -------------------------------------------------------------------------

/**
 * Only for a statement that names a closed round. Checks that the round manifest in the
 * bundle is the one signed, that it drove exactly the regelwerken signed, and that every
 * scenario was green. When the caller can drive rounds (`rerun`), it drives the round again
 * on the given files and scenarios and compares manifests; only then does the answer speak of
 * "these bytes". Open blind spots do not make the grounds false; they are said, as a warning.
 *
 * rerun({ files, features, round }) resolves to { digest } or { skipped: reason }.
 */
async function checkGrounds({ bundle, statement, features, rerun, files }) {
  const v = statement?.predicate?.validatie;
  const round = bundle.ronde;
  const problems = [];
  if (!round) problems.push('De bundel draagt het manifest van de ronde niet.');
  const digest = round ? await sha256Hex(utf8(jcs(round))) : null;
  if (round && digest !== v.rondemanifest_sha256) {
    problems.push('Het manifest van de ronde in de bundel is niet het manifest dat is ondertekend.');
  }
  if (round) {
    const signed = new Set((statement.subject ?? []).map((s) => `${s.name}|sha256:${s.digest?.sha256}`));
    const driven = new Set((round.regelwerken ?? []).map((r) => `${r.name}|${r.regulation_hash}`));
    const same = signed.size === driven.size && [...signed].every((x) => driven.has(x));
    if (!same) problems.push('De ronde reed op andere regelwerken dan er zijn vastgesteld.');
    const red = (round.scenarios ?? []).filter((s) => s.uitkomst !== 'groen');
    if (red.length) problems.push(`${red.length} scenario('s) waren rood: ${red.map((s) => s.naam).join('; ')}.`);
  }
  const open = round?.dekking?.blinde_vlekken ?? [];
  const questions = (round?.relaties?.bevindingen ?? []).filter((f) => f.gewicht === 'vraag');

  let driven = null; // 'same' | 'skipped' | null
  let rerunNote = 'er is geen engine meegegeven';
  if (round && rerun && !problems.length) {
    try {
      const again = await rerun({ files, features, round });
      if (again.skipped) {
        driven = 'skipped';
        rerunNote = again.skipped;
      } else if (again.digest !== v.rondemanifest_sha256) {
        problems.push('Opnieuw gereden op deze bestanden geeft de ronde een ander manifest dan bij het vaststellen.');
        rerunNote = 'opnieuw gereden: een ander manifest';
      } else {
        driven = 'same';
        rerunNote = 'opnieuw gereden in deze browser: hetzelfde manifest';
      }
    } catch (e) {
      problems.push(`De ronde kon niet opnieuw worden gereden: ${e?.message ?? e}`);
      rerunNote = 'opnieuw rijden mislukte';
    }
  }

  const ok = problems.length === 0;
  const scenarios = round?.scenarios ?? [];
  const spots = open.length
    ? `, met ${open.length} open blinde ${open.length === 1 ? 'vlek' : 'vlekken'}: delen die geen scenario toetst`
    : ', zonder open blinde vlekken';
  const asked = questions.length
    ? `, en ${questions.length} open ${questions.length === 1 ? 'rechtsvraag' : 'rechtsvragen'}`
    : '';
  let answer;
  if (!ok) answer = `Nee: ${problems[0].replace(/\.$/, '')}.`;
  else if (driven === 'same') {
    answer = `Op ronde ${v.ronde} van de testbaan, opnieuw gereden in je browser op precies deze bytes: ${scenarios.length} van ${scenarios.length} scenario's groen${spots}${asked}.`;
  } else {
    answer = `Volgens het ondertekende manifest op ronde ${v.ronde} van de testbaan: ${scenarios.length} van ${scenarios.length} scenario's groen${spots}${asked}. Niet opnieuw gereden: ${rerunNote}.`;
  }
  const details = [
    { label: 'Ronde', value: String(v.ronde) },
    { label: 'Manifest van de ronde', value: v.rondemanifest_sha256 },
    { label: "Scenario's", value: `${v.scenarios.groen} van ${v.scenarios.totaal} groen` },
    { label: 'Blinde vlekken open', value: String(v.blinde_vlekken) },
    { label: 'Open rechtsvragen', value: String(v.open_rechtsvragen ?? 0) },
    { label: 'Bewust zonder logica', value: String(v.vastgelegde_keuzes) },
    { label: 'Aanvaarde markeringen', value: String(v.aanvaarde_markeringen ?? 0) },
    { label: 'Engine', value: round?.engine ?? '—' },
    { label: 'Opnieuw gereden', value: rerunNote },
    ...problems.slice(1).map((p) => ({ label: 'Ook', value: p })),
  ];
  return { ok, warning: ok && (open.length > 0 || questions.length > 0 || driven !== 'same'), answer, details };
}

// --- all six ----------------------------------------------------------------------------

const CHECKS = [
  ['content', checkContent],
  ['statement', checkStatement],
  ['authority', checkAuthority],
  ['time', checkTime],
  ['public', checkPublic],
];

/**
 * Verify a bundle against the files and the trust anchors:
 * { files:[{ path, content, id, valid_from, scope? }], bundle, trust:{ caCertificate,
 *   tsaPublicKeyHex, logPublicKeyHex }, log?, features?, rerun? } -> { authentic, questions }.
 *
 * A statement that names a closed round gets a sixth question. `features` are the scenario
 * files ([{ path, content }]); `rerun` drives the round again and resolves to its manifest
 * digest. Without them the round is checked as signed, but not driven again.
 */
export async function verifyBundle({ files, bundle, trust, log, features, rerun }) {
  const statement = readStatement(bundle?.envelope ?? {});
  const questions = [];
  const checks = statement?.predicate?.validatie ? [...CHECKS, ['grounds', checkGrounds]] : CHECKS;
  for (const [id, check] of checks) {
    let outcome;
    try {
      outcome = await check({ files, bundle, trust, log, statement, features, rerun });
    } catch (e) {
      outcome = { ok: false, answer: `Nee: dit kon niet worden gecontroleerd (${e.message}).`, details: [] };
    }
    questions.push({ id, question: QUESTIONS[id], ...outcome });
  }
  // Authentic is the first five: is this exactly what the competent body established. The
  // sixth says what that rests on; it is reported apart, so a weakly grounded vaststelling is
  // not called false, and a well grounded one is not called true when its bytes changed.
  const grounds = questions.find((q) => q.id === 'grounds') ?? null;
  return {
    authentic: questions.filter((q) => q.id !== 'grounds').every((q) => q.ok),
    grounded: grounds ? grounds.ok : null,
    questions,
    // The name to show is the one in the signed statement, not one from outside the bundle.
    declaredBy: statement?.predicate?.bestuursorgaan?.naam ?? null,
  };
}
