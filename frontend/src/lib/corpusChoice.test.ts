import { describe, it, expect } from 'vitest';
import {
  checkAnswers,
  checkBlocker,
  nameFromBranch,
  parseCorpusChoice,
  readDraft,
  sortBranches,
} from './corpusChoice';
import type { CorpusCheck } from './corpusChoice';

describe('parseCorpusChoice', () => {
  it.each([
    ['', { kind: 'none' }],
    ['  ', { kind: 'none' }],
    ['example-org/regelrecht-corpus-example', { kind: 'repo', owner: 'example-org', name: 'regelrecht-corpus-example' }],
    ['https://github.com/example-org/corpus.git', { kind: 'repo', owner: 'example-org', name: 'corpus' }],
    ['example-org/corpus/', { kind: 'repo', owner: 'example-org', name: 'corpus' }],
    ['MinBZK/regelrecht-corpus', { kind: 'central' }],
    ['minbzk/REGELRECHT-corpus', { kind: 'central' }],
    ['example-org', { kind: 'invalid' }],
    ['example-org/corpus/extra', { kind: 'invalid' }],
    ['example org/corpus', { kind: 'invalid' }],
  ])('%j', (text, expected) => {
    expect(parseCorpusChoice(text)).toEqual(expected);
  });
});

function blocked(over: Partial<CorpusCheck> = {}): CorpusCheck {
  return {
    repo_owner: 'example-org',
    repo_name: 'corpus',
    base_branch: null,
    repo_path: 'regulation/nl',
    status: 'blocked',
    message: 'Nee.',
    ...over,
  } as CorpusCheck;
}

describe('checkAnswers', () => {
  const req = { repo_owner: 'example-org', repo_name: 'corpus', repo_path: 'regulation/nl' };

  it('matches the request it echoes', () => {
    expect(checkAnswers(blocked(), req)).toBe(true);
  });

  it('rejects an answer about another repository, branch or path', () => {
    expect(checkAnswers(blocked({ repo_name: 'other' }), req)).toBe(false);
    expect(checkAnswers(blocked({ base_branch: 'develop' }), req)).toBe(false);
    expect(checkAnswers(blocked({ repo_path: null }), req)).toBe(false);
  });

  it('treats a root path as null in the echo', () => {
    expect(checkAnswers(blocked({ repo_path: null }), { ...req, repo_path: '' })).toBe(true);
  });
});

describe('checkBlocker', () => {
  it('blocks on blocked, needs_link and an empty repository without a link', () => {
    expect(checkBlocker(blocked())).toBe('Nee.');
    expect(checkBlocker({ ...blocked(), status: 'needs_link', expired: true } as CorpusCheck)).toMatch(/verlopen/);
    expect(
      checkBlocker({
        ...blocked(),
        status: 'empty',
        private: true,
        default_branch: 'main',
        setup_link: 'missing',
      } as CorpusCheck),
    ).toMatch(/nog leeg/);
  });

  it('does not block on an unavailable check or an empty repository with a link', () => {
    expect(checkBlocker({ ...blocked(), status: 'unavailable', message: 'x' } as CorpusCheck)).toBeNull();
    expect(
      checkBlocker({
        ...blocked(),
        status: 'empty',
        private: true,
        default_branch: 'main',
        setup_link: 'linked',
      } as CorpusCheck),
    ).toBeNull();
  });
});

describe('nameFromBranch', () => {
  it.each([
    ['traject/tarief-wijziging-1a2b3c4d', 'Tarief wijziging'],
    ['traject/tarief', 'Tarief'],
    ['feature-nieuwe-regels', 'Feature nieuwe regels'],
    ['werk-in-uitvoering-12345678', 'Werk in uitvoering'],
    ['main', 'Main'],
    ['', ''],
  ])('%j', (branch, name) => {
    expect(nameFromBranch(branch)).toBe(name);
  });
});

describe('sortBranches', () => {
  it('puts traject branches first and keeps the order otherwise', () => {
    expect(sortBranches(['main', 'traject/b', 'develop', 'traject/a'])).toEqual([
      'traject/b',
      'traject/a',
      'main',
      'develop',
    ]);
  });
});

describe('readDraft', () => {
  it('restores a draft from before the import mode as a new traject', () => {
    sessionStorage.setItem(
      'regelrecht.traject-create-draft',
      JSON.stringify({ name: 'Oud', description: '', corpusText: 'example-org/corpus', advanced: false, baseBranch: '', repoPath: 'regulation/nl' }),
    );
    expect(readDraft()).toMatchObject({ mode: 'new', branch: '', name: 'Oud' });
    sessionStorage.clear();
  });
});
