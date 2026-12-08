---
title: "RegelHet"
description: "A server that runs one legal process on the cells of chronolexography for many users at once, from the application to the decision, with its chronicles in memory or in PostgreSQL."
---

RegelHet is a server that runs one legal process for everyone who uses it: a citizen applies, and an employee of the organization that runs the process decides. The steps are those of the chronolexography PoC, whose kern this server uses as a library. What the component adds is what a shared server needs on top of those steps: a store for the chronicles, sessions, roles, and an API for two kinds of users.

This build stops at the decision. What follows it, such as requests to other parties and the admin panel, comes in a later build.

## Overview

- **Language**: Rust (Axum)
- **Location**: `packages/regelhet/` (crate `regelrecht-regelhet`)
- **Port**: 8000, or 7180 with `just regelhet`
- **Process**: the disabled parking card of the fictitious municipality of Wilgendaal, from `packages/regelhet/bron.yaml`

## What it runs

The server loads one source manifest at startup, in the `bron.yaml` format the [PoC portal](/components/poc-portal) serves sources from, read by the same code (`packages/corpus/src/source_manifest.rs`). It reads the manifest from a local path (`REGELHET_MANIFEST`) and fetches nothing itself. A manifest may make several cases, one per case file under `casussen/`; `REGELHET_CASUS` then names the one to run. Without it the manifest must make exactly one. The server refuses to start when the manifest makes no case, when it makes several and none is chosen, or when the chosen one does not load.

The manifest of this crate shares the parking card with the PoC instead of copying it. Most entries map a directory, but an entry may also name one file: the manifest takes the case file `casussen/gehandicaptenparkeerkaart.yaml` and the directory of the same name from the PoC, so the PoC's other cases stay out. The laws of the State come from `corpus/regulation`, the fictitious regelwerken and the cells of Wilgendaal from the PoC. Only the UI spec, `packages/regelhet/ui_spec.yaml`, belongs to this component.

The field that identifies an applicant is the case's own login field, or else the one field the UI spec has the login fill. For the parking card that is `bsn_aanvrager`.

## The executor

One cell is the executor: the organization this server runs the process for, and the only one whose employees log in. It is the cell the case file names under `cel`, here the municipality. The case's other cells stay in the process, because the steps need their chronicles, but nobody works for them in this server, and no route returns their chronicle.

## How a request runs

Each step loads the chronicles of all cells of the case from the store at one moment, runs the step of the kern (`packages/poc-chronolexografie/src/kern.rs`), and writes what it recorded back in one commit. The store (`ChronicleStore` in `src/store.rs`) appends to several cells at once, all or nothing. Each cell in a commit names the head it was read at. When another request appended in between, the commit is refused and the server runs the step again on the new state; after three runs it answers `409`.

A writing request may carry an `Idempotency-Key` header. Sent again by the same account with the same request, it gets the first answer and nothing is recorded twice. The same key from another account, or with another request, is refused with `409`. A login through the case's login step takes no key: the stored request leaves out the password, so a replay would skip its check.

The day of a step comes from a clock (`src/clock.rs`) that starts on the case's `speeldatum` and that an admin sets with `PUT /api/backoffice/klok`. The day an admin set is kept in the store, so every instance on one database runs on the same day.

## Storage

The store in memory starts empty and is gone when the server stops. The PostgreSQL store (`src/store/postgres.rs`) keeps the chronicles in the schema `wetsproces`, with its own migrations in `packages/regelhet/migrations/`. Those migrations came over unchanged from the larger build this one was cut from, so the schema has tables this build does not write yet, such as those of the link between servers and of notes.

| Table | Holds |
|---|---|
| `grams` | One row per record: the cell, its sequence number, the record as `jsonb`, and `recorded_by` and `recorded_via`, the account whose request recorded it and the channel, `testlogin` in this build. Both are empty for what the server records itself, such as the beginning of the case |
| `heads` | Per cell its head |
| `receipts` | Per idempotency key the request, the account and the answer |
| `sessions` | The login sessions, each with the surface it was made on |
| `test_clock` | The day an admin set the clock to |

`grams` is append-only: a trigger refuses every `UPDATE`, `DELETE` and `TRUNCATE`. A request that holds the character U+0000 is refused with `422` in both stores, because `jsonb` cannot store it. Both stores pass one shared set of contract tests (`src/store/contract.rs`).

`receipts` has no retention period yet. A row keeps the whole request, a citizen's number included, for as long as the database exists.

## Surfaces

Citizens and employees can each have an instance of their own on one database. `REGELHET_SURFACE` says which: `burger`, `backoffice`, or `all` for both on one address, the default. A route of the other side is not registered, so it answers `404`. On the instance for citizens a session never keeps an employee's role, and on the back office a session with only the citizen's role holds no role at all. Each surface has its own session cookie, and a session made on one surface is no session on the other.

## Login

This build has the test login only. `POST /auth/testlogin` gives a session with the roles and claims in its body; the citizens' screen sends a number and a name instead, as a simulated DigiD, and takes only a number from the test range that starts with `99999`. Four more routes support the login:

- `GET /auth/testpersonen` lists the accounts to try.
- `GET /auth/simulatie` tells the screen what the simulated login asks.
- `GET /auth/status` says whether a session is logged in.
- `GET /auth/logout` ends the session.

Because anyone can log in as anyone, the server refuses to start when an OIDC variable is set.

A case can log in through a login step of its own (`inloggen.inlogstap`), as a simulated eHerkenning does: the step's cell checks the user name and password and records the authentication.

The roles form a ladder: `regelhet-lezer` reads, `regelhet-behandelaar` handles, `regelhet-beslisser` decides, and `regelhet-admin` also sets the clock. A citizen has `regelhet-burger`.

## API

The keys in requests and answers are those of the kern (`velden`, `bevindingen`, `op`). An error answers `{ "fout": "<reason>" }`.

| Method and path | Who | What it does |
|---|---|---|
| `GET /health` | anyone | `ok` once the server runs |
| `GET /api/uiterlijk` | anyone | The accent color and the title of the screens |
| `GET /api/casus` | citizen or employee | The case and today's date |
| `GET /api/formulier` | citizen or employee | The forms, with what the UI spec says of each field |
| `GET /api/klok` | citizen or employee | Today's date, and that the clock can be set |
| `GET /api/ik` | citizen or employee | Who is logged in and what the account may do |
| `GET /api/dossier` | citizen | The records about the citizen (`grammen`) and what the kern says of them (`stand`) |
| `POST /api/indieningen` | citizen | A submission: `artikel` (the case's own when left out), `op`, `velden` |
| `POST /api/formulier/systeem` | citizen | What the system would fill in a form and what each check says of it; records nothing |
| `GET /api/backoffice/cellen/{cel}/kroniek` | reader | The executor's chronicle; another cell's answers `403` |
| `GET /api/backoffice/werkvoorraad` | reader | The executor's submissions that wait for a decision |
| `POST /api/backoffice/besluiten` | decider | A decision on a submission of the executor: `op`, `na`, `bevindingen` |
| `PUT /api/backoffice/klok` | admin | Set the date: `{ "datum": "YYYY-MM-DD" }` |

A citizen's application gets the login field from the login, and every other field the UI spec has the system fill from the server; a request that sends such a field is refused with `422`. A submission that refers to a record must refer to one in the citizen's own dossier. An employee names records by id, and a record outside the executor's chronicle answers `404`, the same as one that does not exist.

The server serves the built screens of its surface from `REGELHET_FRONTEND`, and its API alone when that directory is missing.

## Running it locally

```bash
just regelhet                 # both sides on http://localhost:7180, store in memory
just regelhet-check           # does the case of the manifest start?
```

With `REGELHET_STORE=postgres` and `DATABASE_URL` the chronicles stay in PostgreSQL. `just regelhet-check-all` checks every manifest under `packages/regelhet`.

Most tests run on a fictitious case of the crate itself, `packages/regelhet/tests/fixture`: a card that a fictitious municipality grants to whoever lives there. The tests of the login step use the PoC's test source `tests/bron-inlogstap`.
