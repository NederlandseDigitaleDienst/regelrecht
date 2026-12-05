# AGENTS.md

Instructions for coding agents working in this repository (Codex, Copilot,
Cursor, Claude Code and others). This file is the source; `CLAUDE.md` only
imports it, because Claude Code reads that name. Edit this file, not that one.

## Skills

Task-specific instructions live in `.claude/skills/<name>/SKILL.md`. When this
file names a skill (`roadmap`, `poc-add`, `code-reviewer`, ...), read that
`SKILL.md` before starting the task. Claude Code loads them on its own; other
agents open them as ordinary files.

They stay under `.claude/skills/` rather than the cross-tool `.agents/skills/`,
because Claude Code only discovers skills in the former and a symlink between
the two does not survive a Windows checkout.

## Where facts live

This file holds instructions for working in the repository: rules,
conventions, and what to do or avoid. Facts about the system (which components
exist, their URLs, what CI checks, how deployment and cleanup work) live in the
docs site, and this file links to the page instead of repeating it. Open the
page by its repo path; `docs/src/content/docs/operations/ci-cd.md` renders at
`https://docs.regelrecht.rijks.app/operations/ci-cd`.

When you change how the system works, update the docs page in the same pull
request, on the page of the concept the change belongs to ("One page, one
concept" in the `docs-writing` skill). When you find a fact here that the docs
also state, move it there and leave a link: two copies drift.

## Project Overview

**regelrecht** is a platform for machine-readable Dutch law execution, as a
monorepo. The component tour and the full directory map are in
`docs/src/content/docs/guide/architecture.md`, with a page per component under
`docs/src/content/docs/components/`.

BDD step bindings for every engine are generated from `bdd/grammar.yaml`.
**Never hand-edit a generated file** (`grammar.generated.js`, the Rust bindings
from `packages/engine/build.rs`): change `grammar.yaml` and run
`just bdd-codegen`. A failing law-validation scenario (bucket A, next to a law)
means a law changed or the scenario is stale, and a human decides which.

Name an engine or language test file, feature, construct directory or test
function after the construct it tests, not after the law or case it runs on.
Run it on the smallest fictional regelwerk that makes the construct possible, a
fixture of the test's own crate: not the corpus, and not a copy of real
legislation. A mini-version after a real act, with fictional text and only the
articles the test reaches, is fine. The rules and their exceptions are in
`docs/src/content/docs/guide/testing.md`.

## Vocabulary: regelwerk

The definition is in the glossary (`docs/src/content/docs/reference/glossary.md`,
under "RegelRecht-Specific Terms") and the reasoning in RFC-044. What follows is
how to apply it when you write.

- **A regelwerk** (English: rulework, Frisian: regelwurk) is one regulation as
  recorded in the law format, identified by its `$id`. Each dated YAML file is a
  **version** of it. Count versions when you mean files, and regelwerken when
  you mean `$id`s.

Which word a sentence needs:

- **The thing someone adds, opens, enriches, validates, saves or establishes**
  is a regelwerk. Do not write *wetsbestand*, *law file* or, for this meaning,
  *specificatie*.
- **What the legislature laid down** stays *wet*, *regeling* or *wettekst*:
  "dit komt letterlijk uit de wet", wetten.overheid.nl, "Soort regeling". A
  screen a citizen reads keeps those words too; regelwerk is a word for the
  people who make and review them.
- **The schema and the language are not a regelwerk**, and the word never
  becomes a prefix for them. A regelwerk is written in the law format and
  conforms to the schema. The prose linter in `.claude/skills/docs-writing/` rejects such
  compounds.

Replacing an older word is a judgement per occurrence, never a search and
replace: "law YAML" and "specification" mean a regelwerk in one sentence and the
language in the next. When in doubt, leave the old word. Change a document as a
whole or not at all, and leave other authors' RFCs in the words they were
written in. Where a text quotes or paraphrases the paper, keep the paper's term
in parentheses beside the new word.

Code identifiers keep `law` (`law_id`, `ArticleBasedLaw`, the API routes, the
WASM API, the Gherkin steps); werkpakket slugs keep their old words.

## Code is English

Identifiers, comments, test names and messages meant for developers are in
English. Dutch belongs in text a user reads and where this file or a skill asks
for it, such as commit subjects and PR descriptions. Dutch values in the data
(schema values, law ids, YAML keys) stay as they are, and so do Dutch legal
terms and names of concepts (`toeslagpartner`, `regelwerk`) unless a clear,
unambiguous English equivalent exists.

## Development Setup

Prerequisites are in `docs/src/content/docs/guide/getting-started.md`; the local
stack, `just dev-setup` and the pre-commit hooks are in
`docs/src/content/docs/guide/dev-environment.md`.

- Run `just dev-setup` once per machine. It shares one cargo target dir across
  all worktrees, which saves a cold build per worktree. mold is needed only on
  x86_64 Linux, where `packages/.cargo/config.toml` links with it
  (`dev_needs_mold` in `script/dev-lib.sh` decides); elsewhere cargo uses the
  default linker.
- Use the `just` recipes rather than calling `cargo` directly: they are what the
  pre-commit hooks and CI run, so a green `just` run locally is the same check.
  `just` lists them; `docs/src/content/docs/guide/testing.md` says which one to
  run when. Before pushing, run `just check` (or `just test-no-docker` for the
  tests on a machine without Docker).

### Pre-commit Hooks

Install them with `pre-commit install --hook-type pre-commit --hook-type
commit-msg`; without the `commit-msg` type the commit-message check never runs
locally. What the hooks cover is in `docs/src/content/docs/guide/dev-environment.md`.

**NEVER use `--no-verify` when committing.** Fix the underlying problem instead of bypassing hooks.

**No tool branding in commits.** Do not add "Generated with <tool>" or
"Co-Authored-By: <AI agent>" lines to commit messages.

### Commit & PR Title Conventions

PR titles are linted by `.github/workflows/pr-title.yml` (a failing title blocks
merge). The format is **Conventional Commits**: `type(scope): subject`, where
`(scope)` is optional. Commit messages should follow the same shape.

- **Allowed types**: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`,
  `test`, `chore`, `build`, `ci`.
- **Allowed scopes** (optional): `engine`, `admin`, `pipeline`, `harvester`,
  `editor`, `corpus`, `github`, `frontend`, `lawmaking`, `demo`, `docs`, `grafana`,
  `ci`, `schema`, `deps`, `dev`. An unlisted scope fails the lint.
- **The subject MUST start with a lowercase letter** (`subjectPattern:
  ^[a-z].*$`). This is the easiest rule to trip on: `docs: RFC-…` fails because
  "RFC" is uppercase — write `docs: verwijzingen naar RFC's …` instead. Editing
  the PR title re-runs the check; no new commit needed.

Per the global convention these subjects are written in **Dutch** (PR
descriptions too), while code identifiers stay English.

### Every pull request names its werkpakket

**Every PR body ends with a `Werkpakket:` line naming the werkpakket from the
roadmap that the work contributes to.** The check **`Werkpakket genoemd`**
(`.github/workflows/werkpakket-gate.yml`) turns red without it. It is not a
required status check, but treat it as one: write the line whenever you open a
PR; it is not optional and not something to ask about.

```
Werkpakket: referentie-casus-i
Werkpakket: referentie-casus-i, effect-over-tijd
Werkpakket: geen — losse typefout in de docs
```

- **The slug is the werkpakket's `id`**, which is also its filename and its URL.
  The full list is `ls docs/src/content/roadmap/werkpakketten/`, rendered at
  `/roadmap`. Never invent one: an unknown slug fails the check, which then
  suggests the nearest matches.
- **Several werkpakketten** on one line, comma-separated.
- **`geen` needs a reason.** `Werkpakket: geen` on its own fails. Work that
  genuinely belongs to no werkpakket says why: `geen — losse typefout in de
  docs`. Without the reason it is a box that fills itself, and then the check
  measures whether someone can paste a line rather than whether they asked the
  question.
- **Exempt**, decided from the API and not from the workflow: Dependabot PRs and
  fork PRs.

Put it on its own line at the end of the body, in trailer form. That is what
makes it greppable, survives being copied into a merge commit, and lets a later
script total up commits and PRs per werkpakket without this gate changing.

**Write the bare slug.** Do not write a link yourself and do not paste a URL
into the trailer: after the gate passes, a bot turns the slug into a link. How
the gate and the bot work:
`docs/src/content/docs/operations/ci-cd.md#the-werkpakket-gate`.

Commit messages are not checked and carry no trailer requirement. Note that this
repo squash-merges and the squash body is assembled from the individual commit
messages, not the PR body, so a `Werkpakket:` line only reaches `git log` if you
put it in a commit message. Do that when it is useful, not as a rule.

**When the PR touches a law from the corpus, add a `Wet:` line under it**, with
the law's `$id` (the directory name under `corpus/regulation/`):

```
Werkpakket: referentie-casus-i
Wet: wet_op_de_zorgtoeslag
```

This line is optional, because most PRs touch no law. Present, it has to
resolve: the gate rejects an id that is not in the corpus. Do not write the link
yourself, and never invent a BWB number: name the `$id` and let the gate
resolve it.

Which werkpakket a change belongs to is a judgement, so make it deliberately:
match the work to the roadmap rather than reaching for the nearest-sounding
slug. If nothing fits, `geen` with an honest reason is the correct answer, not a
failure. Content changes to the roadmap itself go through the `roadmap` skill.

### Test Data

**Never use real secret or private information in tests.** This is a public
repository — anything in a test fixture is published. Do not put names of
private repositories, internal hostnames, credentials, tokens, real BSNs/personal
data, or any reference to a private working environment into test fixtures,
assertions, comments, or sample data. Use clearly-fictional placeholders instead
(e.g. `example-org/regelrecht-corpus-example`). When a test needs to model a
private/traject-owned source, anonymize the identifiers — the test should prove
the behavior, not leak where the real data lives.

### Git Worktrees

When using git worktrees, create them **inside the project folder** (e.g., `.worktrees/`).

```bash
git worktree add .worktrees/feature-branch feature-branch
```

## Architecture Notes

The law format is in `docs/src/content/docs/concepts/law-format.md`, cross-law
references in `docs/src/content/docs/concepts/cross-law-references.md`, and
delegation (`open_terms` / `implements`) in
`docs/src/content/docs/concepts/inversion-of-control.md`. A working example of
both: `corpus/regulation/nl/wet/wet_op_de_zorgtoeslag/2025-01-01.yaml`.

- The hand-authored `schema/latest/schema.json` is the **canonical contract**.
  The Rust `law-model` (`packages/law-model/`, described in
  `docs/src/content/docs/components/law-model.md`) must conform to it; neither
  is generated from the other. After changing either one, run `just schema-conformance`
  (see `docs/src/content/docs/reference/conformance.md`). Do not "fix" a
  divergence listed in `KNOWN_GAPS` in passing; reconciling those is tracked
  separately.
- A mistake in a released schema version, even in a `description`, is fixed
  with a patch release: a new `schema/vX.Y.Z` directory, wired up like the
  previous release. Never add an overlay, correction table or build-time
  substitution that makes the docs or any other consumer say something
  different from the released `schema.json`. Validators and other
  implementations download the schema itself, so a correction layer hides the
  error instead of fixing it (PR #1579 replaced such an overlay with v0.7.1).
  The same holds more broadly: when a source of truth is wrong, fix the
  source, not a layer on top of it.
- Een PR met een nieuwe schemaversie beschrijft de wijziging in gewone taal in
  de PR-beschrijving; de schema-diff-comment toont de diff
  (`docs/src/content/docs/operations/ci-cd.md#schema-diff-comment-on-prs-that-touch-schema`).

## De demo is meertalig

Lees `frontend-demo/AGENTS.md` voordat je iets wijzigt in `frontend-demo/` of
`corpus/demo/`. Daar staan alle regels, met de reden erbij. Altijd geldt:

- **Nederlands is de bron** (`src/i18n/nl.js`). Werk alle talen bij in dezelfde
  wijziging, hervertaal en draai `node scripts/i18n-bless.mjs`.
- **Vertaal nooit een wettekst of een eigennaam.** Wettekst blijft Nederlands,
  met `lang="nl"`.
- Elke zichtbare tekst gaat door `t()`. Zet nooit een taalcode los in een `===`
  of een objectsleutel, nooit hardgecodeerd in opmaak (gebruik `intlLocale()`),
  en spreek een pagina nooit aan op een letterlijk pad.
- Een pad bevat geen teken dat gecodeerd moet worden, en een Fries woord houdt
  zijn diakriet.

## Rust code

Before you write, change or review Rust, read the `rust-idioms` skill. It holds
idioms from *The Rust Programming Language* that the compiler does not enforce:
ownership in signatures, panic versus `Result`, types that carry their
invariants, function and module size, doc sections.

The skill has a gate, `.claude/skills/rust-idioms/book-lints.mjs`, which runs
clippy with the lints that match those rules and reports only the lines you
changed. It is a check on your own lines and comes on top of `just check`,
which stays what the pre-commit hooks and CI run.

Where the skill and this repository differ, the repository wins:

- The workspace lints warn on `unwrap_used`, `expect_used` and `panic`, and
  `just lint` turns warnings into errors. Propagate the error. An `expect`
  that truly cannot fail carries `#[allow(clippy::expect_used)]` and a comment
  that says why.
- `REVIEW.md` allows no panic on a path reachable during law execution.
- A poisoned lock is recovered or reported in the way the surrounding crate
  already does it, not left to panic.

## Frontend code

Frontends are Vue applications that follow Vue's own conventions: Vite to build,
Vitest to test, single-file components, and composables or Pinia stores for
shared state. The aim is TypeScript for code that runs in the browser (`.ts`,
`<script setup lang="ts">`). The editor, lawmaking, the demo and
`frontend-shared` are there; the PoC frontends are still JavaScript and will be
migrated later, so keep new code in those in JavaScript until then. Scripts
that run in plain Node, the modules they load, and generated files stay
JavaScript. The setup is in `docs/src/content/docs/guide/frontend-code.md`.

- In the editor, state the whole app shares goes in a Pinia setup store under
  `src/stores/`; state of one open document goes in a composable each caller
  creates (`useOpenLaw`). Component tests mount with `testingPinia()` to set
  store state or stub actions. Details:
  `docs/src/content/docs/components/frontend.md#state`.
- Import a TypeScript module without its extension (`'./values'`). Plain Node
  cannot resolve that, so a module that Node loads keeps its `.js`.
- Prefer `unknown` and narrowing over `any`. An `any` or a non-null `!` gets a
  comment saying why it is safe.
- After moving or renaming a module, check the `vi.mock` paths that name it. A
  stale path stops mocking without an error.

## Frontend / UI Components

**All user interface MUST be built with components from the NLDD Designsysteem: https://github.com/NederlandseDigitaleDienst/design-system** (the NLDD `nldd-*` web components, from `@nldd/design-system`). Do not hand-roll custom UI elements when a design-system component exists.

The design system ships its own skills as the plugin `nldd-design-system`,
which `.claude/settings.json` enables from the `nldd` marketplace and updates
automatically. Use `nldd-design-build` for the component hierarchy,
nesting rules and layout patterns, `nldd-design` to look up a component,
attribute, slot or icon, and `nldd-design-validate` (`npx nldd lint`) after
writing or changing `nldd-*` markup. This repository keeps no copy of that
guidance: a copy goes stale with every release of the design system. An agent
other than Claude Code installs the plugin from
https://github.com/NederlandseDigitaleDienst/ai-plugins, or reads the skills in
the design-system repository under `skills/`.

The element prefix is `nldd-`, with two l's. Older prose may still write
`ndd-`; that is stale.
Check an attribute against the package's own `.d.ts` before using it — a web
component with an attribute it does not know renders nothing and reports
nothing, so a guessed attribute fails silently and only in the browser.

### Icon names

When an icon has an alias, prefer the **alias name** over the canonical name — e.g. `icon="harvest"` not `wheat`, `icon="info"` not `info-circle`, `icon="new-account"` not `person-circle-badge-plus`. Aliases are more meaningful and stable; the alias list lives in the design system at `src/components/content/icon/icon-aliases.js`.

### When you can't build what you want with these components

Do **not** silently improvise. Follow these steps in order:

1. **Reconsider the design choice.** Investigate whether the design should be different. Try to conform to existing choices already made elsewhere in regelrecht (look at how other views/components in `frontend/` and `frontend-lawmaking/` solved similar problems) before introducing anything new.
2. **If you still can't proceed: stop and ask.** Tell the user explicitly that you need to take a shortcut, describe what's missing, and ask for permission. The user can then say whether it should be done differently or whether they will request a new feature/component from the design system. Do not take the shortcut without approval.

### Reporting additional CSS

If you needed **any additional CSS styling** on top of the design-system components (overrides, custom spacing, layout hacks, etc.), you **must report this explicitly** to the user — list exactly what custom CSS you added and why. Custom styling on top of the design system is a signal that may need a design-system change, so it must never be hidden.

## Proof-of-concepts

`poc.regelrecht.rijks.app` is één ZAD-component (`poc`) met de pocs erachter,
elk achter een eigen wachtwoord, gerouteerd binnen `packages/poc-portal`. Hoe
het portaal werkt en waarom het één component is:
`docs/src/content/docs/components/poc-portal.md`.

Een poc toevoegen, wijzigen of zijn status aanpassen: lees eerst de
**`poc-add`**-skill. Daar staan de indeling, de subpad-aanpassingen, de plekken
in de deploy die met de hand bij moeten, en de reden achter de regels hieronder.

Drie dingen om te weten voordat je hier iets aanraakt:

- **`corpus-poc/` is geen geldend recht.** Behandel het niet als het corpus: het
  gaat niet door `just validate`, en de harvester heeft er niets mee te maken.
- **Elke poc draagt een `status` en een `voorbehoud`**, allebei verplicht en
  zonder default, op alle drie de plekken: kaart, inlogscherm en een strook
  binnen de poc zelf.
- **Wachtwoorden staan alleen in ZAD**, nooit in de repo. Anne zet ze zelf. Een
  poc zonder wachtwoord mag nooit voor iedereen open staan.

## Published papers are frozen

`docs/src/research/` holds published work: one generated `.html` per paper
with its companions, each produced by a converter next to the paper's LaTeX
source (the page under `docs/src/pages/research/` names which). **Never edit these to match the current state of the
code.** A paper is a claim someone made at a moment in time, and the record of
what was true then is the whole point of citing it. A paper that silently tracks
the codebase cannot be cited at all.

This comes up because the code moves past the paper. RFC-016 added collection
operations to an engine the paper describes as having none ("There is no
aggregation over collections: no `SUM`, no `COUNT`, no iteration"). That
sentence stays. It was accurate when written, and the reader who follows a
citation to it needs to find what the author wrote, not a retrofit.

If the divergence matters, say so somewhere that is not the paper: the RFC that
supersedes it, a docs page, or release notes. If a paper genuinely needs to
change, that is an erratum or a new version, and it is the author's call, not a
side effect of a code change.

## RFC Process

This project uses an RFC process for design decisions.

- **Location**: `docs/src/content/rfcs/`
- **Process document**: See `docs/src/content/rfcs/rfc-000.md`
- **Template**: Use `docs/src/content/rfcs/template.md`

### When to Write an RFC

Write an RFC for:
- Law representation format changes
- Execution engine architecture changes
- Cross-cutting design patterns
- Integration patterns between components

Before you write, edit or review an RFC, read the `rfc-writing` skill. It holds
the frontmatter fields and the full rules for changing an accepted RFC.

### An accepted RFC is not rewritten

An accepted RFC records what was decided then. **Never rewrite its body to match
a changed design:** replacing the title, the central concept or the field
definitions takes a **new RFC**, and the old one goes to `status: Superseded`
with a line pointing at its replacement.

- `status` and `implementation` in the frontmatter do change. Updating a renamed
  reference, adding a note about a later RFC, or adding a pointer when one point
  is amended needs no supersede.
- A factual error may be corrected in place, but only with its source named and
  an entry under `## Corrections`. A fact that changed after acceptance gets a
  note instead. A correction never changes what a concept means, what a category
  contains or what the design does. When anyone disputes that a change is
  factual, treat it as a design change.
- Review questions may be appended as a labeled section of open questions. Do
  not list a reviewer in `authors` for questions or small corrections.

## Code Reviews

After completing significant code changes, review them with the `code-reviewer`
skill (`.claude/skills/code-reviewer/SKILL.md`) before committing.

Run that review in a fresh subagent when your tool has one (in Claude Code: the
Agent tool with `subagent_type: "general-purpose"`), so the review does not
inherit the reasoning that produced the change.

## CI/CD and Deployment

What CI checks, which checks are required, and how the merge gates and the
merge queue work: `docs/src/content/docs/operations/ci-cd.md`. Which components
are deployed where, previews, cleanup, ZAD CLI and secrets:
`docs/src/content/docs/operations/deployment.md`. The instructions below are
what changes how you act.

### The Claude review merge gate

**Claude review completed** is a required check. It passes only once the
automated review has run to completion for this commit and left no finding
marked `🔴 **Critical**`. How it establishes that, and what it cannot protect
against, is in `docs/src/content/docs/operations/ci-cd.md#the-claude-review-gate`.

- **There is no override.** Fix the Critical finding and push again. Do not add
  an escape hatch (a label, a magic comment, an environment variable): an agent
  operates one as easily as a person, while it reads as a human judgement.
- **Wait on the job's `status`, never on the number of review comments.** Zero
  comments means "still running" as often as "nothing to report".
- **No review on the head commit? Start one by hand** with
  `gh workflow run "Claude Code Review" -f pr=<n>`, then rerun the failed gate
  (`gh run rerun <run id> --failed`); the gate takes that review over. Rerunning
  an old `pull_request` run does not help, because it keeps the commit it was
  started for. Toggling the PR to draft and back to ready also works.
- **A PR that edits `.github/workflows/claude-code-review.yml` gets no automatic
  review**: the action skips itself when the file differs from the default
  branch, and the gate then blocks. Such a PR needs a human review and an admin
  merge.
- **Do not rename the step "Record that the review ran"** without changing
  `PROOF_STEP` in `script/await-claude-review.sh`, and do not change
  `CRITICAL_MARKER` without changing the review prompt. The test suites bind
  both pairs; a mismatch makes the gate read past every finding.
- Every comment the review writes ends with `<!-- claude-review -->`; snapshot
  and cleanup select on that line, not on the author.
- A red outcome must state what was established and name no cause it has not
  tested ([issue #1178](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/1178)).
- The logic lives in `script/await-claude-review.sh` and
  `script/claude-review-comments.sh`; change a path that decides green or red
  only together with its test suite next to it.

### Security updates

A Dependabot security update skips the five-day cooldown and turns
**Security update approved** green only once an engineer with write access has
approved it, on the commit being merged; after a rebase or push the approval no
longer counts. That check is not a required status check, so nothing technically
stops a merge: do not merge a security update without that approval.
`claude-dependabot.yml` does not merge security updates either. Details:
`docs/src/content/docs/operations/ci-cd.md#the-security-update-gate`.

The Mattermost notification in that workflow reads its webhook from the
**Dependabot** secret store, not the Actions one. The logic is in
`script/require-security-approval.sh` with its test suite.

### The merge queue

`main` merges through a merge queue. Put a PR in it with:

```bash
gh pr merge <nr> -R NederlandseDigitaleDienst/regelrecht --squash
```

"The merge strategy for main is set by the merge queue" is a notice, not an
error. Do not pass `--delete-branch`; the repository deletes the branch itself.
The GraphQL queries and the `gh run list` command below are in
`docs/src/content/docs/operations/ci-cd.md#the-merge-queue`.

- **A successful command does not mean the PR is queued.** Check
  `mergeQueueEntry`.
- **A PR that drops out of the queue stays `OPEN`.** Never wait for the state to
  leave `OPEN`; follow `mergeQueueEntry` (`MERGED` is done, `OPEN` with
  `mergeQueueEntry: null` is a drop) and read the reason from the
  `REMOVED_FROM_MERGE_QUEUE_EVENT` timeline item.
- **A failure in the queue does not show on the PR.** Find the red run with
  `gh run list --event merge_group`.
- **Flaky test in the queue**: when a test the PR does not touch fails in the
  queue while the PR's run and the latest `main` run are green, queue it once
  more. If it drops a second time on the same failure, find the cause instead of
  queueing it again, and open an issue for the flaky test.
- **When the required checks in the branch protection change, update
  `REQUIRED_CHECKS` in `script/merge-queue-checks.test.mjs` in the same go.**
  Nothing reminds you: the protection changes with a button, not a commit.
- **A required job may skip in the queue (`if:`), but its workflow must run on
  `merge_group`.** A workflow that does not run leaves the check on "Expected"
  and hangs every entry.
- Keep "Require branches to be up to date before merging" off.
- `enforce_admins` is on, so a stuck entry cannot be bypassed: take it out of
  the queue, merge, switch the queue back on.

### Previews

A PR builds and deploys nothing unless it carries the **`deploy:preview`**
label. Add it only when someone needs a running preview; removing it (or
closing the PR) deletes the preview. `deploy:<component>` labels force a
component to build and do nothing without `deploy:preview`. Fork PRs never
build.

A preview sleeps 48 hours after its last deploy. Wake it with the `zad-wake`
skill before a smoketest or `check-deployment`; how sleep-mode works is in
`docs/src/content/docs/operations/deployment.md#sleeping-previews`.

### Cleanup

All image cleanup beyond a PR's own `pr-N` tags runs through
`script/ghcr-cleanup.mjs` from `scheduled-cleanup.yml`. Extend that script; do
not add a second cleaner next to it, because two cleaners do not know each
other's exceptions and production runs on a `sha-` tag. What it protects and
why: `docs/src/content/docs/operations/deployment.md#cleanup`.

### Debugging deploy-preview failures

A timeout on the wait ("Timed out after 900s waiting for the task") only means
ZAD was slower than the window; the deployment carries on. An error with a
status or an exception is what needs diagnosing: `zad logs <deployment>` (e.g.
`zad logs pr429`) and look for `ERROR` lines. `Could not extract URL from
result` with `"status": "superseded"` is harmless; re-run only that job. The
full procedure, including resetting a broken preview database, is in
`docs/src/content/docs/operations/deployment.md#debugging-a-failed-preview-deploy`.

### ZAD CLI

Use [`zad-cli`](https://github.com/RijksICTGilde/zad-cli) with `ZAD_API_KEY`
and `ZAD_PROJECT_ID` in `.env`. Install and common commands:
`docs/src/content/docs/operations/deployment.md#zad-cli`.
