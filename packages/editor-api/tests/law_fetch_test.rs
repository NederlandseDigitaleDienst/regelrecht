//! `law_fetch`: a text from wetten.overheid.nl lands in the traject's
//! repository once the harvest worker has it. The test plays the worker.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{empty_state, local_traject, seed_account_record, session_for, traject_ref};

use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use regelrecht_corpus::dto::PaginationParams;
use regelrecht_editor_api::accounts::AccountRecord;
use regelrecht_editor_api::corpus_handlers::{CorpusLawsResponse, list_traject_corpus_laws};
use regelrecht_editor_api::law_fetch::{FetchLawRequest, FetchState, finish_fetch, request_fetch};
use regelrecht_editor_api::state::AppState;
use regelrecht_pipeline::error::PipelineError;
use regelrecht_pipeline::job_queue::claim_job;
use regelrecht_pipeline::law_convert::{GeneratedLaw, validate_law_yaml};
use regelrecht_pipeline::law_fetch::{LawFetchError, NoTextReason, finish};
use regelrecht_pipeline::models::JobType;
use regelrecht_pipeline::test_utils::TestDb;
use regelrecht_shared::SCHEMA_URL;

const BWB_ID: &str = "BWBR0000001";
const LAW_ID: &str = "voorbeeldregeling";

fn law_yaml() -> String {
    format!(
        "$schema: {SCHEMA_URL}\n$id: {LAW_ID}\nregulatory_layer: WET\n\
         publication_date: '2025-01-01'\nvalid_from: '2025-01-01'\n\
         url: https://wetten.overheid.nl/{BWB_ID}/2025-01-01\nbwb_id: {BWB_ID}\n\
         name: Voorbeeldregeling\narticles:\n  - number: '1'\n    text: Voorbeeldtekst.\n    \
         url: https://wetten.overheid.nl/{BWB_ID}/2025-01-01#Artikel1\n"
    )
}

/// A member of a traject whose repository is a directory of its own.
struct Setup {
    db: TestDb,
    state: AppState,
    account: AccountRecord,
    traject_ref: String,
    repository: tempfile::TempDir,
}

impl Setup {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let account = seed_account_record(&db.pool, "alice@test.local", "Alice").await;
        let repository = tempfile::tempdir().unwrap();
        let traject_id = local_traject(&db.pool, account.id, repository.path()).await;
        Self {
            state: empty_state(db.pool.clone()),
            db,
            account,
            traject_ref: traject_ref(traject_id),
            repository,
        }
    }

    async fn request(&self, bwb_id: &str) -> Result<Uuid, StatusCode> {
        request_fetch(
            State(self.state.clone()),
            Extension(self.account.clone()),
            session_for(&self.account.person_sub).await,
            Path(self.traject_ref.clone()),
            HeaderMap::new(),
            axum::Json(FetchLawRequest {
                bwb_id: bwb_id.to_string(),
            }),
        )
        .await
        .map(|(status, body)| {
            assert_eq!(status, StatusCode::ACCEPTED);
            body.0.job_id
        })
        .map_err(|e| e.status)
    }

    async fn finish(&self, job_id: Uuid) -> Result<(StatusCode, FetchState), StatusCode> {
        finish_fetch(
            State(self.state.clone()),
            Extension(self.account.clone()),
            session_for(&self.account.person_sub).await,
            Path((self.traject_ref.clone(), job_id)),
            HeaderMap::new(),
        )
        .await
        .map(|(status, body)| (status, body.0))
        .map_err(|e| e.status)
    }

    async fn claim(&self) {
        let job = claim_job(&self.db.pool, Some(JobType::TrajectHarvest)).await;
        job.unwrap().expect("a job is waiting");
    }

    /// Request the law and have the worker end the job with `fetched`.
    async fn fetched(&self, fetched: Result<GeneratedLaw, LawFetchError>) -> Uuid {
        let job = self.request(BWB_ID).await.unwrap();
        self.claim().await;
        finish(&self.db.pool, job, fetched).await.unwrap();
        job
    }

    /// The `$id`s a search in the traject finds, and the total it reports.
    async fn search(&self, q: &str) -> (Vec<String>, usize) {
        let CorpusLawsResponse(laws, total) = list_traject_corpus_laws(
            State(self.state.clone()),
            Extension(self.account.clone()),
            session_for(&self.account.person_sub).await,
            Path(self.traject_ref.clone()),
            Query(PaginationParams {
                offset: 0,
                limit: None,
                q: Some(q.to_string()),
                ids: None,
                source: None,
                enriched: false,
                loaded: false,
            }),
            HeaderMap::new(),
        )
        .await
        .unwrap();
        (laws.into_iter().map(|law| law.law_id).collect(), total)
    }

    fn law_file(&self) -> std::path::PathBuf {
        let path = format!("regulation/nl/wet/{LAW_ID}/2025-01-01.yaml");
        self.repository.path().join(path)
    }

    async fn picks(&self) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM traject_laws")
            .fetch_one(&self.db.pool)
            .await
            .unwrap()
    }
}

fn law() -> GeneratedLaw {
    let yaml = law_yaml();
    let meta = validate_law_yaml(&yaml).unwrap();
    GeneratedLaw { yaml, meta }
}

#[tokio::test]
async fn a_fetched_law_lands_in_the_repository_when_its_text_is_there() {
    let setup = Setup::new().await;
    let job = setup.request(&BWB_ID.to_lowercase()).await.unwrap();
    let accepted = StatusCode::ACCEPTED;
    assert_eq!(setup.finish(job).await, Ok((accepted, FetchState::Waiting)));
    setup.claim().await;
    assert_eq!(
        setup.finish(job).await,
        Ok((accepted, FetchState::Fetching))
    );
    assert_eq!(setup.repository.path().read_dir().unwrap().count(), 0);

    finish(&setup.db.pool, job, Ok(law())).await.unwrap();
    let done = FetchState::Done {
        law_id: LAW_ID.to_string(),
    };
    assert_eq!(setup.finish(job).await, Ok((StatusCode::CREATED, done)));
    assert_eq!(
        std::fs::read_to_string(setup.law_file()).unwrap(),
        law_yaml()
    );
    assert_eq!(setup.picks().await, 1);
}

#[tokio::test]
async fn a_caller_that_missed_the_answer_gets_it_again() {
    let setup = Setup::new().await;
    let done = Ok((
        StatusCode::CREATED,
        FetchState::Done {
            law_id: LAW_ID.to_string(),
        },
    ));
    let job = setup.fetched(Ok(law())).await;
    assert_eq!(setup.finish(job).await, done);
    assert_eq!(setup.finish(job).await, done);

    // As after a call that stopped between the commit and the rest.
    sqlx::query("DELETE FROM traject_laws")
        .execute(&setup.db.pool)
        .await
        .unwrap();
    let stopped = setup.fetched(Ok(law())).await;
    assert_eq!(setup.finish(stopped).await, done);
    assert_eq!(setup.picks().await, 1);
}

#[tokio::test]
async fn a_law_that_reads_differently_in_the_traject_is_left_alone() {
    let setup = Setup::new().await;
    let file = setup.law_file();
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let edited = law_yaml().replace("Voorbeeldtekst.", "Bewerkt.");
    std::fs::write(&file, &edited).unwrap();

    let job = setup.fetched(Ok(law())).await;
    assert_eq!(setup.finish(job).await, Err(StatusCode::CONFLICT));
    assert_eq!(std::fs::read_to_string(file).unwrap(), edited);
    assert_eq!(setup.picks().await, 0);
}

#[tokio::test]
async fn a_law_that_cannot_be_fetched_leaves_nothing_behind() {
    for (error, expected) in [
        (
            LawFetchError::NoText(NoTextReason::Announced),
            StatusCode::UNPROCESSABLE_ENTITY,
        ),
        (
            LawFetchError::Failed(PipelineError::Worker("outage".to_string())),
            StatusCode::BAD_GATEWAY,
        ),
    ] {
        let setup = Setup::new().await;
        let job = setup.fetched(Err(error)).await;
        assert_eq!(setup.finish(job).await, Err(expected));
        assert_eq!(setup.repository.path().read_dir().unwrap().count(), 0);
        assert_eq!(setup.picks().await, 0);
    }
}

#[tokio::test]
async fn only_a_bwb_id_is_asked_for_and_only_an_own_fetch_answered() {
    let setup = Setup::new().await;
    let refused = setup.request("wet_op_de_zorgtoeslag").await;
    assert_eq!(refused, Err(StatusCode::BAD_REQUEST));
    let unknown = setup.finish(Uuid::new_v4()).await;
    assert_eq!(unknown, Err(StatusCode::NOT_FOUND));
}

#[tokio::test]
async fn a_search_for_the_bwb_id_finds_the_fetched_regelwerk() {
    let setup = Setup::new().await;
    let yaml = law_yaml();
    let meta = validate_law_yaml(&yaml).unwrap();
    let job = setup.fetched(Ok(GeneratedLaw { yaml, meta })).await;
    // Harvested, but not in this traject: nothing to show, so it can be fetched.
    assert_eq!(setup.search(BWB_ID).await, (vec![], 0));

    setup.finish(job).await.unwrap();
    for q in [BWB_ID, " bwbr0000001 ", "voorbeeld"] {
        assert_eq!(setup.search(q).await, (vec![LAW_ID.to_string()], 1), "{q}");
    }
    assert_eq!(setup.search("BWBR0000009").await, (vec![], 0));
}
