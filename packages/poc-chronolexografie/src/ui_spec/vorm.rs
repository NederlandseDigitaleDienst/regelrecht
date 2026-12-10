//! The shape of what a field holds (`format` on a field the applicant
//! types): a form shows an error under the field and does not submit while
//! the value has another shape, and a server refuses a submission that holds
//! one ([`Veldvorm::genormaliseerd`]):
//!
//! ```yaml
//! - {name: rekeningnummer, format: iban}
//! - {name: contactadres, format: email}
//! ```
//!
//! A shape is a name in [`VORMEN`] with a function that reads a value; a new
//! one, such as a postcode, is a variant, a row there and its function. An
//! empty field has no shape to check: whether it may stay empty is
//! `required`'s to say.
//!
//! Refused: a `format` this does not know, on a field without a name, two
//! elements that give one field different shapes, and a `format` on a field
//! the applicant does not type as one text: one the system fills, one the
//! form hides, a checkbox, or one the screen asks in parts. Whether the law
//! asks the field as text, loading the source checks
//! ([`crate::aanvraagregels::vormen_zonder_tekstveld`]).
//!
//! `format: euro` is the one shape of a number: an amount the law counts in
//! eurocent stands in euros on every screen, as a value shown and as a field
//! typed, and the law gets eurocent:
//!
//! ```yaml
//! - {name: toetsingsinkomen, format: euro}
//! ```
//!
//! The screen converts; a submission holds the whole number of eurocent,
//! and a server refuses one that holds anything else ([`Veldvorm::Euro`]).
//! It may stand on a field the system fills or the form hides, as such a
//! field is still shown. The engine keeps counting in eurocent, and the
//! factor of 100 follows from the unit the law gives the field
//! (`type_spec.unit: eurocent`), not from the UI spec: loading a source
//! refuses `format: euro` on a field with another unit or none
//! ([`crate::kern::euro_zonder_eurocent`]). Typed, an amount has at most two
//! decimals, a whole cent.

use std::collections::BTreeMap;

use super::{Element, element_name};

/// The shape a field's value has (`format`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Veldvorm {
    /// An e-mail address, `name@domain.tld`.
    Email,
    /// An International Bank Account Number (ISO 13616).
    Iban,
    /// An amount the law counts in eurocent, shown and typed in euros.
    Euro,
}

/// Every shape by the name the UI spec gives it.
const VORMEN: &[(&str, Veldvorm)] = &[
    ("email", Veldvorm::Email),
    ("iban", Veldvorm::Iban),
    ("euro", Veldvorm::Euro),
];

impl Veldvorm {
    /// The shape the UI spec names `naam`.
    pub fn lees(naam: &str) -> Option<Self> {
        VORMEN.iter().find(|(n, _)| *n == naam).map(|(_, v)| *v)
    }

    /// The name the UI spec gives the shape.
    pub fn naam(self) -> &'static str {
        VORMEN
            .iter()
            .find(|(_, v)| *v == self)
            .map_or("", |(n, _)| n)
    }

    /// Whether the applicant types a value of this shape as one text: every
    /// shape but an amount in euros, which the law holds as a number.
    pub fn is_tekst(self) -> bool {
        self != Self::Euro
    }

    /// `waarde` as a record holds it: an IBAN without spaces and in capitals,
    /// an e-mail address without the space around it. A submission holds an
    /// amount in euros as a number of eurocent, never as a text.
    ///
    /// # Errors
    ///
    /// What is wrong with `waarde`, when it has another shape.
    pub fn genormaliseerd(self, waarde: &str) -> Result<String, String> {
        match self {
            Self::Email => email(waarde),
            Self::Iban => iban(waarde),
            Self::Euro => Err("a text, not a whole number of eurocent".to_string()),
        }
    }

    /// Whether `waarde` is what a submission holds for an amount in euros: a
    /// whole number of eurocent.
    ///
    /// # Errors
    ///
    /// What is wrong with `waarde`, when it is no whole number.
    pub fn eurocent(waarde: &serde_json::Value) -> Result<(), String> {
        let heel = waarde.as_i64().is_some()
            || waarde.as_u64().is_some()
            || waarde.as_f64().is_some_and(|f| f.fract() == 0.0);
        if heel {
            Ok(())
        } else {
            Err("no whole number of eurocent".to_string())
        }
    }
}

/// The characters of the part of an e-mail address before the `@`, besides
/// letters and digits.
const EMAIL_LOKAAL: &str = ".!#$%&'*+/=?^_`{|}~-";

/// A strict, simple e-mail address: one `@`, before it letters, digits and
/// the usual signs without a dot at either end or two in a row, after it a
/// domain of at least two labels of letters, digits and hyphens, the last
/// one letters only.
fn email(waarde: &str) -> Result<String, String> {
    let adres = waarde.trim();
    let fout = |waarom: &str| Err(format!("no e-mail address ({waarom})"));
    let Some((lokaal, domein)) = adres.split_once('@') else {
        return fout("it has no @");
    };
    if adres.len() > 254 || lokaal.is_empty() || lokaal.len() > 64 {
        return fout("the part before the @ is empty, or it is too long");
    }
    if !lokaal
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || EMAIL_LOKAAL.contains(c))
        || lokaal.starts_with('.')
        || lokaal.ends_with('.')
        || lokaal.contains("..")
    {
        return fout("the part before the @ holds a character an address cannot");
    }
    let labels: Vec<&str> = domein.split('.').collect();
    let label = |l: &&str| {
        !l.is_empty()
            && l.len() <= 63
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !l.starts_with('-')
            && !l.ends_with('-')
    };
    if labels.len() < 2 || !labels.iter().all(label) {
        return fout("the part after the @ is no domain, such as voorbeeld.nl");
    }
    let laatste = labels.last().copied().unwrap_or_default();
    if laatste.len() < 2 || !laatste.chars().all(|c| c.is_ascii_alphabetic()) {
        return fout("the domain ends in no top-level domain, such as .nl");
    }
    Ok(adres.to_string())
}

/// How long the IBAN of a country is, by its country code (the IBAN
/// registry of SWIFT).
const IBAN_LENGTES: &[(&str, usize)] = &[
    ("AD", 24),
    ("AE", 23),
    ("AL", 28),
    ("AT", 20),
    ("AZ", 28),
    ("BA", 20),
    ("BE", 16),
    ("BG", 22),
    ("BH", 22),
    ("BI", 27),
    ("BR", 29),
    ("BY", 28),
    ("CH", 21),
    ("CR", 22),
    ("CY", 28),
    ("CZ", 24),
    ("DE", 22),
    ("DJ", 27),
    ("DK", 18),
    ("DO", 28),
    ("EE", 20),
    ("EG", 29),
    ("ES", 24),
    ("FI", 18),
    ("FK", 18),
    ("FO", 18),
    ("FR", 27),
    ("GB", 22),
    ("GE", 22),
    ("GI", 23),
    ("GL", 18),
    ("GR", 27),
    ("GT", 28),
    ("HR", 21),
    ("HU", 28),
    ("IE", 22),
    ("IL", 23),
    ("IQ", 23),
    ("IS", 26),
    ("IT", 27),
    ("JO", 30),
    ("KW", 30),
    ("KZ", 20),
    ("LB", 28),
    ("LC", 32),
    ("LI", 21),
    ("LT", 20),
    ("LU", 20),
    ("LV", 21),
    ("LY", 25),
    ("MC", 27),
    ("MD", 24),
    ("ME", 22),
    ("MK", 19),
    ("MN", 20),
    ("MR", 27),
    ("MT", 31),
    ("MU", 30),
    ("NI", 28),
    ("NL", 18),
    ("NO", 15),
    ("OM", 23),
    ("PK", 24),
    ("PL", 28),
    ("PS", 29),
    ("PT", 25),
    ("QA", 29),
    ("RO", 24),
    ("RS", 22),
    ("RU", 33),
    ("SA", 24),
    ("SC", 31),
    ("SD", 18),
    ("SE", 24),
    ("SI", 19),
    ("SK", 24),
    ("SM", 27),
    ("SO", 23),
    ("ST", 25),
    ("SV", 28),
    ("TL", 23),
    ("TN", 24),
    ("TR", 26),
    ("UA", 29),
    ("VA", 22),
    ("VG", 24),
    ("XK", 20),
    ("YE", 30),
];

/// An IBAN: a country code this knows, the length of that country, two check
/// digits, and the check of ISO 7064 (the number with its first four
/// characters moved to the end and each letter read as 10 to 35 leaves 1
/// when divided by 97). Spaces are left out and letters are capitals.
fn iban(waarde: &str) -> Result<String, String> {
    let nummer: String = waarde
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    let fout = |waarom: String| Err(format!("no IBAN ({waarom})"));
    if !nummer.chars().all(|c| c.is_ascii_alphanumeric()) {
        return fout("it holds a character that is no letter or digit".into());
    }
    let land = nummer.get(..2).unwrap_or_default();
    let Some((_, lengte)) = IBAN_LENGTES.iter().find(|(l, _)| *l == land) else {
        return fout(format!(
            "it starts with no country code this knows: '{land}'"
        ));
    };
    if nummer.len() != *lengte {
        return fout(format!(
            "an IBAN of {land} holds {lengte} characters, this one {}",
            nummer.len()
        ));
    }
    if !nummer[2..4].chars().all(|c| c.is_ascii_digit()) {
        return fout("its third and fourth character are no check digits".into());
    }
    let rest = nummer[4..]
        .chars()
        .chain(nummer[..4].chars())
        .filter_map(|c| c.to_digit(36))
        .fold(0u32, |rest, cijfer| {
            let breed = if cijfer > 9 { 100 } else { 10 };
            (rest * breed + cijfer) % 97
        });
    if rest != 1 {
        return fout("its check digits do not fit the number".into());
    }
    Ok(nummer)
}

/// Per field the shape of its value (`format`), over every element. A shape
/// on a field without a name, one this does not know, and two elements that
/// give one field different shapes, are refused.
pub(super) fn per_veld(elements: &[Element]) -> Result<BTreeMap<String, Veldvorm>, String> {
    let mut uit: BTreeMap<String, (Veldvorm, String)> = BTreeMap::new();
    for (i, element) in elements.iter().enumerate() {
        let naam = element_name(element.id.as_ref(), i);
        for field in &element.fields {
            let Some(format) = &field.format else {
                continue;
            };
            let Some(veld) = field.name.as_deref().filter(|v| !v.is_empty()) else {
                return Err(format!(
                    "the UI spec: {naam} gives `format` to a field without a `name`"
                ));
            };
            let Some(vorm) = Veldvorm::lees(format) else {
                let bekend: Vec<&str> = VORMEN.iter().map(|(n, _)| *n).collect();
                return Err(format!(
                    "the UI spec: {naam} gives '{veld}' the `format` '{format}', which is none \
                     of: {}",
                    bekend.join(", ")
                ));
            };
            match uit.get(veld) {
                Some((eerder, door)) if *eerder != vorm => {
                    return Err(format!(
                        "the UI spec: {door} and {naam} give '{veld}' different `format`"
                    ));
                }
                Some(_) => {}
                None => {
                    uit.insert(veld.to_owned(), (vorm, naam.clone()));
                }
            }
        }
    }
    Ok(uit.into_iter().map(|(v, (w, _))| (v, w)).collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn an_iban_holds_a_country_its_length_and_check_digits_that_fit() {
        for goed in [
            "NL91ABNA0417164300",
            "nl91 abna 0417 1643 00",
            " NL91\u{a0}ABNA 0417 1643 00 ",
            "DE89370400440532013000",
            "BE68 5390 0754 7034",
            "GB82WEST12345698765432",
            "NO9386011117947",
        ] {
            let iban = Veldvorm::Iban.genormaliseerd(goed).unwrap();
            assert!(!iban.contains(char::is_whitespace), "{iban}");
            assert_eq!(iban, iban.to_uppercase());
        }
        assert_eq!(
            Veldvorm::Iban
                .genormaliseerd("nl91 abna 0417 1643 00")
                .unwrap(),
            "NL91ABNA0417164300"
        );
        for (fout, waarom) in [
            ("NL91ABNA0417164301", "check digits"),
            ("NL19ABNA0417164300", "check digits"),
            ("NL91ABNA041716430", "18 characters"),
            ("NL91ABNA04171643000", "18 characters"),
            ("ZZ91ABNA0417164300", "country code"),
            ("9191ABNA0417164300", "country code"),
            ("NLXXABNA0417164300", "check digits"),
            ("NL91-ABNA-0417164300", "no letter or digit"),
            ("NL91ABNÄ0417164300", "no letter or digit"),
            ("N", "country code"),
            ("", "country code"),
        ] {
            let e = Veldvorm::Iban.genormaliseerd(fout).unwrap_err();
            assert!(e.contains(waarom), "{fout}: {e}");
        }
    }

    #[test]
    fn an_e_mail_address_is_a_name_an_at_and_a_domain_with_a_top_level() {
        for goed in [
            "a@voorbeeld.nl",
            "  voor.naam+label@sub.voorbeeld-domein.example ",
            "o'neil_1@x1.io",
        ] {
            assert_eq!(Veldvorm::Email.genormaliseerd(goed).unwrap(), goed.trim());
        }
        for fout in [
            "",
            "voorbeeld.nl",
            "a@",
            "@voorbeeld.nl",
            "a@voorbeeld",
            "a@voorbeeld.",
            "a@.nl",
            "a@voorbeeld..nl",
            "a@-voorbeeld.nl",
            "a@voorbeeld-.nl",
            "a@voorbeeld.n",
            "a@voorbeeld.n1",
            "a b@voorbeeld.nl",
            "a@voor beeld.nl",
            "a@b@voorbeeld.nl",
            ".a@voorbeeld.nl",
            "a.@voorbeeld.nl",
            "a..b@voorbeeld.nl",
            "a@voorbeeld.nl,b@voorbeeld.nl",
            "é@voorbeeld.nl",
        ] {
            assert!(Veldvorm::Email.genormaliseerd(fout).is_err(), "{fout}");
        }
    }

    #[test]
    fn every_shape_reads_by_its_name() {
        for (naam, vorm) in VORMEN {
            assert_eq!(Veldvorm::lees(naam), Some(*vorm));
            assert_eq!(vorm.naam(), *naam);
            assert_eq!(serde_json::to_value(vorm).unwrap(), serde_json::json!(naam));
        }
        assert_eq!(Veldvorm::lees("postcode"), None);
    }

    #[test]
    fn an_amount_in_euros_is_held_as_a_whole_number_of_eurocent() {
        use serde_json::json;
        assert!(!Veldvorm::Euro.is_tekst());
        assert!(Veldvorm::Iban.is_tekst());
        for goed in [json!(0), json!(123_456), json!(-500), json!(1200.0)] {
            assert!(Veldvorm::eurocent(&goed).is_ok(), "{goed}");
        }
        for fout in [json!(12.5), json!("1234,56"), json!(null), json!(true)] {
            assert!(Veldvorm::eurocent(&fout).is_err(), "{fout}");
        }
        assert!(Veldvorm::Euro.genormaliseerd("12,50").is_err());
    }
}
