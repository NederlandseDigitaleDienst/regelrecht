//! Enrich-op-aanvraag: een gebruiker laat een wet uit zijn traject verrijken.
//!
//! Taak-flow (spec: taken-mechanisme): dit endpoint snapshot de wet-YAML als
//! input-blob in Postgres en enqueue't een enrich-job met `deliver: "task"`.
//! De worker raakt GitHub nooit aan; het resultaat komt terug als review-taak
//! van de aanvrager, en de goedkeuring loopt via het gewone law-save-pad.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::{Extension, Json};
use tower_sessions::Session;
use uuid::Uuid;

use regelrecht_pipeline::enrich_v2::kept::{KEPT_FILE, KeptProposals};
use regelrecht_pipeline::enrich_v2::request::{
    EnrichRequest as PipelineRequest, Overlap, Recipe, Scope, entries_of,
};
use regelrecht_pipeline::enrich_v2::stelsel::{Consumer, STELSEL_FILE, StelselContext};
use regelrecht_pipeline::job_queue::{self, CreateJobRequest};
use regelrecht_pipeline::kept_proposals;
use regelrecht_pipeline::models::{JobType, Priority};
use regelrecht_pipeline::tasks::{self, BlobKind};

use crate::accounts::AccountRecord;
use crate::corpus_handlers::{
    ReadScope, document_etag, read_law_yaml, require_traject_corpus_from_ref,
    require_traject_corpus_with_scan_token,
};
use crate::error::{ErrorCode, HandlerError};
use crate::state::AppState;
use crate::traject_corpus::{ConsumersResult, TrajectCorpus};
use crate::trajects::resolve_traject;

/// Bovengrens op de gesnapshotte wet-YAML. Ruim boven elke echte wet, klein
/// genoeg dat job_blobs geen blob-opslag wordt (zelfde motivatie als de
/// user_notes-caps).
const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;

/// Prioriteit boven de corpus-brede bulk (default 50): een mens wacht erop.
const TASK_ENRICH_PRIORITY: i32 = 80;

/// Maximum aantal gelijktijdig actieve (pending/processing) taak-flow-jobs
/// per account. Beschermt de prio-80-queue en het LLM-uurbudget tegen een
/// scripted flood; ruim boven normaal menselijk gebruik.
const MAX_ACTIVE_TASK_JOBS_PER_ACCOUNT: i64 = 20;

#[derive(serde::Serialize)]
pub struct EnrichRequestResponse {
    pub job_id: Uuid,
}

/// Optional body of the enrich request. Without it, or without `provider`,
/// the deployment's `TASK_ENRICH_PROVIDER` decides; without `articles` the
/// whole regelwerk is enriched.
#[derive(serde::Deserialize, Default)]
pub struct EnrichRequest {
    #[serde(default)]
    pub provider: Option<String>,
    /// The articles to enrich, by number.
    #[serde(default)]
    pub articles: Option<Vec<String>>,
    /// What the run does with them; without it the model is written and
    /// checked. An unknown name is refused when the body is read.
    #[serde(default)]
    pub recipe: Option<Recipe>,
}

/// The most articles one request may name. A request is one agent session,
/// and the walk over the whole regelwerk exists for anything larger.
const MAX_REQUEST_ARTICLES: usize = 15;

/// The longest article number a request may name. Real ones stay far below
/// it (`2.1.b`, `69.17`, `4a`).
const MAX_ARTICLE_CHARS: usize = 40;

/// The pipeline's request for the articles a user named.
///
/// The request type itself says what a well-formed request is; this adds what
/// only the editor knows: whether the regelwerk as the user sees it has the
/// articles. The worker refuses an unknown article too, but only after the job
/// has waited its turn.
fn scoped_request(articles: Vec<String>, yaml: &str) -> Result<PipelineRequest, HandlerError> {
    let bad_request = |message: String| HandlerError::from((StatusCode::BAD_REQUEST, message));
    // Longer than any article number, and the refusal below would repeat it.
    if articles
        .iter()
        .any(|a| a.chars().count() > MAX_ARTICLE_CHARS)
    {
        return Err(bad_request(
            "De aanvraag noemt geen geldig artikel.".to_string(),
        ));
    }
    // An article named twice is asked for once.
    let mut seen = std::collections::HashSet::new();
    let articles: Vec<String> = articles
        .into_iter()
        .filter(|article| seen.insert(article.clone()))
        .collect();
    if articles.len() > MAX_REQUEST_ARTICLES {
        return Err(bad_request(format!(
            "Een aanvraag noemt hoogstens {MAX_REQUEST_ARTICLES} artikelen."
        )));
    }
    let request = PipelineRequest::for_articles(articles);
    request
        .validate()
        .map_err(|_| bad_request("De aanvraag noemt geen geldig artikel.".to_string()))?;
    let entries = entry_numbers(yaml);
    if let Some(missing) = request
        .scope
        .articles()
        .iter()
        .find(|article| entries_of(&entries, article).is_empty())
    {
        return Err(bad_request(format!(
            "Artikel {missing} staat niet in dit regelwerk."
        )));
    }
    Ok(request)
}

/// The refusal when the unique index finds a second run for the whole law.
const ALREADY_RUNNING: &str = "Er loopt al een verrijking voor dit regelwerk.";

/// Why a request has to wait for a run already going in the traject, or
/// `None` when nothing is in the way. The editor shows this text as it is.
fn overlap_refusal(overlap: &Overlap, scope: &Scope) -> Option<String> {
    match overlap {
        Overlap::None => None,
        Overlap::WholeLaw if scope.is_whole_law() => Some(format!(
            "{ALREADY_RUNNING} Het hele regelwerk verrijken kan pas als die klaar is."
        )),
        Overlap::WholeLaw => Some(
            "Er loopt al een verrijking van het hele regelwerk. Wacht tot die klaar is."
                .to_string(),
        ),
        Overlap::Articles(articles) => {
            let which = match articles.as_slice() {
                [one] => format!("artikel {one}"),
                [rest @ .., last] => format!("de artikelen {} en {last}", rest.join(", ")),
                // `Overlap::Articles` is never empty; the arm only completes the match.
                [] => return Some(ALREADY_RUNNING.to_string()),
            };
            Some(format!(
                "Er loopt al een verrijking van {which}. Wacht tot die klaar is, of kies een \
                 ander artikel."
            ))
        }
    }
}

/// `request` with the recipe a user named.
///
/// The request type refuses what does not go together; this adds what only the
/// editor knows: whether the articles have a model to check. A check of an
/// article without one would run, find nothing and deliver nothing, and the
/// user would wait for that.
fn with_recipe(
    request: PipelineRequest,
    recipe: Recipe,
    yaml: &str,
) -> Result<PipelineRequest, HandlerError> {
    let bad_request = |message: String| HandlerError::from((StatusCode::BAD_REQUEST, message));
    let request = request.with_recipe(recipe);
    if recipe == Recipe::Verify {
        if request.scope.is_whole_law() {
            return Err(bad_request(
                "Controleren kan alleen voor artikelen, niet voor het hele regelwerk.".to_string(),
            ));
        }
        let modelled = modelled_entry_numbers(yaml);
        if let Some(bare) = request
            .scope
            .articles()
            .iter()
            .find(|article| entries_of(&modelled, article).is_empty())
        {
            return Err(bad_request(format!(
                "Artikel {bare} heeft nog geen model om te controleren."
            )));
        }
    }
    request
        .validate()
        .map_err(|_| bad_request("De aanvraag is niet geldig.".to_string()))?;
    Ok(request)
}

/// How long a request waits for the readers of the regelwerk. The lookup
/// builds the traject's index on first use, which on a large corpus takes
/// longer than someone should wait for a button.
const STELSEL_BUDGET: std::time::Duration = std::time::Duration::from_secs(5);

/// Who reads this regelwerk from elsewhere in the traject, for the worker to
/// put before the agent and to check the result against.
///
/// `None` when the answer does not come within [`STELSEL_BUDGET`]. The job
/// then runs without the context, as every job did before it existed. The
/// lookup itself runs on, detached, so the index is there for the next
/// request; cancelling it with the request would start the build over every
/// time.
async fn stelsel_context(traject: Arc<TrajectCorpus>, law_id: &str) -> Option<StelselContext> {
    let lookup = {
        let law_id = law_id.to_string();
        tokio::spawn(async move { traject.consumers_of(&law_id).await })
    };
    match tokio::time::timeout(STELSEL_BUDGET, lookup).await {
        Ok(Ok(found)) => Some(stelsel_from(law_id, found)),
        Ok(Err(error)) => {
            tracing::warn!(%law_id, %error, "stelselcontext lookup failed; enriching without it");
            None
        }
        Err(_) => {
            tracing::info!(%law_id, "stelselcontext not ready in time; enriching without it");
            None
        }
    }
}

/// The traject's answer in the form the worker reads.
fn stelsel_from(law_id: &str, found: ConsumersResult) -> StelselContext {
    let total = found.consumers.len();
    // Through the wire names, so a kind the corpus crate gains before the
    // pipeline knows it is left out, and the context then says it is not
    // complete, in place of a build that no longer compiles or a reader that
    // is filed under the wrong kind.
    let consumers: Vec<Consumer> = found
        .consumers
        .into_iter()
        .filter_map(|consumer| {
            serde_json::to_value(consumer)
                .ok()
                .and_then(|wire| serde_json::from_value(wire).ok())
        })
        .collect();
    let complete = found.complete && consumers.len() == total;
    StelselContext::new(law_id, consumers, complete)
}

/// The number of every entry under `articles`, in document order. Empty for a
/// file that is not a regelwerk, and every article is then reported missing.
fn entry_numbers(yaml: &str) -> Vec<String> {
    let Ok(doc) = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(yaml) else {
        return Vec::new();
    };
    doc.get("articles")
        .and_then(serde_yaml_ng::Value::as_sequence)
        .map(|articles| {
            articles
                .iter()
                .filter_map(|article| match article.get("number")? {
                    serde_yaml_ng::Value::String(number) => Some(number.clone()),
                    // An unquoted `number: 3` is a number in YAML and still
                    // article 3 to whoever asks for it.
                    serde_yaml_ng::Value::Number(number) => Some(number.to_string()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The number of every entry under `articles` that has a model.
fn modelled_entry_numbers(yaml: &str) -> Vec<String> {
    let Ok(doc) = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(yaml) else {
        return Vec::new();
    };
    doc.get("articles")
        .and_then(serde_yaml_ng::Value::as_sequence)
        .into_iter()
        .flatten()
        // `machine_readable: ~` is a key without a model.
        .filter(|article| {
            article
                .get("machine_readable")
                .is_some_and(|model| !model.is_null())
        })
        .filter_map(|article| match article.get("number")? {
            serde_yaml_ng::Value::String(number) => Some(number.clone()),
            serde_yaml_ng::Value::Number(number) => Some(number.to_string()),
            _ => None,
        })
        .collect()
}

/// The provider a request in a traject runs on when it names none: the
/// traject's own default, or the deployment's when the traject has none.
///
/// A traject default the pipeline no longer knows (a provider that was
/// removed after the owner chose it) falls back to the deployment's with a
/// warning: refusing would block every enrichment in the traject on a
/// setting the requester may not be allowed to change.
pub(crate) fn default_provider<'a>(
    traject_default: Option<&'a str>,
    deployment_default: &'a str,
) -> &'a str {
    match traject_default {
        None => deployment_default,
        Some(p) if regelrecht_pipeline::enrich::ENRICH_PROVIDERS.contains(&p) => p,
        Some(p) => {
            tracing::warn!(
                provider = p,
                fallback = deployment_default,
                "traject default enrich provider is unknown; using the deployment default"
            );
            deployment_default
        }
    }
}

/// The provider for this request: the one asked for if the pipeline knows
/// it, the default (see [`default_provider`]) if none was asked for. An
/// unknown name is a 400 rather than a silent fallback, so a typo never
/// runs on another model.
fn resolve_provider(requested: Option<&str>, default: &str) -> Result<String, HandlerError> {
    match requested.map(str::trim).filter(|p| !p.is_empty()) {
        None => Ok(default.to_string()),
        Some(p) => known_provider(p).map(str::to_string),
    }
}

/// `name`, trimmed, when the pipeline knows it as a provider.
///
/// # Errors
///
/// 400 for any other name, the empty one included.
pub(crate) fn known_provider(name: &str) -> Result<&str, HandlerError> {
    let name = name.trim();
    if regelrecht_pipeline::enrich::ENRICH_PROVIDERS.contains(&name) {
        return Ok(name);
    }
    Err((
        StatusCode::BAD_REQUEST,
        format!(
            "Onbekende provider '{name}'; kies uit: {}.",
            regelrecht_pipeline::enrich::ENRICH_PROVIDERS.join(", ")
        ),
    )
        .into())
}

/// POST /api/trajects/{traject_ref}/corpus/laws/{law_id}/enrich
///
/// # Errors
///
/// 503 without a database, 400 for an unknown provider or for articles that
/// are not in the law, 413 when the law is
/// too large, 409 when an enrichment of it is already running, and whatever
/// resolving the traject, reading the law or storing the request answers.
pub async fn request_enrich(
    State(state): State<AppState>,
    session: Session,
    Extension(account): Extension<AccountRecord>,
    Path((traject_ref, law_id)): Path<(String, String)>,
    headers: axum::http::HeaderMap,
    body: Option<Json<EnrichRequest>>,
) -> Result<(StatusCode, Json<EnrichRequestResponse>), HandlerError> {
    let pool = state.pool.as_ref().ok_or_else(|| {
        HandlerError::unavailable(
            ErrorCode::DatabaseUnavailable,
            "database niet geconfigureerd",
        )
    })?;

    // Zelfde guard + resolutie als de document-upload: membership-check en
    // traject-id voor de payload/taak.
    let traject = require_traject_corpus_from_ref(&state, &session, &traject_ref).await?;
    let resolved = resolve_traject(pool, &traject_ref).await?;
    let traject_id = resolved.id;
    let request = body.map(|Json(r)| r).unwrap_or_default();
    let provider = resolve_provider(
        request.provider.as_deref(),
        default_provider(
            resolved.enrich_provider.as_deref(),
            &state.config.task_enrich_provider,
        ),
    )?;

    // Snapshot de wet zoals de gebruiker hem nu ziet (traject-scope),
    // inclusief het per-request leestoken voor de writable-own source —
    // zonder service-token leest de wet-body anders via de seed of 404't.
    let scope = ReadScope::for_traject(&state, account.id, &headers, traject).await;
    let yaml = read_law_yaml(&scope, &law_id).await?;
    if yaml.len() > MAX_INPUT_BYTES {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            "Deze versie is te groot om via een taak te verrijken.".to_string(),
        )
            .into());
    }
    let source_etag = document_etag(&yaml);
    let enrich_request = match request.articles {
        None => PipelineRequest::default(),
        Some(articles) => scoped_request(articles, &yaml)?,
    };
    let enrich_request = with_recipe(enrich_request, request.recipe.unwrap_or_default(), &yaml)?;

    // After everything that can refuse the request for what it says: the
    // first lookup in a traject builds its index, and nobody should wait for
    // that to hear that an article does not exist.
    // With the member's own token as a candidate, as the consumers route
    // takes it: the index of a traject whose repository needs one is
    // otherwise built without that repository. A failure here costs the
    // context, not the request.
    let stelsel = match require_traject_corpus_with_scan_token(
        &state,
        &session,
        &account,
        &headers,
        &traject_ref,
    )
    .await
    {
        Ok(traject) => stelsel_context(traject, &law_id).await,
        Err(_) => None,
    };

    // Synthetisch repo-relatief pad: de parent-directorynaam fungeert als
    // slug voor de feature-file-detectie in execute_enrich.
    let yaml_path = format!("laws/{law_id}/law.yaml");

    let payload = regelrecht_pipeline::enrich::EnrichPayload {
        request: enrich_request,
        pass: Default::default(),
        law_id: law_id.clone(),
        yaml_path: yaml_path.clone(),
        provider: Some(provider),
        depth: None,
        requested_by: Some(account.id),
        deliver: Some("task".into()),
        traject_id: Some(traject_id),
        traject_ref: Some(traject_ref.clone()),
        source_etag: Some(source_etag),
        new_law: None,
        chunk_articles: None,
        skip_mvt: None,
        // Wachtrij-payload: de sessie hoort bij de run, niet bij de rij.
        session: None,
    };
    let payload_json = serde_json::to_value(&payload).map_err(internal("payload serialiseren"))?;

    // Input-blob + job in één transactie (patroon document-upload), idempotent
    // op (law_id, provider) via de bestaande unieke actieve-enrich-index.
    let mut tx = pool.begin().await.map_err(internal("begin tx"))?;

    enforce_task_job_cap(&mut tx, account.id).await?;

    // max_attempts 3 (default expliciet): transiënte fouten (fork-exhaustion,
    // provider-hiccups) zijn retryable; de input-blob overleeft tot definitief
    // falen, dus een retry her-materialiseert gewoon.
    let req = CreateJobRequest::new(JobType::Enrich, &law_id)
        .with_traject_ref(&traject_ref)
        .with_priority(Priority::new(TASK_ENRICH_PRIORITY))
        .with_payload(payload_json)
        .with_max_attempts(3);
    // Two enrichments of a regelwerk in a traject may run side by side when
    // they are about different articles, whatever the model; the index below
    // only refuses a second job for the whole law with the same provider.
    let overlap =
        job_queue::traject_enrich_overlap(&mut tx, &law_id, &traject_ref, &payload.request.scope)
            .await
            .map_err(internal("lopende verrijking opzoeken"))?;
    if let Some(message) = overlap_refusal(&overlap, &payload.request.scope) {
        return Err(HandlerError::from((StatusCode::CONFLICT, message)));
    }
    let job = job_queue::create_enrich_job_if_not_exists(&mut *tx, req)
        .await
        .map_err(internal("enqueue enrich"))?
        .ok_or_else(|| HandlerError::from((StatusCode::CONFLICT, ALREADY_RUNNING.to_string())))?;
    tasks::insert_blob(&mut *tx, job.id, BlobKind::Input, &yaml_path, &yaml)
        .await
        .map_err(internal("input-blob opslaan"))?;
    if let Some(stelsel) = &stelsel {
        // Beside the law, where the worker looks for it.
        let path = format!("laws/{law_id}/{STELSEL_FILE}");
        tasks::insert_blob(&mut *tx, job.id, BlobKind::Input, &path, &stelsel.to_json())
            .await
            .map_err(internal("stelselcontext opslaan"))?;
    }
    // What earlier runs wrote for entries of this regelwerk while asked for
    // others, as far as it is still about the text the regelwerk has now.
    let kept = KeptProposals::current(
        kept_proposals::load(&mut *tx, traject_id, &law_id)
            .await
            .map_err(internal("bewaarde voorstellen opzoeken"))?,
        &yaml,
    );
    if !kept.is_empty() {
        let path = format!("laws/{law_id}/{KEPT_FILE}");
        tasks::insert_blob(&mut *tx, job.id, BlobKind::Input, &path, &kept.to_json())
            .await
            .map_err(internal("bewaarde voorstellen opslaan"))?;
    }
    tx.commit().await.map_err(internal("commit"))?;

    Ok((
        StatusCode::ACCEPTED,
        Json(EnrichRequestResponse { job_id: job.id }),
    ))
}

/// Bovengrens op de meegegeven weergavenaam: hij landt in taak-titels en in
/// de job-payload, dus onbegrensde user input hoort daar niet thuis.
const MAX_LAW_NAME_CHARS: usize = 200;

#[derive(serde::Deserialize)]
pub struct TrajectHarvestRequest {
    pub bwb_id: String,
    /// Weergavenaam uit de zoekresultaten (optioneel; alleen voor titels).
    #[serde(default)]
    pub law_name: Option<String>,
}

#[derive(serde::Serialize)]
pub struct TrajectHarvestResponse {
    pub job_id: Uuid,
}

/// Valideer en normaliseer een door de gebruiker aangeleverd BWB-id.
/// Canonieke vorm is hoofdletters (`BWBR0018451`); lowercase input wordt
/// genormaliseerd. De vorm-check is bewust ruim (BWBR/BWBV/…): de harvester
/// zelf is de autoriteit over wat echt bestaat.
fn normalize_bwb_id(raw: &str) -> Option<String> {
    let id = raw.trim().to_ascii_uppercase();
    let ok = id.starts_with("BWB")
        && (6..=20).contains(&id.len())
        && id.chars().all(|c| c.is_ascii_alphanumeric());
    ok.then_some(id)
}

/// POST /api/trajects/{traject_ref}/corpus/harvest
///
/// Start een traject-scoped harvest via het taken-mechanisme: enqueue een
/// `traject_harvest`-job (BWB-download op de harvest-worker) die een
/// taak-flow-enrich ketent (zie `pipeline::traject_harvest`). De aanvraag is
/// direct zichtbaar in het takenpaneel als lopende aanvraag; het resultaat
/// komt terug als `law_create`-review-taak van de aanvrager.
pub async fn request_traject_harvest(
    State(state): State<AppState>,
    session: Session,
    Extension(account): Extension<AccountRecord>,
    Path(traject_ref): Path<String>,
    axum::Json(req): axum::Json<TrajectHarvestRequest>,
) -> Result<(StatusCode, Json<TrajectHarvestResponse>), HandlerError> {
    let pool = state.pool.as_ref().ok_or_else(|| {
        HandlerError::unavailable(
            ErrorCode::DatabaseUnavailable,
            "database niet geconfigureerd",
        )
    })?;

    let bwb_id = normalize_bwb_id(&req.bwb_id).ok_or((
        StatusCode::BAD_REQUEST,
        "Geen geldig BWB-id (verwacht bijv. BWBR0018451).".to_string(),
    ))?;
    let law_name = req
        .law_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(MAX_LAW_NAME_CHARS).collect::<String>());

    // Zelfde guard + resolutie als de enrich-aanvraag: membership-check en
    // traject-id voor de payload/taak.
    let _traject = require_traject_corpus_from_ref(&state, &session, &traject_ref).await?;
    let resolved = resolve_traject(pool, &traject_ref).await?;

    let payload = regelrecht_pipeline::traject_harvest::TrajectHarvestPayload {
        bwb_id: bwb_id.clone(),
        traject_id: resolved.id,
        traject_ref: traject_ref.clone(),
        law_name,
        // The chained enrichment runs on the traject's model, as a request
        // that names none would.
        provider: Some(
            default_provider(
                resolved.enrich_provider.as_deref(),
                &state.config.task_enrich_provider,
            )
            .to_string(),
        ),
        requested_by: Some(account.id),
        deliver: Some("task".into()),
    };
    let payload_json = serde_json::to_value(&payload).map_err(internal("payload serialiseren"))?;

    let mut tx = pool.begin().await.map_err(internal("begin tx"))?;

    enforce_task_job_cap(&mut tx, account.id).await?;

    // Serialiseer per (traject, wet) en dedup dan tegen actieve jobs: twee
    // leden die dezelfde wet tegelijk aanvragen zouden anders allebei langs
    // de SELECT komen (zelfde TOCTOU-klasse en remedie als harvest_request).
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('traject_harvest:' || $1 || ':' || $2, 0))",
    )
    .bind(&traject_ref)
    .bind(&bwb_id)
    .execute(&mut *tx)
    .await
    .map_err(internal("harvest-lock nemen"))?;

    let existing: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM jobs \
         WHERE job_type = 'traject_harvest' AND law_id = $1 AND traject_ref = $2 \
           AND status IN ('pending', 'processing') \
         LIMIT 1",
    )
    .bind(&bwb_id)
    .bind(&traject_ref)
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal("actieve harvest-jobs zoeken"))?;
    if existing.is_some() {
        return Err((
            StatusCode::CONFLICT,
            "Er loopt al een ophaal-aanvraag voor deze wet in dit traject.".to_string(),
        )
            .into());
    }

    // max_attempts 3: BWB-outages en netwerkfouten zijn transiënt en de
    // harvest is idempotent; deterministische fouten failt de worker
    // terminaal (zie process_next_traject_harvest_job).
    let req = CreateJobRequest::new(JobType::TrajectHarvest, &bwb_id)
        .with_traject_ref(&traject_ref)
        .with_priority(Priority::new(TASK_ENRICH_PRIORITY))
        .with_payload(payload_json)
        .with_max_attempts(3);
    let job = job_queue::create_job(&mut *tx, req)
        .await
        .map_err(internal("enqueue traject-harvest"))?;
    tx.commit().await.map_err(internal("commit"))?;

    Ok((
        StatusCode::ACCEPTED,
        Json(TrajectHarvestResponse { job_id: job.id }),
    ))
}

/// Per-account-cap op actieve taak-flow-jobs, binnen de transactie van de
/// aanroeper. Serialiseert eerst per account (xact-scoped advisory lock):
/// de COUNT-then-INSERT is anders een TOCTOU-race (zelfde klasse en remedie
/// als harvest_request). Telt naast enrich- ook law_convert- en
/// traject_harvest-jobs mee: die ketenen immers elk een enrich-job na.
/// Gedeeld door `request_enrich`, `request_traject_harvest` en de law-upload
/// in `corpus_handlers`.
pub(crate) async fn enforce_task_job_cap(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    account_id: Uuid,
) -> Result<(), HandlerError> {
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('task_enrich:' || $1::text, 0))")
        .bind(account_id.to_string())
        .execute(&mut **tx)
        .await
        .map_err(internal("account-lock nemen"))?;

    let (active_count,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM jobs \
         WHERE job_type IN ('enrich', 'law_convert', 'traject_harvest') \
           AND status IN ('pending', 'processing') \
           AND payload->>'requested_by' = $1",
    )
    .bind(account_id.to_string())
    .fetch_one(&mut **tx)
    .await
    .map_err(internal("actieve taak-jobs tellen"))?;
    if active_count >= MAX_ACTIVE_TASK_JOBS_PER_ACCOUNT {
        return Err((
            StatusCode::TOO_MANY_REQUESTS,
            "Je hebt te veel verrijkingen tegelijk lopen; wacht tot er een paar klaar zijn."
                .to_string(),
        )
            .into());
    }
    Ok(())
}

fn internal<E: std::fmt::Display>(what: &'static str) -> impl FnOnce(E) -> (StatusCode, String) {
    move |e| {
        tracing::error!(error = %e, what, "enrich-aanvraag mislukt");
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            "Er ging iets mis bij het aanvragen van de verrijking.".to_string(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// De per-account-cap query vergelijkt `payload->>'requested_by'` (een
    /// JSON-string) met `account.id.to_string()`. Dat is alleen correct als
    /// serde een `Uuid` als dezelfde lowercase-hyphenated string serialiseert
    /// als `Uuid::to_string()` — anders telt de query altijd 0 en is de cap
    /// een no-op. Pin dat aannames hier vast.
    #[test]
    fn uuid_serializes_to_same_string_as_to_string() {
        let id = Uuid::new_v4();
        let json = serde_json::to_value(id).expect("uuid serialiseert");
        assert_eq!(json, serde_json::Value::String(id.to_string()));
    }

    #[test]
    fn normalize_bwb_id_accepts_and_uppercases_valid_ids() {
        assert_eq!(
            normalize_bwb_id("BWBR0018451").as_deref(),
            Some("BWBR0018451")
        );
        assert_eq!(
            normalize_bwb_id("  bwbr0018451 ").as_deref(),
            Some("BWBR0018451")
        );
        // Verdragen (BWBV) vallen ook onder BWB.
        assert_eq!(
            normalize_bwb_id("BWBV0001000").as_deref(),
            Some("BWBV0001000")
        );
    }

    const TWO_ARTICLES: &str = "articles:\n  - number: '1'\n  - number: '2.1'\n  - number: '2.2'\n";

    fn refusal(result: Result<PipelineRequest, HandlerError>) -> String {
        match result {
            Ok(request) => panic!("expected a refusal, got {request:?}"),
            Err(error) => format!("{error:?}"),
        }
    }

    #[test]
    fn a_check_is_asked_for_articles_that_have_a_model() {
        let law = "articles:\n  - number: '1'\n  - number: '2.1'\n    machine_readable: {}\n";
        let for_two = || PipelineRequest::for_articles(vec!["2".to_string()]);

        let request = with_recipe(for_two(), Recipe::Verify, law).unwrap();
        assert_eq!(request, for_two().with_recipe(Recipe::Verify));

        let bare = PipelineRequest::for_articles(vec!["1".to_string()]);
        assert!(refusal(with_recipe(bare, Recipe::Verify, law)).contains("nog geen model"));
        let null = law.replace("machine_readable: {}", "machine_readable: ~");
        assert!(refusal(with_recipe(for_two(), Recipe::Verify, &null)).contains("nog geen model"));
        let whole = PipelineRequest::default();
        assert!(refusal(with_recipe(whole, Recipe::Verify, law)).contains("alleen voor artikelen"));
        // Without a recipe nothing about the request changes.
        assert_eq!(
            with_recipe(PipelineRequest::default(), Recipe::Translate, law).unwrap(),
            PipelineRequest::default()
        );
    }

    #[test]
    fn a_request_for_an_article_names_the_article_and_not_its_entries() {
        let request = scoped_request(vec!["2".to_string()], TWO_ARTICLES).unwrap();

        assert_eq!(
            request,
            PipelineRequest::for_articles(vec!["2".to_string()])
        );
    }

    #[test]
    fn an_article_the_law_does_not_have_is_refused_by_name() {
        let refused = refusal(scoped_request(
            vec!["1".to_string(), "20".to_string()],
            TWO_ARTICLES,
        ));

        assert!(refused.contains("Artikel 20 staat niet"), "{refused}");
    }

    #[test]
    fn an_empty_list_of_articles_is_refused_and_not_read_as_the_whole_law() {
        let refused = refusal(scoped_request(Vec::new(), TWO_ARTICLES));

        assert!(refused.contains("geen geldig artikel"), "{refused}");
    }

    /// A regelwerk with articles `1` through `count`.
    fn law_with(count: usize) -> String {
        let entries: String = (1..=count)
            .map(|n| format!("  - number: '{n}'\n"))
            .collect();
        format!("articles:\n{entries}")
    }

    fn numbers(count: usize) -> Vec<String> {
        (1..=count).map(|n| n.to_string()).collect()
    }

    #[test]
    fn as_many_articles_as_one_request_takes_are_accepted() {
        let law = law_with(MAX_REQUEST_ARTICLES + 1);

        let request = scoped_request(numbers(MAX_REQUEST_ARTICLES), &law).unwrap();

        assert_eq!(request.scope.articles().len(), MAX_REQUEST_ARTICLES);
    }

    #[test]
    fn more_articles_than_one_request_takes_are_refused() {
        let law = law_with(MAX_REQUEST_ARTICLES + 1);

        let refused = refusal(scoped_request(numbers(MAX_REQUEST_ARTICLES + 1), &law));

        assert!(refused.contains("hoogstens"), "{refused}");
    }

    #[test]
    fn an_article_named_twice_is_asked_for_once() {
        let twice = vec!["2".to_string(), "1".to_string(), "2".to_string()];

        let request = scoped_request(twice, TWO_ARTICLES).unwrap();

        assert_eq!(
            request,
            PipelineRequest::for_articles(vec!["2".to_string(), "1".to_string()])
        );
    }

    #[test]
    fn an_overlong_article_is_refused_without_being_repeated() {
        let long = "9".repeat(MAX_ARTICLE_CHARS + 1);

        let refused = refusal(scoped_request(vec![long.clone()], TWO_ARTICLES));

        assert!(refused.contains("geen geldig artikel"), "{refused}");
        assert!(!refused.contains(&long), "{refused}");
    }

    #[test]
    fn the_readers_of_a_law_reach_the_worker_in_its_own_form() {
        use crate::traject_corpus::LawConsumer;
        use regelrecht_corpus::source_map::LawBindingKind;
        use regelrecht_pipeline::enrich_v2::stelsel::ConsumerKind;
        let found = ConsumersResult {
            consumers: vec![LawConsumer {
                law_id: "andere_wet".to_string(),
                article: "7".to_string(),
                target: "premie".to_string(),
                target_article: Some("2".to_string()),
                kind: LawBindingKind::Overrides,
            }],
            complete: true,
            skipped_count: 0,
        };

        let stelsel = stelsel_from("testwet", found);

        assert!(stelsel.complete);
        assert_eq!(
            stelsel.consumers,
            vec![Consumer {
                law_id: "andere_wet".to_string(),
                article: "7".to_string(),
                target: "premie".to_string(),
                target_article: Some("2".to_string()),
                kind: ConsumerKind::Overrides,
            }]
        );
    }

    #[test]
    fn an_incomplete_answer_stays_incomplete_on_its_way_to_the_worker() {
        let found = ConsumersResult {
            consumers: Vec::new(),
            complete: false,
            skipped_count: 0,
        };

        assert!(!stelsel_from("testwet", found).complete);
    }

    #[test]
    fn resolve_provider_defaults_when_none_is_asked_for() {
        assert_eq!(resolve_provider(None, "claude").unwrap(), "claude");
        assert_eq!(resolve_provider(Some("  "), "claude").unwrap(), "claude");
    }

    #[test]
    fn resolve_provider_takes_a_known_provider() {
        assert_eq!(
            resolve_provider(Some("opencode"), "claude").unwrap(),
            "opencode"
        );
        assert_eq!(
            resolve_provider(Some("claude"), "opencode").unwrap(),
            "claude"
        );
    }

    #[test]
    fn default_provider_prefers_the_traject_default_over_the_deployment() {
        assert_eq!(default_provider(Some("opencode"), "claude"), "opencode");
        assert_eq!(default_provider(None, "claude"), "claude");
    }

    #[test]
    fn default_provider_ignores_a_traject_default_the_pipeline_no_longer_knows() {
        assert_eq!(default_provider(Some("retired"), "claude"), "claude");
    }

    #[test]
    fn a_requested_provider_wins_over_the_traject_default() {
        let default = default_provider(Some("opencode"), "claude");
        assert_eq!(resolve_provider(Some("claude"), default).unwrap(), "claude");
        assert_eq!(resolve_provider(None, default).unwrap(), "opencode");
    }

    #[test]
    fn known_provider_takes_only_a_name_the_pipeline_knows() {
        assert_eq!(known_provider(" opencode ").unwrap(), "opencode");
        for name in ["", "vlam"] {
            let status = known_provider(name).unwrap_err().status;
            assert_eq!(status, StatusCode::BAD_REQUEST);
        }
    }

    #[test]
    fn resolve_provider_rejects_an_unknown_provider() {
        let status = resolve_provider(Some("vlam"), "claude").unwrap_err().status;
        assert_eq!(status, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn normalize_bwb_id_rejects_garbage() {
        assert!(normalize_bwb_id("").is_none());
        assert!(normalize_bwb_id("BWB").is_none());
        assert!(normalize_bwb_id("CVDR681386").is_none());
        assert!(normalize_bwb_id("BWBR00184-1").is_none());
        assert!(normalize_bwb_id("BWBR001845100000000000").is_none());
        assert!(normalize_bwb_id("wet_op_de_zorgtoeslag").is_none());
    }

    #[test]
    fn nothing_in_the_way_is_no_refusal() {
        assert_eq!(overlap_refusal(&Overlap::None, &Scope::default()), None);
    }

    #[test]
    fn a_refusal_says_what_is_running() {
        let article = Scope::Articles {
            articles: vec!["5".to_string()],
        };
        assert_eq!(
            overlap_refusal(&Overlap::WholeLaw, &article).as_deref(),
            Some("Er loopt al een verrijking van het hele regelwerk. Wacht tot die klaar is.")
        );
        assert!(
            overlap_refusal(&Overlap::WholeLaw, &Scope::default())
                .is_some_and(|m| m.contains("Het hele regelwerk verrijken kan pas"))
        );
        assert_eq!(
            overlap_refusal(&Overlap::Articles(vec!["5".to_string()]), &article).as_deref(),
            Some(
                "Er loopt al een verrijking van artikel 5. Wacht tot die klaar is, of kies een \
                 ander artikel."
            )
        );
        let three = Overlap::Articles(vec!["3".into(), "4".into(), "5".into()]);
        assert!(overlap_refusal(&three, &article).is_some_and(|m| {
            m.starts_with("Er loopt al een verrijking van de artikelen 3, 4 en 5.")
        }));
    }
}
