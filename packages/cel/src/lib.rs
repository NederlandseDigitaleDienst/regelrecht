//! A cell that records an application in its chronicle, as a dated fact
//! (chronolexography, RFC-022 and RFC-046).
//!
//! The law contains no recording vocabulary. It says that an article
//! establishes an application (`produces.submission`, RFC-045) and which hooks
//! apply to it. The cell derives the record from that ([`shape`]): the fields
//! are the parameters of the establishing article and of those hooks, the
//! moment that counts is the one the law names (`produces.moment`) and has its
//! own key in the chronolexogram. Recording executes the article, so the hooks
//! run, and appends one chronolexogram to the chronicle ([`chronicle`]).
//!
//! The decision on an application is a second chronolexogram ([`decision`],
//! RFC-046). It refers to the application; where each value comes from follows
//! from the law and that reference. The cell reads its chronicle back through
//! its reductions ([`reading`], RFC-048): rulework of the kind `REDUCTIE` the
//! cell keeps in its directory (`reductions`), whose outputs it gives as named
//! answers (`cel.yaml`, [`identity`]). The policy of the deciding authority
//! binds an open term of the law to such an answer.
//!
//! A submission may refer to a decision (RFC-045 §6): a field of type
//! `decision` holds it, and the deciding article gets its decision value.
//! A decision output of the deciding article is a decision taken in turn,
//! which the cell keeps as part of the decision that took it: one act, one
//! record ([`cell`]). A submission that refers to a
//! decision, such as an objection, is decided like any other: the law says
//! what it holds and how it is decided, and the cell knows no article that
//! does this.
//!
//! An article that fires as a hook on an application or a decision may
//! require a fact `when` an output is true (`requires[].when`, RFC-060): the
//! fact that is recorded once something is done. The cell derives the
//! pending facts from its chronicle and records each once a person or a
//! coupled system did the work ([`pending`]).
//!
//! A cell knows the other cells of its sphere only by the questions they
//! answer ([`sphere`]): who they are, what they answer up to a sequence
//! number of their chronicle or on a day,
//! which facts their records require of it, and when they recorded a fact for
//! one of its records. It never reads their chronicles.

pub mod cell;
pub mod chronicle;
pub mod decision;
pub mod error;
pub mod files;
pub mod identity;
pub mod pending;
pub mod reading;
pub mod shape;
pub mod sources;
pub mod sphere;
pub mod versions;

pub use cell::{Cell, Reference};
pub use chronicle::{
    Afschrift, Chronicle, EXECUTOGRAM, Gram, GramMoment, Received, ReceivedDecision,
};
pub use decision::{DecisionShape, Input, Source};
pub use error::{Error, Result, Weigering, Weigeringsoort};
pub use files::{Bundle, Disk, Files};
pub use pending::{
    Awaited, Executor, PendingFact, RecordedBy, Request, Simulated, System, SystemRun,
};
pub use reading::{AnswerParameter, Binding, GivenAnswer, Term};
pub use shape::{Field, Moment, Shape};
pub use sources::CitedSource;
pub use sphere::{ReadUpTo, Required, SphereCell};
pub use versions::{LawChange, LawSince};
