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

describe('patchArticle on text with unusual ends', () => {
  it('writes text that ends in blank lines', () => {
    const out = patched(LAW, '1', { text: 'Lid 1\n\n' });
    expect(articles(out)[0]!.text).toBe('Lid 1\n\n');
    expect(out).toContain('# Tussen tekst en model.');
  });

  it('turns quoted text with a comment behind it into a block', () => {
    const source = swap(LAW, 'text: Korte tekst.', "text: 'Korte tekst.'");
    expect(patched(source, '2', { text: 'Een.\nTwee.\n' })).toContain('text: | # kort\n      Een.\n      Twee.\n');
  });

  it('ends the file with a newline', () => {
    expect(patched(LAW.trimEnd(), '2', { text: 'Een.\nTwee.\n' })).toMatch(/Twee\.\n$/);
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

  describe('in a list where items shift', () => {
    const LIST = `articles:
  - number: '1'
    machine_readable:
      actions:
        # Over a.
        - output: a
          value: 1 # een
        # Over b.
        - output: b
          value: 2 # twee
        # Over c.
        - output: c
          value: 3 # drie
      rates:
        - 100 # tarief 2024
        - 200 # tarief 2025
        - 300 # tarief 2026
`;
    const A = '        # Over a.\n        - output: a\n          value: 1 # een\n';
    const B = '        # Over b.\n        - output: b\n          value: 2 # twee\n';

    it('moves an item with its comments', () => {
      expect(edited(LIST, (mr) => mr.actions.splice(0, 2, mr.actions[1], mr.actions[0]))).toBe(
        swap(LIST, A + B, B + A),
      );
    });

    it('takes the comment above along when the moved item changed too', () => {
      const out = edited(LIST, (mr) => {
        const [a] = mr.actions.splice(0, 1);
        mr.actions.splice(1, 0, { ...a, value: 9 });
      });
      expect(out).toBe(swap(LIST, A + B, B + '        # Over a.\n        - output: a\n          value: 9\n'));
    });

    it('keeps comments at their own item when one goes and another changes', () => {
      const out = edited(LIST, (mr) => {
        mr.actions.splice(0, 1);
        mr.actions[0].value = 9;
        mr.rates = [200, 350];
      });
      expect(out).toContain('        - output: b\n          value: 9 # twee\n');
      expect(out).toContain('      rates:\n        - 200 # tarief 2025\n        - 350 # tarief 2026\n');
      expect(out).not.toMatch(/een|2024/);
    });

    it('drops a comment when it is unclear which item it was about', () => {
      const out = edited(LIST, (mr) => (mr.rates = [100, 250]));
      expect(out).toContain('      rates:\n        - 100 # tarief 2024\n        - 250\n');
    });

    it('gives a new item no comment of the one it replaces', () => {
      const out = edited(LIST, (mr) => mr.actions.splice(1, 1, { output: 'd', value: 4 }));
      expect(out).toContain('        - output: d\n          value: 4\n');
      expect(out).not.toContain('# twee');
    });

    it('keeps the comments of an item that is only renamed', () => {
      expect(edited(LIST, (mr) => (mr.actions[1].output = 'd'))).toBe(swap(LIST, 'output: b', 'output: d'));
    });

    it('adds an item above the first', () => {
      expect(edited(LIST, (mr) => mr.actions.unshift({ output: 'd' }))).toBe(
        swap(LIST, A, `        - output: d\n${A}`),
      );
    });

    it('moves the last item to the front', () => {
      const C = '        # Over c.\n        - output: c\n          value: 3 # drie\n';
      expect(edited(LIST, (mr) => mr.actions.unshift(mr.actions.pop()))).toBe(swap(LIST, A + B + C, C + A + B));
    });

    it('swaps two items with the same name together with their comments', () => {
      const twice = swap(LIST, 'output: b', 'output: a');
      const second = B.replace('output: b', 'output: a');
      expect(edited(twice, (mr) => mr.actions.splice(0, 2, mr.actions[1], mr.actions[0]))).toBe(
        swap(twice, A + second, second + A),
      );
    });

    it('moves items in a file with Windows line endings', () => {
      const out = edited(LIST.replaceAll('\n', '\r\n'), (mr) => mr.actions.reverse());
      expect(out.replaceAll('\r\n', '')).not.toMatch(/[\r\n]/);
      expect(out).toContain(B.replaceAll('\n', '\r\n'));
    });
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

  // js-yaml reads these back; the backend's parser refuses or changes them.
  it.each(['a\u2028b', 'a\u2029b', 'a\u0085b', 'a\u007fb', 'a\u0092b', '\tEen.\nTwee.\n', '\tEen.'])(
    'returns null for characters not every parser reads the same: %j',
    (text) => {
      expect(patchArticle(LAW, '1', { text })).toBeNull();
    },
  );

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
