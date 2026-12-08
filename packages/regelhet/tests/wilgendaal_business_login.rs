//! The tests of the login of a business on this branch's Wilgendaal case, for what main's
//! tests on the fictional fixture (`business_login.rs`) do not reach
//! yet: the parts of #2051 that have not landed on main.
//!
//! The simulated login of a case that identifies an applicant by its KvK
//! number, through the login step of the case: the test source of the
//! chronolexography PoC (`tests/bron-inlogstap`), whose accredited service
//! knows the users bakker, kapper and bloemist.

#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "wilgendaal/mod.rs"]
mod common;

use std::path::PathBuf;

use common::{config, offline_login};
use regelrecht_regelhet::app;
use regelrecht_regelhet::config::{Mode, StoreChoice};

#[tokio::test]
async fn stable_mode_refuses_a_case_with_the_simulated_login_step() {
    let mut c = config(Mode::Stable);
    c.manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../poc-chronolexografie/tests/bron-inlogstap/bron.yaml");
    c.subject_claim = Some("kvk_nummer".to_owned());
    // Refused before the store is opened, so no database is reached.
    c.store = StoreChoice::postgres("postgres://unused@localhost:1/none");
    let refused = app::build_with(&c, offline_login()).await;
    assert!(
        matches!(refused, Err(app::StartupError::StableSimulatedLoginStep)),
        "{:?}",
        refused.err()
    );
}
