//! Compact JWS with ES256 (RFC 7515, RFC 7518 §3.4), on the primitives of
//! `aws-lc-rs`, the cryptographic library the server already links for TLS.
//! This module writes no primitive of its own: it puts an ECDSA signature
//! over P-256 in the compact serialisation of a JWS.
//!
//! What it accepts is narrow on purpose: ES256 only, a P-256 key only, and
//! a header with a `crit` or another `alg` is refused before any key
//! touches the token, so no request can ask for a weaker algorithm.

use std::fmt;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::{
    ECDSA_P256_SHA256_FIXED, ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair,
    ParsedPublicKey,
};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The only signature algorithm accepted and made.
pub const JWS_ALG: &str = "ES256";

/// The length of a P-256 coordinate in a JWK.
const COORDINATE_LEN: usize = 32;

/// The length of a fixed ES256 signature: `r || s`.
const SIGNATURE_LEN: usize = 64;

/// The longest token this module reads; a longer one is refused before it
/// is decoded.
pub const MAX_TOKEN_LEN: usize = 256 * 1024;

/// Why a token or key is refused. The variants say which check failed, for
/// the log and the tests; an answer to a caller says less.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JoseError {
    #[error("malformed: {0}")]
    Malformed(&'static str),
    #[error("the algorithm `{0}` is not accepted")]
    Algorithm(String),
    #[error("the key is not a valid P-256 key")]
    Key,
    #[error("the signature does not verify")]
    Signature,
    #[error("the cryptographic library failed")]
    Crypto,
}

fn b64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

fn unb64url(text: &str, what: &'static str) -> Result<Vec<u8>, JoseError> {
    URL_SAFE_NO_PAD
        .decode(text)
        .map_err(|_| JoseError::Malformed(what))
}

/// A public P-256 key as a JWK (RFC 7517).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Jwk {
    pub kty: String,
    pub crv: String,
    pub x: String,
    pub y: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alg: Option<String>,
    #[serde(default, rename = "use", skip_serializing_if = "Option::is_none")]
    pub use_: Option<String>,
}

impl Jwk {
    /// The uncompressed SEC1 point of the key, after checking that it is a
    /// P-256 signing key of the right size.
    fn point(&self) -> Result<Vec<u8>, JoseError> {
        if self.kty != "EC" || self.crv != "P-256" {
            return Err(JoseError::Key);
        }
        if self.use_.as_deref().is_some_and(|u| u != "sig")
            || self.alg.as_deref().is_some_and(|a| a != JWS_ALG)
        {
            return Err(JoseError::Key);
        }
        let x = unb64url(&self.x, "a JWK coordinate")?;
        let y = unb64url(&self.y, "a JWK coordinate")?;
        if x.len() != COORDINATE_LEN || y.len() != COORDINATE_LEN {
            return Err(JoseError::Key);
        }
        let mut point = Vec::with_capacity(1 + 2 * COORDINATE_LEN);
        point.push(0x04);
        point.extend_from_slice(&x);
        point.extend_from_slice(&y);
        Ok(point)
    }

    /// The JWK of an uncompressed SEC1 P-256 point.
    fn from_point(point: &[u8]) -> Result<Self, JoseError> {
        let Some((&0x04, xy)) = point.split_first() else {
            return Err(JoseError::Key);
        };
        if xy.len() != 2 * COORDINATE_LEN {
            return Err(JoseError::Key);
        }
        let (x, y) = xy.split_at(COORDINATE_LEN);
        Ok(Self {
            kty: "EC".into(),
            crv: "P-256".into(),
            x: b64url(x),
            y: b64url(y),
            kid: None,
            alg: None,
            use_: None,
        })
    }
}

/// A public ES256 key that has been checked to be a point on P-256.
pub struct VerifyingKey {
    key: ParsedPublicKey,
}

impl fmt::Debug for VerifyingKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VerifyingKey")
    }
}

impl VerifyingKey {
    /// The key in `jwk`, checked: a P-256 key whose point lies on the curve.
    ///
    /// # Errors
    ///
    /// [`JoseError::Key`] for any other key.
    pub fn from_jwk(jwk: &Jwk) -> Result<Self, JoseError> {
        let key = ParsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, jwk.point()?)
            .map_err(|_| JoseError::Key)?;
        Ok(Self { key })
    }

    /// The claims of `jws` when this key signed it.
    ///
    /// # Errors
    ///
    /// When the token is malformed, uses another algorithm than
    /// [`JWS_ALG`] or a `crit` header, or the signature does not verify.
    pub fn verify(&self, jws: &str) -> Result<Jws, JoseError> {
        let parts = Jws::parse(jws)?;
        let signature = unb64url(parts.signature, "the JWS signature")?;
        if signature.len() != SIGNATURE_LEN {
            return Err(JoseError::Signature);
        }
        self.key
            .verify_sig(parts.signing_input.as_bytes(), &signature)
            .map_err(|_| JoseError::Signature)?;
        Ok(parts.decoded)
    }
}

/// A JWS read apart, header and claims, verified or not:
/// [`Jws::unverified`] gives one whose signature nobody checked, to find the
/// key that should have made it.
#[derive(Debug, Clone)]
pub struct Jws {
    pub header: Map<String, Value>,
    pub claims: Map<String, Value>,
}

struct JwsParts<'a> {
    signing_input: &'a str,
    signature: &'a str,
    decoded: Jws,
}

/// The JSON object a base64url segment holds.
fn object(segment: &str, what: &'static str) -> Result<Map<String, Value>, JoseError> {
    let bytes = unb64url(segment, what)?;
    match serde_json::from_slice(&bytes) {
        Ok(Value::Object(map)) => Ok(map),
        _ => Err(JoseError::Malformed(what)),
    }
}

impl Jws {
    fn parse(jws: &str) -> Result<JwsParts<'_>, JoseError> {
        if jws.len() > MAX_TOKEN_LEN {
            return Err(JoseError::Malformed("a token that is too long"));
        }
        let mut segments = jws.split('.');
        let (Some(header), Some(claims), Some(signature), None) = (
            segments.next(),
            segments.next(),
            segments.next(),
            segments.next(),
        ) else {
            return Err(JoseError::Malformed("a JWS has three segments"));
        };
        let decoded = Jws {
            header: object(header, "the JWS header")?,
            claims: object(claims, "the JWS claims")?,
        };
        if decoded.header.contains_key("crit") {
            return Err(JoseError::Malformed("a `crit` header"));
        }
        match decoded.header.get("alg") {
            Some(Value::String(a)) if a == JWS_ALG => {}
            Some(Value::String(a)) => return Err(JoseError::Algorithm(a.clone())),
            _ => return Err(JoseError::Malformed("a header without `alg`")),
        }
        // `header.claims`, a prefix of `jws` ending before the second dot.
        let signing_input = &jws[..header.len() + 1 + claims.len()];
        Ok(JwsParts {
            signing_input,
            signature,
            decoded,
        })
    }

    /// The header and claims of `jws`, without checking its signature, for
    /// finding the key that should have made it. Nothing read here may be
    /// trusted until [`VerifyingKey::verify`] passed.
    ///
    /// # Errors
    ///
    /// When the token is malformed or uses another algorithm than
    /// [`JWS_ALG`].
    pub fn unverified(jws: &str) -> Result<Self, JoseError> {
        Ok(Self::parse(jws)?.decoded)
    }

    /// The text claim `name`.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.claims.get(name).and_then(Value::as_str)
    }
}

/// An ES256 private key, with its public JWK.
pub struct SigningKey {
    pair: EcdsaKeyPair,
    jwk: Jwk,
}

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningKey").finish_non_exhaustive()
    }
}

impl SigningKey {
    fn from_pair(pair: EcdsaKeyPair) -> Result<Self, JoseError> {
        let jwk = Jwk::from_point(pair.public_key().as_ref())?;
        Ok(Self { pair, jwk })
    }

    /// A fresh key from the CSPRNG.
    ///
    /// # Errors
    ///
    /// [`JoseError::Crypto`] when the library fails.
    pub fn generate() -> Result<Self, JoseError> {
        let pair = EcdsaKeyPair::generate(&ECDSA_P256_SHA256_FIXED_SIGNING)
            .map_err(|_| JoseError::Crypto)?;
        Self::from_pair(pair)
    }

    /// The key in a PEM `PRIVATE KEY` block (PKCS#8), as `openssl genpkey`
    /// writes it.
    ///
    /// # Errors
    ///
    /// [`JoseError::Malformed`] when there is no such block,
    /// [`JoseError::Key`] when it holds no P-256 key.
    pub fn from_pkcs8_pem(pem: &str) -> Result<Self, JoseError> {
        const BEGIN: &str = "-----BEGIN PRIVATE KEY-----";
        const END: &str = "-----END PRIVATE KEY-----";
        let start = pem
            .find(BEGIN)
            .ok_or(JoseError::Malformed("no PEM `PRIVATE KEY` block"))?
            + BEGIN.len();
        let end = pem[start..]
            .find(END)
            .ok_or(JoseError::Malformed("an unterminated PEM block"))?
            + start;
        let body: String = pem[start..end]
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect();
        let der = STANDARD
            .decode(body)
            .map_err(|_| JoseError::Malformed("the PEM body"))?;
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &der)
            .map_err(|_| JoseError::Key)?;
        Self::from_pair(pair)
    }

    /// The key as PKCS#8 PEM, as the configuration takes it.
    ///
    /// # Errors
    ///
    /// [`JoseError::Crypto`] when the library fails.
    pub fn to_pkcs8_pem(&self) -> Result<String, JoseError> {
        let der = self.pair.to_pkcs8v1().map_err(|_| JoseError::Crypto)?;
        let body = STANDARD.encode(der.as_ref());
        let mut pem = String::from("-----BEGIN PRIVATE KEY-----\n");
        for line in body.as_bytes().chunks(64) {
            pem.push_str(&String::from_utf8_lossy(line));
            pem.push('\n');
        }
        pem.push_str("-----END PRIVATE KEY-----\n");
        Ok(pem)
    }

    /// The public key, as a JWK.
    pub fn public_jwk(&self) -> &Jwk {
        &self.jwk
    }

    /// A compact JWS of `claims`, with `typ: jwt` and `alg: ES256`.
    ///
    /// # Errors
    ///
    /// [`JoseError::Crypto`] when signing fails.
    pub fn sign(&self, claims: &Value) -> Result<String, JoseError> {
        let header = serde_json::json!({ "typ": "jwt", "alg": JWS_ALG });
        let input = format!(
            "{}.{}",
            b64url(header.to_string().as_bytes()),
            b64url(claims.to_string().as_bytes())
        );
        let signature = self
            .pair
            .sign(&SystemRandom::new(), input.as_bytes())
            .map_err(|_| JoseError::Crypto)?;
        if signature.as_ref().len() != SIGNATURE_LEN {
            return Err(JoseError::Crypto);
        }
        Ok(format!("{input}.{}", b64url(signature.as_ref())))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_token_verifies_under_its_own_key_only() {
        let key = SigningKey::generate().unwrap();
        let other = SigningKey::generate().unwrap();
        let jws = key.sign(&json!({ "a": 1 })).unwrap();
        let verified = VerifyingKey::from_jwk(key.public_jwk())
            .unwrap()
            .verify(&jws)
            .unwrap();
        assert_eq!(verified.claims["a"], json!(1));
        let refused = VerifyingKey::from_jwk(other.public_jwk())
            .unwrap()
            .verify(&jws);
        assert_eq!(refused.unwrap_err(), JoseError::Signature);
    }

    #[test]
    fn a_key_survives_its_pem() {
        let key = SigningKey::generate().unwrap();
        let again = SigningKey::from_pkcs8_pem(&key.to_pkcs8_pem().unwrap()).unwrap();
        assert_eq!(again.public_jwk(), key.public_jwk());
    }

    #[test]
    fn another_algorithm_or_a_crit_header_is_refused_before_the_key() {
        let claims = b64url(b"{}");
        for header in [r#"{"alg":"none"}"#, r#"{"alg":"ES256","crit":["x"]}"#] {
            let jws = format!("{}.{claims}.", b64url(header.as_bytes()));
            assert!(Jws::unverified(&jws).is_err(), "{header}");
        }
    }
}
