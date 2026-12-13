---
title: "RegelHet link"
description: "How two RegelHet servers, each running one cell of a case, ask each other what one cell answers another, over a signed HTTP route, and what each side checks."
---

A RegelHet server can run one cell of a case and leave the other cells to servers of their own. The municipality then runs on one server and the inspection service on another, and each keeps only its own chronicle. When the municipality needs something of the inspection service, it asks that server, which answers from its chronicle. No record crosses between them, only the questions of [Asking another cell](/concepts/chronolexography/#asking-another-cell) and their answers. That is what the [chronolexography](/concepts/chronolexography/) paper asks: a cell reduces its own records when another asks ("Reductie vindt altijd plaats ín de cel waar de betreffende chronolexogrammen zijn vastgelegd"), and whoever needs a fact consults its source, not a copy ("Er ontstaat geen datadubbeling omdat altijd de bron wordt geraadpleegd").

This page describes that link: what is configured, what travels, what each side checks, and what happens when the other server is down. The server itself is described on the [RegelHet](/components/regelhet) page.

The code is in `packages/regelhet/src/link.rs` and the modules under `src/link/`. The answering side is `src/service/link.rs`.

## Configuration

Without peers there is no link: the server runs every cell of the case itself, the link routes do not exist, and nothing changes from a server built before the link. A deployment runs one server per cell, each configured from its own environment with the variables below. Only the PoC host runs several servers in one process ([The PoC host](/components/regelhet#the-poc-host)).

| Variable | What it sets |
|---|---|
| `REGELHET_CEL` | The cell this server works for, whose employees log in. Without it, the cell the case file names under `cel`. |
| `REGELHET_KOPPELING_PEERS` | A JSON list of the cells that run elsewhere, each with `cel`, `url`, and optionally `sleutel` (its public key as a JWK), `grantHash`, and `voorkant`, the address of that cell's screens, which the admin panel links to. |
| `REGELHET_KOPPELING_SLEUTEL` | This server's private ES256 key, PKCS#8 PEM. |
| `REGELHET_KOPPELING_SLEUTEL_FILE` | The same key, read from a file. Setting both is refused. |
| `REGELHET_KLOK_VAN` | A linked cell whose server's test clock this server follows ([The test clock](#the-test-clock)). |

A server given no private key makes one at every start. That suits the test mode this build runs in, and nothing else: a peer that pinned the old public key stops trusting the server after a restart. A peer without a pinned key must have an `https` address. Its key is then read from `GET /koppeling/v1/sleutel`, and read again when a signature stops verifying. The server tries that at most once every ten seconds per peer, whether the last try worked or not.

The server refuses to start when `REGELHET_CEL` or a peer is not a cell of the case, or when a peer is the server's own cell.

```json
[
  {
    "cel": "fictieve_keuringsdienst",
    "url": "https://keuringsdienst.example.invalid",
    "sleutel": { "kty": "EC", "crv": "P-256", "x": "…", "y": "…" }
  }
]
```

## The questions

Every question goes to `POST /koppeling/v1/vragen` as a compact JWS with the media type application/jose. Its claims are those of a JWT, plus the question under `vraag`. The kind of question is in `soort`. Three kinds are the questions a cell of the sphere answers (`SphereCell` in `packages/cel/src/sphere.rs`). The trait's other question, who a cell is, is never asked: each server reads it from the case. The last kind, `klok`, asks for the day of the test clock.

| `soort` | Asks | Answers |
|---|---|---|
| `antwoord` | What the cell answers under `naam`, with `parameters`, for an execution on `rekendatum`, from its chronicle up to and including sequence number `up_to_sequence`, or else as it knew things on `bekend_op`; with `uitleg`, also how. | `waarde`, `herkomst` with the chronicle it read (`chronicle`) and the sequence number it read up to in it (`last_sequence`) and, when asked, `spoor`; or `geen_antwoord: true`. |
| `vereist` | Which facts the records of the asked cell require of the asking one. | Per fact its `feit`, `record`, `sinds`, `velden`, `bevoegde` and, when it waits for another, `na`. |
| `vastgelegd` | On which day the asked cell recorded each fact for a record of the asking one. | The same list, each with `vastgelegd_op` or `null`. |
| `klok` | What day the asked server's test clock gives. | `vandaag`. |

A question of the municipality to the inspection service, decoded:

```json
{
  "iss": "fictieve_gemeente",
  "aud": "fictieve_keuringsdienst",
  "iat": 1772445600,
  "exp": 1772445660,
  "jti": "3f0c9e5b1a7d4e2c8b6f0a1d2c3e4f5a",
  "vraag": {
    "soort": "antwoord",
    "naam": "keuring_goedgekeurd",
    "parameters": { "bsn_aanvrager": "999990032" },
    "rekendatum": "2026-03-02",
    "bekend_op": "2026-03-02",
    "uitleg": true
  }
}
```

The answer is a JWS of the asked cell for the asking one, with its own `jti` and the question's under `in_antwoord_op`:

```json
{
  "iss": "fictieve_keuringsdienst",
  "aud": "fictieve_gemeente",
  "iat": 1772445600,
  "exp": 1772445660,
  "jti": "9a8b7c6d5e4f30211203f4e5d6c7b8a9",
  "in_antwoord_op": "3f0c9e5b1a7d4e2c8b6f0a1d2c3e4f5a",
  "antwoord": {
    "soort": "antwoord",
    "waarde": true,
    "herkomst": { "…": "the provenance the engine gives an answer" },
    "spoor": { "…": "how the reduction came to it" }
  }
}
```

The answer is signed too, because it goes into a decision. The asking server checks the signature, the sender, the audience, `in_antwoord_op` and `exp` before it uses the answer, and refuses an `herkomst` that names another cell or another answer than the one it asked, or that read past the sequence number asked for. Asked up to a sequence number, it also refuses an answer from another chronicle than the one that number counts in. The decision cites the answer among its `sources`, as it does for an answer of a cell that runs locally, and keeps the signed answer beside it under `signed` ([Chronolexography](/concepts/chronolexography#answers-of-other-cells)). A replay asks the inspection service again with `up_to_sequence` set to the number the answer read.

## What the asked server checks

A question that does not verify gets `401`. These are the checks:

- the sender is a peer;
- the signature verifies under that peer's key;
- the audience is this server's cell;
- `iat` lies within sixty seconds of the server's clock, and `exp` is not past and at most sixty seconds after `iat`;
- the token carries no `in_antwoord_op`, so an answer cannot be sent back as a question;
- the server has not seen the `jti` before, whether it answered that question or refused it.

The server keeps each `jti` in memory until its `exp`, so a restart forgets them. That is safe because a question older than sixty seconds is refused anyway. It does assume one replica per cell: two replicas each keep their own list.

A question that verifies is then checked for a ground, from the regelwerken the asked server loaded itself:

- **`antwoord`**: a policy in force on `rekendatum` binds an open term to `naam`, and that term names the asked cell as competent. The policy must also be the asking cell's own, or one the law gives the term to ([RFC-046](/rfcs/rfc-046) §9). The asking engine checks the same ground; the asked server does not rely on that. The ground is per answer, not per person: a cell with a ground may ask the answer about any `parameters`.
- **`vereist`**: some regelwerk in force today requires a fact of which the asking cell is the competent authority.
- **`vastgelegd`**: every record asked after is one of the asking cell. A cell does not ask after another cell's records.
- **`klok`**: any linked cell may ask, unless the asked server follows another clock itself. This keeps two servers from following each other in a circle.

Without a ground the answer is `403`. Neither refusal says why: the body is one fixed sentence, and the log of the asked server names the check that failed.

## When the other server does not answer

The asking server tries twice, each attempt for at most five seconds, when the other server does not answer or answers with a `5xx`. A `4xx` is a refusal and is not retried, and neither is an answer that does not verify. When no answer comes, the step that asked stops: the server records nothing in its own chronicle and answers `503`. A refusal from the other server gives `502`. Both answers name the cell under `koppeling`, by its id and the name the case gives it. The screens then say whose server failed and that nothing was recorded. A plain `503` without `koppeling` still means this server is busy. There is no fallback to a value entered by hand, and the employee tries again later; the button stays as it was, so trying again is one click.

Answers are not kept between steps. An `antwoord` the engine asks twice in one execution goes over the wire once; `vereist` and `vastgelegd` go out every time the kern asks them, one question per fact for `vastgelegd`.

## The work list of a cell elsewhere

On the server of the inspection service, `REGELHET_CEL` names that cell, and its employees log in there. The back office then works for that cell, not for the cell the case file names. `GET /api/backoffice/open-werk` lists what the records of the municipality require of it, each with the values the record gives (`given`) and the cell that asks (`from`), as the municipality answered `vereist` a moment ago. The server holds no record of the municipality to list them from. The facts its employees record by hand, and the fields the system fills in them, are also those of the inspection service.

Each load of the work list asks the municipality, so it takes a round trip over the link, and a `503` when the municipality's server does not answer.

A request is recorded once. The fact goes into the inspection service's chronicle with the municipality's record as `received`; the next `vereist` takes it off the list, because the asking server subtracts what it recorded itself. A second attempt finds no request and is refused.

A request also lapses when its record is undone. When the municipality records a fact that revokes the decision a request rests on, the next `vereist` no longer returns it: the request leaves the work list of the inspection service, and recording it is refused. Nothing travels when that happens; the municipality only answers the next question differently.

## The test clock

Two servers that each keep a test clock can disagree on the day. The inspection service could then date an inspection before the application it answers, and its cell refuses that. With `REGELHET_KLOK_VAN` naming the municipality, the inspection service's server asks the municipality its day (`klok`) whenever a step needs one, so one admin sets the day for both. `GET /api/klok` on the following server says so under `volgt` with `bestuurbaar: false`, and `PUT /api/backoffice/klok` there answers `409`. The checks at startup still run on the server's own clock. When the followed server does not answer, a step stops as for any other question, with `503`. Emptying the test environment on the followed server sets its clock back to the case's `speeldatum`. The following server keeps its records with their later days, so empty both together.

## Through FSC

A peer with a `grantHash` is not called directly. Every request to it goes to this server's own FSC outway at `url`, with the header `Fsc-Grant-Hash`. What is sent stays the same, signature included. FSC decides which organization may call; the signature says which cell asks.

## Open points

- **The server signs as its own cell.** A question always carries the server's cell as `iss`, also when another cell that runs locally asks, such as an external party the admin panel enters. For `vereist` and `vastgelegd` the cell on the other server is not asked: the server refuses rather than ask under the wrong name. An `antwoord` does not say who asks it, so it goes out under the server's own cell; the local engine's own ground check (RFC-046 §9) is what stops a cell without a ground.
- **Open work of the executor alone.** A server with cells elsewhere computes the open work of its own cell only. A cell elsewhere answers only the cell of the server that asks. Another cell that runs here, such as the court beside the municipality, therefore cannot learn what a cell elsewhere requires of it. The admin panel then gives its `open_work` as `null` and says that this server does not compute it.
- **The ground check knows no `decides_for`.** The engine accepts a policy whose holder decides for the receiving cell; the asked server checks only the asking cell's own name.
- **One authority, several cells.** An inspection service that works for several municipalities answers each from all its records, the open question of [RFC-061](/rfcs/rfc-061).
- **No notification.** A server learns that another recorded a fact only by asking again, as when a work list loads.
- **Withdrawing an application.** An applicant cannot withdraw an application yet: the kern refuses a fact that refers to a submission, so nothing can revoke one. A request on an application therefore stays open until the asked cell records it.
