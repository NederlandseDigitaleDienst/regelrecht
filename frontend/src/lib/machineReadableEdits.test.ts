import { describe, expect, it } from 'vitest';
import { applyDelete, applySave } from './machineReadableEdits';
import type { MachineReadableSection } from './lawFormat';

function section(): MachineReadableSection {
  return {
    definitions: { drempel: 100 },
    execution: {
      parameters: [{ name: 'bsn' }],
      input: [{ name: 'inkomen' }],
      output: [{ name: 'hoogte' }],
      actions: [{ output: 'hoogte', value: 1 }],
    },
  };
}

describe('applySave', () => {
  it('renames a definition and keeps its value', () => {
    const mr = section();
    applySave(mr, { section: 'definition', key: 'drempel', newKey: 'grens', data: 150 });
    expect(mr.definitions).toEqual({ grens: 150 });
  });

  it('replaces and appends rows', () => {
    const mr = section();
    applySave(mr, { section: 'input', index: 0, data: { name: 'vermogen' } });
    applySave(mr, { section: 'add-output', data: { name: 'recht' } });
    expect(mr.execution?.input).toEqual([{ name: 'vermogen' }]);
    expect(mr.execution?.output).toEqual([{ name: 'hoogte' }, { name: 'recht' }]);
  });

  it('creates the lists a save writes to on an empty section', () => {
    const mr: MachineReadableSection = {};
    applySave(mr, { section: 'add-parameter', data: { name: 'bsn' } });
    expect(mr.definitions).toEqual({});
    expect(mr.execution?.parameters).toEqual([{ name: 'bsn' }]);
  });

  // `section()` always has an execution, hence the `!` below.
  it('patches the decision under the key the article holds its acts in', () => {
    const acts = section();
    acts.execution!.acts = [{ kind: 'AANVRAAG' }, { kind: 'BESLUIT', legal_character: 'BESCHIKKING' }];
    applySave(acts, { section: 'produces', key: 'variant', data: 'TOEKENNING' });
    expect(acts.execution?.acts).toEqual([
      { kind: 'AANVRAAG' },
      { kind: 'BESLUIT', legal_character: 'BESCHIKKING', variant: 'TOEKENNING' },
    ]);
    expect(acts.execution?.produces).toBeUndefined();

    const old = section();
    old.execution!.produces = { legal_character: 'BESCHIKKING' };
    applySave(old, { section: 'produces', key: 'decision_type', data: 'TOEKENNING', acts: true });
    expect(old.execution?.produces).toEqual({ legal_character: 'BESCHIKKING', decision_type: 'TOEKENNING' });
    expect(old.execution?.acts).toBeUndefined();
  });

  it('writes a first decision under `acts` in a law on schema v0.10.0', () => {
    const mr = section();
    applySave(mr, { section: 'produces', key: 'legal_character', data: 'BESCHIKKING', acts: true, lawId: 'fictieve_regeling' });
    expect(mr.execution?.acts).toEqual([{ kind: 'algemene_wet_bestuursrecht#BESLUIT', legal_character: 'BESCHIKKING' }]);
    expect(mr.execution?.produces).toBeUndefined();
  });
});

describe('applyDelete', () => {
  it('removes a definition by name and a row by index', () => {
    const mr = section();
    applyDelete(mr, { section: 'definition', key: 'drempel' });
    applyDelete(mr, { section: 'action', index: 0 });
    expect(mr.definitions).toEqual({});
    expect(mr.execution?.actions).toEqual([]);
  });

  it('ignores a stale index or a missing key', () => {
    const mr = section();
    applyDelete(mr, { section: 'parameter', index: 5 });
    applyDelete(mr, { section: 'definition', key: 'onbekend' });
    expect(mr).toEqual(section());
  });
});
