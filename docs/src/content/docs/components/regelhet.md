---
title: "RegelHet"
description: "A server that runs one legal process on the cells of chronolexography for many users at once, behind a login through Keycloak, with its chronicles in memory or in PostgreSQL."
---

RegelHet is a server that runs one legal process, from application to decision and on to objection and appeal, for everyone who uses it. It is one implementation built on the regelrecht method; another system can run the same cells in its own way. The process steps are those of the chronolexography PoC; this component adds what a shared server needs on top of them.

## Overview

- **Language**: Rust (Axum)
- **Location**: `packages/regelhet/` (crate `regelrecht-regelhet`)
- **Intended URLs**: `regelhet.regelrecht.rijks.app` for citizens and `regelhet-backoffice.regelrecht.rijks.app` for employees (not deployed yet)
- **Port**: 8000
- **Process**: the disabled parking card of the fictitious municipality of Wilgendaal, from `packages/regelhet/bron.yaml`

## What it runs

The server loads exactly one source manifest at startup, the same `bron.yaml` format the [PoC portal](/components/poc-portal) serves sources from, read by the same code (`packages/corpus/src/source_manifest.rs`). The server reads it from a local path (`REGELHET_MANIFEST`) and fetches nothing itself. In the image that is the manifest the image ships with; a deployment can put another case at that path, as the Helm chart does: it unpacks a copy of the case into `/case`, or clones the case repository there before the server starts. That repository may be on GitHub or elsewhere. A manifest may make several cases, one per case file under `casussen/`, so that one repository holds several processes. `REGELHET_CASUS` then names the one this server runs. Without it the manifest must make exactly one case. The server refuses to start when the manifest makes none, when it makes several and none is chosen, when it makes none by the chosen name, and when any of its cases does not load.

The first case is the disabled parking card (BABW, article 49). It runs three cells: the municipality that decides, the GGD that examines the applicant and advises, and the administrative court that decides on an appeal. The laws and regulations of the State come from the regelrecht corpus, the fictitious regelwerken of Wilgendaal and the cells from the PoC's corpus; only the case file in `packages/regelhet/casussen/` and the UI spec `packages/regelhet/ui_spec.yaml` belong to this component. The server takes the case's own login field (`inloggen.veld`) as the field that identifies a citizen, or else the one field its UI spec has the login fill (`fill: {by: system}` without a source). Here that is `bsn_aanvrager`, marked in the UI spec. The server refuses to start when it finds no such field or more than one.

## The executor and the external parties

One cell is the executor: the organization this server runs the process for, and the only one whose employees log in to the back office. It is the case's own cell, which the case file names under `cel`; for the parking card that is the municipality. No setting of the server names it, so another case brings its own executor.

The other cells of the case stay in the process, because the steps need their chronicles, but nobody works for them in this server. Modeling them as organizations with employees of their own would not end: the GGD depends on other parties in turn, and those on others. What such an external party does comes in through the admin panel instead. An admin (`regelhet-admin`) enters there, on the party's behalf, what the process allows of it at that moment: the GGD records its advice, the court decides on an appeal and sends a copy of its judgment to the municipality. The panel uses the same forms as the rest of the back office, derived from the law and the UI spec.

What the executor sees of an external party follows the process. The municipality reads what the GGD sends it, which lands in the municipality's own chronicle, and not the GGD's chronicle. The admin panel shows of a party only what an input needs: the submissions that wait for its decision, and its decisions of which no other cell has received a copy. Neither the panel nor any route of the back office returns a party's chronicle.

The admin panel exists in test mode and in stable mode, because until there is a real link with such a party it is the only way its acts reach the process. A party can also run on a server of its own, linked with this one: its staff log in there and see their own requests, and the two servers exchange what each has to know as signed messages. The panel then points to that party's own system, and takes input for it only as a fallback in test mode. [A link between servers](/components/regelhet-koppeling) describes it; it carries facts, so a party that decides, such as the court, stays in the panel.

## A request to an external party and the answer back

Two facts of one article with the same parameters, each established by another cell, form a message: when one cell records the first, the other cell records the second, its receipt, in its own chronicle, in the same step and with the same values. Nothing reads across. The receiving cell answers from its own chronicle, and no letter is simulated beyond those two records. The kern delivers every fact this way (`afleveren` in `kern.rs`), in whichever direction the article points.

For the parking card it runs both ways:

| Direction | Article | The sender records | The receiver records |
|---|---|---|---|
| The municipality asks the GGD for an examination | 9 of the municipality's fictitious policy | `geneeskundig_onderzoek_aangevraagd` | `verzoek_om_geneeskundig_onderzoek_ontvangen` |
| The GGD sends its advice back | 5 of the same policy | `geneeskundig_advies_uitgebracht` | `geneeskundig_advies_ontvangen` |

The request comes from the executor's policy. The case file names, under `bij_aanvraag`, the articles the server runs when an application comes in, with what the system knows of it:

```yaml
bij_aanvraag:
  - artikel: beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#9
    parameters:
      datum_verzoek: date        # the day the application came in
      aanvraag: submission       # the id of the application
    antwoord:
      feit: beleid_gehandicaptenparkeerkaart_gemeente_wilgendaal#5#geneeskundig_advies_uitgebracht
      datum: datum_onderzoek
```

The article gets the fields of the application as well. Its one output, `geneeskundig_onderzoek_aanvragen`, says whether the college asks. It does not while a request about the same applicant is open, nor when the college gave the applicant a card before, since the college may then forgo the examination (article 2, second paragraph, of the Regeling gehandicaptenparkeerkaart). Both come from the municipality's cell, through article 10, which binds them to its answers. When the article says yes, the request and its receipt at the GGD land in the commit of the application. The store keeps `beleid` as their `recorded_via` and the article as their `recorded_by`, so the chronicle shows that the server recorded them by policy and not at anyone's request.

A request stays open until an answer belongs to it: the fact under `antwoord`, recorded by the cell that received the request, with the same values in the fields both hold (here `bsn_aanvrager`) and a day under `datum` on or after the day of the request. A second application from the same applicant while the request is open asks nothing again, and a retry under the same `Idempotency-Key` gets the first answer without recording anything.

The admin panel lists the open requests per party. The admin answers from such a request: the body of `POST /api/backoffice/beheer/vastleggingen` names the request's receipt under `verzoek`, and the server takes the fields the request holds from it, so the form does not ask for the citizen number. The answer is refused when it is another fact than the one under `antwoord`, when it names another applicant, or when its examination is dated before the request. Once answered, the request leaves the list, and the advice reaches the municipality as it always did.

An advice without a request stays possible, for an applicant about whom no request is open. That covers the applicant who had a card before: the policy asks nothing then, but the college may still want an examination. The panel keeps that path in reserve, below the requests, and the form asks for the citizen number. With a request open for that applicant, the server refuses the advice without it, so an answer cannot miss the request it belongs to.

The back office reads the executor's requests through `GET /api/backoffice/verzoeken`: per request the municipality's record, the party it went to, whether it is open, and the municipality's receipt of the answer. It never returns the GGD's records. The employee sees in the timeline of the application that the examination was asked for and whether the advice is in; a request made for an earlier application of the same person, which a new one waits on as well, has a list of its own under what was submitted. The citizen's dossier holds both records of the request, at the municipality and at the GGD, because both name the applicant.

## How a request runs

Where the PoC keeps one visitor's chronicle in the browser, this server keeps every cell's chronicle in a chronicle store. Each step loads all cells of the case from the store at one moment, runs the step of the PoC's kern (`packages/poc-chronolexografie/src/kern.rs`, used as a library), and writes what the step recorded back in one commit. A step can record in more than one cell: the GGD's advice lands in the GGD's chronicle and in the municipality's.

The store (`ChronicleStore` in `src/store.rs`) loads a chronicle per cell and appends to several cells at once, all or nothing. Each cell in a commit names the head it was read at, the number of records in it then. When another request appended in between, the commit is refused and the server runs the step again on the new state. After three runs in all it gives up and answers `409`. A cell the step only read is part of the commit as well, so a decision taken on an outdated view of the GGD's chronicle is refused too.

A writing request may carry an `Idempotency-Key` header. Sent again by the same account with the same key and the same request, it gets the first answer and nothing is recorded twice. The same key with a different request, or from another account, is refused with `409`. Without the header, every request records anew and the store keeps no answer for it. A login through the case's login step takes no key: the stored request leaves out the password, so a replay would skip its check. Only the login step after a Keycloak login commits under a key the server makes from the session and the account, with the password of the simulation, so that requests arriving at once record the login once.

What day it is comes from a clock (`Clock` in `src/clock.rs`). Every step runs on that day and the cell records it as the day of the record. In test mode the day an admin set lives in the store, beside the chronicles, so every instance on one database runs on the same day.

## Storage

Two stores implement `ChronicleStore`. The store in memory starts empty and is gone when the server stops. The PostgreSQL store (`src/store/postgres.rs`) keeps the chronicles in a schema of its own, `wetsproces`, in the database it is given. The schema kept that name through the rename to RegelHet: the chronicles of every running process are in it, and sqlx refuses to start when a migration it applied earlier has changed, so the migrations kept their text as well. Its migrations are in `packages/regelhet/migrations/`, and sqlx's migration table sits in the same schema. They are independent of the pipeline's migrations and touch no table in `public`.

| Table | Holds |
|---|---|
| `grams` | One row per record: the cell, its sequence number in that cell (from 1), the record's id (unique across all cells), a format version, the record as `jsonb`, when it was stored, `recorded_by`, the account whose request recorded it, and `recorded_via`, the channel it came in by: `keycloak`, `testlogin`, `fsc4b`, `beheerpaneel` for what an admin entered for an external party, `beleid` for what the server recorded by the executor's policy, or `koppeling` for what the server of another cell sent (migration `0010_link.sql`) |
| `heads` | Per cell its head |
| `receipts` | Per idempotency key the request, with the account that sent it, and the answer |
| `sessions` | The login sessions of both surfaces, made by the session store (`tower-sessions`) at startup; each carries the surface it was made on |
| `test_clock` | In test mode, the day an admin set the clock to; no row until it is first set |
| `fsc4b_challenges`, `fsc4b_sessions` | The challenges and sessions of [FSC voor Burgers](/components/regelhet-fsc4b) |

`recorded_by` sits beside the record, not inside it: the record says what the law made happen, the column says who asked for it. It holds the Keycloak `sub`, or the account of an app (`fsc4b:` and a key thumbprint). `recorded_via` says which channel: `keycloak`, `testlogin` or `fsc4b`. A record the executor's policy made without a person, such as the request to the GGD or the order of a card, has `beleid` there and the article in `recorded_by` (migration `0009_recorded_via_policy.sql`, see [A request to an external party](#a-request-to-an-external-party-and-the-answer-back)). Both are empty for what the server records itself, such as the case's beginning; `recorded_by` is also empty for records stored before the login existed (migration `0002_recorded_by.sql`), and `recorded_via` for those stored before migration `0003_recorded_via.sql`.

`grams` is append-only, and the database enforces it: a trigger refuses every `UPDATE`, `DELETE` and `TRUNCATE` on it. A request that holds the character U+0000 is refused with `422` in both stores, because `jsonb` cannot store it. A record written in a format version this build does not know is not read; the request fails with `500`, and the server log names the cell, the record and the version.

A commit is one transaction. It claims its idempotency key first, so a retry under the same key waits for the first request and then gets its answer. Then it locks the head rows of its cells in order of name, so that two commits never wait on each other in a circle, and checks every head before it appends. Both stores pass one shared set of contract tests (`src/store/contract.rs`), which includes concurrent commits on one cell.

`receipts` has no retention period yet, and that is an open point. A row keeps the whole request, a citizen's name and number included, for as long as the database exists, while an idempotency key only has to hold for the time a client retries. Two ways are on the table: keep a hash of the request instead of the request itself, or delete receipts after a fixed period, as the sessions are cleaned up now. After that period a retry under an old key runs its step again. The records in `grams` hold the same data for good, so a retention policy for the chronicle itself is a decision of its own.

In the chart (`charts/regelhet`) the database is a CloudNativePG `Cluster` with `helm.sh/resource-policy: keep`: uninstalling the release leaves it and its volume, and a reinstall under the same name takes them up again: it does not start empty. Backups are an option, off by default. `database.backup.spec` is CloudNativePG's `spec.backup` of the Cluster as it is, such as a `barmanObjectStore` with its destination and the Secret of its credentials, and `database.backup.schedule`, a six-field cron expression, adds a `ScheduledBackup`. Both need an object store, which a Fundament cluster does not offer yet. CloudNativePG 1.26 and later prefer the Barman Cloud plugin over `barmanObjectStore`.

## Modes

`REGELHET_MODE` selects the mode and has no default, not even in the image. Without it the server does not start. The mode sets the clock; where the chronicles live is chosen apart from it, with `REGELHET_STORE`.

- `test` uses a clock an admin sets with `PUT /api/backoffice/klok`, starting on the case's `speeldatum`. An admin can also empty the test setup with `POST /api/backoffice/testomgeving/leegmaken`: the records of every cell go, what the admin panel entered for an external party included, with the answers kept under idempotency keys and the day of the test clock, which then stands on the `speeldatum` again. The sessions of the login and of FSC voor Burgers stay, so nobody is logged out; a citizen still logged in sees an empty dossier. It happens in one transaction that first locks the tables in the order a commit takes them. The same transaction records what the case begins with, as at a fresh start, so no request finds the setup empty. A submission whose step read the chronicles before the reset and commits after it is refused by the store: a commit names the generation it read in, and a reset starts a new one. The server then runs the step again on what the reset left, and the submission lands in the emptied setup. On PostgreSQL the chronicles stay append-only: migration `0007_test_reset.sql` lets a `TRUNCATE` through only in a transaction that set `regelhet.leegmaken` itself, which only this route does in the server. Since migration `0008_reset_generation_and_stable.sql`, a server in stable mode marks its database when it starts, and from then on the triggers refuse that `TRUNCATE` as well. Both guard against a mistake in the server, not against a database user who can run SQL. The server log names the account that emptied the setup. The store is `memory` unless `REGELHET_STORE=postgres` asks for PostgreSQL, which gives a lasting chronicle with a clock that can still be moved. On PostgreSQL the day survives a restart, as the chronicles do. With the OIDC variables set it logs in through Keycloak; without them it offers the test login.
- `stable` uses the real date in the Netherlands, in the Europe/Amsterdam time zone, always the PostgreSQL store, and always the login through Keycloak. It refuses to start without the OIDC variables, `OIDC_REQUIRED_ROLE` or `BASE_URL`, and with `REGELHET_STORE=memory`. It also refuses to start without `REGELHET_SURFACE`, or with `all`. It refuses a case with a login step of its own (`inloggen.inlogstap`), and Vlam. In either mode, an OIDC variable set without `OIDC_CLIENT_ID` stops the server, so a half-finished configuration never opens the test login.

| Variable | Default | Meaning |
|---|---|---|
| `REGELHET_MODE` | none | `test` or `stable`. Required. |
| `REGELHET_SURFACE` | `all` in test mode, none in stable mode | Which side the instance serves: `burger`, `backoffice` or `all` (see [Surfaces](#surfaces)) |
| `REGELHET_STORE` | `memory` in test mode, `postgres` in stable mode | Where the chronicles live |
| `DATABASE_URL` | none | The database for the `postgres` store; `DATABASE_SERVER_FULL` is read as fallback. Required with that store. |
| `REGELHET_DB_MAX_CONNECTIONS` | `5` | How many connections an instance holds to that database at most. The chronicles, the sessions and FSC voor Burgers share one pool. At least `2`: the migration holds its lock on one connection while it migrates on another. The startup line names the value. |
| `REGELHET_HEAVY_LIMIT` | `2` | How many heavy evaluations an instance runs at once: a preview, `waarom`, a decision, and the outcomes and tables beside a submission (they take an earlier decision a field refers to, such as the one an objection contests, again with the trace). Each holds a whole decision in memory, so this and the memory limit of the container go together. A request waits for its turn. |
| `REGELHET_HEAVY_WAIT_SECONDS` | `30` | How long such a request waits for its turn. After that the server answers `503` with its reason, and the screens say that the server is too busy. A request whose client goes away while it waits never runs. |
| `REGELHET_MANIFEST` | `packages/regelhet/bron.yaml` | The source manifest |
| `REGELHET_CASUS` | none | The case to run from a manifest that makes several, by the name of its case file: `bedrijfsparkeervergunning` for `casussen/bedrijfsparkeervergunning.yaml`. The error at startup lists the names the manifest makes. The front of an organisation runs no case and refuses it |
| `REGELHET_PORT` | 8000 | The port |
| `REGELHET_FRONTEND` | the build output of `frontend-regelhet/` in the checkout; `/app/frontend` in the image | The built screens, one build per surface in a directory of its name. The server serves `<dir>/<surface>`, and its API alone when there is no `index.html` there |
| `REGELHET_LOGIN` | none | `testlogin` or `oidc`. Without it the OIDC variables decide (see [Login](#login)) |
| `OIDC_CLIENT_ID`, `OIDC_CLIENT_SECRET`, `OIDC_DISCOVERY_URL` | none | The Keycloak client; `KEYCLOAK_BASE_URL` with `KEYCLOAK_REALM` may replace the discovery URL. Required in stable mode. |
| `OIDC_REQUIRED_ROLE` | none | The role every account needs to log in, `regelhet-toegang`. Required with OIDC; a role without the `regelhet-` prefix is refused, because the realm is shared with the editor. |
| `BASE_URL` | none | Where the server is reached, for the redirect back after login. Required in stable mode. An `https://` address marks the session cookie `Secure`, with the test login as well. |
| `REGELHET_SUBJECT_CLAIM` | the case's login key, or `bsn` | The claim that identifies an applicant. Without it the case decides: the key of its login (`inloggen.sleutel`, such as `kvk_nummer`), or `bsn` for a case without one. With Keycloak or FSC voor Burgers it must be set when that key is not `bsn`, and it may not differ from a key the case names. The front of an organisation uses `bsn` unless it is set |
| `REGELHET_ACCENT_COLOR` | none | The accent colour of the screens: the name of an NLDD design-system theme, such as `paars` or `donkergroen`. The server hands it to the screens on `GET /api/uiterlijk`, a route without a login, and they set it as `data-nldd-theme`. A name that is not a theme stops the server at startup. Without it the screens wear `donkerblauw` |
| `REGELHET_TITLE` | the case's `titel` | The title in the bar at the top of the screens, such as `Parkeervergunningen`: at most 80 characters on one line. The server hands it to the screens on `GET /api/uiterlijk` as `titel`, with the case's own `titel` when this is not set. A longer title, or one spread over lines, stops the server at startup, and so does a title on the front of an organisation, whose bar carries the organisation's name |
| `REGELHET_LINK_PEERS`, `REGELHET_LINK_PARTY`, `REGELHET_LINK_KEY_FILE` or `REGELHET_LINK_KEY` | none | The link with the server of another cell of the case; see [A link between servers](/components/regelhet-koppeling) |

When the PostgreSQL store is chosen and the database cannot be reached or migrated, the server stops with that error. It does not fall back to memory.

## Surfaces

Citizens and employees each have their own deployment, with its own address and login. Both run the same image on the same database. `REGELHET_SURFACE` says which one an instance is. What differs between them is decided in one place, `src/surface.rs`.

| | `burger` | `backoffice` | `all` |
|---|---|---|---|
| Routes | the shared routes, the citizen's routes, and FSC voor Burgers when configured | the shared routes and those under `/api/backoffice/` | all of them |
| Roles a session keeps | `regelhet-burger` only | every role but `regelhet-burger` | all |
| Session cookie | `regelhet_burger_session` | `regelhet_backoffice_session` | `regelhet_session` |
| Test accounts | the citizens | the employees and the admin | all |
| Screens | `<REGELHET_FRONTEND>/burger` | `<REGELHET_FRONTEND>/backoffice` | `<REGELHET_FRONTEND>/all` |

A route of the other side is not registered at all, so it answers `404` like any unknown path, also to a session that carries every role. The shared routes are `/health`, the login under `/auth/`, and `/api/casus`, `/api/formulier`, `/api/klok` and `/api/ik`.

On the instance for citizens a request never acts with an employee's role, whatever the token carried. On the back office an account with only the citizen's role holds no role of this server and gets `403` on every route the back office has under `/api/`. The server drops the roles a surface does not admit when a request reads its session, and the session store drops them again each time it stores a session, after a login and after a refresh of the token. The test login and Keycloak go through the same filter.

Both instances keep their sessions in `regelhet.sessions`. Each session carries the surface it was made on, and an instance reads a session of another surface as no session: a cookie from the back office, sent to the instance for citizens under that instance's cookie name, gets `401`. A session from before the surfaces existed carries no surface and is read as none either.

The chronicles and the test clock are shared. A citizen's application on the instance for citizens is in the municipality's chronicle on the back office straight away, and the day an admin sets on the back office is the day the next submission is recorded on.

`all` serves both sides on one address, as one server did before the split. It exists so that `just regelhet` stays one command, and stable mode refuses it. FSC voor Burgers serves citizens, so the configuration refuses that channel on `backoffice`.

## Login

Every route except `/health` and `/auth/...` needs a session. With OIDC configured, `/auth/login` logs in through Keycloak with the shared `packages/auth` crate, as the editor does. The roles and their Keycloak setup are on [Authentication & Roles](/auth-and-roles#regelhet-roles).

Sessions live with the chronicles: in memory with the store in memory, in `regelhet.sessions` with PostgreSQL. The cookie has a name per surface (see [Surfaces](#surfaces)), so it never mixes with the editor's sessions or with the other instance's.

In test mode without OIDC, `POST /auth/testlogin` gives a session with the roles and claims in its body, without Keycloak:

```bash
curl -c jar -H 'content-type: application/json' localhost:7180/auth/testlogin \
  -d '{"sub": "burger-1", "rollen": ["regelhet-burger"], "claims": {"bsn": "999990019"}}'
```

The session it writes has the same keys as one after Keycloak, so every request after it goes through the same checks. The route exists only in that case; with OIDC configured, and always in stable mode, it answers `404`.

The citizens' screen to get in (the simulated DigiD) sends a citizen's number and name instead, and nothing else:

```bash
curl -c jar -H 'content-type: application/json' localhost:7180/auth/testlogin \
  -d '{"bsn": "999990032", "naam": "Anna Voorbeeld"}'
```

The server makes that account itself: the role `regelhet-burger` and no other, the number under the subject claim, and the name in the session, where `GET /api/ik` gives it. It takes only a number of nine digits that passes the eleven test and starts with `99999`, the range made for testing, so a number typed into the simulation is never a real one. A refused number answers `400` with the reason in Dutch. A body that adds roles, claims or a `sub` to the number and name fits neither shape and is refused. The back office serves no citizens and answers `404`.

A case that identifies an applicant by its KvK number (`inloggen.sleutel: kvk_nummer`) gets the same login as a business, as a simulated eHerkenning: the body is `{"nummer": "99990011", "naam": "Bakkerij De Wilg"}` (`nummer` and `bsn` name the same field), the number is eight digits, and the account's `sub` is `bedrijf-<number>`. `GET /auth/testpersonen` then offers the numbers of that key in what the case's cells record before the first step, with the name a record beside them gives (the case's `inloggen.naam`, else `handelsnaam`, `statutaire_naam` or `naam`), such as the businesses of a Chamber of Commerce cell. `GET /auth/simulatie` tells the screen which number the case asks for: its claim, label and number of digits.

A case can also log in through a login step of its own (`inloggen.inlogstap`), as eHerkenning does: the applicant gives a user name of the accredited service and the password of the simulation, `{"gebruikersnaam": "bakker", "wachtwoord": "welkom"}`. The service's cell checks its register, records the authentication the case requires (`inloggen.feit`) in a commit of its own, and asserts the KvK number and the name the session gets. A refused login records nothing and answers `400` with the reason. The simulated login of such a case takes no number, because without the step nothing records the authentication and the application would be left undecided. The test login with an account and its claims, meant for scripts, still does, with every number under an identifying claim checked as the simulated login checks it. `GET /auth/simulatie` lists the user names under `inlogstap`. The step is a simulation, with one password for every user, so a server in stable mode does not start with such a case: a stable chronicle would record an authentication that never happened. On Fundament, run such a case with `auth.mode: test-keycloak`, test mode with a Keycloak of its own.

With Keycloak the same case logs in on the token's claim of that key, and the step runs once per session, the first time the citizen reaches a route of the citizens' side. The Keycloak user name (`preferred_username`, which the server keeps beside the subject claim) is the user name at the step, with the password of the simulation. The step must assert the number the token carries: the server first asks the step what it asserts for that user, without recording, and records the login only when the numbers match at that moment. A refusal records nothing, and the application then lacks the authentication, as after a refused login. Another number than the token's is a mistake in the realm: the server logs it and records nothing either. Each outcome is noted in the session, so the step does not run again on every request. The comparison and the recording happen apart. If the step's register changes in between, the step records the login for the number it then asserts, and the server logs the difference. Issue #2138 proposes to record at the submission instead of the login. The Fundament plugin gives such a realm its test accounts, under the step's user names.

`GET /auth/logout` beside the test login ends the session and sends the browser to `/`, where the screen to get in waits again.

`REGELHET_LOGIN` overrides that choice. `testlogin` gives the test login in test mode even when the OIDC variables are set, and reads none of them. A ZAD preview needs this: its `keycloak` service sets those variables in the container, while the realm may not have the RegelHet roles yet. Stable mode refuses `testlogin`. `oidc` refuses to start without the OIDC variables, and any other value stops the server too. The line `listening on 0.0.0.0:<port>` at startup names the login, the mode, the surface, the store and its pool size (`db_max_connections`), so the log shows what runs. So does `GET /auth/testpersonen`, which lists the accounts the login screen offers, derived from the case: on `burger` the citizens, on `backoffice` a handler and a decider of the executor and the admin.

An app can use the citizen routes through [FSC voor Burgers](/components/regelhet-fsc4b) instead of a session cookie, when that channel is configured. [The citizen's app in the browser](/components/regelhet-burgerapp) does so with the citizen's screens.

A process can also belong to an [organisation](/components/regelhet-organisatie): a front with one login before several processes, which hands a person over to this server with a signed statement at `GET /auth/organisatie`.

## API

The keys in requests and answers are those of the kern, as the PoC uses them (`velden`, `bevindingen`, `op`). Which of the routes below an instance has depends on its surface. The routes under `/api/backoffice/` exist on `backoffice` and `all`, those under `/api/dossier` and `/api/indieningen` on `burger` and `all`, and the others everywhere. An error answers `{ "fout": "<reason>" }`. For a `500` the reason is a fixed sentence and the cause goes to the server log only. A body that does not parse gets axum's own plain-text answer. Without a session the answer is `401`; with a session that lacks the role, `403`.

| Method and path | Who | What it does |
|---|---|---|
| `GET /health` | anyone | `ok` once the server runs |
| `GET /api/casus` | citizen or employee | The case and today's date |
| `GET /api/formulier` | citizen or employee | The forms of the process today, with what the UI spec says of each field; `besluit_direct` says whether a decision is prepared and taken on one screen (`decision_flow: direct` on an element, see [the screens](/components/regelhet-frontend)) |
| `POST /api/formulier/systeem` | citizen | A form before it is submitted, on what it holds now (`artikel`, `velden`): what the system would fill (`systeem`, or why not under `systeem_fout`) and what the rule of each [check](#a-check-under-a-field) says (`controles`). Records nothing |
| `GET /api/klok` | citizen or employee | Today's date, and whether it can be set |
| `GET /api/ik` | citizen or employee | Who is logged in, what the account may do for the executor (`cellen`), and whether it may use the admin panel (`partijen_invoeren`) |
| `GET /api/dossier` | citizen | The records about the citizen, from every cell, with their standing (`stand`, [below](#what-answers-a-submission)), under `vervolg` how far the acts after each of their grants are, and under `verzoeken` per request of the policy the ids of its records in the dossier (the request, its receipt, the answer and the receipt of that), so a screen can hang the answer under its request |
| `GET /api/dossier/waarom/{id}` | citizen | Why a decision in the citizen's dossier came out as it did, without how a cell read its chronicle or any record outside the dossier |
| `GET /api/dossier/tijdlijn/{id}` | citizen | The [timeline](#the-timeline-of-an-application) of the application a record of the dossier belongs to, kept to the dossier |
| `GET /api/dossier/uitkomsten/{id}` | citizen | What a submission of the dossier gives under its own article (`kern::wat_volgt`), values only: what its [acknowledgement](#messages-to-the-citizen) says |
| `POST /api/indieningen` | citizen | A submission: `artikel` (the case's own when left out), `op`, `velden` |
| `GET /api/backoffice/cellen/{cel}/kroniek` | reader | The executor's chronicle, with its head and its standing (`stand`); an external party's answers `403` |
| `GET /api/backoffice/werkvoorraad` | reader | The executor's submissions that wait for a decision (`open`), each with the record to decide after (`na`) when its last decision was revoked |
| `GET /api/backoffice/waarom/{id}` | reader | Why a decision of the executor came out as it did, with its chain of steps (`keten`); nothing of another cell's own chronicle but what reached the executor |
| `GET /api/backoffice/tijdlijn/{id}` | reader | The [timeline](#the-timeline-of-an-application) of the application a record of the executor belongs to: the executor's own records, and of another cell no more than the id of what reached the executor |
| `GET /api/backoffice/uitkomsten/{id}` | reader | What a submission of the executor gives under its own article, as for the citizen |
| `POST /api/backoffice/voorvertoning` | handler | What a decision (`op`, `na`, `bevindingen`) on a submission of the executor would come to; with `?waarom=true` also why and its chain, read as for `waarom` (without it the preview costs a fraction of the memory and time, as why takes the decision again with the engine's whole trace); under `automatisch` what the system would then do itself; under `stil` the findings a policy leaves to the authority for this case, and under `mogelijk` every finding such a policy may leave, reached or not; records nothing |
| `GET /api/backoffice/verzoeken` | reader | The requests the executor's policy made, each with the party, whether it is open, and the executor's receipt of the answer |
| `POST /api/backoffice/vastleggingen` | handler | A fact the executor records: `cel`, `feit`, `velden`, `verwijst_naar`. A fact of [the executor's data](#the-executors-data) a data manager or an admin records instead, about no other record; with `bevestigt` and without `velden` it confirms that proposal ([Rows that start as a proposal](#rows-that-start-as-a-proposal)) |
| `GET /api/backoffice/gegevens` | data manager or admin | [The executor's data](#the-executors-data) as it stands now: per table with `edit` in the UI spec what keeping it says (`beheer`: `feit`, `sleutels`, `toevoegen`, `grondslag`, and where given `alleen_lezen` and `afgeleid`), the table element (`tabel`) and the rows (`rijen`: `waarden`, `velden`, `stuk`, `op`, `eerder`, per looked-up column its record under `opgezocht`, and in a table of proposals `bevestigd` and `te_bevestigen`); `cel_namen` names the cells of those records. Without `edit` in the UI spec the route does not exist |
| `POST /api/backoffice/gegevens/afgeleid` | data manager or admin | What the server would look up for the derived fields of a row: `{tabel, velden}` gives `afgeleid` and `cel_namen` ([Values from other records](#values-from-other-records)). Records nothing. Without `edit` in the UI spec the route does not exist |
| `GET /api/backoffice/vervolg` | reader | Every grant and how far the acts after it are (see [After a grant](#after-a-grant)), and whom it is for: the login field (`aanvrager`) and, where the UI spec fills a field from the name of the login, that name as the application recorded it (`naam`, else null) |
| `POST /api/backoffice/toezendingen` | handler | A copy of the executor's decision `besluit` to the cell it concerns |
| `POST /api/backoffice/besluiten` | decider | A decision on a submission of the executor: `op`, `na`, `bevindingen` |
| `POST /api/backoffice/indieningen` | handler | An application received on paper, entered on behalf of the applicant: `aanvrager`, `naam`, `ontvangen`, `velden` (see [An application on paper](#an-application-on-paper)). Without `paper_intake` in the UI spec the route does not exist |
| `PUT /api/backoffice/klok` | admin | In test mode, set the date with `{ "datum": "YYYY-MM-DD" }` |
| `POST /api/backoffice/concepttoelichting` | decider | A draft explanation of the executor's decision `besluit` in plain language, by Vlam (see [A draft explanation by Vlam](#a-draft-explanation-by-vlam)): `{ "concept", "model" }`. Records nothing. Without Vlam switched on, in test mode only, the route does not exist |
| `POST /api/backoffice/testomgeving/leegmaken` | admin | In test mode, empty the test setup (see [Modes](#modes)); in stable mode the route does not exist |
| `GET /api/backoffice/beheer/partijen` | admin | Per external party the submissions that wait for its decision (`open`, each as `stuk` with `na` as in `werkvoorraad`), its decisions not sent yet (`toe_te_zenden`) and the executor's requests it has not answered (`verzoeken`); under `antwoord_op_verzoek` the facts that answer a request; under `gekoppeld` the parties with a server of their own ([the link](/components/regelhet-koppeling#entering-for-a-linked-party-after-all)) |
| `POST /api/backoffice/beheer/vastleggingen` | admin | A fact an external party records, with the body of `vastleggingen`; an answer to an open request names its receipt under `verzoek` |
| `POST /api/backoffice/beheer/voorvertoning` | admin | What an external party's decision would come to; records nothing |
| `POST /api/backoffice/beheer/besluiten` | admin | An external party's decision on a submission it holds |
| `POST /api/backoffice/beheer/toezendingen` | admin | A copy of an external party's decision to the cell it concerns |

A citizen's application gets `bsn_aanvrager` from the login, and every other field the UI spec has the system fill from the server ([below](#what-the-server-fills-in-an-application)); a request that sends such a field is refused with `422`. A submission that refers to a record (`op`) must refer to one in the citizen's own dossier, and any submission other than the application must refer to one. The dossier is the set of records that hold the citizen's number in that field, with every record that refers to one of them, however indirectly: the decision on the application, an objection to that decision. It is derived from the chronicles on every request and kept nowhere else. Beside the records it carries their standing (`stand`), kept to what is about them and naming no record outside the dossier: an entry that would name one is left out.

An employee names records by id. A record outside the executor's chronicle answers `404`, the same as an id that does not exist; under `/api/backoffice/beheer/` the same holds for a record outside the external parties' chronicles. A cell named in the path or body is public, since the case names its cells: a fact for an external party through `vastleggingen`, or its chronicle, answers `403`, and a cell that is no external party answers `404` in the admin panel. The forms list the fields of a record only for the records the caller may see: a citizen's own dossier, or the executor's chronicle. Each record entered through the admin panel keeps the admin's account in `recorded_by` and `beheerpaneel` in `recorded_via`, while the record itself names the party as its `recording_actor`.

### What answers a submission

Which record is a submission, a decision or a recorded fact, and what answers a submission now, the server takes from the kern of the chronolexography PoC (`stand.rs`), which reads it from the records and the regelwerken. The screens do not work it out themselves. A decision or a fact whose article gives it an effect (`effects`, `revokes`) revokes the record that effect names; a record that is itself revoked revokes nothing. A submission is answered by its last decision while that stands. When a later record revoked it, the answer is the decision that record took in its place, such as the new decision a decision on an objection holds (Awb 7:11). With nothing in its place, a submission whose decision a recorded fact revoked waits for a decision again; one whose decision another decision revoked, such as a withdrawal, waits for nothing.

Per decision the same answer names what can be made against it (`rechtsmiddelen`), with the cell that decides and the last day where the decision gives one. The law decides it, and no output name is special to the kern. A submission contests a decision when the article that decides on it takes a parameter of type `decision`. Per decision the kern runs that article through the engine with the decision as that parameter and every other fact unknown (`Call::hypothetical`). Where the law settles the outcome on the decision alone, the submission is not open: an objection against a decision on an objection is inadmissible by Awb 7:11 with 7:1. Otherwise it is offered, with the cell of Awb 6:4 and the last day the decision gives. The hook of Awb 3:45 still gives the remedy as outputs for the letter. The word for a revoked decision comes from the house style (`herroeping` in `berichtteksten.yaml`), keyed by the condition under which the law revoked it.

That last case is how deciding again works. When a court annuls a decision on an objection with its legal effects, the receipt of the judgment revokes it, and the objection is back in the work queue with that receipt as `na`. The decider decides on it after the receipt, and the cell records the new decision with `after`. The admin panel's `open` follows the same rule for an external party. A decision is offered under `toe_te_zenden` only when its article is one whose copy the law requires a receipt of, the rule `kern::toezenden` applies.

The forms carry the UI spec of the source as the PoC applies it (`src/ui_spec.rs` there): which field is prefilled from which output, which the system fills and which the form hides, and the `label` and `help` a screen shows for a field. The screens are on [RegelHet Screens](/components/regelhet-frontend); the server serves the build of its surface from `REGELHET_FRONTEND`. A path under `/api/`, `/auth/` or `/fsc4b/` that is no route answers `404`; any other path gets the screens' `index.html`.

## The timeline of an application

Both sides show, per application, what happened about it and what comes next. One derivation serves both: the kern collects the records (`tijdlijn.rs` in the chronolexography PoC) and the server adds the next steps (`src/timeline.rs`). A record belongs to an application when it links to one that does, by the links records carry themselves: `refers_to`, `after`, `received`, or a field that holds the id of a record, such as the application a request to the GGD was made for. The answer to a request and its receipts name nothing; the kern's pairing of requests links them. The duplicate of a lost card refers to the decision that granted the card, so it lands in the timeline of the first application. The order follows each chronicle and the links between records, then the day. A test clock that stands still puts a whole process on one day, so the day alone would not do.

The next steps come from what the server already knows, never from a step of a particular law:

- a submission that waits for a decision (`stand`), with the cell that decides on it;
- a request of the policy the other party has not answered;
- each act after a grant that the state of the grant allows now, the system's when the case gives it `door_het_systeem`;
- a decision of an external party whose copy was not sent yet;
- a decision that still counts and gives the field a submission form reads as its deadline (`termijn`), until that day, while no such submission was made against it.

Each step names who is to act: the executor, the system, an external party (entered in the admin panel) or whoever may submit. Some things are not there because nothing generic says them. The kern cannot tell which submission a deadline is for, since the objection and the appeal read the same field, so the timeline names the deadline and the label of its field, not the kind of submission. It also gives no deadline for a decision itself, such as the period a court sets for a new one: that is an output of the judgment that no rule marks as a deadline.

A citizen gets the records of their dossier and no step that names another. An employee gets the executor's own records; the court's judgment shows through the receipt of its copy, and an appeal in the court's chronicle does not show at all.

## A UI spec in layers

A manifest names its UI spec under `ui_spec`: one file, as the parking card does (`packages/regelhet/ui_spec.yaml`), or a list of files, the layers of one UI spec. The source holds a list as one file of several YAML documents, in the order of the list (`source_manifest`), and the server reads it as one register (`ui_spec::lees`). A typical list is a generic layer that says what any application and any decision shows under the general administrative law, then the layer of one executor that fills it in, then a layer with the letters:

```yaml
ui_spec:
  - ui/generiek.yaml
  - ui/uitvoering.yaml
  - ui/brieven.yaml
```

Each layer has `elements`. An element has:

| key | what the server does with it |
|---|---|
| `id`, `element` | names it; a letter and a table are called after it |
| `builds_on` | the id of an element of another layer this one fills in. The server merges the two before anything else reads them: the fields and the outcomes by name (the keys of a field here go over the generic ones, a field of its own follows them), every other key this element does not give itself from the generic one (the pattern, the parts, the step). The generic element then drops out; one that nobody fills in stays as it is |
| `role` | who sees it: a role that names whoever applies or objects (`aanvrager`, `belanghebbende`, `burger`, `indiener`) is the citizen's side, and so is the role of an element that fills in an element of such a role (`rol_generiek`), whatever the executor calls it; `beslisser` and `bestuursorgaan` are the decider's; `behandelaar` is for a handler and up; `gegevensbeheerder` keeps [the executor's data](#the-executors-data) with `edit`; any other role, such as one that advises on an application, is for every employee, the reader included (`gedeeld/rollen.ts`) |
| `basis` | left to the register: the provisions the element rests on |
| `fields` | the fields it shows, asks or fills, each by `name` (below) |
| `adds` | parts it adds to the generic element, each with `part`, `place`, `fields` and `facts`. A part that names fields and facts is a table per field: its rows the list of records the submission holds there, each row with the records of those facts it comes from (below) |
| `facts` | facts whose records the element shows: a table per fact, of the records that belong to the submission |
| `outcomes` | left to the register: what follows from what the element records |
| `letter`, `parts` | a letter ([messages to the citizen](#messages-to-the-citizen)) |
| `table` | a table given in full (a column may add `lookup`, see [Values from other records](#values-from-other-records)): `rows` (`field`, `outcome` or `fact`; beside `fact`, `submission: {<key of a row>: <field of the submission>}` keeps to the records whose key equals that field of the submission, such as those about the applicant, where record and submission name the value apart; a submission without the field shows none), `columns` (each a `name` and a `label`, and `link: true` where a web address in the column is a link; without it the address stays text, as a value may come from what an applicant typed. Set `link: true` only on a column none of whose sources is a submission, nor a fact a policy records with fields of one), `provenance` (each a `fact` and the keys to `match` on), `label` and `help` |

A field has `name` and:

| key | what the server does with it |
|---|---|
| `visibility` | `asked`: an input; `shown`: shown, read-only; `hidden`: not on the form |
| `fill` | `{by: system, ...}`: the server fills it ([below](#what-the-server-fills-in-an-application)). `{from: <regelwerk>#<article>#<output>}` without `by`: a prefill. The form starts with what that output gives for whoever logged in, shows it read-only with where it comes from, and lets the applicant change it with a button; what the applicant submits is what the application holds (`voorgevuld` in `GET /api/formulier`) |
| `editable` | listed per element (`elementen` in `GET /api/formulier`): whether the user may change the field there |
| `required` | `true`: the form does not submit without it |
| `to_build` | listed per element: the model does not carry the name yet |
| `label`, `help`, `group`, `record`, `parts` | how a screen names and asks it |

Every other key of an element or a field is left to the register, so a register that grows a key does not stop the server. `GET /api/formulier` gives every element as the layers merge it (`elementen`: id, element, role, its fields with their visibility, whether they may be changed and how they are filled, and the parts it adds), and the tables (`tabellen`). The back office lists beside a submission the elements for the employee's level, with what the submission and its decision hold of their fields.

## A table from the chronicle

`GET /api/backoffice/tabellen/{id}` gives, beside a submission of the executor, every table of the UI spec but those of [the executor's data](#the-executors-data) (`edit`), which are about no one submission and stand in the panel Gegevens alone (`beheertabellen` of `GET /api/formulier` names them): per row its values and where it comes from (`herkomst`): the record that holds it, and per fact of the table the last record of it that matches the row. A row matches a record on the keys of `match`, or without `match` on every key the row and the record share whose value is no list or record. A row that no record of a fact matches says so (`zonder_herkomst`). Of a record of another cell the table gives the cell, the fact, the record's id and the day, not what else the record holds. A table of a fact holds the records of that fact that belong to the submission: those that match a row of a list of records the submission holds on the keys they share, or else the submission itself; a fact that shares no key with the submission gives every record. The table keeps to the back office's one rule of visibility: rows and sources come only from records the executor has seen, those of its own chronicle and those of another cell that reached it. A record another cell made and never sent is in no row and no source; only a column with `lookup` reads it, for the reason under [Values from other records](#values-from-other-records). `gedeeld/TabelUitKroniek.vue` shows a table with `nldd-table`, a column per key and a tag per record a row comes from; the application form shows a list of records the system filled as such a table, read-only and without sources. The tables come from `packages/regelhet/src/table.rs`. On a screen no column of such a table gets narrower than its longest word: each track of the table has `min-content` as its minimum (`gedeeld/tabel.ts`, `kolomspoor`), and the table scrolls within itself. A `fit-content()` track would not do: its minimum is `auto`, which follows the `min-width: 0` of a cell of the design system, so in a table narrower than its columns every word broke letter by letter.

A field of a record may hold a list of records itself, such as the lists of a result, each with a name and a count. With `each` under `rows` of a table of a fact, each item of that list is a row of its own: the item's keys are columns beside the record's, named in `columns` like any other, and the record's own values and where it comes from stand in the first row of its items only (`vervolg` on the rows after it; `nldd-table` has no row span). A record with an empty list is one row. The server refuses to start when `each` names a field that is no list of the fact in the law in force (`kern::tabellen_zonder_lijst`). Without `each` a cell lists the items one under the other, each key with the label the column gives it under its own `columns`, and a key without one by its value alone; never by its name in the law. A table never gets wider than its place: it scrolls within itself, a column is at least as wide as its longest word and at most 20rem wide unless it is the only one that spreads, and the column of where a row comes from keeps room for its cell, fact and day.

```yaml
- id: T1
  table:
    rows: {fact: 'register_x#3#uitslag_vastgesteld', each: lijsten}
    columns:
      - {name: orgaan, label: Orgaan}
      - {name: aanduiding, label: Lijst}
      - {name: aantal, label: Stemmen}
- id: T2   # the same lists in one cell, an item per line
  table:
    rows: {fact: 'register_x#3#uitslag_vastgesteld'}
    columns:
      - {name: orgaan, label: Orgaan}
      - {name: lijsten, label: Lijsten, columns: [{name: aanduiding, label: Lijst}, {name: aantal, label: Stemmen}]}
```

## The executor's data

Some data the executor keeps itself, such as a register, a figure its policy works with, or the day something opens. An element of the role `gegevensbeheerder` with a `table` of the records of a fact may add `edit`, and the role `regelhet-gegevensbeheerder` then keeps that table in the panel Gegevens of the back office:

```yaml
- id: LEDEN
  element: ledenregister
  role: gegevensbeheerder
  basis: {policy: [{article: '3'}]}
  table:
    rows: {fact: 'regeling_x#3#lid_ingeschreven'}
    columns: [{name: lidnummer, label: Lidnummer}, {name: naam}]
  edit: {latest_per: [lidnummer], add: true}
```

A row is the last record of the fact per value of the keys of `latest_per`, in the place where its keys first came in (`packages/regelhet/src/managed.rs`). To change a row the role records the fact anew with the same keys, and to add one (`add: true`) with keys of its own, through `POST /api/backoffice/vastleggingen` as any fact: with an idempotency key, `recorded_by`, and the checks of the fields. The record before stays in the executor's chronicle, which is only ever added to, so it holds the history of every row. `edit.fact` may be left out; given, it is the fact of the rows. `basis` says what the element rests on: an article of a regelwerk (`regulation`) under `law` or `policy`; one under `policy` without a regulation is of the regelwerk of the fact. The PoC refuses `edit` on an element of another role or without `table`, a table whose rows are no fact or another fact than `edit.fact`, `edit` without a key, and an unknown key in it (`ui_spec/gegevensbeheer.rs`). The server does not start when the executor does not record the fact, or a key is no field of it. A data manager records only such facts, and about no other record; a handler and a decider no longer do, so the work queue does not offer them. An admin may. The element stays a table as before. Without `edit` there is no panel, and the role reads and no more.

### Values from other records

A row of such a table is often a link between two things that other records say more about, such as a person a register names. Three keys bring that in without the role typing it:

```yaml
- id: KOPPELINGEN
  role: gegevensbeheerder
  table:
    rows: {fact: 'regeling_x#4#koppeling_vastgelegd'}
    columns:
      - {name: lijst, label: Lijst}
      - {name: lid, label: Lidnummer}
      - {name: naam_register, label: Naam, lookup: {fact: 'register_x#2#lid_ingeschreven', match: {lidnummer: lid}, value: naam}}
      - {name: stemmen, label: Stemmen, lookup: {fact: 'register_y#3#uitslag_vastgesteld', each: lijsten, match: {aanduiding: lijst, gebied: gebied}, value: aantal}}
  edit:
    latest_per: [lijst, gebied]
    add: true
    readonly: [lid]
    derived:
      naam: {fact: 'register_x#2#lid_ingeschreven', match: {lidnummer: lid}, value: naam}
```

A lookup is the one exception to the back office's rule of visibility, under which a screen shows only what the executor has seen. It reads every cell's chronicle, also records another cell never sent, because the executor has a ground to need that data: whoever has a ground to need data has a right to it. The ground is an article the executor decides under that requires the fact the lookup reads, and the server does not start with a lookup of any other fact. A table's rows and the records of `provenance` keep the rule of visibility.

| key | what it does |
|---|---|
| `lookup` on a column | The column is no field of the row: its value is `value` of the last record of `fact`, in the chronicle of the executor or of any other cell, that equals the row on `match` (`{<field of that record>: <field of the row>}`). With `each` the lookup goes through the items of that list of the record; a key of `match` or `value` the item lacks is the record's own. The last record is the one recorded on the latest day, and of one day the later one. Values are compared as recorded, so the number `1` is not the text `"1"`. Without a match the cell is empty. The column works in every table of the records of a fact (`rows.fact`), also beside a submission ([A table from the chronicle](#a-table-from-the-chronicle)), and is never an input |
| `edit.readonly` | Fields a change of a row keeps. The form shows them read-only with the row's value; a new row gives them. The server refuses a record that differs on one from the row as it stands (`422`) |
| `edit.derived` | Fields nobody types, each a lookup as above on the fields of the row. The server fills the value when it records the row, refuses a value sent along that differs, and refuses the row when no record matches or the record found holds no value (`422`, naming the fact and the fields it looked on) |

Each looked-up cell names the record its value comes from, so a value stays traceable to the cell that recorded it: a row carries per such column `opgezocht.<column>` with `cel`, `wat` (the fact), `stuk` (the record's id) and `op` (the day it was recorded), in `GET /api/backoffice/gegevens` and in `GET /api/backoffice/tabellen/{id}`, both with the names of those cells under `cel_namen` (the second only for a table without `edit`). The screens put it under the value ("Uit <cel>, <feit>, <datum>", `gedeeld/OpgezochtCel.vue`) and link it to the record in the chronicle for an account that reads that chronicle; a record of an external party is named without a link. A lookup shows a value of another cell's record to every employee who sees the table, so name only what they may see. `POST /api/backoffice/gegevens/afgeleid` with `{tabel, velden}` gives a data manager, per derived field, the value and record the server would take now (`afgeleid.<field>`: `waarde`, `herkomst`; `null` without a match); the form asks it again whenever a field it is looked up on changes, and shows the result read-only.

The PoC refuses a lookup without `fact`, `match` or `value`, an unknown key in it, a `lookup` in a table whose rows are no records of a fact or on a key of an item, and a `derived` that is also `readonly` or matched on a derived field (`ui_spec/opzoeken.rs`, `ui_spec/gegevensbeheer.rs`). The server does not start (`kern::opzoekingen_zonder_veld`) when the fact is one no article requires, or one an article requires that the executor does not decide under, `each` is no list of it, a key of `match` or `value` is no field of it (nor a declared column of its list), a field of `match` is no field of the row, or a field under `readonly` or `derived` is no field of the fact kept. The panel shows a search field above a table of eight rows or more, on the text of a row; the table scrolls within itself as a table from the chronicle does.

### A value that links to its document

A column may show its value as a link to the web address another field of the row holds, such as a name that leads to the document it comes from, without a column for the address:

```yaml
columns:
  - {name: lijst, label: Lijst, link: {url: bron_url, title: bron_omschrijving}}
```

`url` and `title` are fields of the fact of the rows (`rows.fact`; with `confirm_from` the proposal) and need not be columns; `title` is optional and becomes the tooltip of the link. A row carries per such column `links.<column>` with `url` and `title`, in `GET /api/backoffice/gegevens` and in `GET /api/backoffice/tabellen/{id}`, and only for an `http(s)` address: without one the value is plain text. The screens open the link in a new tab (`rel="noopener noreferrer"`), in the grouped table also for a column of the group, and for a looked-up column too. A confirmed row keeps the address of the proposal it came from; a row kept without a proposal has none. `link: true` works as before: a web address the column itself holds is a link. The PoC refuses a `link` with an unknown key, without `url` or with an empty field, in a table whose rows are no records of a fact, or on a key of an item; the server does not start when `url` or `title` is no field of the fact of the rows.

### Rows that start as a proposal

A tool of the executor may record a proposal, such as a link it found between a number and a name with the document that shows it. `confirm_from` under `edit` makes the table show those proposals and gives the data manager one button per row that records the fact kept:

```yaml
- id: KOPPELINGEN
  role: gegevensbeheerder
  table:
    rows: {fact: 'regeling_x#4#koppeling_voorgesteld'}   # the proposals
    columns: [{name: lijst}, {name: gebied}, {name: lid}, {name: bron_omschrijving, label: Bron}]
  edit:
    confirm_from:
      records: 'regeling_x#4#koppeling_vastgelegd'       # the fact kept
      fields: {lid: lid, lijst: lijst, gebied: gebied, grond: bron_omschrijving}
      document: {url: bron_url, label: bron_omschrijving}
      label: Match
      latest_per: [lijst, gebied]
```

| key | what it does |
|---|---|
| `records` | The fact the button records: the fact the element keeps (`beheer.feit`). `edit.fact` may repeat it. The table's `rows.fact` is the fact of the proposals |
| `fields` | `{<field of the fact kept>: <field of the proposal>}`: the values the record takes from the proposal. A field the proposal does not hold stays out |
| `document` | The fields of the proposal that hold the web address (`url`) and the description (`label`) of the document it rests on. The panel shows it as a link before the role confirms, and only an `http(s)` address is a link. To keep the address in the fact kept as well, name it under `fields` |
| `label` | What the button says; "Bevestigen" without it |
| `latest_per` | The key of the fact kept, as without `confirm_from` (it may stand under `edit` instead). A proposal is confirmed once a record of the fact kept holds its values on these keys; every key must be among `fields` |

`POST /api/backoffice/vastleggingen` with `{cel, feit, bevestigt: <id of the proposal>}` confirms, for a data manager or an admin as for any fact kept. The request gives no `velden` and no `verwijst_naar` (`422`): the server takes the values from the proposal, fills the fields under `derived`, and records the fact about the proposal (`refers_to`), so the chronicle shows where the row comes from. It refuses (`422`) an id that is no proposal in the executor's chronicle, a proposal a later one with the same key replaced, one that gives no value for a key, and one that is confirmed already.

A row of `GET /api/backoffice/gegevens` is then the last proposal per key (`stuk`, `op`), with `bevestigd: {stuk, op, door}` (the record that confirmed it, its day and the account that asked) or `null`, and while it is `null` `te_bevestigen: {velden, document: {url, label}}`: what confirming would record. A confirmed row shows what the fact kept holds now, under the columns of the proposal, and carries its fields under `velden`.

Beside confirming, `add: true` adds a row without a proposal and `change: true` changes a confirmed row, both with the form as before, with `readonly` and `derived`; such a row comes after the proposals. Without them the server refuses a row given by hand (`422`). In a table without `confirm_from`, `change: false` takes "Wijzigen" off the rows. `lookup` on a column reads the fields a row shows.

The PoC refuses a `confirm_from` whose `records` is no fact or the fact of the rows, that names another fact or key than `edit`, without `fields`, with a key that is not among `fields`, with a field that is also `derived`, with an empty name, or with an unknown key. The server does not start when the executor records neither fact, a name under `fields` or `document` is no field of its fact, or a record of the fact kept may not refer to another record: a fact without effects does so only in a regelwerk on schema v0.8.17 or later.

### Rows per group

Rows often belong together, such as the lists of one member. `group` under `table` of an element with `edit` shows them per group: the columns of the group once, on the left, and the rows of the group beside them.

```yaml
table:
  rows: {fact: 'regeling_x#4#koppeling_voorgesteld'}
  columns:
    - {name: lid, label: Lidnummer}
    - {name: naam_register, label: Naam, lookup: {fact: 'register_x#2#lid_ingeschreven', match: {lidnummer: lid}, value: naam}}
    - {name: lijst, label: Lijst}
    - {name: gebied, label: Gebied}
  group: {by: [lid], columns: [lid, naam_register], first: {lid: 'L-1'}, page: 50}
```

| key | what it does |
|---|---|
| `by` | The fields of a row that make its group: rows equal on all of them stand together |
| `columns` | The columns shown once per group; those of `by` without it. Each is a column of the table, and at least one column stays for the rows. A looked-up column takes its value from the first row of the group |
| `first` | The group that comes first, as `{<field of by>: <value>}` |
| `page` | How many groups show before "Toon meer"; 50 without it |

The order is fixed: the `first` group, then the groups that hold a proposal to confirm, then the rest, each in the order the rows first came into the chronicle; within a group the proposals to confirm, then the rows kept. The server gives the rows as before (`tabel.groep` carries the keys); the panel groups them. The PoC refuses `group` on a table without `edit`, without `by`, with a name empty or twice, with a group column that is no column, with every column in the group, with a `first` on another field than `by`, with `page: 0`, or with an unknown key.

## What the server fills in an application

The UI spec decides how the value of each field of the application comes about. A field without `fill` is the citizen's to fill in. For a field with `fill: {by: system}` the server makes the value itself when the application comes in, inside the step that records it, so the value belongs to the same day and the same chronicles as the record (`kern::systeemvelden`):

| UI spec | Value |
|---|---|
| `{by: system}` | the login: the identifier under the subject claim |
| `{by: system, login: naam}` | the login: the name it gave, empty when it gave none. A login of this server keeps no other claim, so the server refuses to start with a UI spec that asks one |
| `{by: system, submission: date}` | the day of the clock (the test clock in test mode) |
| `{by: system, value: ...}` | that fixed value |
| `{by: system, from: <regelwerk>#<article>#<output>, parameters: {...}}` | the outcome of that article, run on what the server knows of the submission |

`parameters` passes that knowledge to the article under the names of its parameters: `date`, the day of submission, and `login_method`, the means the citizen logged in with. The test login gives `DigiD`, or `eHerkenning` for a case that logs in on a KvK number; the login through Keycloak gives `Keycloak`, and FSC voor Burgers gives `FSC voor Burgers`. For the parking card the date of the application is the day of the clock, the requested decision is the fixed value `gehandicaptenparkeerkaart`, and whether the application is signed follows from article 8 of the municipality's fictitious policy: an application submitted after a login with DigiD counts as signed. Through Keycloak or FSC voor Burgers it does not, so such an application is recorded as unsigned. That is a deliberate choice: the policy names one method it trusts, and a channel it does not name gets no signature it never granted. A session of FSC voor Burgers carries no name, so the name stays empty on that channel.

These fields are input fields of the application: Awb 4:2 asks that an application holds them. The rule generates a value for such a field, and the execution of the law reads it as it would read the same value typed in, so nothing changes in how the law is executed. That is why they are no open terms that policy fills. The choice of the executor sits in an article of its own policy that can be read, explained and changed apart from the law.

This holds for every submission a citizen makes, not only the case's own application: the server fills, per submission, the fields its form asks that the UI spec has the system fill. `GET /api/formulier` gives a citizen, per field the system fills, the value the server would record now (`waarde`), so the form shows what will be recorded for the fields it does not hide. For a hidden field the forms still say how the system fills it, so a screen that shows a recorded application can name the origin. When a rule cannot run, the form says why under `systeem_fout`, and the submission refuses with the reason.

### A check under a field

`check` on a field the citizen fills has a rule look at what the form holds while it is filled in, and puts what the rule says under the field, such as whether a number matches the name it belongs to. It warns; it never stops a submission, since the rule may be wrong and the decision is the authority's. `POST /api/formulier/systeem` runs the rule on the form as the system would fill it, the login field included, and gives per field its output under `controles` (`kern::controles`); a rule that cannot say yet gives `null`. The server refuses to start when a rule is not in the law in force (`ServiceError::Check`). The screens show the messages ([RegelHet Screens](/components/regelhet-frontend)).

```yaml
- name: lidnummer
  check:
    from: 'regeling_x#4#lidnummer_bekend'   # <regelwerk>#<article>#<output>
    messages:                               # per value of the output; another value shows nothing
      true: {tone: success, text: 'Lidnummer {lidnummer} is bekend.'}
      false: {tone: warning, text: 'Dit lidnummer kennen we niet. U kunt de aanvraag toch indienen.'}
    pending: 'We gaan het lidnummer na.'    # optional: while the output has no value
```

### The shape of a field

`format` on a field the applicant types names the shape its value has: `email` or `iban`. The step that records a submission checks it, so the screen's route (`POST /api/indieningen`) and the route for paper (`POST /api/backoffice/indieningen`) both answer 422 for a value of another shape, with what is wrong. An IBAN has a country code the server knows, the length of that country, and check digits that fit the number (ISO 7064, mod 97); spaces and small letters are allowed, and the record holds the number without spaces, in capitals. An e-mail address is read strictly: one `@`, a name before it, and after it a domain of at least two labels that ends in letters. An empty field has no shape to check; whether it may stay empty is `required`'s to say.

```yaml
- {name: rekeningnummer, format: iban, required: true}
- {name: contactadres, format: email}
```

The UI spec is refused with a `format` it does not know, or with one on a field the applicant does not type as one text: a field the system fills, a hidden one, a checkbox, or one asked in `parts`. The server does not start when no submission of the case asks the field as a text. A shape is a row in `ui_spec/vorm.rs` with the function that reads it, and in `gedeeld/vorm.ts` for the screens, so a new one such as a postcode is added in those two places.

### One application at a time

`single_open` on an element holds an applicant to one application under the case's own article at a time. While an earlier application of the same applicant waits for a decision, the server refuses a new one with 422 and names the one that stands in the way, by either route. An application waits when no decision was taken on it, or when its decision was revoked and a new one is to follow ([What answers a submission](#what-answers-a-submission)). RegelHet has no step by which an applicant withdraws an application, so nothing else ends the wait.

```yaml
- id: AANVRAAG
  single_open:
    per: [tijdvak]          # the same applicant and the same value in each of these fields
    after_decision: refuse       # allow (the default): a decided application stands in nobody's way
    message: 'U hebt voor {tijdvak} al een aanvraag gedaan.'
```

`per` names the fields of the application that tell one period from another; a number and the same number as text are the same value. Without `per`, or with `single_open: true`, every application of the applicant counts. With `after_decision: refuse` an application that is decided on keeps standing in the way, whatever the decision was. `message` is what the portal says in the place of the form, with `{field}` for a value of the application that stands in the way. The check runs in the step that records the application, on the chronicles that step runs on and after the system has filled its fields, so a period the system fills counts, and two requests at once do not both get through.

The UI spec is refused with an unknown key under `single_open`, an empty `per`, or two elements that say it differently. The server does not start when `per` names a field the application does not hold.

## An application on paper

An application that comes in on paper reaches the process through an employee. With `paper_intake` on an element of the UI spec, a handler (`regelhet-behandelaar` or up) enters it on behalf of the applicant with `POST /api/backoffice/indieningen`: `aanvrager`, the number the login identifies an applicant by (the subject claim, such as a BSN, or the KvK number for a business), checked as the test login checks it; `naam`, the name where the form fills one from the login; `ontvangen`, the day the application was received; and `velden`, what the applicant filled in, the same fields as on the screen. The server takes it as it takes the citizen's own application, with the same refusals of a field the system fills and the same system values, and runs the step on the day of receipt instead of today, so the date of the application is that day: a letter counts on the day it was received. That day may not lie after today by the clock of the case, and since a chronicle does not go back in time, it may not lie before the executor's last record either. No means of login is known, so a field filled with `login_method` stays empty. With `paper_intake: {field: <field>, value: <value>}` that field of the application holds the value, such as `{field: kanaal, value: papier}`, instead of what the system fills in it otherwise, and a request that sends it is refused. With `typed: [<field>, ...]` beside those two, such as `{field: kanaal, value: papier, typed: [zetel, jaar_oprichting]}`, the employee may type those fields over from the paper form: fields the system fills otherwise, such as one it derives from a register (`fill: {by: system, from: ...}`), which a paper form holds as the applicant wrote it. Only those may stand among `velden` beside what the applicant fills; what the employee gives for one goes in the application instead of the system's value, and the sources of the other fields read it so. One left out or empty the system fills as on the screen. The UI spec is refused when `typed` names a field the system does not fill, the channel's field, or the field the login fills with who applies. The store keeps the employee's account in `recorded_by` and `beheerpaneel` in `recorded_via`, as for what an admin enters for an external party, so the chronicle says who entered it. Without the key the route does not exist.

## What the system fills in a decision

A decision asks the authority its findings. Some of them do not differ per application: the provision a decision is taken under, on whose behalf a mandated employee signs, the way it is made known. The UI spec may have the system fill such a finding, with a fixed value or the day (`fill: {by: system, value: ...}` or `{by: system, submission: date}`), as it fills a field of an application. The forms give them per decision under `systeem`, with the value the server would record today, and those the UI spec hides under `verborgen`; the back office does not ask them and lists the shown ones under the form. The server fills them in the step of the decision and of its preview (`kern::besluit_systeemvelden`), and refuses a request that names one. A finding that depends on the application stays the decider's. Only the executor's own decisions get them: what an external party decides, it decides itself.

### A finding asked on a condition

The form of a decision asks the findings of the deciding article itself, and the preview adds a finding the engine misses on a term a policy leaves to the authority. A finding the decision can do without is asked by neither: an open term with a default on an article the decision reads, such as whether a proof of identity was seen, which counts only for an application on paper. The engine misses nothing, so the term would stay on its default. `ask_when` on a field of the UI spec has the form ask it while a field of the submission decided on holds a value:

```yaml
- name: identiteit_gezien
  label: Identiteitsbewijs ingezien
  ask_when: {field: kanaal, equals: papier}   # a field of the application decided on
```

The forms give the condition per finding under `vraag_als`, and the form of each decision that can take the finding gives its field under `op_voorwaarde`, with the condition as `als`. The decision can take it when the term is judged per case, nothing fills it, the executor answers it, and it stands on an article the decision reaches: the deciding article, a hook at its stages, an article one of them reads an output of, or a policy that fills a term of one of them. The server takes it in `bevindingen` of the preview and of the decision as any finding; the preview counts it as asked by the form, so it reaches a term of a policy as given too. While the condition does not hold, the screen neither asks nor sends it.

It is a key of its own beside `visible_when`. That one narrows a question of a form on what the same form holds, and is refused on a field the system fills; this one adds a question to a decision on what another record holds, the submission, whose channel the system often fills. One field carrying both is refused, as is `ask_when` on a finding the system fills or the UI spec hides, and a condition on a finding asked on a condition itself. Whether the submission has the field and the decision takes the finding, only the law says, so the server refuses to start, and `check` fails, on a condition on a field that no submission the executor decides on holds, on a finding no decision on such a submission takes, and on one the form asks already.

A field of an application that the system fills from a source (`from`) reads the application as the system fills it, the outcomes of the other sources included: a source that needs another's outcome, such as an amount over a designation the system took from a register, runs once that one has run. A field the applicant leaves empty and the law lets be absent reaches the sources as `null`.

## Messages to the citizen

A message to the citizen follows from executing the law. A message that makes a decision known holds the outputs of the decision (`produces.outputs`) and every output of every hook that fires on stage `BEKENDMAKING` of that decision, from the law or from the executor's policy. That stage gives the output its meaning: it is a communication the law requires with the decision, such as the remedy of Awb 3:45 with the body and the last day, or the body on whose behalf of 10:10. An output that is `null` asks for nothing, so a decision without a mandate has no line "Namens". The server knows no article here; what is required comes from the rulework.

How a message looks is in the templates beside the UI spec (`berichten.yaml`, under `berichten` in the manifest), one per record: the decision of an article (`besluit`), the submission an article establishes (`indiening`) or a fact an article requires (`feit`). A template gives each output a place, in the order of its parts: the NLDD element, the heading and the words, with outputs in braces. It may choose a phrase by the value of an output (a grant reads differently from a refusal), and it computes nothing. A part with `uit: keten` shows the chain of the decision from the trace of the engine, the content of the statement of reasons: each term that was filled, its value, and who filled it. That part names no output, because Awb 3:47 and 7:12 make the statement of reasons a duty, not a value. The house style of the authority (`berichtteksten.yaml`, under `berichtteksten`) holds who signs, the letterhead, the names of the channels and the word for a revocation, and no sentence about the law.

A message about a submission or a fact follows from the policy, because no article requires one. The acknowledgement of an application goes only where an output of a hook on the submission says so (`volgt_uit`): in a portal Awb 2:17 asks none, so the policy of the parking card chooses it. The invitation to complete an application is a fact of the policy that gives the opportunity of Awb 4:5. The way a decision goes, paper or the portal, is the output `wijze_van_toezending` of a hook in the policy: Awb 3:41 says only "door toezending of uitreiking". The policy may read a field of the submission for it, as Awb 2:8 asks before sending electronically.

The server checks the templates against the law of the case when it loads a source, and `regelhet check` does the same (`controleer` in `berichten.rs`). For every decision whose procedure has the stage `BEKENDMAKING`, it refuses a missing template, an output the message must show without a place, and a part, key, subject or channel that names something the template's own record does not give. No output name has a rule of its own: the remedy of Awb 3:45 needs a place because it is an output of a hook on `BEKENDMAKING`. A refused source keeps its cases, and no record of them shows a message: there is no fallback to another kind of message. What the law says of a template without making any message wrong, such as a phrase for a value a true-or-false output never has, is a remark (`berichten.opmerkingen`): the employee sees it as a quiet line above the message, it refuses nothing, and it is not frozen with a message sent. CI runs the check over every manifest ([CI/CD](/operations/ci-cd)).

One component shows every message, `gedeeld/Bericht.vue` with `gedeeld/bericht.ts`: to the citizen beside the record, and to the decider in a sheet under a decision taken ("Toon brief"). The screen to decide shows the decision, not the letter; see [the back office screens](/components/regelhet-frontend). What only one record can show is never silent: a value the template has no phrase for, or an output the engine left undetermined. A banner beside "Bericht verzenden" says so, the sheet lists each one, and the citizen sees a notice that the message is not in order. Whether the outcomes of the law fit each other, such as a granted card naming a driver or a passenger, is for the scenarios next to the rulework. The format of a template, its options (an order of the letter with a closing line, a heading under a condition, lettered or numbered lists, a table in blocks, and keys that read another fact about the same submission), and how to add one, are in `packages/regelhet/BERICHTEN.md`.

A message is shown as the letter of an authority: a band with the sender as text (never a logo; the design system has none for a sender other than the central government), the return address over the address block, a column of references on the right (date, our reference, your letter of, subject, channel), the text, the signature and a footer; printed, a letter on paper of 210 by 297 mm with "Blad x van y" on each sheet, and a stamp on a concept. The house style gives the head and foot (`briefhoofd`). An output whose value is a list of rows shows as a table, a column per field.

A message that goes out is a record, not a view built again each time. The templates name the fact of sending (`verzending.feit`): the sender records it in its own chronicle with the kind of message, the record it belongs to, the channel, the day and the message frozen as the citizen reads it, with a SHA-256 hash of it. The citizen reads it from that fact under "Mijn berichten" in her dossier, and the employee sees the version that went, in the record's sheet in the chronicle too. A screen that lists the fields of such a fact shows the letter, not the frozen content as text, and gives the hash as a short label (`lijstvelden` in `gedeeld/bericht.ts`). A later change of the template, the house style or the record does not change it, and a new message replaces the last one by naming it. The day it went is the day the decision was made known. Forwarding a message (`verzending.doorsturen`) is a fact of the same article as its receipt by another cell, such as the court; the core delivers it as any fact between cells. Of two facts with the same parameters, the one the article lists first is sent and the later one is its receipt, so the case's cell records by hand a fact it forwards and never the receipt of one. For the parking card these facts are article 13 of the fictitious policy.

## After a grant

A grant is not the end of the process. For the parking card the municipality orders the card from the printer, its post room establishes that the printed card came in, and the municipality hands it to the citizen, who collects it or gets it by post. Each is a fact the municipality records in its own chronicle, and each refers to the decision that granted the card.

The facts are in the municipality's fictitious policy on cards it issued (`beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal`), each with what it holds. The order is in article 7, which has the system take it (see [Steps the system takes itself](#steps-the-system-takes-itself)); the other two are in article 5:

```yaml
- fact: kaart_besteld_bij_drukker      # article 7
  parameters: [datum_bestelling]
- fact: gedrukte_kaart_ontvangen       # article 5
  parameters: [datum_ontvangst, ontvangst_vastgesteld_door]
- fact: kaart_uitgereikt
  parameters: [datum_uitreiking, per_post_verzonden]
```

The printer is a supplier, not an authority, and has no cell. The municipality records its own acts and what it observes.

The aggregate per decision of the municipality's reduction (`reductie_geldige_gehandicaptenparkeerkaart`, article `kaart`) plays these facts with the decision they refer to. Its state keeps which record granted the card (`toekenningsbesluit`, from article 6 of the same policy) and the day of each act.

Which act can come next follows from that state, not from a list. Article 10 of the policy reads the state of one aggregate and gives an output per act: the card can be ordered while a decision grants it and no order is recorded, the post room can record the receipt once the card is ordered, and the card can be handed out once it is received, as long as nobody handed it out yet. The municipality can hand out the card because the post room recorded that it came in. Each parameter of article 10 is a property of the state, by the same name, so it reads nothing else. When a policy lets two acts happen at the same time, both are possible at once, and the screens show a row for each. That record is the decision on the application, or a decision on objection that put a grant in its place. A grant revoked on objection, or annulled by the court, leaves `toekenningsbesluit` empty, as a refusal does. The case gives that no further consequence: acts recorded before the revocation stay in the chronicle, and the grant leaves the list of grants that wait. What should become of a card that was already handed out is an open point. When a decision on objection puts a new grant in the place of the old one, the acts already done count for the new grant too, and the acts still to come refer to the decision on objection; whether such a card has to be printed again, the case does not say. A card the court grants itself (Awb 8:72, third paragraph, under b) has no act after it here: the municipality does not derive that card.

The case file names the aggregate, the property of the grant, and per act the output of article 10 that says whether it can (`kan`) and the texts a screen shows (`na_toekenning`). The order of the list is only the order on screen:

```yaml
na_toekenning:
  aggregaat: reductie_geldige_gehandicaptenparkeerkaart#kaart
  toekenning: toekenningsbesluit
  stand: Uw kaart is toegekend. De gemeente bestelt haar bij de drukker.
  handelingen:
    - feit: beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal#7#kaart_besteld_bij_drukker
      gedaan: datum_bestelling
      kan: beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal#10#kaart_bestellen_kan
      door_het_systeem:
        artikel: beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal#7
        parameters:
          datum_bestelling: date
          toekenningsbesluit: submission
      stand: Uw kaart wordt gedrukt.
    - feit: beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal#5#gedrukte_kaart_ontvangen
      gedaan: datum_ontvangst
      kan: beleid_verstrekte_gehandicaptenparkeerkaarten_gemeente_wilgendaal#10#ontvangst_vastleggen_kan
      knop: Ontvangst van de gedrukte kaart vastleggen
      stand: Uw kaart ligt klaar.
    # the handing out follows, with a knop as well
```

An act with `knop` is a person's; an act with `door_het_systeem` is the system's and has no button.

The kern (`packages/poc-chronolexografie/src/vervolg.rs`) refuses such a fact unless it refers to a record that grants and article 10 says the act can come for that grant. So a handing out before the receipt is refused, and so is a second receipt or anything after a refusal. The API answers such a request with 422 and the reason: "not possible now", or "already recorded" when the day of the act is set. `GET /api/backoffice/vervolg` and the dossier list per grant the acts that can come now (`kan`). When the case loads, the kern checks that each `kan` is a boolean output of an article in force that reads only properties of the state. The check runs inside the step, on the chronicles the step commits against, so two employees who record the same act at once cannot both succeed. The server holds no rule of the parking card; a case without `na_toekenning` has no acts after a grant.

The UI spec has the system fill the day of each act with the day of the clock, so the test clock sets those days in test mode, and fills `ontvangst_vastgesteld_door` with `postkamer`. The server fills them in the step, as it fills an application, and refuses a request that names them. A fact holds only the fills the system knows itself, a fixed value or the day: a fact comes from an employee, not from a citizen's login.

## Steps the system takes itself

Some steps need no person: no judgement, no observation and nothing done by hand. The system takes them, in the commit of the step that brings them about, so they land together with it or not at all. There is one mechanism for all of them. The case file names an article of the executor's own policy and what the system passes it, and the kern runs it (`opvolgen` in `verzoek.rs`). The article has one boolean output, which says whether to act, and requires one fact the executor establishes, which the system then records with the values of the article's parameters. The parameter values are `date`, the day of the step, or `submission`, the id of the record that brings the step about. Two places in the case file declare such a step:

| Declared under | Occasioned by | For the parking card |
|---|---|---|
| `bij_aanvraag` | an application | article 9 of the parking-card policy: the request to the GGD |
| `door_het_systeem` of an act in `na_toekenning` | a grant whose state allows that act | article 7 of the policy on issued cards: ordering the card |

After every step, whatever it was, the server records each system act that the state now allows for a grant the step changed (`vervolg::automatisch`): a grant on the application, a grant on objection, a new decision after an annulment, or a duplicate. A step about something else brings about no system act, also not one another grant still has pending. A system act passes the same check as a person's ([`vervolg::toets`](#after-a-grant)): article 10 has to allow it, which makes it once per grant and only while the grant counts. For the order of the card the system also runs article 7, whose output says whether to act. Nobody can record a system act by hand. In the work queue its row says the next step waits for the system and has no button.

A system act changes the state, and the new state may allow another system act. So this runs in rounds, each recording at most one act per grant, until a round records nothing. Since an act that is done is no longer allowed, there are never more rounds than acts; past that the step fails and records nothing.

The store keeps `beleid` as `recorded_via` and the article as `recorded_by` for each such record. The chronicle and the dossier pass that on under `door_het_systeem`, per record the article, and the screens add "Automatisch vastgelegd volgens …" to the row. A retry of the step under its `Idempotency-Key` gets the first answer, so the system act is not made twice. `POST /api/backoffice/voorvertoning` also returns `automatisch`: per system act that the decision would bring about, the fact, the article and the record it refers to.

Which steps of the parking card are a person's and which the system's:

| Step | By | Why |
|---|---|---|
| Application, objection, appeal | the citizen | a choice of the citizen |
| Request to the GGD, and its receipt there | the system (article 9) | follows from the application by policy |
| The GGD's advice, the court's ruling and its copy to the municipality | the admin, for that party | the admin panel stands in for that party |
| Receipt of the advice or the ruling at the municipality | the system | delivered with the fact or the copy |
| Copy of the contested decision to the court | the system | goes with the appeal |
| A decision, also on objection or after an annulment | a decider | a judgement |
| Making a decision known to the citizen | no step | the decision is in the dossier as soon as it is recorded |
| Ordering the card | the system (article 7) | nothing to judge or observe |
| Receipt of the printed card | a person of the post room | an observation |
| Handing out the card | a handler | done by hand |
| Copy of an own decision to another cell (`toezendingen`) | a handler | kept by hand: which decision goes where is not settled in the case |

## A draft explanation by Vlam

On the back office a decider can ask for a draft explanation of a decision that was taken. Vlam, the language model service of the Rijksoverheid, writes it in plain language. The button "Concepttoelichting laten opstellen" sits under the decision in the work queue. The server calls Vlam's OpenAI-compatible API itself (`POST {base}/chat/completions`), so the key never reaches the browser.

What goes to Vlam is the decision as an employee of the executor sees it: the article, the date, the outcome and the reasons (`waarom`, with its chain of steps). Before it leaves, the server drops every value whose key names a person, such as the citizen service number, a name, an address or a date of birth, and every record id (`without_personal_data` in `src/vlam.rs`). The facts of the decision do go, health findings included, because they are what the explanation is about. The filter goes by key names: a free-text field, or a field a new case names in a way the list does not know (a licence plate, a KvK number), passes. Treat what reaches Vlam as personal data under the AVG, and settle a DPIA and a processing agreement before real data goes through it. The server follows no redirect from Vlam, asks for a draft of at most 800 tokens and reads at most 256 KiB of the answer. The draft is marked on screen as the text of a language model. The decider edits it, copies it or discards it. Nothing is recorded and the decision does not change.

Because the facts go to a model outside the server, the feature is off by default and runs in test mode only. `REGELHET_VLAM=true` switches it on, with the key and the base URL beside it. Stable mode refuses to start with the switch or the key, and a key without the switch stops the server too, so a forgotten switch does not pass for a feature that quietly does nothing. Off, `GET /api/ik` says `concepttoelichting: false`, the screens hide the button and the route does not exist.

| Variable | Default | Meaning |
|---|---|---|
| `REGELHET_VLAM` | `false` | `true` turns the feature on, in test mode only |
| `REGELHET_VLAM_API_KEY` | none | The API key. Required with `REGELHET_VLAM=true` |
| `REGELHET_VLAM_BASE_URL` | none | The OpenAI-compatible base of Vlam, up to and including `/v1`. Required with `REGELHET_VLAM=true` |
| `REGELHET_VLAM_MODEL` | `vlam-code-vast` | The model |

In the chart, set `vlam.enabled`, put the key in a Secret in the release's namespace and name it in `vlam.existingSecret` (key `api-key`, or `vlam.secretKey`), with `vlam.baseUrl` beside it. The chart refuses `vlam.enabled` with `regelhet.mode: stable`, and `vlam.existingSecret` without `vlam.enabled`. That last refusal is deliberately loud: a release from before chart 0.13.0 that set only `vlam.existingSecret` no longer renders after the upgrade, until `vlam.enabled=true` is added, so Vlam never goes off without anyone noticing. Only the back-office instance gets the variables:

```bash
kubectl create secret generic vlam-fieldlab --from-literal=api-key="$VLAM_KEY"
helm upgrade <release> charts/regelhet --reuse-values \
  --set vlam.enabled=true --set vlam.existingSecret=vlam-fieldlab \
  --set vlam.baseUrl=<base-url>
```

## A lost card

A citizen whose card was handed out and is lost or stolen reports it and applies for a duplicate in one submission. Article 52 of the BABW is the ground: the authority that issued the card gives a duplicate for a card that is lost or destroyed (first paragraph), handed out only against a declaration signed by the applicant that the card is lost, which describes the circumstances (third paragraph). Article 53, first paragraph, under b, says a card loses its validity when a duplicate is issued. Those texts and the machine-readable form of article 52 are in the corpus (`corpus/regulation/nl/amvb/besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw`). The report is the declaration, so one submission covers both: that follows from the third paragraph, and the citizen fills in one form.

```yaml
# BABW article 52, as the case models it
produces:
  - type: AANVRAAG
    requests: besluit_administratieve_bepalingen_inzake_het_wegverkeer_babw#52
    parameters: [bsn_aanvrager, dagtekening, aanvraag_ondertekend, verloren_kaart,
                 datum_vermissing, omstandigheden_verlies, verklaring_naar_waarheid]
  - type: BESCHIKKING
    decision_type: TOEKENNING
    outputs: [duplicaat_verstrekt]
```

The submission refers to the record that granted the card but takes nothing over from it: only a submission that holds the decision it refers to as a field, such as an objection, does that (`Cell::record_submission`). The UI spec has the system fill the citizen number, the day and the signature, the latter by article 8 of the municipality's fictitious policy, as for the application; the name comes from the login as well. The field `verloren_kaart` holds the record the submission refers to, which the system fills (`submission: referred_record`), so the decision knows which card is lost. The citizen fills in the address, which Awb 4:2 asks, and the report. The rest comes from the municipality's fictitious policy:

| What | Where |
|---|---|
| Whether the card reported lost is the card that counts now in its aggregate, handed out and still valid | open term of article 52, bound by article 11 of the parking-card policy to an answer of the municipality's cell (`aanvrager_heeft_uitgereikte_geldige_kaart`, reduction `reductie_geldige_gehandicaptenparkeerkaart`, read by article 8 of the policy on issued cards) |
| What a duplicate does with the card | article 9 of the policy on issued cards: the acts after a grant start again at the decision on the duplicate, and the last day of validity stays |

The decision grants a duplicate when the declaration is signed and says the card is lost, the circumstances are given, and the card it names counts, was handed out and is still valid. In the aggregate of the card, the decision on the duplicate becomes the record that granted, so the lost card no longer counts there and the duplicate is ordered by the system, received by the post room and handed out, as any card. No request to the GGD follows: the case's `bij_aanvraag` runs for the application for a card only.

The case file offers the report beside a card whose state allows no act any more (`na_toekenning.aanvragen`, with the text of the way in and of the form), and gives the line a citizen reads under a card a new one took the place of (`vervallen`). A second report about the same card, while the first waits or later, is refused once the first granted a duplicate: the card it names no longer counts. A report about a card not yet handed out, about a refusal, or about an expired card is refused. A lost duplicate can be reported in turn, once it is handed out. A card found again after a duplicate is an open point: the case gives it no consequence, and the old card stays invalid.

## The post room

To record the receipt, an employee of the post room needs `regelhet-behandelaar`, which records facts and decides nothing. The record says the post room established it, and `recorded_by` names the account. A role per department in Keycloak, so that only the post room records a receipt, is an open point: any handler can record it.

## Running it locally

```bash
just regelhet
```

This starts the server in test mode on port 7180, bound to `0.0.0.0`, with the chronicles in memory and the test login. It serves the screens once `npm run build -w frontend-regelhet` has built them. Set `REGELHET_PORT` for another port and `REGELHET_MANIFEST` for another manifest. To keep the chronicles across restarts, point it at a PostgreSQL database:

```bash
REGELHET_STORE=postgres DATABASE_URL=postgres://postgres:postgres@localhost:5432/regelrecht just regelhet
```

This serves both sides on one address. To run the two environments apart, start an instance per surface on the same database, each on its own port and in a terminal of its own:

```bash
# terminal 1, the citizens
REGELHET_STORE=postgres DATABASE_URL=postgres://postgres:postgres@localhost:5432/regelrecht \
  REGELHET_SURFACE=burger REGELHET_PORT=7182 just regelhet
# terminal 2, the back office
REGELHET_STORE=postgres DATABASE_URL=postgres://postgres:postgres@localhost:5432/regelrecht \
  REGELHET_SURFACE=backoffice REGELHET_PORT=7183 just regelhet
```

## Checking a case before it runs

A case that does not load stops the server at start, and on the cluster that shows only after the pod has restarted a few times. `regelrecht-regelhet check <manifest>` gives the same verdict in a second, without a server, a database or a login:

```bash
just regelhet-check packages/regelhet/iit-groningen/bron.yaml
```

```
case:       individuele_inkomenstoeslag (Individuele inkomenstoeslag)
executor:   gemeente_groningen (gemeente Groningen)
article:    participatiewet#36
outcome:    individuele_inkomenstoeslag_verleend
cells:      gemeente_groningen, rechtbank_noord_nederland
start date: 2026-10-13
ok: packages/regelhet/iit-groningen/bron.yaml starts
```

The check builds the server as it starts in test mode, with the store in memory and the test login, and drops it again (`src/check.rs`). It therefore fails on what the start fails on: a manifest that does not read, a case file the source does not accept, a UI spec the server refuses. It reads no environment, so a `REGELHET_STORE` or `OIDC_*` on the machine does not change the verdict. What it cannot see is what depends on the deployment: the database, the Keycloak of stable mode, a linked party.

A manifest that makes several cases needs the name of the one to check as a second argument, `regelrecht-regelhet check <manifest> <case>`: what `REGELHET_CASUS` is to the server. The check sees what a start in test mode refuses, and not what only stable mode refuses, such as a login the case needs.

Exit code 0 means the case starts, 1 that it does not, with the reason on stderr, and 2 a call without a manifest. A manifest repository can run the check in its own CI with the image, on a runner with Docker:

```bash
docker run --rm -v "$PWD:/case:ro" code.digitaledienst.overheid.nl/regelrecht/regelhet:<commit> \
  regelrecht-regelhet check /case/bron.yaml
```

Take for `<commit>` the version the case runs on, so the check uses the server that will run it. An image from before the check existed ignores the argument and stops with `REGELHET_MODE is not set`.

## Deployment

CI builds the image `regelrecht-regelhet` (`packages/regelhet/Dockerfile`) when the crate or what it depends on changes. The image holds the builds of the screens under `/app/frontend`, so one image runs as either surface, and as the front of an [organisation](/components/regelhet-organisatie). Neither the preview nor the production deploy rolls it out yet: the `regelrecht` deployment has no RegelHet component. See [Deployment](/operations/deployment).

Until then the server runs as a test setup in a ZAD deployment of its own, `fieldlab`, apart from the previews and with a database of its own:

| Component | Host | `REGELHET_SURFACE` | Login |
|---|---|---|---|
| `regelhet-burgers` | `regelhet-burgers-fieldlab-regel-k4c.rig.prd1.gn2.quattro.rijksapps.nl` | `burger` | the test login, with the simulated DigiD |
| `regelhet-medewerkers` | `regelhet-medewerkers-fieldlab-regel-k4c.rig.prd1.gn2.quattro.rijksapps.nl` | `backoffice` | behind the access wall, then Keycloak with the client `regel-k4c-fieldlab` (`REGELHET_LOGIN=oidc`) |

Both run in test mode on PostgreSQL. A push to the pull request of the integration branch builds the image; nothing rolls it out on its own. Putting a build into `fieldlab` takes `zad deployment update-image fieldlab --component <component> --image ghcr.io/nederlandsedigitaledienst/regelrecht-regelhet:sha-<tag>` for each component, and `zad logs fieldlab --component <component>` shows the startup line of the new container.

On a Fundament cluster with Flux, such as one with Haven+, the plugin in `packages/fundament-plugin` lets project members create RegelHet instances from the console: each is a `RegelHet` object in a namespace Fundament made, and runs one case from a git repository. The plugin copies the case into the namespace once, with a Job, at install and after a change of the manifest, and the pods unpack that copy at every start. They need no token and no network access to git, and the plugin can delete the token after the copy. Like `fieldlab` on ZAD, each runs an instance per surface on a PostgreSQL database of its own, here a CloudNativePG `Cluster`. In test mode, the default, both surfaces use the test login. In stable mode (`spec.auth.mode: stable`, a choice in the console's wizard) they log in through a Keycloak of the release itself, on a third address `<name>-login`, with a client per surface, a database of its own and the realm imported at its first start. The plugin installs the Helm chart `charts/regelhet` through a Flux `HelmRelease` per RegelHet, from `main` or, with a `version`, from that commit. The plugin has [its own page](/components/fundament-plugin); the resource, the addresses and how the hosts are reached are in `packages/fundament-plugin/README.md`.

Rolling it out takes two components in the `regelrecht` deployment, from the same image and on the deployment's database (`DATABASE_SERVER_FULL`):

| Component | Domain | `REGELHET_SURFACE` | Keycloak client |
|---|---|---|---|
| `regelhet` | `regelhet.regelrecht.rijks.app` | `burger` | `regelhet` |
| `regelhet-backoffice` | `regelhet-backoffice.regelrecht.rijks.app` | `backoffice` | `regelhet-backoffice` |

1. The Keycloak roles, the two clients and their mappers of [RegelHet roles](/auth-and-roles#regelhet-roles).
2. Each component added by hand, with `zad component add <component> --image ghcr.io/nederlandsedigitaledienst/regelrecht-regelhet:<tag> --deployment regelrecht --port 8000 --service publish-on-web`, its domain, and as user env vars:

   | Variable | `regelhet` | `regelhet-backoffice` |
   |---|---|---|
   | `REGELHET_MODE` | `stable` | `stable` |
   | `REGELHET_SURFACE` | `burger` | `backoffice` |
   | `OIDC_CLIENT_ID` | `regelhet` | `regelhet-backoffice` |
   | `OIDC_CLIENT_SECRET` | the secret of that client | the secret of that client |
   | `OIDC_DISCOVERY_URL` | the realm's discovery URL | the same |
   | `OIDC_REQUIRED_ROLE` | `regelhet-toegang` | `regelhet-toegang` |
   | `BASE_URL` | `https://regelhet.regelrecht.rijks.app` | `https://regelhet-backoffice.regelrecht.rijks.app` |

   FSC voor Burgers, when it is configured, goes on `regelhet` only; its variables are on [FSC voor Burgers](/components/regelhet-fsc4b).
3. Changes in `deploy.yml`:
   - `build-regelhet` in the `needs` and the conditions of `deploy-preview` and `deploy-production`;
   - its result in the check that refuses a half deploy;
   - `add RegelHet regelrecht-regelhet` and `add regelhet-backoffice regelrecht-regelhet` in both component lists.

Both components migrate the schema `wetsproces` and make the sessions table at startup, under one advisory lock, so they take turns. Previews clone their components from `regelrecht`, so a preview can only include the server once the components exist there. A preview gets its own hosts, so their redirect URIs must be allowed on the two Keycloak clients as well, and its `BASE_URL`s differ from production's.
