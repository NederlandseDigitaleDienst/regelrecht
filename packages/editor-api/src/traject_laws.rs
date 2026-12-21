//! The regelwerken the members of a traject picked to work on.
//!
//! One list per traject, shared by its members. The sidebar section "In dit
//! traject" shows it together with the regelwerken changed on the traject's
//! branch (`corpus/changed-laws`), so the list only has to hold what the diff
//! does not: a regelwerk nobody has edited yet, or one whose edits were undone.
//! Taking a regelwerk off the list never touches its files; removing an
//! unedited copy from the traject's repository is [`crate::unedited_copy`].

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use sqlx::PgExecutor;
use uuid::Uuid;

use crate::accounts::AccountRecord;
use crate::error::HandlerError;
use crate::favorites::{get_pool, scope_traject, validate_law_id};
use crate::state::AppState;

/// Most regelwerken one traject's list holds; the list endpoint returns at
/// most this many too.
const MAX_TRAJECT_LAWS: i64 = 1000;

/// Put `law_id` on the list of `traject_id`. Returns whether a row was added:
/// `false` when it was already on the list or the list is full.
///
/// Takes an executor so a caller can record the pick inside its own
/// transaction.
///
/// # Errors
///
/// The database error, when the insert fails.
pub(crate) async fn record_pick<'e>(
    executor: impl PgExecutor<'e>,
    traject_id: Uuid,
    law_id: &str,
    added_by: Uuid,
) -> sqlx::Result<bool> {
    let result = sqlx::query(
        "INSERT INTO traject_laws (traject_id, law_id, added_by) \
         SELECT $1, $2, $3 \
         WHERE (SELECT count(*) FROM traject_laws WHERE traject_id = $1) < $4 \
         ON CONFLICT DO NOTHING",
    )
    .bind(traject_id)
    .bind(law_id)
    .bind(added_by)
    .bind(MAX_TRAJECT_LAWS)
    .execute(executor)
    .await?;
    Ok(result.rows_affected() > 0)
}

/// Take `law_id` off the list of `traject_id`; nothing happens when it is not
/// on it.
///
/// # Errors
///
/// The database error, when the delete fails.
pub(crate) async fn forget_pick<'e>(
    executor: impl PgExecutor<'e>,
    traject_id: Uuid,
    law_id: &str,
) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM traject_laws WHERE traject_id = $1 AND law_id = $2")
        .bind(traject_id)
        .bind(law_id)
        .execute(executor)
        .await?;
    Ok(())
}

fn db_error(what: &'static str) -> impl FnOnce(sqlx::Error) -> StatusCode {
    move |e| {
        tracing::error!(error = %e, what, "traject law list query failed");
        StatusCode::INTERNAL_SERVER_ERROR
    }
}

/// GET /api/trajects/{traject_ref}/laws — the picked law ids, oldest first.
///
/// # Errors
///
/// 403 for a non-member, 503 without a database, and whatever resolving the
/// traject answers.
pub async fn list(
    State(state): State<AppState>,
    axum::Extension(account): axum::Extension<AccountRecord>,
    Path(traject_ref): Path<String>,
) -> Result<Json<Vec<String>>, HandlerError> {
    let traject_id = scope_traject(&state, &account, &traject_ref).await?;
    let rows: Vec<(String,)> = sqlx::query_as(
        "SELECT law_id FROM traject_laws WHERE traject_id = $1 \
         ORDER BY added_at, law_id LIMIT $2",
    )
    .bind(traject_id)
    .bind(MAX_TRAJECT_LAWS)
    .fetch_all(get_pool(&state)?)
    .await
    .map_err(db_error("list"))?;
    Ok(Json(rows.into_iter().map(|(id,)| id).collect()))
}

/// PUT /api/trajects/{traject_ref}/laws/{law_id} — put a regelwerk on the
/// list. 201 when added, 204 when it was there already, 409 when the list is
/// full.
///
/// # Errors
///
/// 400 for a malformed id, 403 for a non-member, 409 for a full list, 503
/// without a database.
pub async fn add(
    State(state): State<AppState>,
    axum::Extension(account): axum::Extension<AccountRecord>,
    Path((traject_ref, law_id)): Path<(String, String)>,
) -> Result<StatusCode, HandlerError> {
    validate_law_id(&law_id)?;
    let traject_id = scope_traject(&state, &account, &traject_ref).await?;
    let pool = get_pool(&state)?;
    if record_pick(pool, traject_id, &law_id, account.id)
        .await
        .map_err(db_error("add"))?
    {
        return Ok(StatusCode::CREATED);
    }
    let (exists,): (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM traject_laws WHERE traject_id = $1 AND law_id = $2)",
    )
    .bind(traject_id)
    .bind(&law_id)
    .fetch_one(pool)
    .await
    .map_err(db_error("check"))?;
    if exists {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(StatusCode::CONFLICT.into())
    }
}

/// DELETE /api/trajects/{traject_ref}/laws/{law_id} — take a regelwerk off the
/// list. Its files stay as they are; a regelwerk with changes stays in the
/// section through the diff.
///
/// # Errors
///
/// 400 for a malformed id, 403 for a non-member, 503 without a database.
pub async fn remove(
    State(state): State<AppState>,
    axum::Extension(account): axum::Extension<AccountRecord>,
    Path((traject_ref, law_id)): Path<(String, String)>,
) -> Result<StatusCode, HandlerError> {
    validate_law_id(&law_id)?;
    let traject_id = scope_traject(&state, &account, &traject_ref).await?;
    forget_pick(get_pool(&state)?, traject_id, &law_id)
        .await
        .map_err(db_error("remove"))?;
    Ok(StatusCode::NO_CONTENT)
}
