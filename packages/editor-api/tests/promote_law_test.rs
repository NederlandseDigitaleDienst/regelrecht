//! Integration tests for `corpus_handlers::promote_corpus_law`: een wet uit
//! de centrale-corpus-seed van het traject kopiëren naar de traject-repo —
//! alle versie-YAML's plus de `scenarios/*.feature`-bestanden, en een 409
//! wanneer de wet al in het traject staat (geen dubbele bestanden).
//!
//! Zelfde hermetische opzet als `traject_reads_test.rs`: lokale sources, geen
//! GitHub/netwerk, handlers direct aangeroepen met inline axum-extractors.
//! Het traject heeft twee sources, zoals in productie: een read-seed die het
//! centrale corpus speelt en een (lege) writable-own repo.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod common;

use common::{
    add_central_seed, empty_state, insert_traject, seed_account, session_for, traject_ref,
};

use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use pretty_assertions::assert_eq;
use sqlx::PgPool;
use tower_sessions::Session;
use uuid::Uuid;

use regelrecht_editor_api::accounts::AccountRecord;
use regelrecht_editor_api::corpus_handlers::promote_corpus_law;
use regelrecht_editor_api::error::{ErrorCode, HandlerError};
use regelrecht_editor_api::law_removal;
use regelrecht_editor_api::state::AppState;

use regelrecht_pipeline::test_utils::TestDb;

const LAW_ID: &str = "wet_voorbeeld_promotie";

/// Traject met twee lokale sources, zoals in productie: een read-seed op
/// `seed_dir` (het "centrale corpus", priority 2) en een writable-own op
/// `own_dir` (priority 0). Saves op seed-wetten routeren naar de
/// writable-own via `write_target_for_source` — hetzelfde pad dat promote
/// gebruikt.
async fn seeded_traject(
    pool: &PgPool,
    owner_id: Uuid,
    own_dir: &std::path::Path,
    seed_dir: &std::path::Path,
) -> Uuid {
    let traject_id = insert_traject(pool, owner_id).await;
    sqlx::query(
        "INSERT INTO traject_corpus_sources
         (traject_id, source_id, name, source_type, local_path,
          priority, scopes, is_writable_own)
         VALUES ($1, 'local', 'Local', 'local'::corpus_source_type, $2,
                 0, '[]'::jsonb, TRUE)",
    )
    .bind(traject_id)
    .bind(own_dir.to_string_lossy().to_string())
    .execute(pool)
    .await
    .unwrap();
    add_central_seed(pool, traject_id, seed_dir).await;
    traject_id
}

fn test_account() -> AccountRecord {
    AccountRecord {
        id: Uuid::new_v4(),
        person_sub: "test-sub".to_string(),
        email: "test@example.gov".to_string(),
        name: "Test User".to_string(),
    }
}

/// Schrijf de volledige wet-map in het centrale corpus: twee versies (met
/// `machine_readable`-marker in de nieuwste) en één scenario-file.
fn write_central_law(central_dir: &std::path::Path) {
    let law_dir = central_dir.join("wet").join(LAW_ID);
    std::fs::create_dir_all(law_dir.join("scenarios")).unwrap();
    std::fs::write(
        law_dir.join("2025-01-01.yaml"),
        format!("$id: {LAW_ID}\nname: Versie 2025\nmachine_readable: MARKER_2025\n"),
    )
    .unwrap();
    std::fs::write(
        law_dir.join("2024-01-01.yaml"),
        format!("$id: {LAW_ID}\nname: Versie 2024\n"),
    )
    .unwrap();
    std::fs::write(
        law_dir.join("scenarios").join("basis.feature"),
        "Feature: basis\n",
    )
    .unwrap();
}

async fn promote(
    state: AppState,
    session: Session,
    tref: &str,
    law_id: &str,
) -> Result<axum::Json<regelrecht_editor_api::corpus_handlers::PromoteResponse>, HandlerError> {
    promote_corpus_law(
        State(state),
        Extension(test_account()),
        session,
        Path((tref.to_string(), law_id.to_string())),
        HeaderMap::new(),
    )
    .await
}

#[tokio::test]
async fn promote_copies_all_versions_and_scenarios_to_the_traject_repo() {
    let db = TestDb::new().await;
    let central = tempfile::tempdir().unwrap();
    write_central_law(central.path());
    let state = empty_state(db.pool.clone());

    let (owner, sub) = seed_account(&db.pool, "alice@test.local").await;
    let traject_dir = tempfile::tempdir().unwrap();
    let traject_id = seeded_traject(&db.pool, owner, traject_dir.path(), central.path()).await;
    let tref = traject_ref(traject_id);

    let response = promote(state.clone(), session_for(&sub).await, &tref, LAW_ID)
        .await
        .expect("promote must succeed");
    assert_eq!(response.0.law_id, LAW_ID);
    assert_eq!(response.0.copied_files, 3, "2 versies + 1 scenario");

    // De volledige wet-map staat nu in de traject-repo, byte-voor-byte,
    // inclusief machine_readable en het scenario.
    let base = traject_dir.path().join("wet").join(LAW_ID);
    let newest = std::fs::read_to_string(base.join("2025-01-01.yaml")).unwrap();
    assert!(newest.contains("MARKER_2025"), "got: {newest}");
    assert_eq!(
        newest,
        std::fs::read_to_string(
            central
                .path()
                .join("wet")
                .join(LAW_ID)
                .join("2025-01-01.yaml")
        )
        .unwrap()
    );
    assert!(base.join("2024-01-01.yaml").exists());
    assert_eq!(
        std::fs::read_to_string(base.join("scenarios").join("basis.feature")).unwrap(),
        "Feature: basis\n"
    );
}

#[tokio::test]
async fn promote_refuses_a_law_already_in_the_traject_repo() {
    let db = TestDb::new().await;
    let central = tempfile::tempdir().unwrap();
    write_central_law(central.path());
    let state = empty_state(db.pool.clone());

    let (owner, sub) = seed_account(&db.pool, "alice@test.local").await;
    let traject_dir = tempfile::tempdir().unwrap();
    let traject_id = seeded_traject(&db.pool, owner, traject_dir.path(), central.path()).await;
    let tref = traject_ref(traject_id);

    let _ = promote(state.clone(), session_for(&sub).await, &tref, LAW_ID)
        .await
        .expect("first promote must succeed");

    // Tweede promote: de wet staat al in de traject-repo → 409, en er
    // veranderen geen bestanden (geen dubbele/overschreven bestanden).
    let before = std::fs::read_to_string(
        traject_dir
            .path()
            .join("wet")
            .join(LAW_ID)
            .join("2025-01-01.yaml"),
    )
    .unwrap();
    let err = promote(state.clone(), session_for(&sub).await, &tref, LAW_ID)
        .await
        .expect_err("second promote must be refused");
    assert_eq!(err.status, StatusCode::CONFLICT);
    let after = std::fs::read_to_string(
        traject_dir
            .path()
            .join("wet")
            .join(LAW_ID)
            .join("2025-01-01.yaml"),
    )
    .unwrap();
    assert_eq!(before, after);
}

#[tokio::test]
async fn promote_keeps_a_traject_edited_scenario_of_a_federated_law() {
    // `save_scenario` routeert scenario's van gefedereerde wetten naar de
    // writable-own zonder dat er een wet-YAML in de traject-repo staat. Zo'n
    // traject-edit mag een promote niet stilletjes overschrijven: de
    // traject-versie wint, de wet-YAML's worden gewoon gekopieerd.
    let db = TestDb::new().await;
    let central = tempfile::tempdir().unwrap();
    write_central_law(central.path());
    let state = empty_state(db.pool.clone());

    let (owner, sub) = seed_account(&db.pool, "alice@test.local").await;
    let traject_dir = tempfile::tempdir().unwrap();
    let scenario_dir = traject_dir
        .path()
        .join("wet")
        .join(LAW_ID)
        .join("scenarios");
    std::fs::create_dir_all(&scenario_dir).unwrap();
    std::fs::write(
        scenario_dir.join("basis.feature"),
        "Feature: basis (traject-edit)\n",
    )
    .unwrap();
    let traject_id = seeded_traject(&db.pool, owner, traject_dir.path(), central.path()).await;
    let tref = traject_ref(traject_id);

    let response = promote(state, session_for(&sub).await, &tref, LAW_ID)
        .await
        .expect("promote must succeed despite the scenario edit");
    assert_eq!(
        response.0.copied_files, 2,
        "2 versies; scenario overgeslagen"
    );

    let base = traject_dir.path().join("wet").join(LAW_ID);
    assert!(base.join("2025-01-01.yaml").exists());
    assert!(base.join("2024-01-01.yaml").exists());
    assert_eq!(
        std::fs::read_to_string(base.join("scenarios").join("basis.feature")).unwrap(),
        "Feature: basis (traject-edit)\n",
        "traject-edit mag niet overschreven worden"
    );
}

#[tokio::test]
async fn promote_404s_for_a_law_missing_from_the_central_corpus() {
    let db = TestDb::new().await;
    let central = tempfile::tempdir().unwrap();
    let state = empty_state(db.pool.clone());

    let (owner, sub) = seed_account(&db.pool, "alice@test.local").await;
    let traject_dir = tempfile::tempdir().unwrap();
    let traject_id = seeded_traject(&db.pool, owner, traject_dir.path(), central.path()).await;
    let tref = traject_ref(traject_id);

    let err = promote(state, session_for(&sub).await, &tref, "wet_bestaat_niet")
        .await
        .expect_err("unknown law must 404");
    assert_eq!(err.status, StatusCode::NOT_FOUND);
}

/// A traject that holds a promoted copy of the central law, and its way back.
struct Promoted {
    db: TestDb,
    state: AppState,
    sub: String,
    tref: String,
    traject_id: Uuid,
    _central: tempfile::TempDir,
    own: tempfile::TempDir,
}

impl Promoted {
    async fn new() -> Self {
        let db = TestDb::new().await;
        let central = tempfile::tempdir().unwrap();
        write_central_law(central.path());
        let state = empty_state(db.pool.clone());
        let (owner, sub) = seed_account(&db.pool, "alice@test.local").await;
        let own = tempfile::tempdir().unwrap();
        let traject_id = seeded_traject(&db.pool, owner, own.path(), central.path()).await;
        sqlx::query("INSERT INTO traject_laws (traject_id, law_id) VALUES ($1, $2)")
            .bind(traject_id)
            .bind(LAW_ID)
            .execute(&db.pool)
            .await
            .unwrap();
        let tref = traject_ref(traject_id);
        let _ = promote(state.clone(), session_for(&sub).await, &tref, LAW_ID)
            .await
            .unwrap();
        Self {
            db,
            state,
            sub,
            tref,
            traject_id,
            _central: central,
            own,
        }
    }

    fn law_dir(&self) -> std::path::PathBuf {
        self.own.path().join("wet").join(LAW_ID)
    }

    /// Write a file in the traject's repository, as another commit would.
    async fn write(&self, relative_path: &str, content: &str) {
        let path = self.own.path().join(relative_path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
        self.state.trajects.invalidate(self.traject_id).await;
    }

    async fn removable(&self) -> bool {
        law_removal::status(
            State(self.state.clone()),
            Extension(test_account()),
            session_for(&self.sub).await,
            Path((self.tref.clone(), LAW_ID.to_string())),
            HeaderMap::new(),
        )
        .await
        .unwrap()
        .0
        .removable
    }

    async fn remove(&self) -> Result<StatusCode, StatusCode> {
        self.try_remove().await.map_err(|e| e.status)
    }

    async fn try_remove(&self) -> Result<StatusCode, HandlerError> {
        law_removal::remove(
            State(self.state.clone()),
            Extension(test_account()),
            session_for(&self.sub).await,
            Path((self.tref.clone(), LAW_ID.to_string())),
            HeaderMap::new(),
        )
        .await
    }

    async fn picked(&self) -> bool {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM traject_laws WHERE traject_id = $1 AND law_id = $2)",
        )
        .bind(self.traject_id)
        .bind(LAW_ID)
        .fetch_one(&self.db.pool)
        .await
        .unwrap()
    }
}

#[tokio::test]
async fn an_unedited_copy_can_be_removed_and_promoted_again() {
    let traject = Promoted::new().await;
    assert!(traject.removable().await);

    assert_eq!(traject.remove().await, Ok(StatusCode::NO_CONTENT));
    for file in [
        "2025-01-01.yaml",
        "2024-01-01.yaml",
        "scenarios/basis.feature",
    ] {
        assert!(!traject.law_dir().join(file).exists(), "{file} is left");
    }
    assert!(!traject.picked().await);
    assert!(!traject.removable().await, "nothing left to remove");
    assert_eq!(traject.remove().await, Err(StatusCode::CONFLICT));

    let again = promote(
        traject.state.clone(),
        session_for(&traject.sub).await,
        &traject.tref,
        LAW_ID,
    )
    .await
    .unwrap();
    assert_eq!(again.0.copied_files, 3);
}

#[tokio::test]
async fn a_copy_with_work_in_it_is_not_removed() {
    for (what, path, content) in [
        (
            "an edited version",
            format!("wet/{LAW_ID}/2025-01-01.yaml"),
            format!("$id: {LAW_ID}\nname: Bewerkt\n"),
        ),
        (
            "an edited scenario",
            format!("wet/{LAW_ID}/scenarios/basis.feature"),
            "Feature: bewerkt\n".to_string(),
        ),
        (
            "an added version",
            format!("wet/{LAW_ID}/2026-01-01.yaml"),
            format!("$id: {LAW_ID}\nname: Versie 2026\n"),
        ),
        (
            "an added scenario",
            format!("wet/{LAW_ID}/scenarios/nieuw.feature"),
            "Feature: nieuw\n".to_string(),
        ),
        (
            "notes",
            format!("annotations/{LAW_ID}/annotations.yaml"),
            "[]\n".to_string(),
        ),
        (
            "another law in its directory",
            format!("wet/{LAW_ID}/ander/2025-01-01.yaml"),
            "$id: wet_ander\nname: Ander\n".to_string(),
        ),
        (
            "a version in another directory",
            format!("amvb/{LAW_ID}/2023-01-01.yaml"),
            format!("$id: {LAW_ID}\nname: Versie 2023\n"),
        ),
    ] {
        let traject = Promoted::new().await;
        traject.write(&path, &content).await;

        assert!(!traject.removable().await, "{what} reads as removable");
        assert_eq!(traject.remove().await, Err(StatusCode::CONFLICT), "{what}");
        assert!(traject.law_dir().join("2024-01-01.yaml").exists(), "{what}");
        assert!(traject.picked().await, "{what}");
    }
}

#[tokio::test]
async fn a_copy_stays_until_its_enrichment_is_finished() {
    let traject = Promoted::new().await;
    let refusal = async || {
        // The action stays on offer, so that the reason can be shown.
        assert!(traject.removable().await);
        traject.try_remove().await.map_err(|e| e.code)
    };

    let job: Uuid = sqlx::query_scalar(
        "INSERT INTO jobs (job_type, law_id, payload)
         VALUES ('enrich', $1, jsonb_build_object('traject_id', $2::text)) RETURNING id",
    )
    .bind(LAW_ID)
    .bind(traject.traject_id)
    .fetch_one(&traject.db.pool)
    .await
    .unwrap();
    assert_eq!(refusal().await, Err(Some(ErrorCode::EnrichmentPending)));

    sqlx::query("UPDATE jobs SET status = 'completed' WHERE id = $1")
        .bind(job)
        .execute(&traject.db.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO tasks (task_type, traject_id, job_id, title, payload)
         VALUES ('job_review', $1, $2, 'Verrijking', jsonb_build_object('law_id', $3::text))",
    )
    .bind(traject.traject_id)
    .bind(job)
    .bind(LAW_ID)
    .execute(&traject.db.pool)
    .await
    .unwrap();
    assert_eq!(refusal().await, Err(Some(ErrorCode::EnrichmentPending)));
    assert!(traject.law_dir().join("2025-01-01.yaml").exists());

    sqlx::query("UPDATE tasks SET status = 'rejected'")
        .execute(&traject.db.pool)
        .await
        .unwrap();
    assert_eq!(refusal().await, Ok(StatusCode::NO_CONTENT));
}

#[tokio::test]
async fn an_enrichment_elsewhere_does_not_keep_a_copy() {
    let traject = Promoted::new().await;
    for (law_id, traject_id) in [(LAW_ID, Uuid::new_v4()), ("wet_ander", traject.traject_id)] {
        sqlx::query(
            "INSERT INTO jobs (job_type, law_id, payload)
             VALUES ('enrich', $1, jsonb_build_object('traject_id', $2::text))",
        )
        .bind(law_id)
        .bind(traject_id)
        .execute(&traject.db.pool)
        .await
        .unwrap();
    }
    assert_eq!(traject.remove().await, Ok(StatusCode::NO_CONTENT));
}
