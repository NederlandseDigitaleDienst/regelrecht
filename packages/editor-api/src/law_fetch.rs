//! Fetching a regelwerk from wetten.overheid.nl into a traject, without a
//! language model. The harvest worker makes the text
//! ([`regelrecht_pipeline::law_fetch`]), and the editor asks how far it is
//! until it is ready; that call writes it to the traject's repository with the
//! member's own credentials. Enriching it is a request of its own
//! ([`crate::task_requests::request_enrich`]).

use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use chrono::Datelike;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;
use uuid::Uuid;

use regelrecht_pipeline::law_fetch::{self, FetchProgress, NoTextReason};

use crate::accounts::AccountRecord;
use crate::corpus_handlers::{
    create_law, created_before, require_editor_user, require_traject_corpus_with_scan_token,
    resolve_traject_documents_writer,
};
use crate::credentials::TrajectCredentials;
use crate::error::{ErrorCode, HandlerError};
use crate::favorites::get_pool;
use crate::state::AppState;
use crate::traject_laws::record_pick;
use crate::trajects::resolve_traject_ref;

#[derive(Deserialize)]
pub struct FetchLawRequest {
    pub bwb_id: String,
}

#[derive(Debug, Serialize)]
pub struct FetchLawResponse {
    pub job_id: Uuid,
}

/// How far a fetch is, for the caller to ask again or to stop.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum FetchState {
    /// In the queue.
    Waiting,
    /// The text is being downloaded and converted.
    Fetching,
    /// The regelwerk is in the traject.
    Done { law_id: String },
}

/// POST /api/trajects/{traject_ref}/corpus/fetches: ask for the text in force
/// today of a BWB law. [`finish_fetch`] says how far it is and puts it in the
/// traject.
///
/// # Errors
///
/// 400 for a malformed BWB id, 403 for a non-member, 428 when writing needs
/// the caller's GitHub link, 429 when the caller has too many fetches going,
/// and 503 without a database.
pub async fn request_fetch(
    State(state): State<AppState>,
    Extension(account): Extension<AccountRecord>,
    session: Session,
    Path(traject_ref): Path<String>,
    headers: HeaderMap,
    Json(request): Json<FetchLawRequest>,
) -> Result<(StatusCode, Json<FetchLawResponse>), HandlerError> {
    let bwb_id = normalize_bwb_id(&request.bwb_id).ok_or((
        StatusCode::BAD_REQUEST,
        "Geen geldig BWB-id (verwacht bijv. BWBR0018451).".to_string(),
    ))?;
    let traject =
        require_traject_corpus_with_scan_token(&state, &session, &account, &headers, &traject_ref)
            .await?;
    let pool = get_pool(&state)?;
    let traject_id = resolve_traject_ref(pool, &traject_ref).await?;

    // A member who still has to link GitHub hears so now, and not when the
    // text is ready.
    let writer = resolve_traject_documents_writer(&state, &traject).await?;
    let _auth = TrajectCredentials::new(&state, account.id, &headers)
        .for_write(&**writer.backend, writer.writable)
        .await?;
    drop(writer);

    let job_id = law_fetch::request(pool, traject_id, &traject_ref, &bwb_id, account.id)
        .await
        .map_err(queue_error)?
        .ok_or((
            StatusCode::TOO_MANY_REQUESTS,
            "Je haalt al te veel regelwerken tegelijk op.".to_string(),
        ))?;
    Ok((StatusCode::ACCEPTED, Json(FetchLawResponse { job_id })))
}

/// POST /api/trajects/{traject_ref}/corpus/fetches/{job_id}: 202 while the
/// fetch is going. Once the text is there, this writes it to the traject's
/// repository and answers 201 with its `law_id`. Asking once more gives the
/// same answer, for a caller that missed it.
///
/// # Errors
///
/// 403 for a non-member, 404 when the caller asked for no such fetch here, 409
/// with `law_exists` when the traject or a source it reads along with already
/// has the regelwerk, 409 without a code when another commit came in between
/// (asking again helps), 422 when there is no text to fetch, 428 when writing needs the caller's
/// GitHub link, 502 when fetching failed, and the repository's error when the
/// commit fails.
pub async fn finish_fetch(
    State(state): State<AppState>,
    Extension(account): Extension<AccountRecord>,
    session: Session,
    Path((traject_ref, job_id)): Path<(String, Uuid)>,
    headers: HeaderMap,
) -> Result<(StatusCode, Json<FetchState>), HandlerError> {
    let author = Some(require_editor_user(&session).await?);
    let pool = get_pool(&state)?;
    let traject_id = resolve_traject_ref(pool, &traject_ref).await?;
    let yaml = match law_fetch::progress(pool, job_id, traject_id, account.id)
        .await
        .map_err(queue_error)?
    {
        None => return Err(StatusCode::NOT_FOUND.into()),
        Some(FetchProgress::Waiting) => {
            return Ok((StatusCode::ACCEPTED, Json(FetchState::Waiting)));
        }
        Some(FetchProgress::Converting) => {
            return Ok((StatusCode::ACCEPTED, Json(FetchState::Fetching)));
        }
        // The answer that said so got lost.
        Some(FetchProgress::PickedUp(law_id)) => return Ok(done(law_id)),
        Some(FetchProgress::NoText(reason)) => {
            return Err((StatusCode::UNPROCESSABLE_ENTITY, no_text_message(&reason)).into());
        }
        Some(FetchProgress::Failed) => {
            return Err(HandlerError::law_fetch_failed());
        }
        Some(FetchProgress::Ready(yaml)) => yaml,
    };

    let traject =
        require_traject_corpus_with_scan_token(&state, &session, &account, &headers, &traject_ref)
            .await?;
    let created = create_law(
        &state,
        account.id,
        &headers,
        &traject,
        traject_id,
        yaml.clone(),
        |law_id| format!("Haal regelwerk {law_id} op van wetten.overheid.nl"),
        author,
    )
    .await;
    let law_id = match created {
        Ok(law) => law.law_id,
        // An earlier call may have written it and stopped before it said so.
        Err(e) if e.code == Some(ErrorCode::LawExists) => {
            created_before(&state, account.id, &headers, &traject, traject_id, &yaml)
                .await?
                .ok_or_else(|| {
                    HandlerError::law_exists(
                        "Dit regelwerk staat al in dit traject of in het centrale corpus.",
                    )
                })?
        }
        Err(e) => return Err(e),
    };
    // The regelwerk is written by now, and the diff lists it without the pick.
    if let Err(e) = record_pick(pool, traject_id, &law_id, account.id).await {
        tracing::warn!(error = %e, law_id = %law_id, "listing a fetched regelwerk failed");
    }
    forget_text(pool, job_id).await;
    Ok(done(law_id))
}

/// Why there is nothing to fetch, for the member who asked.
fn no_text_message(reason: &NoTextReason) -> String {
    match reason {
        // BWB usually has the text on the day itself, at times up to a week later.
        NoTextReason::NotYetInForce { date } => format!(
            "Deze regeling geldt vanaf {}. De tekst is op te halen vanaf die dag, soms een paar \
             dagen later.",
            dutch_date(date)
        ),
        NoTextReason::Withdrawn { date } => format!(
            "Deze regeling is ingetrokken met ingang van {} en heeft geen tekst om op te halen.",
            dutch_date(date)
        ),
        NoTextReason::Announced => {
            "Van deze regeling is nog geen tekst om op te halen.".to_string()
        }
    }
}

/// `2027-01-01` as `1 januari 2027`; anything else as it is.
fn dutch_date(iso: &str) -> String {
    const MONTHS: [&str; 12] = [
        "januari",
        "februari",
        "maart",
        "april",
        "mei",
        "juni",
        "juli",
        "augustus",
        "september",
        "oktober",
        "november",
        "december",
    ];
    let Ok(date) = iso.parse::<chrono::NaiveDate>() else {
        return iso.to_string();
    };
    let month = MONTHS
        .get(date.month0() as usize)
        .copied()
        .unwrap_or_default();
    format!("{} {month} {}", date.day(), date.year())
}

fn done(law_id: String) -> (StatusCode, Json<FetchState>) {
    (StatusCode::CREATED, Json(FetchState::Done { law_id }))
}

/// Left behind, the text goes with the weekly clean-up of job blobs.
async fn forget_text(pool: &sqlx::PgPool, job_id: Uuid) {
    if let Err(e) = law_fetch::forget_text(pool, job_id).await {
        tracing::warn!(error = %e, job_id = %job_id, "dropping a fetched text failed");
    }
}

fn queue_error(error: regelrecht_pipeline::error::PipelineError) -> HandlerError {
    tracing::error!(error = %error, "the queue for fetching laws failed");
    StatusCode::INTERNAL_SERVER_ERROR.into()
}

/// The canonical, upper-case form of a BWB id someone typed; `None` when it has
/// not the shape of one. Whether it exists is for BWB to say.
pub(crate) fn normalize_bwb_id(raw: &str) -> Option<String> {
    let id = raw.trim().to_ascii_uppercase();
    let ok = id.starts_with("BWB")
        && (6..=20).contains(&id.len())
        && id.chars().all(|c| c.is_ascii_alphanumeric());
    ok.then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_law_without_text_says_why() {
        let date = || "2027-01-01".to_string();
        for (reason, text) in [
            (
                NoTextReason::NotYetInForce { date: date() },
                "geldt vanaf 1 januari 2027",
            ),
            (
                NoTextReason::Withdrawn { date: date() },
                "ingetrokken met ingang van 1 januari 2027",
            ),
            (NoTextReason::Announced, "nog geen tekst"),
        ] {
            let message = no_text_message(&reason);
            assert!(message.contains(text), "{message}");
        }
        assert_eq!(dutch_date("onbekend"), "onbekend");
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

    #[test]
    fn normalize_bwb_id_rejects_garbage() {
        assert!(normalize_bwb_id("").is_none());
        assert!(normalize_bwb_id("BWB").is_none());
        assert!(normalize_bwb_id("CVDR681386").is_none());
        assert!(normalize_bwb_id("BWBR00184-1").is_none());
        assert!(normalize_bwb_id("BWBR001845100000000000").is_none());
        assert!(normalize_bwb_id("wet_op_de_zorgtoeslag").is_none());
    }
}
