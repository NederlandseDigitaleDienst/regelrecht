//! The link with the servers of other cells of the case: a cell
//! that runs elsewhere is asked over the wire, and this server answers the
//! cells that run elsewhere and ask it.
//!
//! Only questions and their answers travel, never records: a reduction
//! runs in the cell that holds the records, and the cell that asks
//! consults that source rather than a copy (P9 and P12 of the
//! chronolexografie paper; "Asking another cell" on the concept page
//! `docs/src/content/docs/concepts/chronolexography/index.md`).
//! Each server keeps the chronicle of its own cell (`REGELHET_CEL`) and no
//! copy of another's. A question is one of the questions a cell of the sphere
//! answers ([`regelrecht_cel::SphereCell`]), by its kind ([`wire::Question`]):
//!
//! - `antwoord`: what the asked cell answers as it knew things on a day
//!   (RFC-048), from its own reduction;
//! - `vereist`: which facts the records of the asked cell require of the
//!   asking one (RFC-061);
//! - `vastgelegd`: on which day the asked cell recorded a fact for a record
//!   of the asking one;
//! - `klok`: what day the asked server's test clock gives, for a server
//!   that follows it ([`clock`]).
//!
//! A server that works for another cell than the case's own lists that
//! cell's open work (`kern::vormen_voor`), asked of the cells whose records
//! require it.
//!
//! Every question goes to `POST /koppeling/v1/vragen` as a compact JWS
//! (ES256) of the asking cell (`iss`) for the asked one (`aud`), with a
//! fresh id (`jti`) and a life of [`MAX_AGE`] (`iat`, `exp`). The answer is a
//! JWS of the asked cell for the asking one, naming the question it answers
//! (`in_antwoord_op`): it goes into a decision, and the asking cell must be
//! able to show which cell gave it. A question that does not verify, came
//! too late, or comes a second time ([`Replay`]) gets 401; one the asked
//! cell finds no ground for gets 403 ([`crate::service`]). Neither says
//! more than one fixed sentence; the log names the check that failed.
//!
//! The asking cell is the server's own cell: the server signs as that cell,
//! also when another cell it runs locally asks (an external party the admin
//! panel enters). The asked server checks the ground of the server's own
//! cell, not of the cell that asked within it.
//!
//! Each server signs with its own private key. The public key of a peer is
//! pinned in the configuration, or else read from the peer's
//! `GET /koppeling/v1/sleutel` over https and read again when a signature
//! stops verifying, as after a restart with a fresh key. A key is read from
//! a peer at most once every [`KEY_REFRESH`], whether that worked or not.
//!
//! **Through FSC.** A peer with a grant hash is not called directly: every
//! request to it goes to this server's own FSC outway under the header
//! `Fsc-Grant-Hash`. What is sent stays the same, signature included: FSC
//! says which organization may call, the signature says which cell asks.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{Value, json};

use crate::api::{ApiError, AppState};
use crate::service::{AnswerError, ServiceError};

pub mod clock;
pub mod jose;
pub mod remote;
pub mod settings;
pub mod wire;

use jose::{JoseError, Jwk, Jws, SigningKey, VerifyingKey};
use settings::{KeySource, LinkSettings};
use wire::{Question, Reply};

/// Where a server takes questions.
pub const QUESTIONS_PATH: &str = "/koppeling/v1/vragen";

/// Where a server gives its public key.
pub const KEY_PATH: &str = "/koppeling/v1/sleutel";

/// The header by which a request to an FSC outway names the grant it is
/// made under.
pub const GRANT_HASH_HEADER: &str = "Fsc-Grant-Hash";

/// The media type of a compact JWS in a body.
pub const JOSE: &str = "application/jose";

/// How long a question or an answer counts after it is made (`exp`), and
/// how far the moment it was made (`iat`) may lie from this server's clock.
pub const MAX_AGE: Duration = Duration::from_secs(60);

/// How long one attempt to ask a peer may take.
pub const ATTEMPT_TIMEOUT: Duration = Duration::from_secs(5);

/// How often a question is sent in all when the peer does not answer: the
/// first time and one more.
pub const ATTEMPTS: usize = 2;

/// How long after reading a peer's key, or trying to, this server reads it
/// again: a caller without the key cannot make this server ask the peer
/// more often than that.
pub const KEY_REFRESH: Duration = Duration::from_secs(10);

/// What a question that does not verify reads; the log says why.
pub const UNVERIFIED: &str = "the question is not one of a linked cell for this server";

/// What a question without a ground reads; the log says why.
pub const UNGROUNDED: &str = "this cell has no ground to answer the question";

/// Why a link does not open.
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    #[error("the private key of the link: {0}")]
    Key(JoseError),
    #[error("reading the private key of the link from {path}: {reason}")]
    KeyFile { path: String, reason: String },
    #[error("the public key of the linked cell '{cell}': {reason}")]
    PeerKey { cell: String, reason: String },
    /// A key read from a peer over plain http could come from anyone on
    /// the way.
    #[error("the linked cell '{0}' has no pinned key (`sleutel`), so its address must be https")]
    Unpinned(String),
    /// `REGELHET_KLOK_VAN` names a cell this server is not linked with.
    #[error("REGELHET_KLOK_VAN names '{0}', which is no linked cell of this server")]
    ClockOfUnlinked(String),
}

/// Why a question to a peer got no answer. Each names the cell and the
/// name a screen shows for it (`cel_naam` in the case), so a screen can say
/// whose server did not answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LinkFailure {
    /// The peer did not answer, or not in time, or not with an answer that
    /// verifies.
    #[error("the server of '{cell}' does not answer: {reason}")]
    Unreachable {
        cell: String,
        name: String,
        reason: String,
    },
    /// The peer refused the question.
    #[error("the server of '{cell}' refused the question: {reason}")]
    Refused {
        cell: String,
        name: String,
        reason: String,
    },
}

/// The server of a linked cell.
#[derive(Debug)]
struct Peer {
    /// The name a screen shows for the cell; its id until
    /// [`Link::with_names`] gives one.
    name: String,
    url: String,
    /// Where its employees work ([`settings::PeerSetting::screens`]).
    screens: Option<String>,
    /// The FSC grant under which `url`, an outway, reaches the peer.
    grant_hash: Option<String>,
    /// Its public key when the configuration pins one.
    pinned: Option<Jwk>,
}

/// The ids of the questions this server answered, each until its `exp`: a
/// question asks nothing to be written, but asked again it gives its answer
/// to whoever repeats it.
#[derive(Debug, Default)]
struct Replay(Mutex<BTreeMap<String, u64>>);

impl Replay {
    /// Whether `jti` of `from` is new; it is then kept until `exp`.
    fn first(&self, from: &str, jti: &str, exp: u64) -> Result<bool, String> {
        let mut seen = self
            .0
            .lock()
            .map_err(|_| "the question ids are poisoned".to_string())?;
        let now = now();
        seen.retain(|_, until| *until >= now);
        Ok(seen.insert(format!("{from}\u{0}{jti}"), exp).is_none())
    }
}

/// An answer over the link: what it says, verified, and the compact JWS the
/// peer signed it in.
#[derive(Debug, Clone)]
pub struct SignedReply {
    pub reply: Reply,
    pub jws: String,
}

/// The link of this server, open.
pub struct Link {
    own: String,
    key: SigningKey,
    peers: BTreeMap<String, Peer>,
    /// The public keys read from the peers themselves, by peer.
    fetched: Mutex<BTreeMap<String, Jwk>>,
    /// When this server last tried to read each peer's key.
    tried: Mutex<BTreeMap<String, Instant>>,
    replay: Replay,
    http: reqwest::Client,
}

impl std::fmt::Debug for Link {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Link")
            .field("own", &self.own)
            .field("peers", &self.peers)
            .finish_non_exhaustive()
    }
}

/// The seconds since the Unix epoch.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// A fresh id for a question or an answer: 128 random bits, hex.
fn fresh_id() -> Result<String, String> {
    use aws_lc_rs::rand::SecureRandom;
    let mut bytes = [0u8; 16];
    aws_lc_rs::rand::SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| "the random generator failed".to_string())?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// A token read and verified: who made it, and its claims.
struct Verified {
    from: String,
    jti: String,
    exp: u64,
    token: Jws,
}

impl Link {
    /// The link `settings` describes, for the server of the cell `own`;
    /// none when it names no peer. Without a private key the server makes
    /// one that lasts until it stops.
    ///
    /// # Errors
    ///
    /// When the private key or a pinned public key cannot be read.
    pub fn open(settings: &LinkSettings, own: &str) -> Result<Option<Self>, LinkError> {
        if settings.peers.is_empty() {
            return Ok(None);
        }
        let key = match &settings.key {
            Some(KeySource::Pem(pem)) => SigningKey::from_pkcs8_pem(pem),
            Some(KeySource::File(path)) => {
                let pem = std::fs::read_to_string(path).map_err(|e| LinkError::KeyFile {
                    path: path.display().to_string(),
                    reason: e.to_string(),
                })?;
                SigningKey::from_pkcs8_pem(&pem)
            }
            None => SigningKey::generate(),
        }
        .map_err(LinkError::Key)?;
        let mut peers = BTreeMap::new();
        for peer in &settings.peers {
            let pinned = peer
                .key
                .as_deref()
                .map(|text| {
                    let jwk: Jwk = serde_json::from_str(text).map_err(|e| e.to_string())?;
                    VerifyingKey::from_jwk(&jwk).map_err(|e| e.to_string())?;
                    Ok(jwk)
                })
                .transpose()
                .map_err(|reason: String| LinkError::PeerKey {
                    cell: peer.cell.clone(),
                    reason,
                })?;
            if pinned.is_none() && !peer.url.starts_with("https://") {
                return Err(LinkError::Unpinned(peer.cell.clone()));
            }
            peers.insert(
                peer.cell.clone(),
                Peer {
                    name: peer.cell.clone(),
                    url: peer.url.clone(),
                    screens: peer.screens.clone(),
                    grant_hash: peer.grant_hash.clone(),
                    pinned,
                },
            );
        }
        Ok(Some(Self {
            own: own.to_string(),
            key,
            peers,
            fetched: Mutex::new(BTreeMap::new()),
            tried: Mutex::new(BTreeMap::new()),
            replay: Replay::default(),
            http: regelrecht_auth::http_client(),
        }))
    }

    /// The link with the name a screen shows for each linked cell, as
    /// `name` gives it (`cel_naam` in the case).
    #[must_use]
    pub fn with_names(mut self, name: impl Fn(&str) -> String) -> Self {
        for (cell, peer) in &mut self.peers {
            peer.name = name(cell);
        }
        self
    }

    /// The name a screen shows for the linked cell `cell`, or the id when
    /// it is no linked cell.
    pub fn name_of(&self, cell: &str) -> String {
        self.peers
            .get(cell)
            .map_or_else(|| cell.to_string(), |p| p.name.clone())
    }

    /// Each linked cell as a screen names it: its id, its name, and where
    /// its employees work, if the configuration says.
    pub fn linked(&self) -> impl Iterator<Item = (&str, &str, Option<&str>)> {
        self.peers
            .iter()
            .map(|(cell, p)| (cell.as_str(), p.name.as_str(), p.screens.as_deref()))
    }

    /// The cell this server works for, which signs what it sends.
    pub fn own(&self) -> &str {
        &self.own
    }

    /// The cells this server is linked with: each runs on a server of its
    /// own.
    pub fn cells(&self) -> impl Iterator<Item = &str> {
        self.peers.keys().map(String::as_str)
    }

    /// The routes of the link. No session guards them: a question proves
    /// its sender by its signature, and the key is public.
    pub fn routes() -> Router<AppState> {
        Router::new()
            .route(QUESTIONS_PATH, post(answer))
            .route(KEY_PATH, get(public_key))
    }

    /// A request for `path` on the server of `peer`: straight to its
    /// address, or with a grant to this server's FSC outway.
    fn to(&self, peer: &Peer, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let request = self
            .http
            .request(method, format!("{}{path}", peer.url))
            .timeout(ATTEMPT_TIMEOUT);
        match &peer.grant_hash {
            Some(hash) => request.header(GRANT_HASH_HEADER, hash),
            None => request,
        }
    }

    /// A compact JWS of this cell for `to` holding `claims` beside the
    /// standard ones, and its id.
    fn sign(
        &self,
        to: &str,
        mut claims: serde_json::Map<String, Value>,
    ) -> Result<(String, String), String> {
        let jti = fresh_id()?;
        let iat = now();
        claims.insert("iss".into(), json!(self.own));
        claims.insert("aud".into(), json!(to));
        claims.insert("iat".into(), json!(iat));
        claims.insert("exp".into(), json!(iat + MAX_AGE.as_secs()));
        claims.insert("jti".into(), json!(jti));
        let jws = self
            .key
            .sign(&Value::Object(claims))
            .map_err(|e| e.to_string())?;
        Ok((jws, jti))
    }

    /// Ask the cell `cell` on its server `question`, and give its answer,
    /// verified. A peer that does not answer is asked once more
    /// ([`ATTEMPTS`]), each time for at most [`ATTEMPT_TIMEOUT`]; a peer
    /// that refuses is not.
    ///
    /// # Errors
    ///
    /// [`LinkFailure::Unreachable`] when no attempt gave an answer that
    /// verifies, [`LinkFailure::Refused`] when the peer refused.
    pub async fn ask(&self, cell: &str, question: &Question) -> Result<Reply, LinkFailure> {
        self.ask_signed(cell, question)
            .await
            .map(|signed| signed.reply)
    }

    /// [`Link::ask`], with the answer also as the peer signed it: a decision
    /// that uses the answer keeps that token among its sources.
    ///
    /// # Errors
    ///
    /// As [`Link::ask`].
    pub async fn ask_signed(
        &self,
        cell: &str,
        question: &Question,
    ) -> Result<SignedReply, LinkFailure> {
        let name = self.name_of(cell);
        let unreachable = |reason: String| LinkFailure::Unreachable {
            cell: cell.to_string(),
            name: name.clone(),
            reason,
        };
        let peer = self.peers.get(cell).ok_or_else(|| LinkFailure::Refused {
            cell: cell.to_string(),
            name: name.clone(),
            reason: "it is no linked cell of this server".into(),
        })?;
        let body = serde_json::to_value(question).map_err(|e| unreachable(e.to_string()))?;
        let mut last = String::new();
        for _ in 0..ATTEMPTS {
            let mut claims = serde_json::Map::new();
            claims.insert("vraag".into(), body.clone());
            // A fresh id each attempt: the peer refuses one it saw.
            let (jws, jti) = self.sign(cell, claims).map_err(unreachable)?;
            let sent = self
                .to(peer, reqwest::Method::POST, QUESTIONS_PATH)
                .header(reqwest::header::CONTENT_TYPE, JOSE)
                .body(jws)
                .send()
                .await;
            let response = match sent {
                Ok(response) => response,
                Err(e) => {
                    last = e.to_string();
                    continue;
                }
            };
            let status = response.status();
            let text = match capped(response).await {
                Ok(text) => text,
                Err(e) => {
                    last = e;
                    continue;
                }
            };
            if status.is_server_error() {
                last = format!("{status}");
                continue;
            }
            if !status.is_success() {
                return Err(LinkFailure::Refused {
                    cell: cell.to_string(),
                    name: name.clone(),
                    reason: format!("{status}: {text}"),
                });
            }
            let jws = text.trim();
            return self
                .read_reply(cell, &jti, question, jws)
                .await
                .map(|reply| SignedReply {
                    reply,
                    jws: jws.to_string(),
                })
                .map_err(unreachable);
        }
        Err(unreachable(last))
    }

    /// The answer in `jws`, when the cell `cell` signed it for this one as
    /// the answer to the question `jti`, of the same kind as `question`.
    async fn read_reply(
        &self,
        cell: &str,
        jti: &str,
        question: &Question,
        jws: &str,
    ) -> Result<Reply, String> {
        let verified = self.verify(jws).await?;
        if verified.from != cell {
            return Err(format!(
                "the answer is of '{}', not of '{cell}'",
                verified.from
            ));
        }
        if verified.token.claims.contains_key("vraag")
            || verified.token.text("in_antwoord_op") != Some(jti)
        {
            return Err("the answer is to another question (`in_antwoord_op`)".into());
        }
        let reply: Reply = serde_json::from_value(
            verified
                .token
                .claims
                .get("antwoord")
                .cloned()
                .ok_or("the answer holds no `antwoord`")?,
        )
        .map_err(|e| format!("the answer does not read: {e}"))?;
        let same = matches!(
            (question, &reply),
            (Question::Antwoord { .. }, Reply::Antwoord(_))
                | (Question::Vereist {}, Reply::Vereist { .. })
                | (Question::Vastgelegd { .. }, Reply::Vastgelegd { .. })
                | (Question::Klok {}, Reply::Klok { .. })
        );
        if !same {
            return Err(format!("the answer is not one to `{}`", question.kind()));
        }
        Ok(reply)
    }

    /// The public key of the linked cell `cell`: the pinned one, or else
    /// the one read from its server, read anew when `refresh` says so.
    async fn key_of(&self, cell: &str, refresh: bool) -> Result<VerifyingKey, String> {
        let peer = self
            .peers
            .get(cell)
            .ok_or_else(|| format!("'{cell}' is no linked cell"))?;
        if let Some(jwk) = &peer.pinned {
            return VerifyingKey::from_jwk(jwk).map_err(|e| e.to_string());
        }
        let kept = self
            .fetched
            .lock()
            .map_err(|_| "the kept keys are poisoned".to_string())?
            .get(cell)
            .cloned();
        if let (Some(jwk), false) = (&kept, refresh) {
            return VerifyingKey::from_jwk(jwk).map_err(|e| e.to_string());
        }
        // One read per peer per KEY_REFRESH, counted from the attempt: a
        // peer that is down, or a stream of tokens that claim to be of it,
        // does not make this server ask it again and again.
        {
            let mut tried = self
                .tried
                .lock()
                .map_err(|_| "the key attempts are poisoned".to_string())?;
            if tried.get(cell).is_some_and(|at| at.elapsed() < KEY_REFRESH) {
                return match kept {
                    Some(jwk) => VerifyingKey::from_jwk(&jwk).map_err(|e| e.to_string()),
                    None => Err(format!("the key of '{cell}' was tried just now")),
                };
            }
            tried.insert(cell.to_string(), Instant::now());
        }
        let response = self
            .to(peer, reqwest::Method::GET, KEY_PATH)
            .send()
            .await
            .map_err(|e| e.to_string())?
            .error_for_status()
            .map_err(|e| e.to_string())?;
        let answer: Value = serde_json::from_str(&capped(response).await?)
            .map_err(|e| format!("the key of '{cell}': {e}"))?;
        if answer["cel"] != cell {
            return Err(format!(
                "the server at {} says it is {}, not '{cell}'",
                peer.url, answer["cel"]
            ));
        }
        let jwk: Jwk = serde_json::from_value(answer["sleutel"].clone())
            .map_err(|e| format!("the key of '{cell}': {e}"))?;
        let key = VerifyingKey::from_jwk(&jwk).map_err(|e| e.to_string())?;
        self.fetched
            .lock()
            .map_err(|_| "the kept keys are poisoned".to_string())?
            .insert(cell.to_string(), jwk);
        Ok(key)
    }

    /// The claims of `jws` when a linked cell signed it for this cell, now:
    /// within [`MAX_AGE`] of this server's clock, and not expired.
    async fn verify(&self, jws: &str) -> Result<Verified, String> {
        let claimed = Jws::unverified(jws).map_err(|e| e.to_string())?;
        let from = claimed.text("iss").ok_or("no sender (`iss`)")?.to_string();
        let pinned = self
            .peers
            .get(&from)
            .ok_or_else(|| format!("'{from}' is no linked cell"))?
            .pinned
            .is_some();
        let token = match self.key_of(&from, false).await?.verify(jws) {
            Ok(token) => token,
            // The sender may have a new key since this one was read.
            Err(_) if !pinned => self
                .key_of(&from, true)
                .await?
                .verify(jws)
                .map_err(|e| e.to_string())?,
            Err(e) => return Err(e.to_string()),
        };
        if token.text("aud") != Some(self.own.as_str()) {
            return Err("the token is for another cell (`aud`)".into());
        }
        let number = |name: &str| token.claims.get(name).and_then(Value::as_u64);
        let iat = number("iat").ok_or("no moment it was made (`iat`)")?;
        let exp = number("exp").ok_or("no moment it expires (`exp`)")?;
        let now = now();
        let max = MAX_AGE.as_secs();
        if now.abs_diff(iat) > max {
            return Err("the token was not made just now (`iat`)".into());
        }
        if exp < now || exp > iat + max {
            return Err("the token has expired, or lives too long (`exp`)".into());
        }
        let jti = token.text("jti").ok_or("no id (`jti`)")?.to_string();
        Ok(Verified {
            from,
            jti,
            exp,
            token,
        })
    }

    /// The question in `jws`, and the cell that asks it, when a linked cell
    /// signed it for this cell now and did not ask it before.
    async fn verify_question(&self, jws: &str) -> Result<(String, String, Value), String> {
        let verified = self.verify(jws).await?;
        if !self
            .replay
            .first(&verified.from, &verified.jti, verified.exp)?
        {
            return Err(format!(
                "the question '{}' came before (`jti`)",
                verified.jti
            ));
        }
        if verified.token.claims.contains_key("in_antwoord_op") {
            return Err("the token is an answer, not a question".into());
        }
        let question = verified
            .token
            .claims
            .get("vraag")
            .cloned()
            .ok_or("the token holds no `vraag`")?;
        Ok((verified.from, verified.jti, question))
    }
}

/// The body of `response` as text, refused when it is longer than a token
/// may be ([`jose::MAX_TOKEN_LEN`]).
async fn capped(mut response: reqwest::Response) -> Result<String, String> {
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
        if body.len() + chunk.len() > jose::MAX_TOKEN_LEN {
            return Err("the answer is longer than a token may be".into());
        }
        body.extend_from_slice(&chunk);
    }
    String::from_utf8(body).map_err(|e| e.to_string())
}

/// A refusal of a question: one fixed sentence, whatever the reason, which
/// goes to the log.
fn refused(status: StatusCode, text: &'static str, reason: &str) -> ApiError {
    tracing::warn!(%reason, %status, "a question over the link was refused");
    ApiError::new(status, text)
}

/// A question of a linked cell, answered by this server's own cell, signed.
async fn answer(State(state): State<AppState>, body: String) -> Result<Response, ApiError> {
    let Some(link) = state.link() else {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "there is no such route",
        ));
    };
    let (from, jti, question) = link
        .verify_question(body.trim())
        .await
        .map_err(|reason| refused(StatusCode::UNAUTHORIZED, UNVERIFIED, &reason))?;
    let question: Question = serde_json::from_value(question).map_err(|e| {
        ApiError::new(
            StatusCode::BAD_REQUEST,
            format!("the question does not read: {e}"),
        )
    })?;
    let kind = question.kind();
    let reply = match state.service().answer_peer(&from, question).await {
        Ok(reply) => reply,
        Err(AnswerError::Ungrounded(reason)) => {
            return Err(refused(StatusCode::FORBIDDEN, UNGROUNDED, &reason));
        }
        Err(AnswerError::Service(e)) => return Err(e.into()),
    };
    let mut claims = serde_json::Map::new();
    claims.insert("in_antwoord_op".into(), json!(jti));
    claims.insert(
        "antwoord".into(),
        serde_json::to_value(&reply)
            .map_err(|e| ServiceError::Internal(format!("the answer does not serialize: {e}")))?,
    );
    let (jws, _) = link.sign(&from, claims).map_err(ServiceError::Internal)?;
    tracing::info!(%from, kind, "answered a question over the link");
    Ok(([(header::CONTENT_TYPE, JOSE)], jws).into_response())
}

/// The public key the tokens of this server verify under.
async fn public_key(State(state): State<AppState>) -> Result<Json<Value>, ApiError> {
    let Some(link) = state.link() else {
        return Err(ApiError::new(
            StatusCode::NOT_FOUND,
            "there is no such route",
        ));
    };
    Ok(Json(json!({
        "cel": link.own,
        "sleutel": link.key.public_jwk(),
    })))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use settings::PeerSetting;

    const OWN: &str = "keuringsdienst";
    const PEER: &str = "gemeente";

    /// A link of the cell `OWN` that knows `PEER` by the pinned public key
    /// of `peer`.
    fn link(peer: &SigningKey) -> Link {
        let settings = LinkSettings {
            peers: vec![PeerSetting {
                cell: PEER.into(),
                url: "http://gemeente.example.invalid".into(),
                grant_hash: None,
                screens: None,
                key: Some(serde_json::to_string(peer.public_jwk()).unwrap()),
            }],
            key: None,
        };
        Link::open(&settings, OWN).unwrap().unwrap()
    }

    fn claims() -> Value {
        let iat = now();
        json!({
            "iss": PEER, "aud": OWN, "jti": "1", "iat": iat, "exp": iat + 60,
            "vraag": { "soort": "vereist" },
        })
    }

    /// Why the link refuses the claims after `change`, signed by `key`;
    /// empty when it takes them. Each call has a `jti` of its own, so no
    /// refusal is a replay unless the test makes it one.
    async fn refused(link: &Link, key: &SigningKey, change: impl FnOnce(&mut Value)) -> String {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(100);
        let mut c = claims();
        c["jti"] = json!(
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
                .to_string()
        );
        change(&mut c);
        link.verify_question(&key.sign(&c).unwrap())
            .await
            .err()
            .unwrap_or_default()
    }

    #[tokio::test]
    async fn a_question_is_refused_for_each_claim_that_is_off() {
        let peer = SigningKey::generate().unwrap();
        let link = link(&peer);
        let why = |reason: String, part: &str| assert!(reason.contains(part), "{reason}");
        why(
            refused(&link, &peer, |c| c["aud"] = json!("rechtbank")).await,
            "`aud`",
        );
        why(
            refused(&link, &peer, |c| c["iss"] = json!("rechtbank")).await,
            "no linked cell",
        );
        why(
            refused(&link, &peer, |c| c["iat"] = json!(now() - 3600)).await,
            "`iat`",
        );
        let late = |c: &mut Value| {
            c["iat"] = json!(now() - 50);
            c["exp"] = json!(now() - 1);
        };
        why(refused(&link, &peer, late).await, "`exp`");
        why(
            refused(&link, &peer, |c| c["exp"] = json!(now() + 3600)).await,
            "`exp`",
        );
        let without = |c: &mut Value| {
            c.as_object_mut().unwrap().remove("jti");
        };
        why(refused(&link, &peer, without).await, "`jti`");
        // Under another key than the pinned one, which is never read again
        // from the peer.
        why(
            refused(&link, &SigningKey::generate().unwrap(), |_| {}).await,
            "signature",
        );
        assert_eq!(refused(&link, &peer, |_| {}).await, "");
    }

    #[tokio::test]
    async fn an_answer_is_taken_only_from_the_peer_for_the_question_asked() {
        let peer = SigningKey::generate().unwrap();
        let link = link(&peer);
        let question = Question::Vereist {};
        let reply = |change: &dyn Fn(&mut Value)| {
            let iat = now();
            let mut c = json!({
                "iss": PEER, "aud": OWN, "jti": "a", "iat": iat, "exp": iat + 60,
                "in_antwoord_op": "q", "antwoord": { "soort": "vereist", "feiten": [] },
            });
            change(&mut c);
            peer.sign(&c).unwrap()
        };
        let read = |jws: String| {
            let link = &link;
            let question = &question;
            async move { link.read_reply(PEER, "q", question, &jws).await }
        };
        assert!(read(reply(&|_| {})).await.is_ok());
        let e = read(reply(&|c| c["in_antwoord_op"] = json!("other")))
            .await
            .unwrap_err();
        assert!(e.contains("another question"), "{e}");
        let e = read(reply(&|c| c["vraag"] = json!({ "soort": "vereist" })))
            .await
            .unwrap_err();
        assert!(e.contains("another question"), "{e}");
        let e = read(reply(&|c| {
            c["antwoord"] = json!({ "soort": "vastgelegd", "feiten": [] })
        }))
        .await
        .unwrap_err();
        assert!(e.contains("not one to"), "{e}");
        let e = link
            .read_reply("rechtbank", "q", &question, &reply(&|_| {}))
            .await
            .unwrap_err();
        assert!(e.contains("not of 'rechtbank'"), "{e}");
    }

    #[test]
    fn a_peer_with_a_grant_is_reached_through_the_outway() {
        let settings = LinkSettings {
            peers: vec![PeerSetting {
                cell: PEER.into(),
                url: "https://outway.example.invalid".into(),
                grant_hash: Some("grant-1".into()),
                screens: None,
                key: None,
            }],
            key: None,
        };
        let link = Link::open(&settings, OWN).unwrap().unwrap();
        let peer = &link.peers[PEER];
        let request = link
            .to(peer, reqwest::Method::POST, QUESTIONS_PATH)
            .build()
            .unwrap();
        assert_eq!(
            request.url().as_str(),
            "https://outway.example.invalid/koppeling/v1/vragen"
        );
        assert_eq!(request.headers()[GRANT_HASH_HEADER], "grant-1");
    }

    #[test]
    fn a_peer_without_a_pinned_key_needs_https() {
        let peer = |url: &str| LinkSettings {
            peers: vec![PeerSetting {
                cell: PEER.into(),
                url: url.into(),
                grant_hash: None,
                screens: None,
                key: None,
            }],
            key: None,
        };
        assert!(matches!(
            Link::open(&peer("http://gemeente.example.invalid"), OWN),
            Err(LinkError::Unpinned(_))
        ));
        assert!(Link::open(&peer("https://gemeente.example.invalid"), OWN).is_ok());
    }

    #[tokio::test]
    async fn an_answer_is_no_question() {
        let peer = SigningKey::generate().unwrap();
        let link = link(&peer);
        let reason = refused(&link, &peer, |c| c["in_antwoord_op"] = json!("0")).await;
        assert!(reason.contains("an answer"), "{reason}");
    }

    #[tokio::test]
    async fn a_question_asked_twice_is_answered_once() {
        let peer = SigningKey::generate().unwrap();
        let link = link(&peer);
        let jws = peer.sign(&claims()).unwrap();
        assert!(link.verify_question(&jws).await.is_ok());
        assert!(link.verify_question(&jws).await.is_err());
    }
}
