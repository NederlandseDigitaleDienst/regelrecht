import { describe, it, expect } from 'vitest';
import * as jsyaml from 'js-yaml';
import { patchArticle } from './yamlPatch';
import type { ArticleChanges } from './yamlPatch';

type Machine = Record<string, any>; // any: fixtures of free shape, read by path
interface Article {
  number: string;
  text?: string;
  machine_readable?: Machine;
}

// A fictional regelwerk in the shapes a hand-written corpus has and a dump of
// the whole document destroys.
const LAW = `# Kop: fictief regelwerk.
$id: test_wet
publication_date: '2025-01-01'
articles:
  - number: '1'
    text: |
      Een lange regel die ruim voorbij de tachtig tekens loopt en die niet mag worden omgevouwen.
    # Tussen tekst en model.
    machine_readable:
      definitions:
        drempel:
          value: 100 # per maand
        # Over de factor.
        factor:
          value: 1.0
      execution:
        output:
          - name: recht # de uitkomst
            type: boolean
          # Over de hoogte.
          - name: hoogte
            type: amount
  - number: "2"
    text: Korte tekst. # kort
`;

function articles(source: string): Article[] {
  return (jsyaml.load(source) as { articles: Article[] }).articles;
}

/** Patch article 1's machine_readable with `edit`; fails when it is refused. */
function edited(source: string, edit: (mr: Machine) => void): string {
  const mr = structuredClone(articles(source)[0]!.machine_readable!);
  edit(mr);
  return patched(source, '1', { machine_readable: mr });
}

function patched(source: string, number: string, changes: ArticleChanges): string {
  const out = patchArticle(source, number, changes);
  if (out === null) throw new Error('patchArticle refused');
  return out;
}

/** `source` with `from` replaced by `to`, which must be there. */
function swap(source: string, from: string, to: string): string {
  expect(source).toContain(from);
  return source.replace(from, to);
}

describe('patchArticle on text', () => {
  it('replaces only the text, in the style it had', () => {
    expect(patched(LAW, '2', { text: 'Andere tekst.' })).toBe(swap(LAW, 'Korte tekst.', 'Andere tekst.'));
    expect(patched(LAW, '1', { text: 'Een.\n\nTwee.\n' })).toBe(
      swap(LAW, /^ {6}Een lange.*$/m.exec(LAW)![0], '      Een.\n\n      Twee.'),
    );
  });

  it('writes text with several lines as a block', () => {
    expect(patched(LAW, '2', { text: 'Een.\nTwee.\n' })).toBe(
      swap(LAW, 'text: Korte tekst. # kort', 'text: | # kort\n      Een.\n      Twee.'),
    );
  });
});

describe('patchArticle on machine_readable', () => {
  it('changes a value and keeps the comment behind it', () => {
    expect(edited(LAW, (mr) => (mr.definitions.drempel.value = 250))).toBe(
      swap(LAW, 'value: 100 #', 'value: 250 #'),
    );
  });

  it('drops a comment that was about a part of the replaced value', () => {
    const out = edited(LAW, (mr) => (mr.definitions.drempel = 5));
    expect(out).toBe(swap(LAW, 'drempel:\n          value: 100 # per maand\n', 'drempel: 5\n'));
  });

  it('adds a key below its siblings', () => {
    expect(edited(LAW, (mr) => (mr.definitions.plafond = { value: 5 }))).toBe(
      swap(LAW, '          value: 1.0\n', '          value: 1.0\n        plafond:\n          value: 5\n'),
    );
  });

  it('adds keys in order, also at the end of nested blocks at once', () => {
    const out = edited(LAW, (mr) => {
      mr.execution.output[1].unit = 'eurocent';
      mr.execution.output.push({ name: 'derde' });
      mr.execution.actions = [];
      mr.requires = [];
    });
    expect(out).toBe(
      swap(
        LAW,
        '            type: amount\n',
        '            type: amount\n            unit: eurocent\n          - name: derde\n        actions: []\n      requires: []\n',
      ),
    );
  });

  it('removes the last line of a block and adds a key below its parent', () => {
    const out = edited(LAW, (mr) => {
      delete mr.execution.output[1].type;
      mr.execution.actions = [];
    });
    expect(out).toBe(swap(LAW, '            type: amount\n', '        actions: []\n'));
  });

  it('adds and removes list items without touching the others', () => {
    expect(edited(LAW, (mr) => mr.execution.output.splice(1, 0, { name: 'midden' }))).toBe(
      swap(LAW, '            type: boolean\n', '            type: boolean\n          - name: midden\n'),
    );
    expect(edited(LAW, (mr) => mr.execution.output.pop())).toBe(
      swap(LAW, '          - name: hoogte\n            type: amount\n', ''),
    );
  });

  it('writes an emptied block as {} or [], not as null', () => {
    const out = edited(LAW, (mr) => {
      mr.definitions = {};
      mr.execution.output = [];
    });
    expect(articles(out)[0]!.machine_readable).toEqual({ definitions: {}, execution: { output: [] } });
  });

  it('adds and removes the whole section', () => {
    expect(patched(LAW, '2', { machine_readable: { definitions: { x: { value: 1 } } } })).toBe(
      `${LAW}    machine_readable:\n      definitions:\n        x:\n          value: 1\n`.replace('# kort\n\n', '# kort\n'),
    );
    const without = patched(LAW, '1', { machine_readable: null });
    expect(articles(without)[0]).not.toHaveProperty('machine_readable');
    expect(without).toContain('# Tussen tekst en model.\n  - number: "2"');
  });

  it('quotes strings that another YAML reader takes for a date or a boolean', () => {
    const out = edited(LAW, (mr) => (mr.definitions.factor = { value: '2025-01-01', label: 'yes' }));
    expect(out).toContain("          value: '2025-01-01'\n          label: 'yes'\n");
  });

  it('keeps the comment above a removed key', () => {
    expect(edited(LAW, (mr) => delete mr.definitions.factor)).toBe(
      swap(LAW, '        factor:\n          value: 1.0\n', ''),
    );
  });

  it('keeps Windows line endings', () => {
    const out = edited(LAW.replaceAll('\n', '\r\n'), (mr) => {
      mr.definitions.plafond = { value: 5 };
      mr.execution.output.pop();
    });
    expect(out.replaceAll('\r\n', '')).not.toMatch(/[\r\n]/);
    expect(out).toContain('        plafond:\r\n          value: 5\r\n      execution:\r\n');
  });

  it('follows a file that does not indent its lists', () => {
    const flat = "articles:\n- number: '1'\n  machine_readable:\n    output:\n    - name: a # eerste\n";
    expect(edited(flat, (mr) => mr.output.push({ name: 'b' }))).toBe(`${flat}    - name: b\n`);
    expect(edited(flat, (mr) => (mr.actions = [{ output: 'a' }]))).toBe(
      `${flat}    actions:\n    - output: a\n`,
    );
  });
});

describe('patchArticle refusing', () => {
  it.each([
    ['an article that is not there', LAW, '99'],
    ['YAML that does not parse', 'articles: [\n', '1'],
    ['a document without articles', '$id: test_wet\n', '1'],
    ['an article written on one line', "articles:\n  - {number: '1', text: a}\n", '1'],
  ])('returns null for %s', (_what, source, number) => {
    expect(patchArticle(source, number, { text: 'x' })).toBeNull();
  });

  it('returns null when the change would reach another value, here the blank line `|+` keeps', () => {
    const source = "articles:\n  - number: '1'\n    machine_readable:\n      a: |+\n        x\n\n";
    expect(patchArticle(source, '1', { text: 'nieuw' })).toBeNull();
  });

  it('returns null when another article refers to the edited one', () => {
    const source =
      "articles:\n  - number: '1'\n    machine_readable: &mr\n      a: 1\n  - number: '2'\n    machine_readable: *mr\n";
    expect(patchArticle(source, '1', { machine_readable: { a: 2 } })).toBeNull();
  });
});
