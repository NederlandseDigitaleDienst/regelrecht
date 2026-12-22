//! `law_fetch` against a database: what the member who asked sees while the
//! worker takes the job and ends it. The download itself is not run here.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use pretty_assertions::assert_eq;
use uuid::Uuid;

use regelrecht_harvester::error::{HarvesterError, NoTextReason};
use regelrecht_pipeline::error::PipelineError;
use regelrecht_pipeline::job_queue::claim_job;
use regelrecht_pipeline::law_convert::{GeneratedLaw, validate_law_yaml};
use regelrecht_pipeline::law_fetch::{self, FetchProgress, LawFetchError};
use regelrecht_pipeline::models::JobType;
use regelrecht_pipeline::test_utils::TestDb;

const TRAJECT_REF: &str = "voorbeeld-abcd1234";

struct Member {
    db: TestDb,
    traject: Uuid,
    account: Uuid,
}

impl Member {
    async fn new() -> Self {
        Self {
            db: TestDb::new().await,
            traject: Uuid::new_v4(),
            account: Uuid::new_v4(),
        }
    }

    async fn request(&self, bwb_id: &str) -> Option<Uuid> {
        law_fetch::request(
            &self.db.pool,
            self.traject,
            TRAJECT_REF,
            bwb_id,
            self.account,
        )
        .await
        .unwrap()
    }

    async fn progress(&self, job: Uuid) -> Option<FetchProgress> {
        law_fetch::progress(&self.db.pool, job, self.traject, self.account)
            .await
            .unwrap()
    }

    /// Have a worker take the next job.
    async fn claim(&self) -> Uuid {
        let job = claim_job(&self.db.pool, Some(JobType::TrajectHarvest)).await;
        job.unwrap().unwrap().id
    }

    /// Request `bwb_id` and end the job with `error`.
    async fn failed_with(&self, bwb_id: &str, error: PipelineError) -> Option<FetchProgress> {
        let job = self.request(bwb_id).await.unwrap();
        assert_eq!(self.claim().await, job);
        law_fetch::finish(&self.db.pool, job, Err(LawFetchError::from(error)))
            .await
            .unwrap();
        self.progress(job).await
    }
}

fn law() -> GeneratedLaw {
    let yaml = format!(
        "$schema: {}\n$id: voorbeeldregeling\nregulatory_layer: WET\n\
         publication_date: '2025-01-01'\nvalid_from: '2025-01-01'\n\
         url: https://wetten.overheid.nl/BWBR0000001/2025-01-01\nbwb_id: BWBR0000001\n\
         name: Voorbeeldregeling\narticles:\n  - number: '1'\n    text: Voorbeeldtekst.\n    \
         url: https://wetten.overheid.nl/BWBR0000001/2025-01-01#Artikel1\n",
        regelrecht_shared::SCHEMA_URL
    );
    let meta = validate_law_yaml(&yaml).unwrap();
    GeneratedLaw { yaml, meta }
}

#[tokio::test]
async fn the_text_is_there_from_the_end_of_the_job_until_it_is_picked_up() {
    let member = Member::new().await;
    let job = member.request("BWBR0000001").await.unwrap();
    assert_eq!(member.progress(job).await, Some(FetchProgress::Waiting));

    assert_eq!(member.claim().await, job);
    assert_eq!(member.progress(job).await, Some(FetchProgress::Converting));

    let law = law();
    let yaml = law.yaml.clone();
    law_fetch::finish(&member.db.pool, job, Ok(law))
        .await
        .unwrap();
    assert_eq!(member.progress(job).await, Some(FetchProgress::Ready(yaml)));

    law_fetch::forget_text(&member.db.pool, job).await.unwrap();
    assert_eq!(
        member.progress(job).await,
        Some(FetchProgress::PickedUp("voorbeeldregeling".to_string()))
    );
}

#[tokio::test]
async fn a_law_without_text_is_told_apart_from_a_failure() {
    let member = Member::new().await;
    let date = "2027-01-01".to_string();
    for reason in [
        NoTextReason::Announced,
        NoTextReason::NotYetInForce { date },
    ] {
        let no_text = HarvesterError::NoConsolidatedText {
            bwb_id: "BWBR0000001".to_string(),
            reason: reason.clone(),
        };
        assert_eq!(
            member.failed_with("BWBR0000001", no_text.into()).await,
            Some(FetchProgress::NoText(reason))
        );
    }
    let outage = PipelineError::Worker("BWB does not answer".to_string());
    assert_eq!(
        member.failed_with("BWBR0000002", outage).await,
        Some(FetchProgress::Failed)
    );
}

#[tokio::test]
async fn a_fetch_is_shown_only_to_the_member_who_asked_in_the_traject_it_is_for() {
    let member = Member::new().await;
    let job = member.request("BWBR0000001").await.unwrap();
    for (traject, account) in [
        (Uuid::new_v4(), member.account),
        (member.traject, Uuid::new_v4()),
    ] {
        let seen = law_fetch::progress(&member.db.pool, job, traject, account).await;
        assert_eq!(seen.unwrap(), None);
    }
}

#[tokio::test]
async fn asking_again_follows_the_same_job_and_a_sixth_law_has_to_wait() {
    let member = Member::new().await;
    let first = member.request("BWBR0000001").await.unwrap();
    assert_eq!(member.request("BWBR0000001").await, Some(first));
    for law in 2..=5 {
        assert!(member.request(&format!("BWBR000000{law}")).await.is_some());
    }
    assert_eq!(member.request("BWBR0000006").await, None);
    assert_eq!(member.request("BWBR0000001").await, Some(first));
}

#[tokio::test]
async fn two_requests_at_once_get_one_job() {
    let member = Member::new().await;
    let (one, other) = tokio::join!(member.request("BWBR0000001"), member.request("BWBR0000001"));
    assert_eq!(one, other);
}

#[tokio::test]
async fn a_job_that_lost_its_worker_has_failed_and_can_be_asked_for_again() {
    let member = Member::new().await;
    let job = member.request("BWBR0000001").await.unwrap();
    member.claim().await;
    sqlx::query("UPDATE jobs SET started_at = now() - interval '4 minutes' WHERE id = $1")
        .bind(job)
        .execute(&member.db.pool)
        .await
        .unwrap();
    assert_eq!(member.progress(job).await, Some(FetchProgress::Failed));
    assert_ne!(member.request("BWBR0000001").await, Some(job));
}
