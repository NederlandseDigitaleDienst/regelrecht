//! # regelrecht-law-model
//!
//! The canonical Rust representation of the law-YAML document model — the shape
//! of the files under `corpus/regulation/`. This crate is a dependency-light
//! leaf (serde + serde_json, no engine/runtime deps) that every consumer of the
//! law format can depend on, so the model is defined **once** instead of being
//! re-derived per crate.
//!
//! Scope: document structs/enums plus allocation-free accessors, and
//! [`stored`]: the lossless JSON form of a `Value` and the rule two stored
//! values are compared by. It deliberately contains no YAML loading, security
//! limits or evaluation logic — the engine owns those
//! (`regelrecht_engine::article::LawLoad` for loading, the resolver for
//! execution) and re-exports these types so existing paths keep working.
//!
//! The JSON schema under `schema/` remains the authoritative specification
//! (RFC-013); this crate is one conforming representation of it.

pub mod date;
mod header;
mod model;
pub mod number;
pub mod stored;
mod value;

pub use date::{Date, ParseDateError};
pub use header::{LawHeader, parse_law_header};
pub use model::{
    ActField, ActKind, ActPattern, ActPatterns, ActRelation, Action, ActionOperation, ActionValue,
    Article, ArticleBasedLaw, ArticleFact, ArticleReference, ArticleRoles, AuthorityType, Case,
    Column, CombineOp, CompetentAuthority, DEFAULT_FOREACH_AS, Declaration, DeclaredProperty,
    Definition, Execution, HookDeclaration, HookFilter, HookHostReference, HookPoint,
    ImplementsDeclaration, Input, LegalBasis, MachineReadable, Marking, MarkingResolution, Moment,
    NamedAct, NamedAuthority, OpenTerm, OpenTermDefault, Output, OverrideDeclaration, Parameter,
    Place, Placement, PlacementContainer, Preamble, ProcedureAppliesTo, ProcedureDefinition,
    ProcedureTransition, Produced, ProducedItem, Produces, ProducesList, Projection,
    ProjectionStep, ProvisionReference, RecordAddress, RecordEffect, ResolveSpec, Role, Source,
    Stage, StageRequirement, StateProperty, StepSource, Submission, Temporal, TypeSpec,
    UntranslatableEntry, Variant, foreach_binding, full_article, is_article_address,
    is_article_reference, is_fact_reference, is_variable_reference, legacy_kind,
    legacy_submission_kind, names_fact, names_kind, same_kind, short_kind, split_projections,
};
pub use number::{Number, ParseNumberError, Rounding};
/// The engine reads a version through the model, not from `regelrecht-shared`
/// itself: it sits on the model alone.
pub use regelrecht_shared::parse_schema_version;
pub use value::{MissingFact, MissingKind, Operation, ParameterType, RegulatoryLayer, Value};
