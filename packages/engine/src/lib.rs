//! RegelRecht Engine
//!
//! A Rust implementation of the RegelRecht law execution engine.
//! This library provides functionality for:
//! - Loading and parsing article-based law specifications (YAML)
//! - Executing law logic with variable resolution
//! - Cross-law references and IoC (open terms) resolution
//!
//! # Example
//!
//! ```ignore
//! use regelrecht_engine::{LawExecutionService, Value};
//! use std::collections::HashMap;
//!
//! let mut service = LawExecutionService::new();
//! service.load_law(yaml_str)?;
//!
//! let mut params = HashMap::new();
//! params.insert("BSN".to_string(), Value::String("123456789".to_string()));
//!
//! let result = service.evaluate_law_output(
//!     "wet_op_de_zorgtoeslag",
//!     "heeft_recht_op_zorgtoeslag",
//!     params,
//!     "2024-01-01",
//! )?;
//! ```

mod act_names;
pub mod annotation;
pub mod answer;
pub mod article;
pub mod config;
pub mod context;
pub mod data_source;
mod declared;
mod demand;
pub mod diagnostic;
pub mod engine;
pub mod error;
mod hook_act;
mod load_check;
pub mod operations;
pub mod priority;
mod procedure_group;
pub mod projection;
pub mod receipt;
pub mod resolver;
#[cfg(feature = "validate")]
pub mod schema;
pub mod service;
pub mod signatures;
pub mod trace;
pub mod typecheck;
pub mod types;
pub mod uri;

#[cfg(feature = "wasm")]
pub mod wasm;

// Re-export commonly used items
pub use act_names::{ActNameError, act_name_errors};
pub use annotation::{
    MatchResult, MatchStatus, SelectorHint, SkipReason, TextMatch, TextQuoteSelector,
    law_id_from_source, resolve as resolve_note,
};
pub use answer::{
    Answer, AnswerProvenance, AnswerRequest, Authority, CELL_CHRONICLE, Call, Chronicle,
    ChronicleRead, OpenTermAnswerer, authorities,
};
pub use article::{
    Action, ActionOperation, ActionValue, Article, ArticleBasedLaw, Case, Execution,
    HookDeclaration, HookFilter, HookPoint, LawLoad, MachineReadable, OverrideDeclaration,
    ProcedureDefinition, Source, Stage, UntranslatableEntry,
};
pub use config::{
    MAX_ARRAY_SIZE, MAX_ARTICLES, MAX_CROSS_LAW_DEPTH, MAX_LOADED_LAWS, MAX_OPERATION_DEPTH,
    MAX_PROPERTY_DEPTH, MAX_YAML_SIZE,
};
pub use context::{ACT as ACT_PARAMETER, RuleContext};
pub use data_source::{DataSource, DataSourceMatch, DataSourceRegistry, DictDataSource};
pub use engine::{
    ArticleEngine, ArticleResult, FilledBy, OpenTermFilled, OutputProvenance, RegulationRead,
    Unanswered,
};
pub use error::{EngineError, ExternalError, Result};
pub use hook_act::{Concerning, FactAct};
pub use load_check::{HookCouplingWarning, hook_coupling_warnings, load_refusals};
pub use operations::{ValueResolver, evaluate_value, execute_operation};
pub use projection::{
    Aggregate, ChronicleRecord, ProjectionEvent, ProjectionOptions, ProjectionOutcome, StateChange,
    has_projection,
};
pub use receipt::ExecutionReceipt;
pub use resolver::{
    DeclarationKind, DeclarationNotInForce, DelegationRefusal, HookEntry, ImplementationLookup,
    ProcedureMiss, RuleResolver, names_or_absent,
};
pub use service::{
    ActGrounds, DecisionTerm, ExecutionOutcome, LawExecutionService, LawInfo, LoadedLaw,
    ProcedureStage, ServiceProvider, StageReport, StageState, Submission, SubmissionArticle,
    TransitionCondition,
};
pub use trace::{PathNode, TraceBuilder};
pub use types::{
    Connectivity, LegalStatus, MissingFact, MissingKind, Number, Operation, ParameterType,
    PathNodeType, RegulatoryLayer, ResolveType, Rounding, UntranslatableMode, Value,
};
pub use uri::{ReferenceType, RegelrechtUri, RegelrechtUriBuilder, internal_reference};

/// Library version
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_version() {
        assert_eq!(VERSION, "0.3.0");
    }

    #[test]
    fn test_reexports() {
        // Verify re-exports work
        let _val = Value::Int(42);
        let _op = Operation::Equals;
        let _err = EngineError::DivisionByZero;
    }
}
