//! The editor-api: the backend of the editor in `frontend/`.
//!
//! [`router`] puts the HTTP routes together with their role gates; the binary
//! (`main.rs`) builds the state, wraps the router in a session layer and serves
//! it. Everything a test needs is reachable from here.

pub mod accounts;
pub mod config;
pub mod corpus_handlers;
pub mod corpus_load;
pub mod credentials;
pub mod crypto;
pub mod enrich_review;
pub mod error;
mod favorites;
pub mod feature_flags;
pub mod github_oauth;
mod harvest_proxy;
pub mod health;
pub mod law_fetch;
pub mod law_removal;
mod law_search;
pub mod middleware;
mod router;
pub mod state;
pub mod static_cache;
pub mod task_requests;
mod tasks_api;
pub mod traject_corpus;
pub mod traject_index_diagnosis;
pub mod traject_integrity;
pub mod traject_laws;
pub mod traject_repo_access;
pub mod traject_runs;
pub mod trajects;
pub mod user_notes;
mod user_settings;

pub use router::router;
