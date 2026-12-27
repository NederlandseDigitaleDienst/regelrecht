---
title: "RegelHet"
description: "A server that runs one legal process on the cells of chronolexography for many users at once, with a back office for the executor and an admin panel for the other parties, its chronicles in memory or in PostgreSQL."
---

RegelHet is a server that runs one legal process for everyone who uses it: a citizen applies, and an employee of the organization that runs the process decides. The steps are those of the chronolexography PoC, whose kern this server uses as a library. What the component adds is what a shared server needs on top of those steps: a store for the chronicles, sessions, roles, and an API for two kinds of users.

This build keeps its chronicles in memory or in PostgreSQL, and logs in through a test login only. The screens for citizens and for the back office are in `frontend-regelhet/`.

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

One cell is the executor: the organization this server runs the process for, and the only one whose employees log in. It is the cell the case file names under `cel`, here the municipality, or the one `REGELHET_CEL` names. A cell of the case may also run on a server of its own; this server then asks that server what it needs, over the [RegelHet link](/components/regelhet-koppeling). The other cells that run on this server stay in the process, because the steps need their chronicles, but nobody works for them here, and no route returns their chronicle.

Those other cells are external parties, such as the GGD that advises the municipality. Until a server of their own exists, an admin enters what such a party did in the admin panel (`/api/backoffice/beheer/...`). The panel shows a party only what that input needs: the submissions that wait for its decision, its decisions of which no copy reached another cell, and the facts the law requires of it. What it records lands in the party's own chronicle, kept as entered through the panel (`beheerpaneel`) by the admin's account. A cell that runs on a server of its own is no external party: the panel lists it as linked, enters nothing for it, and links to its screens when the configuration gives them.

## Facts the law requires

A regelwerk can require a fact for a record, such as an advice once an application comes in (`required_when` on an item under `acts`, `requires[].when` before schema v0.10.0; RFC-060, RFC-061 and RFC-062). From the chronicles, the kern derives which of those facts nobody has recorded yet. The server keeps no list of its own: every answer below is derived anew.

- A fact the executor records by hand is its open work. `GET /api/backoffice/open-werk` lists it with the form to record it, and a handler records it with `POST /api/backoffice/vastleggingen`, naming the record under `verwijst_naar`.
- The executor waits for a fact that another authority establishes. The same route lists it under `waiting_for`. The admin panel lists it as that party's open work.
- A fact the cell gives to its system (`executors` in `cel.yaml`) is recorded in the step that made it required. The store keeps such a record as made by the article that declares the fact, through the channel `beleid`, and the chronicle and the timeline mark it under `door_het_systeem`.

The forms of `GET /api/formulier` leave these lists out, since they name the records of every applicant.

An act that a regelwerk only makes possible is in none of these lists. In the parking card case, ordering and handing out a card can follow a decision that grants one (`procedure_transitions`, RFC-062), but no article requires it. A handler records such an act from the menu Vastleggen, which offers every fact the regelwerk lets the executor record on its own. Once the chronicle holds a decision, the sheet asks which one the record is about and sends it as `verwijst_naar`. "Geen besluit" is a valid answer, but the form does not go without one: without the reference, a hook that reads the decision gives an unknown outcome, and the record is missing from the citizen's timeline.

The work queue does not derive which act can still follow which decision ([#2303](https://github.com/NederlandseDigitaleDienst/regelrecht/issues/2303)). Once there is a decision, an empty Te doen tells a handler that no step is required and names what the menu offers, whether or not it was recorded before.

## How a request runs

Each step loads the chronicles of all cells of the case from the store at one moment, runs the step of the kern (`packages/poc-chronolexografie/src/kern.rs`), and writes what it recorded back in one commit. A commit writes in the chronicle of one cell. A cell that needs a fact another cell records asks that cell, which answers from its own chronicle (RFC-061): the GGD's advice lands in the GGD's chronicle alone, and the municipality asks the GGD what it says. The kern records each step in one chronicle; should a step still record in two, the server stores nothing and refuses it with `422`. The commit names the head at which it read the cell it writes to, and the head of every other cell it read (`ChronicleStore` in `src/store.rs`). When another request appended to any of them in between, the commit is refused and the server runs the step again on the new state; after three runs it answers `409`.

A writing request may carry an `Idempotency-Key` header. Sent again by the same account with the same request, it gets the first answer and nothing is recorded twice. The same key from another account, or with another request, is refused with `409`. A login through the case's login step takes no key: the stored request leaves out the password, so a replay would skip its check.

The day of a step comes from a clock (`src/clock.rs`) that starts on the case's `speeldatum` and that an admin sets with `PUT /api/backoffice/klok`. The day an admin set is kept in the store, beside the chronicles. A linked server can take its day from another instead ([The test clock](/components/regelhet-koppeling/#the-test-clock)); it then refuses to be set itself.

## Storage

`REGELHET_STORE` chooses where the chronicles live. With `memory`, the default, they live in the process (`InMemoryStore` in `src/store/memory.rs`): empty at every start and gone when the server stops, together with the sessions. With `postgres` they live in PostgreSQL (`PostgresStore` in `src/store/postgres.rs`), at the database that `DATABASE_URL` names, or else `DATABASE_SERVER_FULL` as ZAD sets it. Any other value stops the server, and so does `postgres` without a database. A server that cannot reach or migrate its database does not start; it never falls back to memory.

Everything lives in the schema `regelhet` of that database, sqlx's migration table included, apart from whatever else the database holds. At startup the server runs the migrations in `packages/regelhet/migrations/` under an advisory lock, so of several instances that start at once one migrates and the others wait. The table `grams` holds one row per record, with its cell and its number in that cell's chronicle. Beside it the schema keeps the heads of the chronicles, the receipts of idempotency keys, the test clock, and the generation that a reset raises. A trigger refuses to change or delete a stored record; only emptying the test environment may truncate the chronicles. Each record carries a format version. When one record is in a format this build does not know, the server refuses the whole chronicle. The sessions of the login go to a table `sessions` in the same schema. Each instance holds at most `REGELHET_DB_MAX_CONNECTIONS` connections (5, at least 2).

A commit is one transaction that appends to one cell. It locks the head of that cell for update and the heads of the cells it only read in shared mode, one by one in the order of the cells' names. Of a commit that read a cell and one that appends to it, the second to lock the head waits for the first. If the appending commit went first, the other sees the moved head and is refused. Records are numbered per chronicle; nothing in the store orders records of different chronicles.

For each record the store keeps the account whose request recorded it (`recorded_by`) and the channel that account came in by (`recorded_via`): `testlogin` for a login, `beheerpaneel` for the admin panel, and `beleid` for a fact a cell's system recorded, with the article that declares the fact in place of an account. Both are empty for what the server records itself, such as the beginning of the case. Beside the chronicles the store keeps, per idempotency key, the request, the account and the answer, and the day an admin set the clock to.

A request that holds the character U+0000 is refused with `422`, on either store, because PostgreSQL cannot keep that character in `jsonb`. The contract tests in `src/store/contract.rs` take any `ChronicleStore`, and both stores run the same set; the PostgreSQL store runs it on a test database: in the `db` leg of CI the PostgreSQL service container, and locally a container that testcontainers starts.

## Surfaces

Citizens and employees can each have an instance of their own. `REGELHET_SURFACE` says which: `burger`, `backoffice`, or `all` for both on one address, the default. Two instances on the same PostgreSQL database share the chronicles and the test clock: a citizen applies at one, and an employee decides at the other on what the citizen sent. They are separate processes that never talk to each other. With the chronicles in memory two instances share nothing, so there only `all` runs the whole process. A route of the other side is not registered, so it answers `404`. On the instance for citizens a session never keeps an employee's role, and on the back office a session with only the citizen's role holds no role at all. Each surface has its own session cookie, and a session made on one surface is no session on the other.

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
| `GET /api/casus` | citizen or employee | The case and today's date, with this server's cell as `cel`. On a server for another cell, the case's own cell moves to `andere_cellen` |
| `GET /api/formulier` | citizen or employee | The forms, with what the UI spec says of each field |
| `GET /api/klok` | citizen or employee | Today's date, and that the clock can be set |
| `GET /api/ik` | citizen or employee | Who is logged in and what the account may do |
| `GET /api/dossier` | citizen | The records about the citizen (`grammen`) and what the kern says of them (`stand`) |
| `GET /api/dossier/waarom/{id}` | citizen | Why a decision in the dossier came out so |
| `GET /api/dossier/uitkomsten/{id}` | citizen | What a submission in the dossier gives under its own article, such as the last day to decide |
| `GET /api/dossier/tijdlijn/{id}` | citizen | The timeline of an application in the dossier |
| `POST /api/indieningen` | citizen | A submission: `artikel` (the case's own when left out), `op`, `velden` |
| `POST /api/formulier/systeem` | citizen | What the system would fill in a form and what each check says of it; records nothing |
| `GET /api/backoffice/cellen/{cel}/kroniek` | reader | The executor's chronicle; another cell's answers `403` |
| `GET /api/backoffice/werkvoorraad` | reader | The executor's submissions that wait for a decision |
| `GET /api/backoffice/open-werk` | reader | The facts the executor records by hand, and those it waits for |
| `GET /api/backoffice/waarom/{id}` | reader | Why a decision of the executor came out so |
| `GET /api/backoffice/uitkomsten/{id}` | reader | What a submission gives under its own article |
| `GET /api/backoffice/tabellen/{id}` | reader | The tables of the UI spec beside a submission |
| `GET /api/backoffice/tijdlijn/{id}` | reader | The timeline of an application, within what the executor has seen |
| `POST /api/backoffice/voorvertoning` | handler | What a decision would come to, with why only under `?waarom=true`; records nothing |
| `POST /api/backoffice/vastleggingen` | handler | A fact of the executor: `cel`, `feit`, `velden`, `verwijst_naar` |
| `POST /api/backoffice/toezendingen` | handler | A copy of a decision of the executor: `besluit` |
| `POST /api/backoffice/besluiten` | decider | A decision on a submission of the executor: `op`, `na`, `bevindingen` |
| `PUT /api/backoffice/klok` | admin | Set the date: `{ "datum": "YYYY-MM-DD" }` |
| `POST /api/backoffice/testomgeving/leegmaken` | admin | Empty the test environment |
| `GET /api/backoffice/beheer/partijen` | admin | Per external party what waits for it |
| `POST /api/backoffice/beheer/vastleggingen` | admin | A fact of an external party |
| `POST /api/backoffice/beheer/voorvertoning` | admin | What a decision of an external party would come to |
| `POST /api/backoffice/beheer/besluiten` | admin | A decision of an external party |
| `POST /api/backoffice/beheer/toezendingen` | admin | A copy of a decision of an external party |

A citizen's application gets the login field from the login, and every other field the UI spec has the system fill from the server; a request that sends such a field is refused with `422`. A submission that refers to a record must refer to one in the citizen's own dossier. An employee names records by id, and a record outside the executor's chronicle answers `404`, the same as one that does not exist.

The server serves the built screens of its surface from `REGELHET_FRONTEND`, and its API alone when that directory is missing. The screens are a Vue app in `frontend-regelhet/`, built once per surface (`all`, `burger`, `backoffice`), each into its own directory under dist. They call only the routes above. The work queue reads `GET /api/backoffice/werkvoorraad` and `GET /api/backoffice/open-werk`; the admin panel reads `GET /api/backoffice/beheer/partijen`.

The image `regelrecht-regelhet` (`packages/regelhet/Dockerfile`) holds the server, the three builds of the screens, and the manifest with the directories it names. CI builds it when its files change, and the deployment runs it as the component `regelhet` behind the PoC portal (see [Behind the PoC portal](#behind-the-poc-portal)). This build runs in test mode only.

## The timeline of an application

`tijdlijn/{id}` gives, for any record, the application at the top of its chain, every record that belongs to it in the order it happened, and what can or must happen next. Which records belong and their order come from the kern (`tijdlijn.rs` in the PoC). The next steps come from what the kern knows of those records, never from a step of a particular law. There are four kinds:

- a submission that waits for a decision;
- a fact the law requires that nobody has recorded yet, with who records it;
- a decision of an external party that has not been sent on;
- a deadline that runs for a submission against a decision.

A citizen gets the part within their dossier, an employee the part the executor has seen (`src/timeline.rs`).

After a submission the citizen lands on a page of its own, `/burger/ontvangen/{id}`, so a reload sends nothing again. Under "Wat er nu gebeurt" it lists the timeline of the submission: first what happened, then what is open. A fact the decision waits for comes before the decision. Where the UI spec names the outcome that holds the last day to decide (`deadline`), the row of the decision shows that day from `GET /api/dossier/uitkomsten/{id}`.

## Tables beside a submission

The UI spec can put tables beside a submission (`tabellen`), each row built from records of the chronicles (`src/table.rs`). A row shows only what the executor has seen: its own records, and what reached it from another cell. A lookup in a column is the one exception, since it reads every cell's chronicle. The server refuses to start on a lookup of a fact that no article of the executor requires, so the executor may see what it looks up.

## Messages to the citizen

What a message to the citizen holds follows from the law: the outputs of a decision and of the hooks that fire on its stage `BEKENDMAKING`. The templates in `packages/regelhet/berichten.yaml` only place them, in the house style of `berichtteksten.yaml`. The server checks the templates against the law when it loads the case. A template that misses an output or names one the law does not give does not stop the server: it starts, shows no record as a message, and gives the reasons under `berichten.weigering`. `just regelhet-check` does fail on such a template, and so does CI. `packages/regelhet/BERICHTEN.md` describes the template model.

## Heavy evaluations

A preview, why a decision came out so, a decision, and the outcomes and tables beside a submission each take a whole decision with the engine's trace. Their memory adds up, so an instance runs at most `REGELHET_HEAVY_LIMIT` of them at once, 2 by default. A request waits up to `REGELHET_HEAVY_WAIT_SECONDS` (30) for its turn and then gets `503`. Set the limit together with the memory limit of the container.

## Emptying the test environment

An admin empties the test environment with `POST /api/backoffice/testomgeving/leegmaken`. Every chronicle goes, with what the admin panel entered, the answers kept under idempotency keys and the day the clock was set to. Then the case's beginning is recorded again. Sessions stay, so nobody is logged out. A commit read before the reset is refused, so no step lands half on the old state.

## Behind the PoC portal

RegelHet runs as the unpublished ZAD component `regelhet` and is reached only through the [PoC portal](/components/poc-portal), at `/regelhet/` on `poc.regelrecht.rijks.app`, behind that PoC's password. The portal forwards the path unchanged. The image runs the linked servers of `packages/regelhet/instanties.yaml` in one process, each under its own path below `/regelhet/` ([The PoC host](#the-poc-host)). A server on its own serves itself under the prefix in `REGELHET_BASE_PATH`, `/` by default. Either way the routes sit under that path, the logout returns to it, and the session cookie is scoped to it, so the other PoCs on the host never receive that cookie. The session cookie is always `Secure`. The browser reaches the portal over HTTPS, but the portal forwards plain HTTP, so the server cannot see which scheme the browser used. Each server serves both sides (`REGELHET_SURFACE=all`) in test mode, so whatever a visitor records is gone at the next deploy.

A build with a relative base (`POC_BASE=./`) names its files as `./assets/…`. The server writes its path in front of each of them and names the path in a `<meta name="regelhet-basis">`. The image builds the screens that way, so one build serves every path; every call to the server goes through `src/gedeeld/basis.ts`, which reads the path from that element. A build for one path (`POC_BASE=/regelhet/`) still works under that path.

### The PoC host

A deployment of RegelHet is one server with one cell, the binary `regelrecht-regelhet`. To show a [link](/components/regelhet-koppeling) behind one address and one password, the image runs a second binary, `regelrecht-regelhet-poc` (`packages/regelhet/src/bin/regelhet-poc/`). It starts several of those servers in one process, each under a path of its own, and nothing about the server changes for it.

`REGELHET_INSTANTIES` names a YAML file that lists the servers. Per server the file gives its `pad` and, where it differs from the process, its `manifest`, `casus`, `cel`, `klok_van` and `titel`. The port, the surface, the store and the screens are the process's own. The host refuses the variables that configure one server: `REGELHET_BASE_PATH`, `REGELHET_CEL`, `REGELHET_KLOK_VAN` and the three `REGELHET_KOPPELING_*` variables.

Servers that run the same case are linked as peers, each with its own store and its own key. They reach each other at `http://127.0.0.1:<port><pad>`, through the same port as a visitor, so a question between two of them crosses the loopback signed and checked as between two machines. Each server makes its key when the process starts and gives the public half to the others, pinned; nothing about the keys is configured. The admin panel links a peer's `voorkant` to its path.

Two paths may not overlap, because the session cookie of the one would reach the other. `/regelhet/gemeente/` and `/regelhet/ggd/` can stand side by side; `/regelhet/` and `/regelhet/ggd/` cannot. A request for a path above the first server, such as `/regelhet/`, is redirected to it. `/health` answers once, for the whole process. With more than one server the host refuses a PostgreSQL store, because the servers would share one schema. They keep their chronicles in memory. A restart empties all of them at once, so no server remembers what another has forgotten.

On the portal the file holds the municipality of Wilgendaal at `/regelhet/gemeente/` and its GGD at `/regelhet/ggd/`, following the municipality's clock. The court runs in both. A citizen applies at the municipality; the request for medical advice then appears in the work list of the GGD, whose employee records the advice there. A server or a case is added with an entry in that file; ZAD needs no change.

## Running it locally

```bash
just regelhet                 # both sides on http://localhost:7180
just regelhet-check           # does the case of the manifest start?
just poc-regelhet             # the PoC host: linked servers under /regelhet/, as behind the portal
```

To keep the chronicles between runs, or to run the two sides apart, start the server with `REGELHET_STORE=postgres` and a `DATABASE_URL`. Give each side its own `REGELHET_SURFACE` and `REGELHET_PORT` on the same database.

`just regelhet-check-all` checks every manifest under `packages/regelhet`.

Open the screens on `localhost`. Chrome and Firefox keep a `Secure` cookie on `http://localhost`, but not on plain HTTP to any other host. Through a LAN address or `host.docker.internal` the login seems to succeed, but the next request has no session.

Most tests run on a fictitious case of the crate itself, `packages/regelhet/tests/fixture`: a card that a fictitious municipality grants to whoever lives there. The tests of the login step use the PoC's test source `tests/bron-inlogstap`.
