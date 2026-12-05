//! What can go wrong in a cell.

/// An error of the cell.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The law or the chronicle does not give the cell what it needs: two
    /// articles that ask one datum differently, a chronicle line that is no
    /// chronolexogram.
    #[error("setup: {0}")]
    Setup(String),
    /// A request the cell refuses: an article that establishes no
    /// submission, a field the law does not ask, the moment that counts, a
    /// value of the wrong type, a chronolexogram dated before the last.
    #[error("refused: {0}")]
    Refused(String),
    /// A request the cell refuses for what a form can cause, with what a
    /// screen needs to say so in its own words ([`Weigering`]). It reads as
    /// a refusal: `refused: <message>`.
    #[error("refused: {}", .0.bericht)]
    Geweigerd(Weigering),
    /// The engine failed.
    #[error("engine: {0}")]
    Engine(#[from] regelrecht_engine::EngineError),
    /// A value cannot be stored, read back or compared
    /// ([`regelrecht_law_model::stored`]): a damaged decimal, a record the
    /// engine resolved or computed that holds the decimal key (a supplied
    /// one is refused before), an integer against a decimal of the same
    /// value.
    #[error("value: {0}")]
    Stored(#[from] regelrecht_law_model::stored::StoredError),
    /// Reading or writing the chronicle failed.
    #[error("chronicle: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

/// A refusal a form can cause, structured: what kind it is, the field or
/// finding it is about, and the article that asks that field, so a screen
/// says it in its own words without reading the English message. The cell
/// names no article of its own: `artikel` is an article of the law of the
/// case, the one that declares the field or, for what the decision lacks,
/// the deciding article that asks it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Weigering {
    pub soort: Weigeringsoort,
    /// The field or finding it is about.
    pub veld: String,
    /// The article that declares or asks it, `<law>#<article>`.
    pub artikel: String,
    /// For a field the law does not ask: the kind of submission it was
    /// given in, as `produces` names it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub indiening: Option<String>,
    /// The message in English, for a developer and a log.
    pub bericht: String,
}

/// The kinds of [`Weigering`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Weigeringsoort {
    /// The application lacks a field the decision needs.
    OntbreektInAanvraag,
    /// The decision asks a finding of the deciding authority, or a value it
    /// supplies, not given.
    BevindingOntbreekt,
    /// A value does not fit the type the law declares.
    PastNiet,
    /// A field the law does not ask in this submission.
    NietGevraagd,
    /// A policy leaves a finding to the authority for this case, not given.
    BeleidLaatOver,
    /// A term the law leaves to the authority per case, not judged yet.
    NietBeoordeeld,
}

impl Weigering {
    /// The refusal of `soort` about `veld`, declared by `artikel`, with the
    /// English `bericht`.
    pub fn new(
        soort: Weigeringsoort,
        veld: impl Into<String>,
        artikel: impl Into<String>,
        bericht: impl Into<String>,
    ) -> Self {
        Self {
            soort,
            veld: veld.into(),
            artikel: artikel.into(),
            indiening: None,
            bericht: bericht.into(),
        }
    }
}

impl Error {
    /// The message of a refusal, structured or not: what `refused: ` is
    /// followed by. `None` for any other error.
    pub fn refusal(&self) -> Option<&str> {
        match self {
            Self::Refused(m) => Some(m),
            Self::Geweigerd(w) => Some(&w.bericht),
            _ => None,
        }
    }
}

impl From<Weigering> for Error {
    fn from(w: Weigering) -> Self {
        Self::Geweigerd(w)
    }
}

pub(crate) fn setup(message: impl Into<String>) -> Error {
    Error::Setup(message.into())
}

pub(crate) fn refused(message: impl Into<String>) -> Error {
    Error::Refused(message.into())
}

/// A refusal of `soort` about the field `veld`, which `artikel` declares,
/// with the English `bericht` ([`Weigering`]).
pub(crate) fn geweigerd(
    soort: Weigeringsoort,
    veld: &str,
    artikel: &str,
    bericht: impl Into<String>,
) -> Error {
    Error::Geweigerd(Weigering::new(soort, veld, artikel, bericht))
}
