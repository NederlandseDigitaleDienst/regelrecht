---
title: "Pipeline"
description: "A PostgreSQL-backed job queue that orchestrates and tracks the law-processing workflow."
---

The pipeline is a PostgreSQL-backed job queue and law status tracking system that orchestrates the law processing workflow.

## Overview

- **Language**: Rust
- **Location**: `packages/pipeline/`
- **Database**: PostgreSQL
- **Key feature**: Reliable concurrent job processing with `FOR UPDATE SKIP LOCKED`

## Architecture

The pipeline coordinates two processing stages: **harvesting** (downloading laws from wetten.nl) and **enrichment** (adding machine-readable logic via LLM).

```mermaid
flowchart LR
    subgraph Pipeline
        Q[Job Queue]
        S[Law Status Tracker]
    end
    subgraph Workers
        HW[Harvest Worker]
        EW[Enrich Worker]
    end
    BWB[BWB / wetten.nl] -->|XML| HW
    HW -->|YAML| Corpus[Corpus Juris]
    HW -->|claim/complete| Q
    EW -->|claim/complete| Q
    Q --> S
    LLM[LLM Provider] -->|machine_readable| EW
    EW -->|enriched YAML| Corpus
```

## Modules

| Module | Purpose |
|--------|---------|
| `job_queue.rs` | Job creation, claiming (`FOR UPDATE SKIP LOCKED`), completion, failure with auto-retry |
| `law_status.rs` | Per-law status tracking through 11 states |
| `harvest.rs` | Harvest execution: download XML from BWB, convert to YAML |
| `harvest_request.rs` | The one entry point for "request a harvest", shared by the pipeline API and the admin API |
| `law_fetch.rs` | Fetching the text of a law for one traject, without a language model |
| `traject_harvest.rs` | Harvest of a law for one traject as a job that chains an enrichment |
| `enrich.rs` | Enrichment execution: call the LLM to add `machine_readable` sections |
| `enrich_v2/` | The model-free parts of enrichment: the request, the write scope, checks, capability plan, reference graph, closing pass |
| `document_convert.rs` | Uploaded document (docx, PDF and others) to a markdown werkdocument |
| `law_convert.rs` | Uploaded PDF or Word document to a base rulework, followed by a task-flow enrich |
| `law_migrate.rs` | Lift a version of a rulework to schema v0.7.1 (structurally v0.7.0); a version at v0.8.0 or later is left alone |
| `markings.rs`, `untranslatables.rs` | Persist the markings and untranslatables the enrichment agent reports |
| `tasks.rs` | Personal review tasks that tie a finished job to the account that requested it |
| `feature_flags.rs` | Read and write the shared `feature_flags` table |
| `worker.rs` | Polling loops for the harvest and enrich workers |
| `health.rs` | The small HTTP health endpoint inside each worker |
| `api/` | Handlers of the `pipeline-api` service |
| `models.rs` | Data types: `Job`, `LawEntry`, `JobType`, `JobStatus`, `LawStatusValue`, `Priority` |
| `config.rs` | Configuration from environment variables |
| `db.rs` | Connection pool creation and migration runner |
| `error.rs` | Error types (`PipelineError`) |

## Binaries

| Binary | Source | What it is |
|--------|--------|------------|
| `regelrecht-harvest-worker` | `src/bin/harvest_worker.rs` | Claims `harvest` and `traject_harvest` jobs |
| `regelrecht-enrich-worker` | `src/bin/enrich_worker.rs` | Claims `enrich`, `document_convert` and `law_convert` jobs, which share the LLM CLI environment and the hourly budget |
| `regelrecht-pipeline-api` | `src/bin/pipeline_api.rs` | Internal HTTP service, see [Pipeline API](#pipeline-api) |
| `law-check` | `src/bin/law_check.rs` | Runs the deterministic enrichment checks over ruleworks, without database, git or model. Exits 1 on schema errors; `--strict` fails on every finding; `--corpus` adds the cross-law binding check |
| `law-source` | `src/bin/law_source.rs` | Compares a rulework's text with the official BWB toestand. Exits 1 when an article drifts, is missing or is fabricated. `--rewrite` replaces the text with the official one and keeps `machine_readable` per article |
| `law-migrate` | `src/bin/law_migrate.rs` | Lifts versions of ruleworks to schema v0.7.1 (the v0.7.0 shape; v0.7.1 changed only descriptions) and validates the result. A version at v0.8.0 or later stays as it is and is validated against its own schema. A required field it cannot fill is reported, never guessed; it writes only with `--write` |
| `enrich-once` | `src/bin/enrich_once.rs` | Runs the real enrichment loop against a directory on disk, without database or git, so a worker change can be tried on one law locally |

Run the four tools from `packages/` with
`cargo run -p regelrecht-pipeline --bin <name> -- <args>`. The usage of each is
in the doc comment at the top of its source file.

## Job Lifecycle

```mermaid
stateDiagram-v2
    [*] --> Pending: create_job
    Pending --> Processing: claim_job (FOR UPDATE SKIP LOCKED)
    Processing --> Completed: complete_job
    Processing --> Pending: fail_job (retries left)
    Processing --> Failed: fail_job (max attempts reached)
    Processing --> Pending: reap_orphaned_jobs (heartbeat stale)
    Processing --> Failed: reap_orphaned_jobs (no retries)
    Pending --> Cancelled: stop requested
    Processing --> Cancelled: stop seen at a heartbeat
```

Workers claim jobs atomically using PostgreSQL's `FOR UPDATE SKIP LOCKED`, so multiple workers can safely process jobs concurrently without blocking each other.

### Automatic Retries

When a job fails and has attempts remaining (`attempts < max_attempts`), it returns to `Pending` for retry. Default `max_attempts` is 3.

### Orphan Reaping

A worker that holds a job records a heartbeat on it every 30 seconds
(`heartbeat_at`), from the moment it claims the job until it is done. A job in
`Processing` whose last heartbeat is older than the orphan timeout (default 5
minutes) is reset to `Pending` or marked `Failed`. That is how a crashed or
restarted worker is handled.

How long a job has been running does not count: a worker that keeps beating
keeps its job, and the job timeout (`WORKER_JOB_TIMEOUT_SECS`) decides when it
gives up. The heartbeat itself stops 10 minutes after the job timeout, so a
worker that is alive but stuck (a hung `git push`) loses its job to the reaper
instead of holding it until the pod restarts. A database outage longer than
the orphan timeout also costs the jobs in flight, because no heartbeat lands
while the database is down. Before the heartbeat, the
reaper measured from `started_at`, so a run still working past the orphan
timeout was put back to `Pending` and its result refused when it finished.

### Stopping a job

A member of a traject can stop two kinds of run in it: an enrichment delivered
as review tasks, and a document conversion. Both routes in the editor API
(`DELETE /api/trajects/{ref}/runs/{job_id}`, and the older
`DELETE .../corpus/documents/jobs/{job_id}` for conversions) call
`traject_runs::stop_traject_run`. The corpus-wide runs, law conversions and
traject harvests cannot be stopped this way.

A pending job becomes `Cancelled` at once, and its input goes: the input blobs
of an enrichment, the upload of a conversion. A processing job gets
`cancel_requested_at`. The worker's heartbeat reads that column on every beat
and fires a token; the worker drops the run, which kills the agent's whole
process group, and marks the job `Cancelled`. The worker therefore stops within
one heartbeat interval, 30 seconds, plus the time it takes to kill the agent.
The heartbeat keeps beating while the worker winds down, so the reaper leaves
the job alone.

A stopped job delivers nothing: no result blobs, no review tasks, no proposals
kept for a later run, and no continuation job. It gets no failure task either,
since nothing failed, and no retry. A job that fails or is reaped after a stop
was requested also ends as `Cancelled` (`fail_job`, `fail_job_terminal` and
`reap_orphaned_jobs` read the column), and the reaper's aftercare drops its
blobs without creating a task.

A stop can arrive while the worker delivers the result. The delivering
transaction locks the job's row first (`stop_requested_for_update`) and checks
for a stop under that lock, and the stop is one `UPDATE` that only touches a
`Pending` or `Processing` row. Whichever takes the lock first decides: a stop
that came first discards the result and cancels the job; a stop that waited
finds the job `Completed` and changes nothing. A job never ends both completed
and stopped. A run that finished just before the stop may already have queued
its continuation job; that is a new run, and is stopped on its own.

`Cancelled` is a terminal status. It does not count as active, so it blocks
neither a new request for the same law (`idx_unique_active_enrich_job`,
`traject_enrich_active`) nor the target name of a new upload.

## Law Status Tracking

Each law in the corpus progresses through processing states:

```mermaid
stateDiagram-v2
    [*] --> Unknown
    Unknown --> Queued: harvest job created
    Queued --> Harvesting: worker claims job
    Harvesting --> Harvested: harvest succeeds
    Harvesting --> HarvestFailed: job retries exhausted
    HarvestFailed --> Harvesting: re-queued (fail count below threshold)
    HarvestFailed --> HarvestExhausted: fail count reaches threshold
    Harvested --> Enriching: enrich job claimed
    Enriching --> Enriched: enrichment succeeds
    Enriching --> EnrichFailed: job retries exhausted
    EnrichFailed --> Enriching: re-queued (fail count below threshold)
    EnrichFailed --> EnrichExhausted: fail count reaches threshold
    Harvesting --> NotHarvestable: no consolidated text
    NotHarvestable --> [*]
```

`NotHarvestable` is the terminal one. A work can have no consolidated text to
harvest because it was withdrawn, is not yet in force, or has only been
announced. The skip reason is uniform, so the status is a single value and the
precise reason and date go into the harvest job's result. The job is completed
rather than failed, so it is never retried; a future law can be re-harvested by
hand once its text appears.

## Pipeline API

Besides the workers, the crate builds one HTTP service, `pipeline-api` (`src/bin/pipeline_api.rs`, image `regelrecht-pipeline-api`). It has no public address and no authentication of its own. The editor API forwards `/api/harvest/*` to it (see `PIPELINE_API_URL` on [Editor API](./editor-api)) and does the auth checks in front of it.

| Route | Purpose |
|-------|---------|
| `POST /harvest` | Create a harvest job for one law |
| `POST /harvest/batch` | Create harvest jobs for several laws |
| `GET /harvest/status` | Job and law status |
| `GET /harvest/search` | Search BWB for a law to harvest |
| `GET /harvest/validity` | Whether the law in `?bwb_id=` applies today, from its BWB manifest: `{"status": "in_force"}` (with `last_day` when the end is already known), `{"status": "ended", "last_day": "2017-12-31", "repealed_on": "2018-01-01"}` or `{"status": "not_yet_in_force"}`. `last_day` is `null` for a law that was withdrawn before it had a text. `repealed_on` is BWB's date of repeal, when it has one; with a repeal that reaches back it is later than the day after `last_day`. 502 when BWB gives no usable answer |
| `GET /health` | Liveness |

## Harvest Worker

The harvest worker:
1. Polls the queue for pending harvest jobs
2. Downloads law XML from BWB (wetten.nl)
3. Converts XML to YAML via the harvester library
4. Writes YAML to the corpus
5. Creates enrich jobs for each LLM provider, but only when `ENRICH_AUTO_ENQUEUE` is on (it is off by default) and the law is not `enrich_exhausted`
6. Creates follow-up harvest jobs for the laws the harvested text references

Before the corpus queue it looks at the `traject_harvest` queue, every two
seconds while it is idle, because someone in the editor waits for those jobs.
The corpus queue keeps its own backoff (`WORKER_MAX_POLL_INTERVAL_SECS`). The
worker runs one job at a time, so a fetch waits for a harvest that is already
running.

A `traject_harvest` job with `deliver: "fetch"` (`law_fetch.rs`) fetches the
version of one law that is in force today. The worker converts it to YAML and
stores the text with the job; it has no access to the traject's repository. The
[editor API](/components/editor-api#traject-corpus) picks the text up and
commits it. The conversion runs here and not in the pipeline API because a large
law takes a few hundred megabytes. Such a job gets one attempt, and one account
can have five of them going. Jobs with `deliver: "task"`, which chain an
enrichment, are no longer created; the worker still runs the ones queued
earlier.

Two mechanisms pull in further laws, each with its own limit:

- **References in the text.** Step 6 follows the external references the
  harvester finds in the XML. A follow-up job carries its parent's depth plus
  one, and the chain stops at `MAX_HARVEST_DEPTH` (1000, in `harvest.rs`). That
  constant guards against runaway recursion and is not a tuning knob; the chain
  normally ends because every referenced law is already harvested or queued.
- **Related legislation from enrichment.** After an enrich job, the related
  legislation the agent reports (delegated regelingen, cross-law sources, legal
  bases the harvester misses) is harvested only while the enrich job's depth is
  below `RELATED_HARVEST_MAX_DEPTH` (default 2). This is the limit that bounds
  how far one enrichment can grow the corpus.

## Enrich Worker

The enrich worker:
1. Polls the queue for pending enrich jobs, within the hourly budget (`ENRICH_HOURLY_LIMIT`)
2. Spawns an LLM CLI process to generate `machine_readable` sections
3. Writes progress to the job every 10 seconds (see [Progress and stalls](#progress-and-stalls))
4. Computes coverage score (the stored `law_entries.coverage_score` is the cumulative fraction of articles with `machine_readable`; the per-run delta rides in the job result)
5. Pushes the result to a per-provider branch (`enrich/` followed by the provider name, `opencode` or `claude`) for review

The hourly budget applies to the `claude` provider, which runs on a personal
subscription token, whatever the worker's own `LLM_PROVIDER` is: a user picks
the provider per enrichment in the editor. It counts claude runs per clock hour
(Europe/Amsterdam), and because it is counted in the `jobs` table it survives a
restart. Once the claude runs of the hour are used up, claude jobs wait for the
next hour and the worker keeps running jobs for other providers. The `opencode`
provider (VLAM) has no cap for now. The budget fails closed: without
`ENRICH_HOURLY_LIMIT`, or with `0`, no claude job runs, so a forgotten variable
cannot spend the subscription on the whole corpus.

### Large laws and agent sessions

A large law does not fit in one agent session. The worker splits it into
windows of at most `ENRICH_MAX_ARTICLES_PER_RUN` articles (default 15) and owns
the cursor itself: it lives in `.enrichment.yaml` on the `enrich/{provider}`
branch, each chunk pushes its own result, and the next chunk is queued in the
same transaction that completes the current one. A law of N articles is done in
at most `ceil(N / 15)` successful runs, whatever the model does.

The walk skips the entries that hold the text of an
[annex](./harvester#annexes), because a model belongs to the article that refers
to the annex. The context the agent gets does list the annexes an article
names. This holds for every window mode, also when `ENRICH_MAX_ARTICLES_PER_RUN`
is 0, and annexes do not count in the coverage score. The editor offers no
enrichment of a single annex; a request that names one through the CLI or the
API does enrich it.

Task-flow enrichments (`deliver: task`) walk the same windows but push nothing.
Each window is its own job with its own review tasks. The next job takes the
current job's result as its input blobs: the proposal, so the next window
builds on what this one enriched, and `.enrichment.yaml`, which carries the
cursor. A window's review tasks cover the articles that window changed. The
last window is wider: its closing reconcile pass and binding check run over the
whole law, so it can also carry tasks for articles from earlier windows.

A new law (`new_law`, from an upload or a harvest into a traject) is created as
a whole, so its windows produce no review task along the way. Only the last
window does, with the complete law as one proposal. If a window fails for good,
the requester gets a failure task and the earlier windows' work is lost; the
law has to be uploaded or harvested again.

When an existing law takes more than one window, a window whose proposal cannot
be compared article by article fails and is retried, the last window included.
It does not fall back to one task for the whole law, because that proposal also
contains the earlier windows' articles, and approving it would silently restore
changes a reviewer had rejected.

Within one window, `ENRICH_SESSION_REUSE` decides how the translation pass and
the feedback rounds of the gates share an agent session: all of them (`window`,
the default), only the repairs of the hard gates (`repair`), or none (`off`). It applies to
the claude provider and never crosses a window. Token use and cost of every
call land in the job result (`agent_calls`, `usage`), which is how the modes are
compared; `enrich-once --session-reuse` prints the same table locally.

The reasoning behind both, including why a window follows document order rather
than "the next articles without `machine_readable`", is in the doc comments on
`plan_chunk` and `SessionReuse` in `enrich.rs`.

### Requests and scope

What an enrichment is asked to do travels in the job payload as `request`, with
a `version` and a `scope`. The type is `EnrichRequest` in
`enrich_v2/request.rs`, and it is the only definition: the editor-api, the
admin API and `enrich-once` build that type and write none of its keys by hand.

| `scope.kind` | What the run does |
|---|---|
| `whole_law` | Walks the law from the cursor on, a window at a time. A payload without a `request` means this. |
| `articles` | Enriches the articles in `scope.articles` in one run and moves no cursor. An article stands for its entry and every entry the harvest hung under it: `69` covers `69.1` and `69.1.a`. |

A request can also name a `recipe`: which skills the agent is sent through.
A recipe is a variant of `Recipe` in `enrich_v2/request.rs` and a list of steps
in `chain()` in `enrich_v2/capabilities.rs`; the planner, the prompt and the
list of denied tools read that list, so a new recipe needs no change there.

| `recipe` | What the run does |
|---|---|
| `translate` | Writes the model from the text (`law-generate`) and checks it against the text (`law-reverse-validate`). A request without a `recipe` means this. |
| `verify` | Checks the model that is there against the text and corrects what the text does not support (`law-reverse-validate` alone). Only for a request for articles, because the walk over a whole law keeps its cursor for the translation. The run may only change the entries that had a model: one it writes for an entry without a model is put back and kept like any other change outside the scope. A check that finds nothing to correct succeeds and delivers no review task. |

The gates and the scope are the same for every recipe. A request carries the
lowest version that can express it: version 2 when it names a recipe other
than `translate`, version 1 otherwise, so a request that asks for nothing new
still runs on a worker from before recipes.

A worker refuses a payload whose `version` is higher than the one it reads
(`CONTRACT_VERSION`), and it refuses a field inside `request` that it does not
know at a version it does know. Before this, a worker dropped what it did not
recognize and ran what was left, and what is left of "enrich article 3" is
"enrich the whole law". A worker from before requests existed still does that,
which is why a new kind of request is only sent once every worker that can
claim the job has been deployed with the version that reads it.

A task-flow job that is refused fails for good and its requester gets the
failure task. A refused job that the reaper finds takes its law out of
`enriching` and gets no retry, because the retry would be queued without the
request.

A request for named articles is delivered as review tasks (`deliver: task`) and
gets no follow-up job. The corpus-wide lane refuses it. That lane reads a run
that did not finish the law as one window of a walk and queues the next one
for the whole law, and it marks the law `enriched` when a run reports the walk
finished. A request for articles is neither.

Runs on different articles of one regelwerk in one traject go side by side,
whichever model runs them; a run for the whole regelwerk, or one that shares an
article with a run already going, waits. `Scope::overlap` decides what two
scopes share, with an article covering what the harvest hung under it, and
`job_queue::traject_enrich_overlap` checks a new request against the runs of
that regelwerk in that traject under an advisory lock. The proposals of two
runs on different articles are reviewed and taken over article by article,
each spliced into the regelwerk as it is at that moment; only a run whose
result could not be split into articles delivers one task for the whole
regelwerk, and taking that over replaces the file. Runs that finish side by
side write their [kept proposals](#kept-proposals) one after the other
(`kept_proposals::lock`). A run that finishes later can keep a draft for an
article another run has just delivered, as a run started after that one
could already; the next run of that article then gets the draft beside its
text. The
unique index `idx_unique_active_enrich_job` leaves a request for articles
alone and still refuses a second run for the whole law with the same provider,
which the corpus-wide lane and the follow-up jobs rely on.

A request for articles gets the binding gate as soon as it has written,
wherever the walk over the law stands. The gate asks two things. Inside the
requested articles a reference to nothing is a defect once the walk has
finished and a possible forward reference before that, as it is for a window.
Outside them the request changes nothing, but it can break what is there: it
renames an output, and an article it never opened now reads a name that no
longer exists. Such a reference is put to the agent with the instruction to
repair it in the requested articles, and the job fails when it is still
broken afterwards. A reference outside the request that was already dangling
before the run is left alone. Someone who asks for article 3 gets a proposal
for article 3, and the rest of the law still runs.

The closing pass follows a request only on a law whose walk has finished, and
then connects inside the requested articles alone. A request from the editor
never meets that condition: the task flow keeps no cursor, so such a run does
not know whether the law was walked. A new input of a requested article is
therefore not connected to an output elsewhere in the law by the run itself.

A request for an article that already has a model rewrites that model, and the
rewrite counts as the output of the run. A window of the walk gets no such
credit: there the run has to add a model, record a gap or report what it
reviewed, because the cursor moves on the strength of it.

In the editor a member of a traject chooses between the open article and the
whole regelwerk when asking for an enrichment. The editor API checks that the
regelwerk has each article and takes at most 15 in one request. Nothing in
the editor API checks which version the workers run, so the rule above holds
here too: the workers get the version that reads a request's scope before the
editor API that sends one.

A run with a window is held to it: a window of the walk, a request for
articles, and each slice of a window that `ENRICH_WINDOW_CONCURRENCY` splits.
After the translation pass and after every feedback round, the worker compares
the law with what it was before the run. It puts back each entry outside the
window that changed, removes each entry that was added, and restores each entry
that was removed, inside the window too. This happens before the next gate
reads the file, so the gates judge the law the run delivers.

The restore keeps as much of the file as it can, and checks its own result
before using it. First it puts the lines of the restored entries into the file
the agent left. If that does not check out, it puts the lines of the entries
the agent was allowed to change into the file from before the run; a run that
changed nothing inside its window then leaves that file byte for byte. As a
last resort it writes the parsed law out again, which loses the comments. The
order of the entries and the keys beside `articles` are not held.

What was put back is in the job result as `scope_reverted`: the entry, what the
run had done to it (`changed`, `added` or `removed`), the pass after which it
was restored, and in `proposed` the `machine_readable` the run had written for
it, when it wrote one of at most 32 KiB. A window that
`ENRICH_WINDOW_CONCURRENCY` split reports its entries without `proposed`. A
feedback round that follows is told which entries were put back, so that it
fits its own entries to them and does not make the same change again. A law that cannot be compared, because a pass left it
unreadable or two entries carry the same number, is left as it is. The pass is
then listed in `scope_unchecked`, and the next pass is compared with the same
law from before the run.

The closing reconcile pass and the binding gate write across the whole law on
purpose, also when they follow a request for articles on a law whose walk had
already finished. Where either wrote, the final schema gate starts from the law
as they left it, and the entries the binding repair changed join its window.

### Kept proposals

A model a run wrote for an entry outside its window is not delivered, and it is
not thrown away either. In the task flow the worker keeps it when the run
finishes, in the table `enrich_kept_proposals`: one per entry of a regelwerk in
a traject, with a digest of the entry's `text` and the articles the run was
asked for. A newer proposal for the same entry replaces the older one. Every
review task of the run carries the numbers of the entries in `put_back`, and in
`put_back_kept` those a proposal was kept for. Left out of both are an entry
the run added and an entry the run delivered itself, which a split window can
put back when one agent writes in another's slice. Nothing is kept for an entry
the run left without a model of its own.

Whoever requests an enrichment hands what is kept to the worker as
`.enrichment-kept.json`, an input file beside the law, and a walk passes the
file on from window to window, so a model the first window wrote for an entry
further on reaches the window that owns that entry. The worker adds the
proposals for the entries of its window to the context brief as an earlier
draft that nobody reviewed, to be checked against the text of the law. It never
applies one. A proposal written against another text than the entry has now is
left out, and so is one that is not a YAML mapping or that carries a code
fence, because the brief is a prompt. A run that delivers a proposal for the
entry removes what was kept for it.

A corpus-wide run keeps nothing: it has no traject to keep it under.

### Readers in other laws

The worker in the task flow has one regelwerk and no corpus, so it cannot see
which articles in other laws read an output it is about to rename. Whoever
requests the enrichment can. The editor API looks the readers up in the
traject (see the [implements-index](/components/corpus#the-implements-index))
and hands them over as `.enrichment-stelsel.json`, an input file beside the
regelwerk. Per reader it holds the law, the article, what it reaches here (an
output, an article or an open term) and how: `source_output`,
`source_article`, `source_projection`, `implements` or `overrides`. The file says whether the list
is complete, and holds at most 400 readers; a list that was cut counts as
incomplete. The names in it come from other regelwerken and end up in a prompt, so the
worker drops a reader whose law, article or name holds anything but letters,
digits, spaces and `_ - . :`, or runs past 120 characters, and counts the list
as incomplete then too.

The worker uses the file twice. The context brief gains a section with the
readers of the articles of this run, so the agent sees them before it writes.
And the binding gate of a request for articles compares the result against
them: a reader whose reference held before the run and no longer holds is put
to the agent with the instruction to keep or restore the name, and the job
fails when it is still broken afterwards. A reference that already reached
nothing before the run is left alone. The brief says the same thing the gate
enforces: where the law's text seems to require a change that breaks a reader,
the agent keeps the name and reports it, because changing two laws together
is a person's decision.

Without the file the worker does what it did before. No file means nobody
computed the readers, which is different from a file that lists none. The
editor API waits five seconds for the lookup, because the first one in a
traject builds the index; after that the job is queued without the file and
the lookup finishes in the background for the next request. In a walk over
the whole regelwerk the file travels along to each next window, and there the
readers appear in the brief only: the gate that checks them runs for requests
for articles.

### The type gate

After the schema gate, the worker asks the engine whether it would load the law.
The engine refuses a whole law on one finding, so a regelwerk that is
schema-valid can still fail to open in the editor. The gate finds that while the
agent that wrote the article can still repair it. It asks two things:

- **The load rules**, which the schema cannot express. An article that produces
  two decisions breaks one (RFC-045). The rules are the engine's own list,
  `load_refusals` in `load_check.rs`, which loading a law goes through as well,
  so a rule added there also holds here. A rule names its first fault per
  article: a second fault of the same rule in one article only shows once the
  first is repaired. These findings start with `[load]`.
- **The type check**: the nullability rules of RFC-036 and the typing rules of
  RFC-037. These findings start with the rule, such as `[T4]`.

The gate is hard, like the schema gate: the findings go to the agent for one
round, and a finding that survives fails the job, which then commits nothing.
A round that leaves the law unreadable to the engine fails the job as well.

While the walk is under way the gate reports only on the articles of its
window. It leaves out what a later window has yet to write: a call to an article
(`source.article`), a request for its decision (`requests`) or a reference to its
fact. The window cannot repair that and the job would fail on every attempt.

A load refusal the agent is not asked about is recorded in `unmeasured` on the
gate, and the job does not fail on it. That is one about an entry outside the
window (`3.2` and `3` are different entries here), one that waits on a later
window, or one of no article, such as a `valid_from` that is no date. So a run
that breaks another article records that and does not repair it.

The gate runs a second time after the closing pass and the final schema gate,
in the result as `types-final`, because those write too. In the run that ends
the walk this second time covers the whole law, so it also reports what an
earlier window left, and the calls that were left out before. If its repair
writes, the result is held to the schema once more, without another round.
A request for articles keeps to its articles both times, also on a law whose
walk has finished.

Three limits:

- The law is checked on its own. The part of rule N5 that compares an input
  with the output of another law needs that law, and `just validate` checks it
  against the whole corpus.
- A law the engine cannot read before any round ran, such as a file over the
  size the engine takes, is not checked. The result says so in `unmeasured`, and
  the job does not fail on it. This includes the few load rules that apply while
  the engine reads the file, where it stops at the first refusal.
- Some load refusals only show once another is repaired. One that shows up in the
  last round fails the job.

`ENRICH_FEEDBACK_ROUNDS=types=0` turns the gate into a measurement: the
findings are in the result, no round runs and the job does not fail on them.

### Progress and stalls

The claude provider runs with `--output-format stream-json`, so the worker
reads each event as it happens: assistant turns, tool calls, a partial event
per token, and the closing `result` with the token use. Every 10 seconds the
worker writes `jobs.progress` with two parts:

- at the top level, the note the agent writes before each step (`phase`,
  `step`, `total_steps`), as before;
- under `worker`, what the worker saw: the current call (`translate` or a
  gate), the last call started, how long the current one has run, how long ago the agent last wrote anything, the
  number of turns and tool calls, the last few tool calls (`Edit
  laws/…/law.yaml`), and how many of the law's articles carry
  `machine_readable` so far. The tool summary names the tool and what it works
  on, never the text it writes.

The job detail sheet on the Harvester page shows this while a job runs, and
keeps the last state on a job that stopped. That is the place to look when a
run times out: the error itself also ends with a line on what the agent did
last. When the claude CLI exits with an error, such as an API call that kept
failing, the error also carries the reason the CLI gave in its closing
`result` event. The CLI writes nothing to stderr in that case, so without it
the job would only say `exit status: 1`.

In the editor, *Taken* and the details of a run show less: the step and, in the
details, how many articles of the law are executable. `run_activity.rs` derives
both from the JSON, and the editor's API sends nothing else from it. The step
follows from the last call the worker started, so it is the same for every
provider. It stays while the worker runs its own checks between two calls and
after the last call until the job ends, the commit of its result included.
With `ENRICH_WINDOW_CONCURRENCY` above 1 the windows share it, and the step is
that of whichever window started a call last. The
agent's note is not used. There is no percentage: a gate only calls the agent
when it has findings, and the article count covers the whole law, so it can be
complete while the gates still run. Claiming a job clears the progress of an
earlier attempt. A worker that lost its claim can still write progress for a
moment, because the write carries no claim. A claude job held back by the hourly budget shows as queued,
because the reason is only in the worker's log.

A claude call that writes nothing for `ENRICH_AGENT_IDLE_SECS` (default 600)
is stopped as stalled, and fails like a timeout, with the same retries. With
partial events on, a long answer arrives as a stream of events, so silence
means no token at all. The limit is generous because an API retry after an
overload is silent for a while too. `0` turns the check off. The check leaves
opencode alone, because it writes an event per finished part and can be quiet
for longer, and it leaves the document and law conversions alone, because a
converter run through Bash is silent while it works.

With `ENRICH_WINDOW_CONCURRENCY` above 1 the windows of a job share one view
of the agent: the counts add up, and the stall check fires only once every
window has gone quiet.

### Definitions and units

The `law-generate` skill writes every constant in `definitions` in the
structured form, with a `type` and, for a quantity, a `type_spec.unit`
(RFC-023). Money is `type: amount` with `unit: eurocent`.

The deterministic check `definition-type` reports a definition that holds a
number without a `type`, because nothing then says whether 0.137 is a share or
a factor, or whether 3971900 is cents. Its findings go back to the agent as a
feedback round.

### LLM Providers

`LLM_PROVIDER` selects `opencode` (the default) or `claude`. The binary and model
come from `OPENCODE_PATH` / `OPENCODE_MODEL` or `CLAUDE_PATH` / `CLAUDE_MODEL`,
with `LLM_PATH` and `LLM_MODEL` as the fallback for either. `LLM_PROVIDER` is the
worker's default: a job that names a provider in its payload runs on that one,
which is how the editor lets a user pick a model per enrichment.

The `opencode` provider talks to VLAM, the language model API of SSC-ICT, and
the editor shows it under that name. Its model lives in
`packages/pipeline/opencode.json`; the model is DeepSeek, under VLAM's alias
`vlam-code-vast`. The only route to VLAM is the platform service `vlam` on ZAD, which puts `VLAM_API_URL`
(a proxy into VLAM) in the pod. At startup the enrich worker writes opencode's
user configuration with `$VLAM_API_URL/v1` as the endpoint. Without that
service the provider has no endpoint, and the worker logs a warning. The key
comes from SSC-ICT, not from ZAD, and is set as `VLAM_API_KEY`; the worker
writes it to opencode's `auth.json`, readable by the worker alone. It does this
only where the image's `opencode.json` exists, so a worker started on a
developer's machine leaves their home alone. `enrich-once` never does it and
runs on the opencode configuration and credentials the developer already has.

Before the worker starts, the image's entrypoint logs `VLAM check` lines: the
model as VLAM lists it, the result of one short chat call, and whether the
model answers a call that offers it a tool. Together they show on every deploy
whether the key works and whether the model can do the tool calls an
enrichment depends on.

The chat call is asked three times: plainly, with `reasoning_effort: low`, and
with `chat_template_kwargs: {thinking: false}`. Each line gives the completion
tokens and whether the reasoning came back in a field of its own, by length
only. A server that ignores a setting answers as if it were absent, so two
lines with the same token count do not prove the setting was rejected.

`limit.output` in `opencode.json` is 0, which makes opencode send its own
ceiling as `max_tokens` on every call: 32000 in version 1.19.5, and whatever a
later version raises it to. The chat call in the check asks for 32000 too, so a
deploy also shows whether VLAM accepts it. That number is written in
`entrypoint-enrich.sh` and has to follow an opencode upgrade. Going above the
ceiling needs `OPENCODE_EXPERIMENTAL_OUTPUT_TOKEN_MAX`.

`limit.input` is 240000, the `max_input_tokens` VLAM lists for the model.
opencode summarizes a session once a step passes that number minus a reserve of
at most 20000, so at 220000 tokens, and a higher output ceiling does not change
that. `limit.context` is required next to it and has the same value. There is
no useful default: without `limit` opencode never summarizes on its token count.
A model with another maximum needs other values here.

opencode asks for permission before it touches a path outside the working
directory or reads a `.env` file. In a worker nobody can answer, and the
automatic rejection ends the run with exit code 0, which looks like an agent
that was done. `opencode.json` therefore denies both: the model gets the error
and continues. Two directories outside the working directory stay available:
`/tmp/opencode`, which opencode's shell tool tells the model to use for
temporary files, and opencode's own directory for long tool output. With
`TMPDIR` set, the first one moves and needs another rule.

If the model reasons before it acts, the reasoning can count against that
limit even when VLAM reports zero reasoning tokens. The three chat lines of the
check show this for the configured model. A step that runs into the limit ends
without finishing what it was writing, and opencode then stops as if the work
were done. The worker warns on `agent step cut off by the output limit`, and the
error of a run that produced nothing says how many steps were cut off.

The VLAM key allows four requests at a time, shared by every deployment that
uses it. `opencode.json` therefore turns off the two things that make opencode
send requests side by side: subagents (the `task` tool) and the request for a
session title, which nothing here uses. An opencode call then sends one request
at a time, and a worker runs one job at a time.
`ENRICH_WINDOW_CONCURRENCY` above 1 multiplies that. Nothing counts requests
across deployments, so more than four workers running an opencode job at once
can still exceed the limit. A worker that has just started also runs the
`VLAM check`, one request at a time, next to its first job.

The worker sets `OPENCODE_PERMISSION` on every opencode call that gets no
shell, such as an enrichment. It denies `bash`, `webfetch` and `websearch`,
plus any tool the chain plan withholds. It also sets
`OPENCODE_DISABLE_PROJECT_CONFIG`, because an `opencode.json` in the checkout,
where the agent can write, could otherwise hand the shell back. opencode then
reads no `AGENTS.md` or `CLAUDE.md` from the checkout either; it still finds the
skills. The document conversion, and the law conversion when it starts from the
raw file, need a shell for their converter and keep these tools.

Every opencode step is logged with why it ended, the tokens it used, and how
many characters it wrote as text, as reasoning and as tool arguments
(`text_chars`, `reasoning_chars`, `tool_input_chars`). Counting needs
opencode's `--thinking`, which the worker passes; without it opencode leaves
reasoning out of its output. Characters are not tokens (count three to four
per token), but the split says where a cut-off step's output went:

- Large `reasoning_chars`: the model was still thinking.
- Large `text_chars`: it was writing prose, or reasoning inline. If the startup
  check says VLAM returns no separate reasoning field, reasoning arrives as
  text.
- A tool call the limit interrupted shows up as `invalid` with a large
  `tool_input_chars` on the cut-off step (opencode repairs the half-written
  call into that tool, with the partial arguments in its error), or as
  `<tool> (error)` with no arguments just after it.

What differs between the two CLIs lives in one dialect per provider, under
`packages/pipeline/src/agent/`: the command line, what a line of output means,
and whether a call can continue a session, stalls when it goes quiet, or names
its model. Starting the process and watching it is the same for both. The tests
play recorded output of each provider through it, from
`packages/pipeline/tests/fixtures/agent-streams/`; the opencode recordings there
are still assembled by hand
([#1895](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/1895)).

The LLM subprocess runs with a stripped environment (allowlisted vars only) for security.

The image pins the claude CLI (`packages/pipeline/Dockerfile`, version
2.1.303). The CLI is a native binary: the image installs the platform package
`@anthropic-ai/claude-code-linux-x64-musl` and links its binary as `claude`,
because the wrapper package `@anthropic-ai/claude-code` only puts the binary in
place from a postinstall script, which the install skips.

The claude provider runs Opus 5.5 (`claude-opus-5-5`) unless `CLAUDE_MODEL` or
`LLM_MODEL` names another model. Left to itself the CLI picks a model from its
version and the subscription behind the token, and that choice moved from Opus
to Sonnet without a change on our side. The stripped environment keeps the
CLI's own variables (`ANTHROPIC_MODEL`, `CLAUDE_CODE_EFFORT_LEVEL`) out.
Without `LLM_EFFORT` the CLI picks the effort too; that depends on a
server-side setting, and the CLI reports it nowhere.
The CLI does report the model, in the `init` event at the start of the
stream-json output. The worker records it: per call in the job result's
`agent_calls`, as `models` on the result, as `model` in `.enrichment.yaml`
(which said `default` when no model was set), and in the progress the
Harvester page shows while a job runs.

opencode writes neither an `init` event nor a closing total. For the model the
worker records the one opencode was told to use. When neither `OPENCODE_MODEL`
nor `LLM_MODEL` names one, the enrich worker takes it from `opencode.json`.
The usage of a call is the sum of its steps' `step_finish` events, with
reasoning tokens counted as output. An opencode call never continues a session, so an opencode
job runs with `session_reuse: off` whatever `ENRICH_SESSION_REUSE` says: every
call is recorded as cold, and no feedback prompt tells it that it wrote the file
earlier in the same conversation.

## Configuration

### Database and workers

| Variable | Default | Purpose |
|----------|---------|---------|
| `DATABASE_URL` | required | PostgreSQL connection string; `DATABASE_SERVER_FULL` is read as fallback |
| `DATABASE_MAX_CONNECTIONS` | 5 | Connection pool size |
| `REGULATION_REPO_PATH` | `./regulation-repo` | Local checkout the workers write to |
| `REGULATION_OUTPUT_BASE` | `regulation/nl` | Directory inside that checkout where harvested laws land |
| `WORKER_POLL_INTERVAL_SECS` | 5 | Queue poll interval |
| `WORKER_MAX_POLL_INTERVAL_SECS` | 60 | Max backoff interval |
| `WORKER_JOB_TIMEOUT_SECS` | 1200 (20 min) | Job execution timeout |
| `WORKER_ORPHAN_TIMEOUT_SECS` | 300 (5 min) | How long a processing job may go without a heartbeat before it is reaped; at least 120 |
| `WORKER_MAX_CONSECUTIVE_RESOURCE_FAILURES` | 5 | Consecutive fork or out-of-memory failures after which the worker exits, so the platform restarts it with a clean process table |
| `EXHAUSTED_THRESHOLD` | 10 | Consecutive failures after which a law becomes `harvest_exhausted` or `enrich_exhausted` |
| `RELATED_HARVEST_MAX_DEPTH` | 2 | Depth up to which related legislation from enrichment is harvested |
| `HEALTH_PORT` | 8000 | Port of the worker's health endpoint |
| `PORT` | 8000 | Listen port of `pipeline-api` |

The corpus checkout is configured by the [corpus library](./corpus)
(`packages/corpus/src/config.rs`). Without `CORPUS_REPO_URL` the workers run
without one.

| Variable | Default | Purpose |
|----------|---------|---------|
| `CORPUS_REPO_URL` | none | Corpus repository to clone and push to |
| `CORPUS_REPO_PATH` | `/tmp/corpus-repo` | Where the clone lives |
| `CORPUS_BRANCH` | derived | Branch to use; a preview deployment derives its own from `HOSTNAME` / `DEPLOYMENT_NAME` |
| `CORPUS_GIT_TOKEN` | none | Token for the central corpus repository only, never for a traject repository |
| `CORPUS_GIT_AUTHOR_NAME`, `CORPUS_GIT_AUTHOR_EMAIL` | `regelrecht-harvester`, `noreply@minbzk.nl` | Commit author |

### Enrichment

| Variable | Default | Purpose |
|----------|---------|---------|
| `ENRICH_HOURLY_LIMIT` | 0 (claude paused) | Claude enrich runs per clock hour; must be set for claude jobs to run at all. opencode runs are not capped |
| `ENRICH_NIGHT_MULTIPLIER` | 1 | Multiplier on the hourly limit between 00:00 and 08:00 (Europe/Amsterdam) |
| `ENRICH_AUTO_ENQUEUE` | off | `true` (or `1`, `yes`, `on`) makes a completed harvest queue enrich jobs; otherwise enrichment is requested explicitly through `POST /api/enrich-jobs` on the [Harvester Admin](./admin) API |
| `LLM_PROVIDER` | `opencode` | `opencode` or `claude` |
| `LLM_PATH`, `LLM_MODEL` | none | Fallback binary and model for either provider |
| `OPENCODE_PATH`, `OPENCODE_MODEL` | the opencode binary, provider default | Binary and model for opencode. Unless this or `LLM_PATH` is set, the entrypoint in the image sets the path to the platform build for the CPU (with or without AVX2) |
| `VLAM_API_KEY` | none | Key for VLAM, used by the opencode provider |
| `CLAUDE_PATH`, `CLAUDE_MODEL` | `claude`, `claude-opus-5-5` | Binary and model for claude |
| `LLM_EFFORT` | none | Reasoning effort passed to the provider (`claude --effort`) |
| `LLM_TIMEOUT_SECS` | 600 (10 min) | Ceiling per agent call |
| `CLAUDE_CODE_OAUTH_TOKEN` | none | Subscription token for the claude provider; several comma-separated tokens are rotated over time |
| `SKILLS_DIR` | `/opt/skills` | Skills baked into the image, linked into the checkout when the directory exists |
| `ENRICH_MAX_ARTICLES_PER_RUN` | 15 | Max articles per enrich run (chunked enrichment); `0` disables chunking |
| `ENRICH_FEEDBACK_ROUNDS` | 1 | Feedback rounds per gate; `2` or `checks=2,marking=3`. The gates are `schema`, `types`, `checks`, `marking`, `reconcile` and `binding` |
| `ENRICH_SESSION_REUSE` | `window` | Session sharing within one window: `window`, `repair` or `off` |
| `ENRICH_STEPS` | every step | Which steps of the chain to run, e.g. `reconcile` for the closing pass alone |
| `ENRICH_WINDOW_MODE` | `entries` | What a window is: `entries` counts entries, `layers` uses the dependency layers of RFC-033 |
| `ENRICH_WINDOW_CONCURRENCY` | 1 | Windows run side by side, each in its own copy of the checkout and its own agent session |
| `ENRICH_CONTEXT_BRIEF` | on | `0` withholds the context brief the worker writes beside the law |
| `ENRICH_MAX_RSS_MB` | 3500 | Memory ceiling for the agent subprocess |
| `ENRICH_AGENT_IDLE_SECS` | 600 | Stop a claude call that writes nothing for this long; `0` turns it off |
| `CODE_COMMIT` | empty | Commit of the running image, recorded in the enrichment metadata |

`LLM_TIMEOUT_SECS` is a ceiling per agent call, and one run makes several: a
translation pass, a feedback round per gate, the closing pass and the final
schema and type gates. The worker lowers it when the job budget cannot hold that many,
so raising `LLM_TIMEOUT_SECS` without raising `WORKER_JOB_TIMEOUT_SECS` buys
nothing.

The shares are not equal. The translation pass writes every
`machine_readable` in its window and is capped at three shares of the job
budget, less a 30 s reserve; each feedback round the run may make is capped at
one, counted from `ENRICH_FEEDBACK_ROUNDS`. A lower `LLM_TIMEOUT_SECS` stays as
it is. With `WORKER_JOB_TIMEOUT_SECS=3900` and one round per gate the caps are
about 1055 s for the translation and 352 s per round. More rounds per gate make
every share smaller.

## Database Schema

The pipeline crate owns the migrations (`packages/pipeline/migrations/`) for the
whole platform database, so the editor API's tables (accounts, trajects, notes,
settings, feature flags) are created here too. The two the pipeline itself runs
on:

**`jobs`** - Job queue with retry tracking, priority ordering, and JSONB payload/result/progress columns. Partial index `WHERE status = 'pending'` for efficient claiming.

**`law_entries`** - Per-law status tracking with foreign keys to harvest/enrich jobs and a coverage score (0.0–1.0).

Next to those, `tasks` and `job_blobs` carry review tasks and their payloads,
and `markings` and `untranslatables` hold what enrichment reported.

Migrations run automatically at startup using an advisory lock for coordination.

## Testing

```bash
just pipeline-test               # Unit tests (no Docker)
just pipeline-integration-test   # Integration tests (Docker + testcontainers)
```

Integration tests use `testcontainers` to spin up ephemeral PostgreSQL instances; no local database setup is required.

## Further reading

- [Harvester](./harvester) - the BWB law downloader used by harvest jobs
- [Architecture](/guide/architecture) - where the pipeline fits in the system
