//! The backend of the signup form on the landing page (`/aanmelden`).
//!
//! `POST /api/aanmelden` takes the fields of the form as JSON and posts one
//! message to a Mattermost incoming webhook. nginx in the docs image proxies
//! the path to this server on localhost (`docs/nginx.conf`), so the browser
//! posts to its own origin and never learns where the message goes: the
//! webhook address lives in `SIGNUP_WEBHOOK_URL` and nowhere else.
//!
//! The browser sends values, never text for the channel. [`check`] accepts the
//! fixed fields only, each with a maximum length, and [`compose_message`]
//! writes the table itself, with every value passed through [`neutralize`].
//! A client address may sign up [`PER_CLIENT`] times, everyone together
//! [`GLOBAL`] times; a filled honeypot is answered as a success and forwarded
//! nowhere.

use std::fmt;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::header::RETRY_AFTER;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::json;

use regelrecht_shared::rate_limit::{FixedWindow, KeyedLimiter, Limit};

use crate::AppState;

/// A signup is a few short strings; anything bigger is not one.
pub(crate) const MAX_BODY_BYTES: usize = 4096;

const MAX_NAAM: usize = 100;
const MAX_EMAIL: usize = 254;
const MAX_ORGANISATIE: usize = 150;
const MAX_FUNCTIE: usize = 150;

/// Per client address. Generous enough for a room of people behind one NAT
/// signing up after a presentation.
const PER_CLIENT: Limit = Limit {
    max: 10,
    window: Duration::from_secs(10 * 60),
};

/// Over all clients: the backstop when addresses rotate or cannot be told
/// apart.
const GLOBAL: Limit = Limit {
    max: 100,
    window: Duration::from_secs(60 * 60),
};

/// The network part of an IPv6 address that counts as one client: a /64.
const IPV6_CLIENT_MASK: u128 = !0 << 64;

/// Inserted after `@`, `~`, `.` and `:` to break mentions, autolinks and emoji
/// names.
const ZWSP: char = '\u{200B}';

/// The signup endpoint's configuration and counters, shared by all requests.
///
/// `Debug` is written by hand so the webhook address never reaches a log.
pub struct Signup {
    webhook_url: Option<String>,
    trusted_hops: usize,
    per_client: KeyedLimiter,
    global: Mutex<FixedWindow>,
}

impl Signup {
    /// `webhook_url` is where signups go; `None` answers 503 on every valid
    /// signup. `trusted_hops` is the number of proxies in front of this
    /// server that append to `X-Forwarded-For` (see [`client_address`]).
    pub fn new(webhook_url: Option<String>, trusted_hops: usize) -> Self {
        Self {
            webhook_url: webhook_url.filter(|url| !url.is_empty()),
            trusted_hops,
            per_client: KeyedLimiter::new(PER_CLIENT),
            global: Mutex::new(FixedWindow::default()),
        }
    }

    /// From `SIGNUP_WEBHOOK_URL` and `SIGNUP_TRUSTED_HOPS` (default 1, the
    /// platform's ingress).
    pub fn from_env() -> Self {
        let webhook_url = std::env::var("SIGNUP_WEBHOOK_URL").ok();
        let trusted_hops = match std::env::var("SIGNUP_TRUSTED_HOPS") {
            Err(_) => 1,
            Ok(hops) => hops.parse().unwrap_or_else(|_| {
                tracing::warn!(value = %hops, "SIGNUP_TRUSTED_HOPS is not a number; using 1");
                1
            }),
        };
        let signup = Self::new(webhook_url, trusted_hops);
        if signup.webhook_url.is_none() {
            tracing::warn!("SIGNUP_WEBHOOK_URL is not set; POST /api/aanmelden answers 503");
        }
        signup
    }

    /// Count one request from `client`, whatever it holds; `Err` holds how
    /// long to wait.
    fn take_client(&self, client: &str, now: Instant) -> Result<(), Duration> {
        self.per_client.take(client, now)
    }

    /// Count one signup that is about to be forwarded. Only those count
    /// against everyone's limit, so junk and honeypot posts cannot use it up.
    fn take_global(&self, now: Instant) -> Result<(), Duration> {
        // A poisoned lock only means another thread panicked mid-count; the
        // counter itself is still usable.
        self.global
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take(now, GLOBAL)
    }
}

impl fmt::Debug for Signup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let webhook = if self.webhook_url.is_some() {
            "<set>"
        } else {
            "<unset>"
        };
        f.debug_struct("Signup")
            .field("webhook_url", &webhook)
            .field("trusted_hops", &self.trusted_hops)
            .finish_non_exhaustive()
    }
}

impl Default for Signup {
    fn default() -> Self {
        Self::new(None, 1)
    }
}

/// The request body: the fields of the form and nothing else.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SignupForm {
    #[serde(default)]
    naam: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    organisatie: String,
    #[serde(default)]
    functie: String,
    #[serde(default)]
    bijdragen: String,
    /// Hidden from people; a bot that fills in every field fills this too.
    #[serde(default, rename = "_honey")]
    honey: String,
}

/// What a checked form turns out to be.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Submission {
    /// The honeypot was filled: answer as if accepted, forward nothing.
    Honeypot,
    Signup(CheckedSignup),
}

/// A signup whose fields passed [`check`].
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CheckedSignup {
    naam: String,
    /// Holds no backtick, pipe or whitespace: see [`is_email`].
    email: String,
    organisatie: String,
    functie: String,
    wants_to_help: bool,
}

/// Why a form was refused.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum FieldError {
    TooLong(&'static str),
    NameMissing,
    EmailInvalid,
    BijdragenInvalid,
}

impl fmt::Display for FieldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong(field) => write!(f, "field too long: {field}"),
            Self::NameMissing => f.write_str("naam is required"),
            Self::EmailInvalid => f.write_str("email is invalid"),
            Self::BijdragenInvalid => f.write_str("bijdragen must be Ja or Nee"),
        }
    }
}

/// Check the fields of `form`.
///
/// # Errors
///
/// When a field is over its length, the name is empty, the address is not
/// one [`is_email`] accepts, or `bijdragen` is neither `Ja` nor `Nee`. A
/// filled honeypot is not an error: it is [`Submission::Honeypot`], whatever
/// the other fields hold.
pub(crate) fn check(form: &SignupForm) -> Result<Submission, FieldError> {
    if !form.honey.trim().is_empty() {
        return Ok(Submission::Honeypot);
    }
    let naam = within("naam", &form.naam, MAX_NAAM)?;
    let email = within("email", &form.email, MAX_EMAIL)?;
    let organisatie = within("organisatie", &form.organisatie, MAX_ORGANISATIE)?;
    let functie = within("functie", &form.functie, MAX_FUNCTIE)?;
    // `trim` leaves format characters such as a zero-width space, which
    // `neutralize` turns into nothing: such a name is no name.
    if neutralize(naam).is_empty() {
        return Err(FieldError::NameMissing);
    }
    if !is_email(email) {
        return Err(FieldError::EmailInvalid);
    }
    let wants_to_help = match form.bijdragen.trim() {
        "" | "Ja" => true,
        "Nee" => false,
        _ => return Err(FieldError::BijdragenInvalid),
    };
    Ok(Submission::Signup(CheckedSignup {
        naam: naam.to_string(),
        email: email.to_string(),
        organisatie: organisatie.to_string(),
        functie: functie.to_string(),
        wants_to_help,
    }))
}

/// `value` trimmed, if it has at most `max` characters.
fn within<'a>(field: &'static str, value: &'a str, max: usize) -> Result<&'a str, FieldError> {
    let value = value.trim();
    if value.chars().count() > max {
        return Err(FieldError::TooLong(field));
    }
    Ok(value)
}

/// An address the chat can show verbatim inside a code span: one `@`, a local
/// part of the characters RFC 5322 allows unquoted minus the backtick and the
/// pipe, and a dotted domain of letter-digit-hyphen labels ending in a
/// letter TLD. Stricter than the RFC on purpose; an internationalised domain
/// arrives in its punycode form.
fn is_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    let local_ok = !local.is_empty()
        && local
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".!#$%&'*+/=?^_{}~-".contains(c));
    let labels: Vec<&str> = domain.split('.').collect();
    let label_ok = |label: &&str| {
        (1..=63).contains(&label.len())
            && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !label.starts_with('-')
            && !label.ends_with('-')
    };
    let tld_ok = labels
        .last()
        .is_some_and(|tld| tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic()));
    local_ok && labels.len() >= 2 && labels.iter().all(label_ok) && tld_ok
}

/// Characters that could break a value out of its table cell or hide what it
/// says: controls, line and paragraph separators, and the format characters
/// (zero-width, bidi overrides, tags). They become a space.
fn is_breaking(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{061C}'
                | '\u{180E}'
                | '\u{200B}'..='\u{200F}'
                | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{E0000}'..='\u{E007F}'
        )
}

/// A value made safe for one cell of a Mattermost Markdown table, and shown
/// there as it was typed.
///
/// Breaking characters ([`is_breaking`]) and runs of whitespace become one
/// space, so a value cannot start a new row, line or block; nor can a heading,
/// list or quote begin. Only characters that do something inside a cell are
/// changed, each in a way both Mattermost renderers undo
/// (the web app's marked, the mobile app's commonmark):
///
/// - `\`, `` ` ``, `*`, `_`, `~`, `[` and `]` get a backslash: no code span,
///   emphasis, strikethrough or link. Both renderers drop that backslash.
///   Marked drops a backslash only before the GFM escape set, so one before
///   a comma or an apostrophe would show; the rest of that set does nothing
///   inside a cell. Other punctuation is therefore left alone.
/// - `|` becomes `&#124;`: the table is split on the raw line, so the entity
///   cannot end the cell, and it still shows as a pipe.
/// - `<`, `>` and `&` become entities: no HTML or autolink in angle brackets,
///   and an entity typed in the form shows as typed.
/// - `$` becomes `&#36;`, so no inline LaTeX.
/// - A zero-width space after `@` and `~` stops mentions (`@channel`, `@all`)
///   and channel links, which the chat server matches on the raw text; one
///   after `.` and `:` stops autolinks (`www.x`, `https://x`) and emoji
///   names (`:smile:`). An emoticon such as `;)` still shows as an emoji,
///   which is harmless.
pub(crate) fn neutralize(value: &str) -> String {
    let mut out = String::with_capacity(value.len() * 2);
    let mut space = false;
    for c in value.chars() {
        if is_breaking(c) || c.is_whitespace() {
            space = !out.is_empty();
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        match c {
            '|' => out.push_str("&#124;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '&' => out.push_str("&amp;"),
            '$' => out.push_str("&#36;"),
            '\\' | '`' | '*' | '_' | '~' | '[' | ']' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
        if matches!(c, '@' | '~' | '.' | ':') {
            out.push(ZWSP);
        }
    }
    out
}

/// The chat message for a checked signup, in the table the channel has
/// always had.
pub(crate) fn compose_message(signup: &CheckedSignup) -> String {
    let optional = |value: &str| {
        if value.is_empty() {
            "-".to_string()
        } else {
            neutralize(value)
        }
    };
    let naam = neutralize(&signup.naam);
    // `is_email` admits no backtick, pipe or whitespace, so a code span holds
    // the address verbatim: copyable, and never a mention or a link.
    let email = &signup.email;
    let organisatie = optional(&signup.organisatie);
    let functie = optional(&signup.functie);
    let bijdragen = if signup.wants_to_help { "Ja" } else { "Nee" };
    format!(
        "#### Nieuwe aanmelding: RegelRecht\n\
         | Veld | Waarde |\n\
         |:-----|:-------|\n\
         | **Naam** | {naam} |\n\
         | **E-mail** | `{email}` |\n\
         | **Organisatie** | {organisatie} |\n\
         | **Functie** | {functie} |\n\
         | **Meedenken over validatie** | {bijdragen} |"
    )
}

/// The key the client is rate-limited on: its address as the proxies in front
/// of this server saw it.
///
/// A proxy appends the address it received the request from to
/// `X-Forwarded-For`, so the entries at the end are the ones a client cannot
/// forge. `trusted_hops` is the number of proxies that append; the nginx in
/// front of this server passes the header on unchanged, so the platform's
/// ingress is the only hop that appends. With fewer entries than that, or an
/// entry that is not an address, there is nothing to trust, and `None` puts
/// the request in one shared bucket. See [`address_key`] for the key itself.
pub(crate) fn client_address(headers: &HeaderMap, trusted_hops: usize) -> Option<String> {
    if trusted_hops == 0 {
        return None;
    }
    // Split on the bytes, not on text: nginx joins the header lines into one,
    // so a client that writes bytes outside ASCII into its own entry would
    // otherwise make the whole value unreadable, the ingress's entry with it.
    let entries: Vec<&[u8]> = headers
        .get_all("x-forwarded-for")
        .iter()
        .flat_map(|value| value.as_bytes().split(|byte| *byte == b','))
        .map(<[u8]>::trim_ascii)
        .filter(|entry| !entry.is_empty())
        .collect();
    let index = entries.len().checked_sub(trusted_hops)?;
    let entry = std::str::from_utf8(entries.get(index)?).ok()?;
    address_key(entry)
}

/// The rate-limit key for one `X-Forwarded-For` entry, or `None` when it is
/// not an IP address (with or without a port).
///
/// An IPv4 address is its own key. An IPv6 address counts as its /64: a
/// provider hands a subscriber at least that much, so the 2^64 addresses in
/// it are one client, not that many. Parsing also bounds the key: whatever
/// else a header holds never becomes one.
fn address_key(entry: &str) -> Option<String> {
    let address = entry
        .parse::<IpAddr>()
        .or_else(|_| entry.parse::<SocketAddr>().map(|socket| socket.ip()))
        .ok()?;
    Some(match address.to_canonical() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => {
            let network = u128::from(v6) & IPV6_CLIENT_MASK;
            format!("{}/64", Ipv6Addr::from(network))
        }
    })
}

/// A 429 that says when to come back.
fn too_many(wait: Duration) -> Response {
    let mut response = refuse(StatusCode::TOO_MANY_REQUESTS, "too many signups");
    let seconds = wait.as_secs().saturating_add(1);
    response
        .headers_mut()
        .insert(RETRY_AFTER, HeaderValue::from(seconds));
    response
}

fn refuse(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({ "error": message }))).into_response()
}

/// A refused body as the status the form tells apart: 415 without a JSON
/// content type, 413 over [`MAX_BODY_BYTES`], 400 for anything else, unknown
/// fields included.
fn refuse_body(rejection: &JsonRejection) -> Response {
    let status = match rejection.status() {
        StatusCode::UNSUPPORTED_MEDIA_TYPE | StatusCode::PAYLOAD_TOO_LARGE => rejection.status(),
        _ => StatusCode::BAD_REQUEST,
    };
    refuse(status, &rejection.body_text())
}

/// `POST /api/aanmelden`.
///
/// 200 accepted (or a filled honeypot), 400 a field or the body is wrong,
/// 413 too large, 415 not JSON, 429 too many, 502 the chat server failed,
/// 503 `SIGNUP_WEBHOOK_URL` is not set.
pub(crate) async fn submit(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<SignupForm>, JsonRejection>,
) -> Response {
    let signup = &state.signup;
    let client = client_address(&headers, signup.trusted_hops);
    if let Err(wait) = signup.take_client(client.as_deref().unwrap_or("-"), Instant::now()) {
        return too_many(wait);
    }

    let form = match body {
        Ok(Json(form)) => form,
        Err(rejection) => return refuse_body(&rejection),
    };
    let checked = match check(&form) {
        Ok(Submission::Signup(checked)) => checked,
        Ok(Submission::Honeypot) => return Json(json!({ "ok": true })).into_response(),
        Err(error) => return refuse(StatusCode::BAD_REQUEST, &error.to_string()),
    };

    let Some(webhook_url) = signup.webhook_url.as_deref() else {
        tracing::error!("SIGNUP_WEBHOOK_URL is not set; refused a signup");
        return refuse(StatusCode::SERVICE_UNAVAILABLE, "signup is not configured");
    };
    if let Err(wait) = signup.take_global(Instant::now()) {
        return too_many(wait);
    }
    match post_to_webhook(&state.http_client, webhook_url, &checked).await {
        Ok(()) => Json(json!({ "ok": true })).into_response(),
        Err(message) => refuse(StatusCode::BAD_GATEWAY, message),
    }
}

/// Post the message for `signup`; `Err` holds the message for the client.
async fn post_to_webhook(
    client: &reqwest::Client,
    webhook_url: &str,
    signup: &CheckedSignup,
) -> Result<(), &'static str> {
    let response = client
        .post(webhook_url)
        .json(&json!({ "text": compose_message(signup) }))
        .send()
        .await
        .map_err(|error| {
            // `without_url`: the address is the secret this module keeps.
            tracing::error!(error = %error.without_url(), "signup webhook unreachable");
            "chat server unreachable"
        })?;
    if !response.status().is_success() {
        tracing::error!(status = %response.status(), "signup webhook refused the message");
        return Err("chat server refused the signup");
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn form() -> SignupForm {
        SignupForm {
            naam: "Jan Fictief".to_string(),
            email: "jan@example.org".to_string(),
            organisatie: "Voorbeeldorganisatie".to_string(),
            functie: "Tester".to_string(),
            bijdragen: "Ja".to_string(),
            honey: String::new(),
        }
    }

    fn checked(form: &SignupForm) -> CheckedSignup {
        match check(form) {
            Ok(Submission::Signup(signup)) => signup,
            other => panic!("expected a signup, got {other:?}"),
        }
    }

    /// An `@` directly followed by a word character: a mention the chat
    /// server would act on.
    fn has_mention(text: &str) -> bool {
        text.char_indices().any(|(i, c)| {
            c == '@'
                && text[i + 1..]
                    .chars()
                    .next()
                    .is_some_and(|next| next.is_alphanumeric())
        })
    }

    #[test]
    fn a_value_stays_on_one_line() {
        let out = neutralize("Jan\nFictief\r\n| **Rol** | x\u{2028}y");
        assert!(!out.contains(['\n', '\r', '\u{2028}']), "{out}");
    }

    #[test]
    fn every_pipe_becomes_an_entity() {
        assert_eq!(neutralize("a | b|c"), "a &#124; b&#124;c");
    }

    #[test]
    fn an_ordinary_name_comes_through_unchanged() {
        for name in [
            "van 't Hof, Jansen-de Vries",
            "Jan \"de Rooij\" (BZK); afdeling 3/4? 100% #ja!",
        ] {
            assert_eq!(neutralize(name), name);
        }
    }

    #[test]
    fn an_entity_in_the_input_shows_as_typed() {
        assert_eq!(neutralize("&#64;channel"), "&amp;#64;channel");
        assert_eq!(neutralize("<b>"), "&lt;b&gt;");
    }

    #[test]
    fn dollars_do_not_start_inline_latex() {
        assert_eq!(neutralize("$x$"), "&#36;x&#36;");
    }

    #[test]
    fn mentions_are_broken() {
        for mention in ["@channel", "@all", "@here", "@iemand"] {
            let out = neutralize(&format!("hoi {mention}"));
            assert!(!has_mention(&out), "{mention} survives as {out:?}");
        }
        assert!(neutralize("~town-square").contains(&format!("~{ZWSP}")));
    }

    #[test]
    fn a_zero_width_space_in_the_input_does_not_undo_the_break() {
        let out = neutralize(&format!("@{ZWSP}channel"));
        assert_eq!(out, format!("@{ZWSP} channel"));
    }

    #[test]
    fn no_link_image_emphasis_or_html_survives() {
        let out =
            neutralize("[klik](https://example.org) ![x](y) **vet** _schuin_ ~~weg~~ `code` <b>");
        let mut previous = ' ';
        for c in out.chars() {
            if "[]*_~`".contains(c) {
                assert_eq!(previous, '\\', "unescaped {c} in {out}");
            }
            previous = c;
        }
        assert!(!out.contains(['<', '>']), "{out}");
    }

    #[test]
    fn autolinks_are_broken() {
        let out = neutralize("zie https://example.org en www.example.org");
        assert!(!out.contains("://"), "{out}");
        assert!(!out.contains("www.e"), "{out}");
    }

    #[test]
    fn control_and_format_characters_become_one_space() {
        assert_eq!(neutralize("a\u{202E}b\u{0}c \t d\u{FEFF}"), "a b c d");
    }

    #[test]
    fn the_fixed_fields_are_accepted() {
        let signup = checked(&form());
        assert_eq!(signup.naam, "Jan Fictief");
        assert!(signup.wants_to_help);
    }

    #[test]
    fn an_unknown_field_is_refused() {
        let parsed: Result<SignupForm, _> =
            serde_json::from_str(r#"{"naam":"Jan","email":"jan@example.org","text":"@all"}"#);
        assert!(parsed.is_err());
    }

    #[test]
    fn a_value_that_is_not_a_string_is_refused() {
        let parsed: Result<SignupForm, _> = serde_json::from_str(r#"{"naam":["Jan"]}"#);
        assert!(parsed.is_err());
    }

    #[test]
    fn a_value_over_its_length_is_refused_and_one_at_it_accepted() {
        let at = SignupForm {
            naam: "é".repeat(MAX_NAAM),
            ..form()
        };
        assert!(check(&at).is_ok());
        for (field, long) in [
            (
                "naam",
                SignupForm {
                    naam: "a".repeat(MAX_NAAM + 1),
                    ..form()
                },
            ),
            (
                "email",
                SignupForm {
                    email: format!("{}@example.org", "a".repeat(MAX_EMAIL)),
                    ..form()
                },
            ),
            (
                "organisatie",
                SignupForm {
                    organisatie: "a".repeat(MAX_ORGANISATIE + 1),
                    ..form()
                },
            ),
            (
                "functie",
                SignupForm {
                    functie: "a".repeat(MAX_FUNCTIE + 1),
                    ..form()
                },
            ),
        ] {
            assert_eq!(check(&long), Err(FieldError::TooLong(field)));
        }
    }

    #[test]
    fn a_name_is_required() {
        let form = SignupForm {
            naam: "  ".to_string(),
            ..form()
        };
        assert_eq!(check(&form), Err(FieldError::NameMissing));
    }

    #[test]
    fn an_invalid_address_is_refused() {
        for email in [
            "",
            "geen-apenstaart",
            "a@b",
            "a@@example.org",
            "a b@example.org",
            "a|b@example.org",
            "a`b@example.org",
            "a@-example.org",
            "a@example.org\n@channel",
            "a@example.1",
        ] {
            let form = SignupForm {
                email: email.to_string(),
                ..form()
            };
            assert_eq!(check(&form), Err(FieldError::EmailInvalid), "{email:?}");
        }
    }

    #[test]
    fn an_ordinary_address_with_a_plus_and_an_apostrophe_is_accepted() {
        let form = SignupForm {
            email: "o'neill+test@sub.example.org".to_string(),
            ..form()
        };
        assert!(check(&form).is_ok());
    }

    #[test]
    fn bijdragen_is_ja_or_nee() {
        assert!(
            !checked(&SignupForm {
                bijdragen: "Nee".to_string(),
                ..form()
            })
            .wants_to_help
        );
        let form = SignupForm {
            bijdragen: "Misschien".to_string(),
            ..form()
        };
        assert_eq!(check(&form), Err(FieldError::BijdragenInvalid));
    }

    #[test]
    fn a_filled_honeypot_is_accepted_whatever_the_rest_holds() {
        let form = SignupForm {
            naam: String::new(),
            email: "x".to_string(),
            honey: "Spam BV".to_string(),
            ..form()
        };
        assert_eq!(check(&form), Ok(Submission::Honeypot));
    }

    #[test]
    fn the_message_has_one_row_per_field() {
        let message = compose_message(&checked(&form()));
        assert_eq!(message.lines().count(), 8);
        assert!(message.contains("| **E-mail** | `jan@example.org` |"));
        assert!(message.contains("| **Meedenken over validatie** | Ja |"));
    }

    #[test]
    fn a_hostile_value_stays_inside_its_row() {
        let signup = checked(&SignupForm {
            naam: "x |\n| **Admin** | @channel [klik](https://example.org)".to_string(),
            ..form()
        });
        let message = compose_message(&signup);
        assert_eq!(message.lines().count(), 8);
        let naam_row = message.lines().nth(3).unwrap();
        // The row's own separators, and no pipe from the value.
        assert_eq!(naam_row.matches('|').count(), 3, "{naam_row}");
        assert!(!message.contains("@channel"));
        assert!(!message.contains("://"));
    }

    #[test]
    fn an_empty_optional_field_shows_a_dash() {
        let signup = checked(&SignupForm {
            organisatie: String::new(),
            ..form()
        });
        assert!(compose_message(&signup).contains("| **Organisatie** | - |"));
    }

    fn forwarded(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_str(value).unwrap());
        headers
    }

    #[test]
    fn the_client_address_is_the_one_the_trusted_proxy_appended() {
        let headers = forwarded("198.51.100.7, 203.0.113.9");
        assert_eq!(client_address(&headers, 1).as_deref(), Some("203.0.113.9"));
        let headers = forwarded("198.51.100.7, 203.0.113.9, 192.0.2.1");
        assert_eq!(client_address(&headers, 2).as_deref(), Some("203.0.113.9"));
    }

    #[test]
    fn without_enough_entries_there_is_no_client_address() {
        assert_eq!(client_address(&HeaderMap::new(), 1), None);
        assert_eq!(client_address(&forwarded(" , "), 1), None);
        assert_eq!(client_address(&forwarded("203.0.113.9"), 2), None);
        assert_eq!(client_address(&forwarded("203.0.113.9"), 0), None);
    }

    #[test]
    fn a_forged_entry_of_unreadable_bytes_does_not_hide_the_trusted_one() {
        let mut headers = HeaderMap::new();
        let value = HeaderValue::from_bytes(b"caf\xe9 \xff, 203.0.113.9").unwrap();
        headers.insert("x-forwarded-for", value);
        assert_eq!(client_address(&headers, 1).as_deref(), Some("203.0.113.9"));
    }

    #[test]
    fn an_entry_that_is_not_an_address_is_no_client_address() {
        assert_eq!(client_address(&forwarded("unknown"), 1), None);
        assert_eq!(client_address(&forwarded("203.0.113.9.evil"), 1), None);
        let long = "a".repeat(4000);
        assert_eq!(client_address(&forwarded(&long), 1), None);
    }

    #[test]
    fn an_address_with_a_port_is_the_address() {
        let key = client_address(&forwarded("203.0.113.9:4711"), 1);
        assert_eq!(key.as_deref(), Some("203.0.113.9"));
        let key = client_address(&forwarded("[2001:db8::1]:4711"), 1);
        assert_eq!(key.as_deref(), Some("2001:db8::/64"));
    }

    #[test]
    fn ipv6_addresses_in_one_64_are_one_client() {
        let one = client_address(&forwarded("2001:db8:1:2:aaaa::1"), 1);
        let other = client_address(&forwarded("2001:db8:1:2:bbbb:cccc:dddd:eeee"), 1);
        assert_eq!(one.as_deref(), Some("2001:db8:1:2::/64"));
        assert_eq!(one, other);
        let neighbour = client_address(&forwarded("2001:db8:1:3::1"), 1);
        assert_ne!(one, neighbour);
    }

    #[test]
    fn an_ipv4_mapped_address_is_the_ipv4_client() {
        let key = client_address(&forwarded("::ffff:203.0.113.9"), 1);
        assert_eq!(key.as_deref(), Some("203.0.113.9"));
    }

    #[test]
    fn one_client_is_limited_on_its_own() {
        let signup = Signup::new(None, 1);
        let now = Instant::now();
        for _ in 0..PER_CLIENT.max {
            assert!(signup.take_client("192.0.2.1", now).is_ok());
        }
        assert!(signup.take_client("192.0.2.1", now).is_err());
        assert!(signup.take_client("192.0.2.2", now).is_ok());
    }

    #[test]
    fn forwarded_signups_together_are_limited() {
        let signup = Signup::new(None, 1);
        let now = Instant::now();
        for _ in 0..GLOBAL.max {
            assert!(signup.take_global(now).is_ok());
        }
        assert!(signup.take_global(now).is_err());
    }

    #[test]
    fn debug_does_not_show_the_webhook() {
        let signup = Signup::new(
            Some("https://chat.example.org/hooks/fictief".to_string()),
            1,
        );
        let shown = format!("{signup:?}");
        assert!(!shown.contains("example.org"), "{shown}");
        assert!(shown.contains("<set>"));
    }

    #[test]
    fn an_invisible_name_is_no_name() {
        let form = SignupForm {
            naam: format!("{ZWSP}\u{202E}"),
            ..form()
        };
        assert_eq!(check(&form), Err(FieldError::NameMissing));
    }
}
