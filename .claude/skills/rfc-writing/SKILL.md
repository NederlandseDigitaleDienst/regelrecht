---
name: rfc-writing
description: RFC frontmatter fields, and what may change in an accepted RFC (supersede, note or factual correction). Use when writing, editing, correcting, superseding or reviewing an RFC under docs/src/content/rfcs/.
---

# Writing and changing RFCs

When to write an RFC, and where the process document and the template are, is
in `AGENTS.md` under "RFC Process". For the prose, follow the `docs-writing`
skill.

## RFC Metadata (frontmatter)

RFC metadata lives in YAML **frontmatter**, not a bold-labelled body preamble.
The fields are `title`, `status`, `implementation`, `topic`, `date`, `authors`,
optional `depends_on`, and optional `short_title`. `topic` files the RFC under a
group on the RFC index; the allowed values live in `docs/src/lib/rfc-topics.ts`.
The docs site
(`docs/src/pages/rfcs/`, parsed by `docs/src/lib/rfcs.ts`) renders `status` and
`implementation` as NDD tags and the rest as a header line — there is no rehype
preamble plugin.

Two orthogonal fields, both required on every RFC so an absent tag never reads
as "unknown":

- **`status`** — lifecycle only: `Draft | Proposed | Accepted | Rejected | Superseded`.
  A built-and-merged RFC is `Accepted`, not `Draft`; "Draft" means the design
  itself is unsettled.
  `Reserved` is the one status outside that lifecycle: a placeholder holding a
  number an open pull request has claimed. It needs `reserved_by` (the PR URL) and
  carries no `implementation`; see the comment in `docs/src/content.config.ts`.
- **`implementation`** — build state: `Implemented | Partially implemented | Not implemented`.
  Independent of `status` (code can land ahead of acceptance). Ground the value
  in the actual codebase, not the RFC's aspirations.

## An accepted RFC is not rewritten

Once an RFC is accepted it records what was decided then, so a change of design
gets a **new RFC** and the old one goes to `status: Superseded` with a line
pointing at its replacement. The text underneath stays as it was written. This
is the same reason the published papers are frozen: a document that quietly
tracks the code cannot be cited, and a reader who follows a reference has to
find what the author wrote.

The frontmatter is not the design. `status` moving to `Superseded` or
`Rejected`, and `implementation` tracking what is built, are records *about* the
document and are expected to change; that is what those fields are for. What
stays put is the body: the claim the author made, apart from the factual
corrections described below.

What else needs no supersede: updating a reference when another document is
renamed, and *adding* a note about what a later RFC did with the old decision.
An RFC that is amended on one point, rather than replaced, keeps its status and
gains a pointer; its own text stays as it was.

What does need one: replacing the title, the central concept, or the field
definitions. The case that produced this rule: schema v0.7.0 renames the channel
RFC-012 describes from `untranslatables` to `markings`, and the first attempt
rewrote RFC-012 to match. That would have made every existing citation to it
point at a document about a different field, while a version on schema v0.5.x
still carries `untranslatables` and the engine still reads it. The RFC keeps its
text and goes to `Superseded` instead, and the RFC introducing the new channel
carries the new design.

A factual error in the body may be corrected in place: a wrong article or lid,
a wrong body or organization, an example that relies on a regulation that had
already lapsed when the RFC was accepted, a citation that points at the wrong
source, an example filed under the wrong category because the facts about it
were wrong. The rule protects the decision, and a wrong article number is not a
decision the author made. A fact that was true when the RFC was accepted and
changed later (a regulation that lapsed since, a deadline that moved) is not an
error; it gets a note, not a correction. Two conditions. The correction names
its source: the statute, or the review that found it, as a link to the pull
request or issue. And every corrected RFC ends with a `## Corrections` section
that lists each one: the date, what changed, and where the correction came
from, so a reader who cited the old text can see what moved. A correction that
changes what a concept means, what a category contains, or what the design does
is not a factual correction; it gets an issue or a new RFC. When anyone disputes
that a change is factual, treat it as a design change.

Questions from a linked review (a pull request or issue) may be appended to an
accepted RFC as a clearly labeled section of open questions: like a note, they
change no decision. A reviewer whose text substantially lands in the body may
be added to `authors`. Open questions and small corrections credit the reviewer
in their own section instead, because `authors` reads as endorsement of the
design and a reviewer who questions it should not be listed as its author.
