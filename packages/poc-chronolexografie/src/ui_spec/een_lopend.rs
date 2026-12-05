//! One application at a time (`single_open` on an element): while an
//! application of the same applicant under the case's own article waits for
//! a decision, a server refuses another one, and the portal shows a message
//! with a link to the one that waits instead of an empty form
//! ([`EenLopend`]):
//!
//! ```yaml
//! - id: AANVRAAG
//!   single_open:
//!     per: [tijdvak]
//!     after_decision: refuse
//!     message: 'U hebt al een aanvraag voor {tijdvak} gedaan.'
//! ```
//!
//! `per` names the fields of the application that tell one period from
//! another, such as a year: only an application that holds the same values
//! in them stands in the way. Without it, or with `single_open: true`, any
//! application of the applicant does. `after_decision: refuse` keeps
//! refusing once the earlier application is decided on; without it, or with
//! `allow`, a decided application stands in nobody's way. `message` is what
//! the portal then says, with `{field}` for a value of the application that
//! stands in the way.
//!
//! Refused: an unknown key, a `per` that names no field or a field twice, an
//! `after_decision` other than `allow` or `refuse`, an empty `message`, and
//! two elements that say it differently. Whether the application holds the
//! fields of `per` the law says; loading the source checks it
//! ([`crate::aanvraagregels::perioden_zonder_veld`]).

use serde::Deserialize;
use serde_yaml_ng::Value;

use super::Element;

/// One application at a time per applicant (`single_open` on an element).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct EenLopend {
    /// The fields whose values tell one period from another (`per`); empty
    /// when every application of the applicant counts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub per: Vec<String>,
    /// Whether an application that is decided on still stands in the way
    /// (`after_decision`).
    pub na_besluit: NaBesluit,
    /// What the portal says in the place of the form (`message`), with
    /// `{field}` for a value of the application that stands in the way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub melding: Option<String>,
}

/// What an application that is decided on means for a new one
/// (`after_decision`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NaBesluit {
    /// The applicant may apply again.
    #[default]
    Allow,
    /// A new application is refused as before the decision.
    Refuse,
}

/// `single_open` as the UI spec writes it, in its map form.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SingleOpen {
    per: Option<Vec<String>>,
    #[serde(default)]
    after_decision: NaBesluit,
    message: Option<String>,
}

/// What the element `e`, named `naam`, says of one application at a time.
pub(super) fn lees(e: &Element, naam: &str) -> Result<Option<EenLopend>, String> {
    let v = match &e.single_open {
        None | Some(Value::Bool(false)) => return Ok(None),
        Some(Value::Bool(true)) => return Ok(Some(EenLopend::default())),
        Some(v) => v,
    };
    let regel: SingleOpen = serde_yaml_ng::from_value(v.clone()).map_err(|fout| {
        format!(
            "the UI spec: `single_open` of {naam} is `true`, `false` or a map with `per`, \
             `after_decision` (`allow` or `refuse`) and `message`: {fout}"
        )
    })?;
    let mut per: Vec<String> = Vec::new();
    if let Some(velden) = &regel.per {
        if velden.is_empty() {
            return Err(format!(
                "the UI spec: `per` of `single_open` of {naam} names no field; leave it out \
                 when every application of the applicant counts"
            ));
        }
        for veld in velden {
            let veld = veld.trim();
            if veld.is_empty() || per.iter().any(|v| v == veld) {
                return Err(format!(
                    "the UI spec: `per` of `single_open` of {naam} names a field twice, or none"
                ));
            }
            per.push(veld.to_string());
        }
    }
    if regel
        .message
        .as_deref()
        .is_some_and(|m| m.trim().is_empty())
    {
        return Err(format!(
            "the UI spec: `message` of `single_open` of {naam} is empty; leave it out for the \
             screen's own words"
        ));
    }
    Ok(Some(EenLopend {
        per,
        na_besluit: regel.after_decision,
        melding: regel.message,
    }))
}
