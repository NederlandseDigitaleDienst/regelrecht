import { describe, expect, it } from 'vitest';
import {
  actsKeyOf,
  actsOf,
  decisionOf,
  legalCharacterOf,
  producedDecision,
  producedItems,
  producedSubmission,
  recordedActsOf,
  submissionKindOf,
  transitionsOf,
  withDecisionField,
  type ProducedItem,
  variantName,
} from './produces';

const object = { legal_character: 'BESCHIKKING', submission: { kind: 'AANVRAAG' } };
const list = [
  { type: 'AANVRAAG', parameters: ['bsn_jongere'] },
  { type: 'BESCHIKKING', decision_type: 'TOEKENNING', outputs: ['verlof_verleend'] },
];

describe('produces', () => {
  it('reads the object form as one produced item', () => {
    expect(producedItems(object)).toEqual([object]);
    expect(producedDecision(object)).toBe(object);
    expect(producedSubmission(object)).toBe(object);
    expect(legalCharacterOf(object)).toBe('BESCHIKKING');
    expect(submissionKindOf(object)).toBe('AANVRAAG');
  });

  it('reads the list form item by item, by type', () => {
    expect(producedItems(list)).toBe(list);
    expect(producedDecision(list)).toBe(list[1]);
    expect(producedSubmission(list)).toBe(list[0]);
    expect(legalCharacterOf(list[0])).toBeNull();
    expect(submissionKindOf(list[0])).toBe('AANVRAAG');
    expect(legalCharacterOf(list[1])).toBe('BESCHIKKING');
    expect(submissionKindOf(list[1])).toBeNull();
  });

  it('reads an objection as a submission, and the decision on it as the decision (Awb 7:11)', () => {
    const objection = [
      { type: 'BEZWAAR' },
      { type: 'BESCHIKKING', outputs: ['bezwaar_ontvankelijk', 'bestreden_besluit_herroepen'] },
    ];
    expect(legalCharacterOf({ type: 'BEZWAAR' })).toBeNull();
    expect(submissionKindOf({ type: 'BEZWAAR' })).toBe('BEZWAAR');
    expect(producedDecision(objection)).toBe(objection[1]);
    expect(producedSubmission(objection)).toBe(objection[0]);
  });

  it('reads an appeal as a submission, and the judgment on it as the decision (Awb 8:70)', () => {
    const appeal = [
      { type: 'BEROEP' },
      { type: 'UITSPRAAK', outputs: ['beroep_ontvankelijk', 'beroep_gegrond'] },
    ];
    expect(submissionKindOf(appeal[0])).toBe('BEROEP');
    expect(legalCharacterOf(appeal[0])).toBeNull();
    expect(legalCharacterOf(appeal[1])).toBe('UITSPRAAK');
    expect(producedDecision(appeal)).toBe(appeal[1]);
    expect(producedSubmission(appeal)).toBe(appeal[0]);
  });

  it('gives the decision in the object form terms', () => {
    expect(decisionOf(list)).toEqual({ legal_character: 'BESCHIKKING', variant: 'TOEKENNING', decision_type: 'TOEKENNING' });
    expect(decisionOf({ legal_character: 'BESCHIKKING', variant: 'AANSLAG' })?.variant).toBe('AANSLAG');
    expect(decisionOf(object)?.legal_character).toBe('BESCHIKKING');
    expect(decisionOf([list[0]])).toBeNull();
    expect(decisionOf({ submission: { kind: 'AANVRAAG' } })).toBeNull();
  });

  it('is empty without produces', () => {
    expect(producedItems(undefined)).toEqual([]);
    expect(producedDecision(null)).toBeNull();
    expect(producedSubmission(undefined)).toBeNull();
    expect(producedDecision([{ type: 'AANVRAAG' }])).toBeNull();
    expect(decisionOf(null)).toBeNull();
  });

  it('patches a field of the decision, in either form', () => {
    expect(withDecisionField(object, 'decision_type', 'TOEKENNING')).toEqual({ ...object, decision_type: 'TOEKENNING' });
    expect(withDecisionField(undefined, 'decision_type', 'TOEKENNING')).toEqual({ decision_type: 'TOEKENNING' });
    expect(withDecisionField({ decision_type: 'TOEKENNING' }, 'decision_type', null)).toBeUndefined();
    const patched = withDecisionField(list, 'decision_type', 'AFWIJZING') as ProducedItem[];
    expect(patched[1]?.decision_type).toBe('AFWIJZING');
    expect(list[1].decision_type).toBe('TOEKENNING');
    expect((withDecisionField(list, 'legal_character', 'TOETS') as ProducedItem[])[1]?.type).toBe('TOETS');
    expect(withDecisionField(list, 'legal_character', null)).toEqual([list[0]]);
    expect(withDecisionField([list[1]], 'legal_character', null)).toBeUndefined();
  });

  it('leaves a list without a decision alone, until a legal character adds one', () => {
    const application = [list[0]];
    expect(withDecisionField(application, 'decision_type', 'TOEKENNING')).toBe(application);
    expect(withDecisionField(application, 'legal_character', null)).toBe(application);
    expect(withDecisionField(application, 'legal_character', 'BESCHIKKING')).toEqual([list[0], { type: 'BESCHIKKING' }]);
  });
});

describe('legalCharacterOf in schema v0.10.0', () => {
  it('reads the legal character beside the kind of a list item', () => {
    expect(legalCharacterOf({ type: 'BESLUIT', legal_character: 'BESCHIKKING' })).toBe('BESCHIKKING');
  });

  it('reads the kind of a decision that gives no legal character', () => {
    expect(legalCharacterOf({ type: 'BESLUIT' })).toBe('BESLUIT');
  });

  it('reads no decision in an act that gives no legal character', () => {
    for (const kind of ['AFGIFTE', 'TOEZENDING', 'GENEESKUNDIG_ONDERZOEK']) {
      expect(legalCharacterOf({ kind })).toBeNull();
    }
    expect(legalCharacterOf({ kind: 'BESLUIT', legal_character: 'BESCHIKKING' })).toBe('BESCHIKKING');
    expect(decisionOf([{ kind: 'AANVRAAG' }, { kind: 'AFGIFTE' }])).toBeNull();
  });

  it('finds the decision of a list whose decision gives a legal character', () => {
    const list = [{ type: 'AANVRAAG' }, { type: 'BESLUIT', legal_character: 'BESCHIKKING' }];
    expect(decisionOf(list)?.legal_character).toBe('BESCHIKKING');
  });
});

describe('variantName', () => {
  it('gives a named variant as written', () => {
    expect(variantName('TOEKENNING')).toBe('TOEKENNING');
  });
  it('gives nothing for a variant read from a string output', () => {
    expect(variantName('$soort')).toBeUndefined();
  });
  it('lets decisionOf show no variant for one read from an output', () => {
    expect(decisionOf([{ type: 'BESCHIKKING', variant: '$soort' }])?.variant).toBeUndefined();
  });
});

describe('acts in schema v0.10.0', () => {
  const acts = [
    { kind: 'AANVRAAG', parameters: ['bsn_jongere'] },
    { kind: 'BESLUIT', legal_character: 'BESCHIKKING', variant: 'TOEKENNING' },
  ];

  it('reads the acts of an execution under either key', () => {
    expect(actsOf({ acts })).toBe(acts);
    expect(actsOf({ produces: list })).toBe(list);
    expect(actsKeyOf({ acts })).toBe('acts');
    expect(actsKeyOf({ produces: object })).toBe('produces');
    expect(actsKeyOf({})).toBeNull();
  });

  it('reads what an article records, on either version', () => {
    expect(recordedActsOf({ requires: [{ fact: 'onderzoek', parameters: ['bsn'] }, {}] })).toEqual([
      { name: 'onderzoek', kind: undefined, parameters: ['bsn'], effects: undefined },
    ]);
    expect(recordedActsOf({})).toEqual([]);
    expect(recordedActsOf(undefined)).toEqual([]);
  });

  it('reads an act without outputs as recorded, also in an article with outputs', () => {
    const recorded = recordedActsOf({
      act_kinds: [{ kind: 'UITSPRAAK' }, { kind: 'HOREN' }, { kind: 'TOEZENDING' }],
      execution: {
        acts: [
          { kind: 'UITSPRAAK', outputs: ['gegrond'] },
          { kind: 'TOEZENDING', competent_authority: { name: 'griffier' }, parameters: ['dagtekening'] },
          { kind: 'regeling#ONDERZOEK', required_when: '$nodig' },
        ],
      },
    });
    expect(recorded.map((r) => r.name)).toEqual(['TOEZENDING', 'ONDERZOEK', 'HOREN']);
    expect(recorded[0].parameters).toEqual(['dagtekening']);
    expect(recorded[1].kind).toBe('regeling#ONDERZOEK');
  });

  it('reads a submission by the transitions, not as recorded', () => {
    const transitions = transitionsOf([
      { procedure_transitions: [{ from: { kind: 'AANVRAAG' }, to: { kind: 'BESLUIT' } }] },
      null,
    ]);
    const section = {
      execution: {
        acts: [{ kind: 'awb#AANVRAAG', parameters: ['bsn'] }, { kind: 'awb#BESLUIT', outputs: ['verleend'] }],
      },
    };
    expect(submissionKindOf(section.execution.acts[0], transitions, section.execution.acts)).toBe('awb#AANVRAAG');
    expect(submissionKindOf(section.execution.acts[1], transitions, section.execution.acts)).toBeNull();
    expect(recordedActsOf(section, transitions)).toEqual([]);
    // Without the transitions the application leads nowhere and is recorded.
    expect(recordedActsOf(section).map((r) => r.name)).toEqual(['AANVRAAG']);
  });

  it('reads a variant on a transition as a condition, not as a part of the act', () => {
    const transitions = [{ from: { kind: 'AANVRAAG', variant: 'SPOED' }, to: { kind: 'BESLUIT' } }];
    const items = [{ kind: 'AANVRAAG' }, { kind: 'BESLUIT', outputs: ['verleend'] }];
    expect(submissionKindOf(items[0], transitions, items)).toBe('AANVRAAG');
  });

  it('reads an act by its kind', () => {
    const transitions = [{ from: { kind: 'AANVRAAG' }, to: { kind: 'BESLUIT' } }];
    expect(producedSubmission(acts, transitions)).toBe(acts[0]);
    expect(submissionKindOf(acts[0], transitions, acts)).toBe('AANVRAAG');
    expect(producedSubmission(acts)).toBeNull();
    expect(decisionOf(acts)).toEqual({
      legal_character: 'BESCHIKKING',
      variant: 'TOEKENNING',
      decision_type: undefined,
    });
  });

  it('sets the legal character beside the kind, and keeps the act when it is cleared', () => {
    expect(withDecisionField(acts, 'legal_character', 'TOETS', true)).toEqual([
      acts[0],
      { ...acts[1], legal_character: 'TOETS' },
    ]);
    expect(withDecisionField(acts, 'legal_character', null, true)).toEqual([
      acts[0],
      { kind: 'BESLUIT', variant: 'TOEKENNING' },
    ]);
  });

  it('adds a decision for a legal character as the Awb\'s BESLUIT in full, and leaves other fields until there is one', () => {
    const application = [acts[0]];
    expect(withDecisionField(application, 'legal_character', 'BESCHIKKING', true, 'fictieve_regeling')).toEqual([
      acts[0],
      { kind: 'algemene_wet_bestuursrecht#BESLUIT', legal_character: 'BESCHIKKING' },
    ]);
    // The rulework that declares BESLUIT names it short.
    expect(withDecisionField(application, 'legal_character', 'BESCHIKKING', true, 'algemene_wet_bestuursrecht')).toEqual([
      acts[0],
      { kind: 'BESLUIT', legal_character: 'BESCHIKKING' },
    ]);
    expect(withDecisionField(application, 'variant', 'TOEKENNING', true)).toEqual(application);
    expect(withDecisionField(undefined, 'variant', 'TOEKENNING', true)).toBeUndefined();
  });

  it('keeps one decision when its legal character is cleared and set again', () => {
    const decided = [acts[0], { kind: 'algemene_wet_bestuursrecht#BESLUIT', legal_character: 'BESCHIKKING', variant: 'TOEKENNING' }];
    const cleared = withDecisionField(decided, 'legal_character', null, true, 'fictieve_regeling') as ProducedItem[];
    expect(cleared).toEqual([acts[0], { kind: 'algemene_wet_bestuursrecht#BESLUIT', variant: 'TOEKENNING' }]);
    expect(withDecisionField(cleared, 'legal_character', 'TOETS', true, 'fictieve_regeling')).toEqual([
      acts[0],
      { kind: 'algemene_wet_bestuursrecht#BESLUIT', variant: 'TOEKENNING', legal_character: 'TOETS' },
    ]);
    // A rulework that declares its own BESLUIT keeps its one act of that kind too.
    const ownKind = withDecisionField(
      [acts[0], { kind: 'BESLUIT', variant: 'TOEKENNING' }],
      'legal_character',
      'BESCHIKKING',
      true,
      'fictieve_regeling',
    );
    expect(ownKind).toEqual([acts[0], { kind: 'BESLUIT', variant: 'TOEKENNING', legal_character: 'BESCHIKKING' }]);
    // In the Awb itself, its short BESLUIT is the same kind.
    const own = withDecisionField([{ kind: 'BESLUIT' }], 'legal_character', 'BESCHIKKING', true, 'algemene_wet_bestuursrecht');
    expect(own).toEqual([{ kind: 'BESLUIT', legal_character: 'BESCHIKKING' }]);
  });
});
