//! The store behind [`crate::enrich_v2::kept`]: one kept proposal per entry of
//! a regelwerk in a traject.
//!
//! The worker writes here when a run finishes, in the transaction that
//! completes the job, and whoever requests an enrichment reads here to write
//! the file the next run gets.

use uuid::Uuid;

use crate::enrich_v2::kept::KeptProposal;
use crate::error::Result;

/// Serialise the writers of what is kept for a regelwerk in a traject, until
/// the transaction ends.
///
/// Runs on different articles of one regelwerk finish side by side, and each
/// one forgets the entries it delivered and keeps the ones it put back. Two
/// such transactions touch the same rows in opposite order (one forgets 3 and
/// keeps 5, the other forgets 5 and keeps 3) and would deadlock; the loser
/// would then be retried as a whole new run. Call this first in the
/// transaction that writes here.
///
/// # Errors
///
/// Returns an error when the database refuses the lock.
pub async fn lock(conn: &mut sqlx::PgConnection, traject_id: Uuid, law_id: &str) -> Result<()> {
    sqlx::query(
        "SELECT pg_advisory_xact_lock(hashtextextended('enrich_kept:' || $1 || ':' || $2, 0))",
    )
    .bind(traject_id.to_string())
    .bind(law_id)
    .execute(conn)
    .await?;
    Ok(())
}

/// Keep `proposals` for a regelwerk in a traject. A proposal for an entry
/// that already has one replaces it: the newer run saw the newer law.
///
/// # Errors
///
/// Returns an error when the database refuses a write.
pub async fn keep(
    conn: &mut sqlx::PgConnection,
    traject_id: Uuid,
    law_id: &str,
    job_id: Uuid,
    proposals: &[KeptProposal],
) -> Result<()> {
    for kept in proposals {
        sqlx::query(
            r#"
            INSERT INTO enrich_kept_proposals
                (traject_id, law_id, article, proposed, text_digest, requested, job_id)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            ON CONFLICT (traject_id, law_id, article) DO UPDATE SET
                proposed = EXCLUDED.proposed,
                text_digest = EXCLUDED.text_digest,
                requested = EXCLUDED.requested,
                job_id = EXCLUDED.job_id,
                created_at = now()
            "#,
        )
        .bind(traject_id)
        .bind(law_id)
        .bind(&kept.article)
        .bind(&kept.proposed)
        .bind(&kept.text_digest)
        .bind(sqlx::types::Json(&kept.requested))
        .bind(job_id)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Drop what is kept for `articles`: a run delivered a proposal for them, so
/// the draft has been used or passed over.
///
/// # Errors
///
/// Returns an error when the database refuses the delete.
pub async fn forget(
    conn: &mut sqlx::PgConnection,
    traject_id: Uuid,
    law_id: &str,
    articles: &[String],
) -> Result<()> {
    if articles.is_empty() {
        return Ok(());
    }
    sqlx::query(
        "DELETE FROM enrich_kept_proposals \
         WHERE traject_id = $1 AND law_id = $2 AND article = ANY($3)",
    )
    .bind(traject_id)
    .bind(law_id)
    .bind(articles)
    .execute(conn)
    .await?;
    Ok(())
}

/// Everything kept for a regelwerk in a traject, by entry.
///
/// # Errors
///
/// Returns an error when the lookup fails in the database.
pub async fn load<'e, E>(executor: E, traject_id: Uuid, law_id: &str) -> Result<Vec<KeptProposal>>
where
    E: sqlx::PgExecutor<'e>,
{
    let rows = sqlx::query_as::<_, (String, String, String, sqlx::types::Json<Vec<String>>)>(
        "SELECT article, proposed, text_digest, requested FROM enrich_kept_proposals \
         WHERE traject_id = $1 AND law_id = $2 ORDER BY article",
    )
    .bind(traject_id)
    .bind(law_id)
    .fetch_all(executor)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(article, proposed, text_digest, requested)| KeptProposal {
            article,
            proposed,
            text_digest,
            requested: requested.0,
        })
        .collect())
}
