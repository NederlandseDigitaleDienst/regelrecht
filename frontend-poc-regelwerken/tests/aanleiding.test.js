// A beschikking comes about on an application, when a submission in the regelwerken requests it
// (RFC-045), or without one. The test track flags a beschikking without a submission whose text
// speaks of an application. These tests need no engine: the check reads only the regelwerken.
import { readFileSync, readdirSync } from 'node:fs';
import { resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import * as yaml from 'js-yaml';
import { coverage } from '../src/testbaan/coverage.js';

const law = (id, articles) => ({ content: yaml.dump({ $id: id, articles }) });
const besluit = (number, { text = 'Het college verleent ontheffing.', extra = [], output = { name: 'ontheffing', type: 'boolean' } } = {}) => ({
  number,
  text: `**Besluit**\n\n${text}`,
  machine_readable: {
    execution: {
      produces: extra.length ? [...extra, { type: 'BESCHIKKING', outputs: [output.name] }] : { legal_character: 'BESCHIKKING', decision_type: 'TOEKENNING' },
      output: [output],
      actions: [{ output: output.name, value: true }],
    },
  },
});
const tekst = (number, text, title = 'Artikel') => ({ number, text: `**${title}**\n\n${text}` });
const indienen = (number, item) => ({ number, text: '**Indienen**\n\nEen verzoek wordt schriftelijk ingediend.', machine_readable: { execution: { produces: [item] } } });
const spots = (files) => coverage(files, []).blindSpots.filter((b) => b.kind === 'aanvraag-ontbreekt');
const keys = (files) => spots(files).map((b) => `${b.law}#${b.article}`);

describe('a beschikking without a submission', () => {
  it('is taken without application when the text speaks of none', () => {
    const files = [law('demo_verordening', [besluit('3')])];
    expect(spots(files)).toEqual([]);
    expect(coverage(files, []).beschikkingen).toEqual([{ law: 'demo_verordening', article: '3', what: 'Besluit', requestedBy: [] }]);
  });

  it('is flagged when its own text speaks of an application', () => {
    expect(spots([law('demo_verordening', [besluit('3', { text: 'Het college verleent op verzoek ontheffing.' })])])).toEqual([
      { kind: 'aanvraag-ontbreekt', law: 'demo_verordening', article: '3', what: 'Besluit: de tekst spreekt van "verzoek"' },
    ]);
  });

  it('is flagged when an article of its regelwerk about the application speaks of one', () => {
    const files = [law('demo_verordening', [besluit('3'), tekst('4', 'Een aanvraag wordt binnen drie maanden ingediend.', 'Aanvraag')])];
    expect(spots(files)).toEqual([{ kind: 'aanvraag-ontbreekt', law: 'demo_verordening', article: '3', what: 'Besluit: artikel 4 spreekt van "aanvraag"' }]);
  });

  it('is not flagged for a mere mention elsewhere in its regelwerk', () => {
    expect(keys([law('demo_verordening', [besluit('3'), tekst('1', 'aanvraag: een verzoek om een besluit.', 'Begripsbepalingen')])])).toEqual([]);
  });

  it('is flagged when an article it reads speaks of an application', () => {
    const besluitDat = besluit('3');
    besluitDat.machine_readable.execution.input = [{ name: 'datum', source: { regulation: 'demo_besluit', output: 'ingangsdatum' } }];
    const ingang = { number: '4', text: '**Ingang**\n\nMet ingang van de maand waarin deze is aangevraagd.', machine_readable: { execution: { output: [{ name: 'ingangsdatum', type: 'date' }], actions: [] } } };
    expect(spots([law('demo_verordening', [besluitDat]), law('demo_besluit', [ingang])])).toEqual([
      { kind: 'aanvraag-ontbreekt', law: 'demo_verordening', article: '3', what: 'Besluit: demo_besluit, artikel 4 spreekt van "aangevraagd"' },
    ]);
  });

  it('reads any inflection, case ignored', () => {
    for (const text of ['De aanvrager verstrekt de gegevens.', 'Wat is aangevraagd, wordt beoordeeld.', 'Verzoeken worden schriftelijk gedaan.', 'Op Verzoek of op verzoek.']) {
      expect(keys([law('demo_verordening', [besluit('3', { text })])]), text).toEqual(['demo_verordening#3']);
    }
  });

  it('is not flagged for an article of another regelwerk', () => {
    expect(keys([law('demo_verordening', [besluit('3')]), law('demo_ander', [tekst('1', 'Een aanvraag wordt ingediend.')])])).toEqual([]);
  });
});

describe('a submission', () => {
  it('in the same article covers the beschikking (RFC-045)', () => {
    const aanvraag = { type: 'AANVRAAG', requests: 'demo_verordening#3', parameters: ['bsn'] };
    const files = [law('demo_verordening', [besluit('3', { text: 'Op aanvraag.', extra: [aanvraag] })])];
    expect(spots(files)).toEqual([]);
    expect(coverage(files, []).beschikkingen[0].requestedBy).toEqual(['demo_verordening#3']);
  });

  it('in another article covers the beschikking, and that article no longer counts as a signal', () => {
    const files = [law('demo_verordening', [besluit('3'), indienen('5', { type: 'AANVRAAG', requests: 'demo_verordening#3' })])];
    expect(spots(files)).toEqual([]);
    expect(coverage(files, []).beschikkingen[0].requestedBy).toEqual(['demo_verordening#5']);
  });

  it('of any kind covers it: objection and appeal too', () => {
    for (const type of ['BEZWAAR', 'BEROEP']) {
      const files = [law('demo_verordening', [besluit('3', { text: 'Op verzoek.' })]), law('demo_awb', [indienen('1', { type, requests: 'demo_verordening#3' })])];
      expect(spots(files), type).toEqual([]);
    }
  });

  it('in the object form covers the beschikking of its own article', () => {
    const art = besluit('3', { text: 'Op aanvraag.' });
    art.machine_readable.execution.produces = { legal_character: 'BESCHIKKING', submission: { kind: 'AANVRAAG' } };
    expect(spots([law('demo_verordening', [art])])).toEqual([]);
  });

  it('for another article does not cover it', () => {
    const files = [law('demo_verordening', [besluit('3', { text: 'Op aanvraag.' }), indienen('5', { type: 'AANVRAAG', requests: 'demo_verordening#4' })])];
    expect(keys(files)).toEqual(['demo_verordening#3']);
  });
});

describe('which articles count, as in casus.rs', () => {
  it('not an article whose decision another article reads', () => {
    const lezer = {
      number: '9',
      text: '**Lezer**',
      machine_readable: { execution: { input: [{ name: 'ontheffing', source: { regulation: 'demo_verordening', output: 'ontheffing' } }], output: [{ name: 'x', type: 'boolean' }] } },
    };
    const files = [law('demo_verordening', [besluit('3', { text: 'Op aanvraag.' })]), law('demo_lezer', [lezer])];
    expect(spots(files)).toEqual([]);
    expect(coverage(files, []).beschikkingen).toEqual([]);
  });

  it('not an article that takes a decision in turn', () => {
    expect(spots([law('demo_verordening', [besluit('3', { text: 'Op aanvraag.', output: { name: 'beslissing', type: 'decision' } })])])).toEqual([]);
  });
});

describe('the test corpus', () => {
  const corpus = resolve(import.meta.dirname, '../../corpus-poc/regelwerken');
  const filesOf = (slug, nummer) => {
    const dir = resolve(corpus, slug);
    const pakket = yaml.load(readFileSync(resolve(dir, 'pakket.yaml'), 'utf8'));
    const round = nummer ? pakket.rondes.find((r) => r.nummer === nummer) : (pakket.rondes ?? [{ nummer: 1 }]).at(-1);
    return pakket.regelwerken.map((r) => ({ content: readFileSync(resolve(dir, round.regels?.[r.id] ?? r.pad), 'utf8') }));
  };
  // What the last round of each package flags. Lage Weiden regulates the application outside
  // its regelwerken (Uitvoeringsregeling Invorderingswet 1990, article 7), and Rivierland names
  // it only in its definitions, so the signal misses both.
  const expected = {
    'lage-weiden-kwijtschelding': [],
    'ommerkerk-kwijtschelding': ['demo_verordening_kwijtschelding_ommerkerk#4'],
    'rivierland-bijzondere-bijstand': [],
    'vlietdorp-hondenbelasting': ['demo_beleidsregel_hondenbelasting_vlietdorp#1'],
    'vlietdorp-kwijtschelding': [],
  };
  for (const slug of readdirSync(corpus)) {
    it(`${slug}: the last round flags only the expected beschikkingen`, () => {
      expect(keys(filesOf(slug))).toEqual(expected[slug]);
    });
  }

  it('vlietdorp-kwijtschelding: round 2 lacks the application that round 3 establishes in article 5', () => {
    expect(keys(filesOf('vlietdorp-kwijtschelding', 2))).toEqual(['demo_verordening_kwijtschelding_vlietdorp#4']);
    const r3 = coverage(filesOf('vlietdorp-kwijtschelding', 3), []).beschikkingen;
    expect(r3.find((b) => b.article === '4').requestedBy).toEqual(['demo_verordening_kwijtschelding_vlietdorp#5']);
  });

  it('vlietdorp-hondenbelasting: the assessment does not count, because the exemption reads its amount', () => {
    const b = coverage(filesOf('vlietdorp-hondenbelasting'), []).beschikkingen.map((x) => `${x.law}#${x.article}`);
    expect(b).toEqual(['demo_beleidsregel_hondenbelasting_vlietdorp#1']);
  });
});
