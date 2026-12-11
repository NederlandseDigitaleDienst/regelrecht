//! A RegelHet: a server that runs one legal process on the cells of
//! the regelrecht method, for every user at once.
//!
//! What it runs comes from one source manifest that ships with it
//! ([`case`]): one case, its cells and the regelwerken they run. The process
//! steps are those of the chronolexografie poc (`regelrecht_poc_chronolexografie::kern`),
//! used as a library; this crate adds no step of its own. Where the poc
//! keeps one visitor's game in the browser, this server loads the cells from
//! a [`store::ChronicleStore`] for every request, runs the step and writes
//! the new records back ([`service`]). What day it is comes from a
//! [`clock::Clock`].
//!
//! The parts:
//!
//! - [`config`]: the surface, the store, the manifest, the port and the
//!   look of the screens, from the environment;
//! - [`base_path`]: the path the server serves itself under, `/` or a
//!   prefix behind a proxy;
//! - [`theme`]: the accent colour of the screens, a theme of the NLDD
//!   design system;
//! - [`surface`]: which side of the process an instance serves, citizens or
//!   the back office, and what differs between them;
//! - [`access`]: the roles, and who a request comes from;
//! - [`login`]: the test login, and the sessions ([`sessions`]);
//! - [`identity`]: what identifies an applicant, and how the simulated
//!   login checks it;
//! - [`clock`]: the clock trait, with a clock the API can set;
//! - [`store`]: the chronicle store trait, with the store in memory and the
//!   one in Postgres;
//! - [`dossier`]: which records are about one person;
//! - [`visibility`]: what a reader may see of what explains a decision;
//! - [`case`]: the one case, from the manifest;
//! - [`check`]: whether a case starts, for `regelrecht-regelhet check`;
//! - [`service`]: the steps, against a store and a clock;
//! - [`link`]: the link with the servers of cells that run elsewhere, which
//!   this server asks and answers;
//! - [`api`]: the HTTP API over the service;
//! - [`app`]: what the binary builds from a [`config::Config`].

pub mod access;
pub mod api;
pub mod app;
pub mod base_path;
pub mod case;
pub mod check;
pub mod clock;
pub mod config;
pub mod dossier;
pub mod external;
mod frontend;
pub mod identity;
pub mod instances;
pub mod link;
pub mod login;
pub mod service;
pub mod sessions;
pub mod store;
pub mod surface;
pub mod table;
pub mod theme;
pub mod timeline;
pub mod visibility;
