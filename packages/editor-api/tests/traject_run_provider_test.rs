//! The route that moves a pending enrichment of a traject to another
//! provider, against a real database: what it changes, when it answers 409,
//! and whom it refuses. Handlers are invoked directly, as in
//! `trajects_test.rs`; the role gate of the route is in `router_gates_test.rs`.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{empty_state, insert_traject, seed_account_record, traject_ref};

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

use regelrecht_editor_api::accounts::AccountRecord;
use regelrecht_editor_api::state::AppState;
use regelrecht_editor_api::traject_runs::{self, SwitchProviderRequest};

use regelrecht_pipeline::job_queue::{self, CreateJobRequest};
use regelrecht_pipeline::models::{JobStatus, JobType};
use regelrecht_pipeline::provider_pause::{Pause, record_pause};
use regelrecht_pipeline::test_utils::TestDb;

const LAW_ID: &str = "voorbeeldwet";

/// A traject with its owner and one pending enrichment requested in it.
struct Fixture {
    db: TestDb,
    state: AppState,
    owner: AccountRecord,
    traject_ref: String,
    job_id: Uuid,
}

async fn fixture() -> Fixture {
    let db = TestDb::new().await;
    let state = empty_state(db.pool.clone());
    let owner = seed_account_record(&db.pool, "owner@example.org", "Owner").await;
    let traject_id = insert_traject(&db.pool, owner.id).await;
    let traject_ref = traject_ref(traject_id);
    let request = CreateJobRequest::new(JobType::Enrich, LAW_ID)
        .with_traject_ref(&traject_ref)
        .with_payload(json!({
            "deliver": "task",
            "law_id": LAW_ID,
            "provider": "claude",
            "yaml_path": format!("laws/{LAW_ID}/law.yaml"),
            "traject_id": traject_id.to_string(),
            "traject_ref": traject_ref,
        }));
    let job_id = job_queue::create_job(&db.pool, request).await.unwrap().id;
    Fixture {
        db,
        state,
        owner,
        traject_ref,
        job_id,
    }
}

/// The status of a switch request, and the text of a refusal.
async fn switch_answer(
    fixture: &Fixture,
    account: &AccountRecord,
    provider: &str,
) -> (StatusCode, String) {
    let answer = traject_runs::switch_provider(
        State(fixture.state.clone()),
        Extension(account.clone()),
        Path((fixture.traject_ref.clone(), fixture.job_id)),
        Json(SwitchProviderRequest {
            provider: provider.to_string(),
        }),
    )
    .await;
    match answer {
        Ok(Json(body)) => {
            assert_eq!(body.provider, provider);
            (StatusCode::OK, String::new())
        }
        Err(e) => (e.status, e.message),
    }
}

async fn switch(fixture: &Fixture, account: &AccountRecord, provider: &str) -> StatusCode {
    switch_answer(fixture, account, provider).await.0
}

async fn provider_of(pool: &PgPool, job_id: Uuid) -> String {
    let job = job_queue::get_job(pool, job_id).await.unwrap();
    job.payload.unwrap()["provider"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn a_member_moves_a_pending_enrichment_to_another_provider() {
    let fixture = fixture().await;

    let status = switch(&fixture, &fixture.owner, "opencode").await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        provider_of(&fixture.db.pool, fixture.job_id).await,
        "opencode"
    );
    let job = job_queue::get_job(&fixture.db.pool, fixture.job_id)
        .await
        .unwrap();
    assert_eq!(job.status, JobStatus::Pending);
}

#[tokio::test]
async fn an_enrichment_that_already_started_answers_conflict() {
    let fixture = fixture().await;
    job_queue::claim_enrich_job(&fixture.db.pool, None, "claude")
        .await
        .unwrap()
        .expect("the pending enrichment");

    let (status, text) = switch_answer(&fixture, &fixture.owner, "opencode").await;

    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(text, "Deze verrijking is al gestart of gestopt.");
    assert_eq!(
        provider_of(&fixture.db.pool, fixture.job_id).await,
        "claude"
    );
}

#[tokio::test]
async fn a_provider_that_is_held_back_itself_answers_conflict_with_the_reason() {
    let at_its_limit = Pause::HourlyCap {
        cap: 2,
        until: chrono::Utc::now() + chrono::Duration::minutes(30),
    };
    let without_budget = Pause::NoBudget {
        expires_in: std::time::Duration::from_secs(600),
    };
    for (pause, expected) in [
        (
            at_its_limit,
            "Dit taalmodel wacht nu zelf op zijn uurlimiet.",
        ),
        (without_budget, "Dit taalmodel verrijkt hier nu niet."),
    ] {
        let fixture = fixture().await;
        record_pause(&fixture.db.pool, "opencode", pause)
            .await
            .unwrap();

        let (status, text) = switch_answer(&fixture, &fixture.owner, "opencode").await;

        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(text, expected);
        assert_eq!(
            provider_of(&fixture.db.pool, fixture.job_id).await,
            "claude"
        );
    }
}

#[tokio::test]
async fn a_provider_that_already_enriches_the_law_answers_conflict_with_its_own_text() {
    let fixture = fixture().await;
    let other = job_queue::get_job(&fixture.db.pool, fixture.job_id)
        .await
        .unwrap();
    let mut payload = other.payload.unwrap();
    payload["provider"] = json!("opencode");
    let request = CreateJobRequest::new(JobType::Enrich, LAW_ID)
        .with_traject_ref(&fixture.traject_ref)
        .with_payload(payload);
    job_queue::create_job(&fixture.db.pool, request)
        .await
        .unwrap();

    let (status, text) = switch_answer(&fixture, &fixture.owner, "opencode").await;

    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(
        text,
        "Er loopt al een verrijking van dit regelwerk met dit taalmodel."
    );
}

#[tokio::test]
async fn someone_who_is_not_a_member_is_refused() {
    let fixture = fixture().await;
    let outsider = seed_account_record(&fixture.db.pool, "outsider@example.org", "Outsider").await;

    let status = switch(&fixture, &outsider, "opencode").await;

    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(
        provider_of(&fixture.db.pool, fixture.job_id).await,
        "claude"
    );
}

#[tokio::test]
async fn an_unknown_provider_is_refused() {
    let fixture = fixture().await;

    let status = switch(&fixture, &fixture.owner, "vlam").await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        provider_of(&fixture.db.pool, fixture.job_id).await,
        "claude"
    );
}
