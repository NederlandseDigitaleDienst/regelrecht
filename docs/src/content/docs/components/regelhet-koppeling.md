---
title: "RegelHet link"
description: "How two RegelHet servers, each running one cell of a case, ask each other what one cell answers another, over a signed HTTP route, and what each side checks."
---

A RegelHet server can run one cell of a case and leave the other cells to servers of their own. The municipality then runs on one server and the inspection service on another, and each keeps only its own chronicle. When the municipality needs something of the inspection service, it asks that server, which answers from its chronicle. No record crosses between them, only the questions of [Asking another cell](/concepts/chronolexography/#asking-another-cell) and their answers. That is what the [chronolexography](/concepts/chronolexography/) paper asks: a cell reduces its own records when another asks ("Reductie vindt altijd plaats ín de cel waar de betreffende chronolexogrammen zijn vastgelegd"), and whoever needs a fact consults its source, not a copy ("Er ontstaat geen datadubbeling omdat altijd de bron wordt geraadpleegd").

This page describes that link: what is configured, what travels, what each side checks, and what happens when the other server is down. The server itself is described on the [RegelHet](/components/regelhet) page.

The code is in `packages/regelhet/src/link.rs` and the modules under `src/link/`. The answering side is `src/service/link.rs`.

## Configuration

Without peers there is no link: the server runs every cell of the case itself, the link routes do not exist, and nothing changes from a server built before the link.

| Variable | What it sets |
|---|---|
| `REGELHET_CEL` | The cell this server works for, whose employees log in. Without it, the cell the case file names under `cel`. |
| `REGELHET_KOPPELING_PEERS` | A JSON list of the cells that run elsewhere, each with `cel`, `url`, and optionally `sleutel` (its public key as a JWK) and `grantHash`. |
| `REGELHET_KOPPELING_SLEUTEL` | This server's private ES256 key, PKCS#8 PEM. |
| `REGELHET_KOPPELING_SLEUTEL_FILE` | The same key, read from a file. Setting both is refused. |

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

Every question goes to `POST /koppeling/v1/vragen` as a compact JWS with the media type application/jose. Its claims are those of a JWT, plus the question under `vraag`. The kind of question is in `soort`, and there are three, one for each question a cell of the sphere answers (`SphereCell` in `packages/cel/src/sphere.rs`). Who a cell is, the fourth, is not asked: each server reads it from the case.

| `soort` | Asks | Answers |
|---|---|---|
| `antwoord` | What the cell answers under `naam`, with `parameters`, for an execution on `rekendatum`, as it knew things on `bekend_op`; with `uitleg`, also how. | `waarde`, `herkomst` and, when asked, `spoor`; or `geen_antwoord: true`. |
| `vereist` | Which facts the records of the asked cell require of the asking one. | Per fact its `feit`, `record`, `sinds`, `velden`, `bevoegde` and, when it waits for another, `na`. |
| `vastgelegd` | On which day the asked cell recorded each fact for a record of the asking one. | The same list, each with `vastgelegd_op` or `null`. |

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

The answer is signed too, because it goes into a decision. The asking server checks the signature, the sender, the audience, `in_antwoord_op` and `exp` before it uses the answer, and refuses an `herkomst` that names another cell or another answer than the one it asked. The decision keeps that `herkomst`, as it does for an answer of a cell that runs locally; the signed answer itself is not stored.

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

- **`antwoord`**: a policy in force on `rekendatum` binds an open term to `naam`, and that term names the asked cell as competent. The policy must also be the asking cell's own, or one the law gives the term to ([RFC-056](/rfcs/rfc-056)). The asking engine checks the same ground; the asked server does not rely on that. The ground is per answer, not per person: a cell with a ground may ask the answer about any `parameters`.
- **`vereist`**: some regelwerk in force today requires a fact of which the asking cell is the competent authority.
- **`vastgelegd`**: every record asked after is one of the asking cell. A cell does not ask after another cell's records.

Without a ground the answer is `403`. Neither refusal says why: the body is one fixed sentence, and the log of the asked server names the check that failed.

## When the other server does not answer

The asking server tries twice, each attempt for at most five seconds, when the other server does not answer or answers with a `5xx`. A `4xx` is a refusal and is not retried, and neither is an answer that does not verify. When no answer comes, the step that asked stops: the server records nothing in its own chronicle and answers `503`, naming the cell that did not answer. A refusal from the other server gives `502`. There is no fallback to a value entered by hand, and the employee tries again later.

Answers are not kept between steps. An `antwoord` the engine asks twice in one execution goes over the wire once; `vereist` and `vastgelegd` go out every time the kern asks them, one question per fact for `vastgelegd`.

## Through FSC

A peer with a `grantHash` is not called directly. Every request to it goes to this server's own FSC outway at `url`, with the header `Fsc-Grant-Hash`. What is sent stays the same, signature included. FSC decides which organization may call; the signature says which cell asks.

## Open points

- **The server signs as its own cell.** A question always carries the server's cell as `iss`, also when another cell that runs locally asks, such as an external party the admin panel enters. For `vereist` and `vastgelegd` the cell on the other server is not asked: the server refuses rather than ask under the wrong name. An `antwoord` does not say who asks it, so it goes out under the server's own cell; the local engine's own ground check (RFC-056) is what stops a cell without a ground.
- **The ground check knows no `decides_for`.** The engine accepts a policy whose holder decides for the receiving cell; the asked server checks only the asking cell's own name.
- **One authority, several cells.** An inspection service that works for several municipalities answers each from all its records, the open question of [RFC-061](/rfcs/rfc-061).
- **No notification.** A server learns that another recorded a fact only by asking again, as when a work list loads.
- **The screens.** The work list of a cell whose requests come from elsewhere, and the error on the screen when a peer does not answer, are not built yet.
