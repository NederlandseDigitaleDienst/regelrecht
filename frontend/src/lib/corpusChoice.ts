/**
 * The corpus choice of the create-traject form: what the user typed or
 * picked, the two endpoints behind it (`corpus_choice.rs` in the editor-api),
 * and a draft that survives the GitHub connect flow.
 */
import { apiFetchJson } from './apiFetch';
import type { RequestError } from './apiFetch';

/** The central corpus, as `owner/name`. Choosing it is explicit, never a default. */
export const CENTRAL_CORPUS = 'MinBZK/regelrecht-corpus';
/** The subpath a new traject uses unless the user changes it. */
export const DEFAULT_REPO_PATH = 'regulation/nl';

export type LinkState = 'linked' | 'missing' | 'expired' | 'unconfigured';

/** One repository of `GET /api/trajects/corpus-options`. */
export interface RepoOption {
  owner: string;
  name: string;
  private: boolean;
  default_branch: string;
  likely_corpus: boolean;
}

/** `GET /api/trajects/corpus-options` (RepoOptions in corpus_choice.rs). */
export interface RepoOptions {
  link: LinkState;
  github_login?: string;
  repos: RepoOption[];
  complete: boolean;
  error?: string;
}

export type CorpusChoice =
  | { kind: 'none' }
  | { kind: 'central' }
  | { kind: 'repo'; owner: string; name: string }
  | { kind: 'invalid' };

const SEGMENT = '[A-Za-z0-9_-][A-Za-z0-9_.-]{0,99}';
const REPO_PATTERN = new RegExp(`^(${SEGMENT})/(${SEGMENT})$`);

/**
 * What the corpus field holds. Accepts `owner/name`, also as a GitHub URL or
 * with a trailing `.git`; the central corpus typed by hand is the central
 * choice, since the server refuses it as a repository of one's own.
 */
export function parseCorpusChoice(text: string): CorpusChoice {
  const trimmed = text
    .trim()
    .replace(/^https?:\/\/github\.com\//i, '')
    .replace(/\.git$/i, '')
    .replace(/\/+$/, '');
  if (!trimmed) return { kind: 'none' };
  if (trimmed.toLowerCase() === CENTRAL_CORPUS.toLowerCase()) return { kind: 'central' };
  const match = REPO_PATTERN.exec(trimmed);
  if (!match) return { kind: 'invalid' };
  return { kind: 'repo', owner: match[1]!, name: match[2]! };
}

/** Body of `POST /api/trajects/corpus-check`. */
export interface CorpusCheckRequest {
  repo_owner: string;
  repo_name: string;
  base_branch?: string;
  repo_path: string;
}

export interface VersionFailure {
  path: string;
  reason: string;
}

export interface ReadyCheck {
  status: 'ready';
  private: boolean;
  default_branch: string;
  /** The branch that was checked: the requested one, or the default branch. */
  checked_branch: string;
  branches: string[];
  branches_complete: boolean;
  regelwerken: number;
  versions: number;
  checked: number;
  failures: VersionFailure[];
  complete: boolean;
  /** Empty means the repository root. */
  suggested_path?: string;
}

export type CheckOutcome =
  | ReadyCheck
  | { status: 'empty'; private: boolean; default_branch: string; setup_link: LinkState }
  | { status: 'needs_link'; expired: boolean }
  | { status: 'blocked'; message: string }
  | { status: 'unavailable'; message: string };

/** `POST /api/trajects/corpus-check` (CorpusCheck in corpus_choice.rs). */
export type CorpusCheck = CheckOutcome & {
  repo_owner: string;
  repo_name: string;
  base_branch: string | null;
  repo_path: string | null;
};

export function fetchRepoOptions(): Promise<RepoOptions> {
  return apiFetchJson<RepoOptions>('/api/trajects/corpus-options');
}

/**
 * Check a repository. A 400 (malformed input, the central repo typed as a
 * repo) comes back as a blocked outcome with the server's message. Resolves
 * to null when `signal` aborted the request.
 */
export async function fetchCorpusCheck(
  req: CorpusCheckRequest,
  signal?: AbortSignal,
): Promise<CorpusCheck | null> {
  try {
    return await apiFetchJson<CorpusCheck>('/api/trajects/corpus-check', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify(req),
      signal,
    });
  } catch (e) {
    if (signal?.aborted) return null;
    const err = e as RequestError;
    const echo = {
      repo_owner: req.repo_owner,
      repo_name: req.repo_name,
      base_branch: req.base_branch ?? null,
      repo_path: req.repo_path || null,
    };
    if (err.status === 400) return { ...echo, status: 'blocked', message: err.message };
    return {
      ...echo,
      status: 'unavailable',
      message: 'De repository kon niet worden gecontroleerd.',
    };
  }
}

/** Whether `check` answers `req`, and not an earlier choice. */
export function checkAnswers(check: CorpusCheck, req: CorpusCheckRequest): boolean {
  return (
    check.repo_owner === req.repo_owner &&
    check.repo_name === req.repo_name &&
    (check.base_branch ?? '') === (req.base_branch ?? '') &&
    (check.repo_path ?? '') === req.repo_path
  );
}

/** Why `check` stops a traject from being created, or null when it does not. */
export function checkBlocker(check: CorpusCheck): string | null {
  switch (check.status) {
    case 'blocked':
      return check.message;
    case 'needs_link':
      return check.expired
        ? 'Je GitHub-koppeling is verlopen. Koppel je account opnieuw om deze repository te gebruiken.'
        : 'Koppel je GitHub-account om deze repository te gebruiken.';
    case 'empty':
      return check.setup_link === 'linked'
        ? null
        : 'Deze repository is nog leeg. Koppel je GitHub-account, dan richt de editor haar in bij het aanmaken.';
    case 'ready':
    case 'unavailable':
      return null;
  }
}

/** Start a traject on a new branch, or import an existing branch. */
export type CreateMode = 'new' | 'import';

/** What the form keeps across the GitHub connect flow, which leaves the page. */
export interface CreateDraft {
  mode: CreateMode;
  name: string;
  description: string;
  corpusText: string;
  advanced: boolean;
  baseBranch: string;
  /** The existing branch to import. */
  branch: string;
  repoPath: string;
}

const DRAFT_KEY = 'regelrecht.traject-create-draft';

export function saveDraft(draft: CreateDraft): void {
  try {
    sessionStorage.setItem(DRAFT_KEY, JSON.stringify(draft));
  } catch {
    // Storage full or blocked: the detour then costs the typed text, as before.
  }
}

export function readDraft(): CreateDraft | null {
  try {
    const raw = sessionStorage.getItem(DRAFT_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    if (typeof parsed !== 'object' || parsed === null) return null;
    const d = parsed as Partial<CreateDraft>;
    return {
      mode: d.mode === 'import' ? 'import' : 'new',
      name: typeof d.name === 'string' ? d.name : '',
      description: typeof d.description === 'string' ? d.description : '',
      corpusText: typeof d.corpusText === 'string' ? d.corpusText : '',
      advanced: d.advanced === true,
      baseBranch: typeof d.baseBranch === 'string' ? d.baseBranch : '',
      branch: typeof d.branch === 'string' ? d.branch : '',
      repoPath: typeof d.repoPath === 'string' ? d.repoPath : DEFAULT_REPO_PATH,
    };
  } catch {
    return null;
  }
}

export function clearDraft(): void {
  try {
    sessionStorage.removeItem(DRAFT_KEY);
  } catch {
    // Nothing to clear when storage is unavailable.
  }
}

/** Branches of earlier trajects first; otherwise the order stays. */
export function sortBranches(branches: readonly string[]): string[] {
  const traject = branches.filter((b) => b.startsWith('traject/'));
  return [...traject, ...branches.filter((b) => !b.startsWith('traject/'))];
}

/**
 * A traject name read from a branch name: without `traject/` and the
 * `-<8 hex>` a created traject branch ends in, dashes as spaces, first letter
 * uppercase.
 */
export function nameFromBranch(branch: string): string {
  const words = branch
    .trim()
    .replace(/^traject\//, '')
    .replace(/-[0-9a-f]{8}$/, '')
    .replace(/-+/g, ' ')
    .trim();
  return words.charAt(0).toUpperCase() + words.slice(1);
}
