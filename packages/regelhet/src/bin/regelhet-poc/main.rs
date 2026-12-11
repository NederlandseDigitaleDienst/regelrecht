//! The host of the RegelHet PoC: several servers in one process, each under
//! a path of its own and linked to the others over the loopback
//! ([`instances`]). A real deployment runs `regelrecht-regelhet`, one
//! server per cell; this binary exists so the PoC portal can show a link
//! between two servers behind one address and one password.
//!
//! The environment configures the process as it configures one server
//! (`regelrecht_regelhet::config`), and `REGELHET_INSTANTIES` names the
//! file that lists the servers.

mod instances;

use std::process::ExitCode;

use instances::{Instances, VARIABLE};
use regelrecht_regelhet::app;
use regelrecht_regelhet::config::Config;

#[tokio::main]
async fn main() -> ExitCode {
    regelrecht_auth::install_crypto_provider();
    regelrecht_shared::telemetry::init_subscriber("info");
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!(error = %e, "regelhet-poc stopped");
            eprintln!("regelhet-poc: {e}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::from_env(|k| std::env::var(k).ok())?;
    let instances = Instances::from_env(|k| std::env::var(k).ok(), &config)?;
    let paths: Vec<String> = instances
        .configs()
        .iter()
        .map(|c| format!("{}/", c.base_path.prefix()))
        .collect();
    let router = instances.build().await?;
    let router = app::with_request_spans(router);
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", config.port)).await?;
    tracing::info!(
        variable = VARIABLE,
        paths = ?paths,
        surface = %config.surface,
        store = config.store.name(),
        "listening on 0.0.0.0:{}",
        config.port
    );
    axum::serve(listener, router).await?;
    Ok(())
}
