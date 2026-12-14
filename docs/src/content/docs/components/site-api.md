---
title: "Site API"
description: "The small Rust server next to nginx in the docs image that takes the signup form of the landing page and posts it to the team's chat."
---

The site-api is the backend of the website at `regelrecht.rijks.app`. The site itself is static and served by nginx; the site-api answers the one path that needs a server, the signup form on `/aanmelden`. It runs in the docs image next to nginx, on localhost, and is not a ZAD component of its own. The crate is `packages/site-api`.

## Signup form

The form posts JSON to `/api/aanmelden` on the site's own host, and nginx passes it on to the site-api. The site-api checks the fields and posts one message per signup to a Mattermost incoming webhook. The browser never learns the webhook's address, because anyone who has it can write to the channel.

The browser sends values, and the server writes the message. The body is JSON of at most 4 KB with only the fields of the form: `naam`, `email`, `organisatie`, `functie`, `bijdragen` (`Ja` or `Nee`) and the hidden honeypot `_honey`. Each has a maximum length, and any other key is refused with 400. An address must be one the chat can show verbatim in a code span, so a backtick, a pipe or whitespace in it is refused.

Every other value is neutralized before it goes into the Markdown table, and should still read as typed in the channel. Control characters and invisible format characters become a space, so a value stays on its row.

A backslash goes before ``\``, `` ` ``, `*`, `_`, `~`, `[` and `]`, which the web and mobile apps both remove again. The web app removes a backslash only before a fixed set of characters, so one before a comma or an apostrophe would show, and the rest of that set does nothing inside a table cell. A pipe becomes `&#124;`, and `<`, `>`, `&` and `$` become entities as well, so they cannot end the cell, form HTML or start inline LaTeX. Apart from these, punctuation is left alone, and a name like `van 't Hof, Jansen-de Vries` arrives unchanged.

A zero-width space after `@`, `~`, `.` and `:` stops mentions such as `@channel`, channel links, emoji names such as `:smile:` and autolinks. An emoticon such as `;)` still shows as an emoji.

A filled honeypot gets a 200 and goes nowhere.

A client may post 10 times per 10 minutes, whatever the posts hold. Across all clients, at most 100 signups an hour reach the chat. Only signups that pass the checks and are sent to the chat count toward that, including one the chat then refuses. Past either limit the answer is 429 with `Retry-After`. The client is the last entry of `X-Forwarded-For`, the one the platform's ingress appends; nginx passes the header on unchanged, so earlier entries a client writes itself do not count.

An IPv6 client is its /64 network, because one subscriber holds all the addresses in it. An entry that is not an IP address puts the request in a bucket shared with every other request without a usable address. The server keeps counters for at most 10,000 clients at a time; a client beyond that shares one counter with the others that did not fit, so a flood of addresses cannot grow the memory.

Without `SIGNUP_WEBHOOK_URL` a valid signup gets a 503, and a webhook that fails gives a 502. In both cases the form shows its error message, so nobody is thanked for a signup that went nowhere.

The fixed-window counters come from `regelrecht_shared::rate_limit`, which the editor API also uses for its GitHub fetch budget.

## Configuration

Set on the ZAD component `docs`.

| Variable | Default | Purpose |
|----------|---------|---------|
| `SIGNUP_WEBHOOK_URL` | none | Mattermost incoming webhook that receives the signups. A secret: set it in ZAD, never in the repository. Without it `/api/aanmelden` answers 503. |
| `SIGNUP_TRUSTED_HOPS` | `1` | How many proxies append to `X-Forwarded-For` in front of the site; the client address is the entry that many from the end. |
| `SITE_API_PORT` | `7402` | Port on localhost; `docs/nginx.conf` proxies to 7402 |
| `RUST_LOG` | `info` | Log filter |

## Running locally

`astro dev` does not run the site-api, so the form gets a 404 there. To try the endpoint, run `cargo run -p regelrecht-site-api` in `packages/` with `SIGNUP_WEBHOOK_URL` set, and post to `http://127.0.0.1:7402/api/aanmelden`.
