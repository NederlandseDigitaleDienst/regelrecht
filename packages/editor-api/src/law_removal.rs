//! Taking a regelwerk out of a traject's repository again, as long as nobody
//! worked on it.
//!
//! A promoted or fetched regelwerk is a set of new files on the traject's
//! branch, so the diff counts it as changed and taking it off the list alone
//! would not remove it from "In dit traject". Its files may go when nothing is
//! lost by it: every file is on the branch only, and is either equal to the
//! file at the same path in a source the traject reads along with, or a text
//! without a model that no commit touched since it was added.

use std::collections::HashSet;
use std::path::{Path as FsPath, PathBuf};

use axum::Json;
use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use serde::Serialize;
use tower_sessions::Session;

use regelrecht_corpus::annotation_sidecar::{LegacyFallback, read_sidecar};
use regelrecht_corpus::backend::RepoBackend;
use regelrecht_corpus::error::CorpusError;
use regelrecht_pipeline::tasks::enrichment_is_pending;

use crate::accounts::AccountRecord;
use crate::corpus_handlers::{
    corpus_read_error, corpus_write_error, require_editor_user,
    require_traject_corpus_with_scan_token, resolve_own_read_token,
    resolve_traject_documents_writer,
};
use crate::credentials::TrajectCredentials;
use crate::error::HandlerError;
use crate::favorites::get_pool;
use crate::state::AppState;
use crate::traject_corpus::TrajectCorpus;
use crate::traject_laws::forget_pick;
use crate::trajects::resolve_traject_ref;

#[derive(Debug, Serialize)]
pub struct RemovalStatus {
    /// The regelwerk is in the traject's repository and [`remove`] takes it.
    pub removable: bool,
}

/// GET /api/trajects/{traject_ref}/corpus/laws/{law_id}/removable: whether
/// [`remove`] would take the regelwerk out of the traject. It says nothing
/// about an enrichment that is not finished: that passes, and [`remove`]
/// answers with the reason.
///
/// # Errors
///
/// 403 for a non-member, 428 when reading the repository needs the caller's
/// GitHub link, and the read error when a source cannot be read.
pub async fn status(
    State(state): State<AppState>,
    Extension(account): Extension<AccountRecord>,
    session: Session,
    Path((traject_ref, law_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Json<RemovalStatus>, HandlerError> {
    let traject =
        require_traject_corpus_with_scan_token(&state, &session, &account, &headers, &traject_ref)
            .await?;
    let token = resolve_own_read_token(&state, account.id, &headers, &traject).await?;
    let Some(own) = traject.corpus.backends.get(&traject.writable_own_source_id) else {
        return Ok(Json(RemovalStatus { removable: false }));
    };
    let backend = own.backend.lock().await;
    let files = removable_files(&traject, &**backend, &law_id, token.as_deref())
        .await
        .map_err(corpus_read_error("law"))?;
    drop(backend);
    Ok(Json(RemovalStatus {
        removable: files.is_some(),
    }))
}

/// DELETE /api/trajects/{traject_ref}/corpus/laws/{law_id}: delete the
/// regelwerk's files from the traject's repository and take it off the
/// traject's list.
///
/// # Errors
///
/// 409 when someone worked on the regelwerk in the traject, and with the code
/// `enrichment_pending` while an enrichment of it is not finished; 403 for a
/// non-member, 428 when writing needs the caller's GitHub link, and the
/// repository's error when a read or the commit fails.
pub async fn remove(
    State(state): State<AppState>,
    Extension(account): Extension<AccountRecord>,
    session: Session,
    Path((traject_ref, law_id)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<StatusCode, HandlerError> {
    let author = Some(require_editor_user(&session).await?);
    let traject =
        require_traject_corpus_with_scan_token(&state, &session, &account, &headers, &traject_ref)
            .await?;
    let pool = get_pool(&state)?;
    let traject_id = resolve_traject_ref(pool, &traject_ref).await?;

    let writer = resolve_traject_documents_writer(&state, &traject).await?;
    let auth = TrajectCredentials::new(&state, account.id, &headers)
        .for_write(&**writer.backend, writer.writable)
        .await?;
    let files = removable_files(&traject, &**writer.backend, &law_id, auth.read_token())
        .await
        .map_err(corpus_read_error("law"))?
        .ok_or_else(|| {
            (
                StatusCode::CONFLICT,
                "Aan dit regelwerk is in dit traject gewerkt, dus het kan er niet uit.".to_string(),
            )
        })?;
    // The proposal is about files that would be gone.
    if enrichment_is_pending(pool, traject_id, &law_id)
        .await
        .map_err(|e| {
            tracing::error!(error = %e, law_id = %law_id, "looking up enrichments failed");
            HandlerError::from(StatusCode::INTERNAL_SERVER_ERROR)
        })?
    {
        return Err(HandlerError::enrichment_pending());
    }
    // An edit can still land between the check and the commit, from GitHub or
    // another replica. This delete then fails instead of taking the edit along.
    for file in &files {
        writer
            .backend
            .delete_file_as_read(file)
            .await
            .map_err(corpus_write_error("law"))?;
    }
    let persisted = writer
        .backend
        .persist(
            &auth.into_write_context(format!("Haal regelwerk {law_id} uit het traject"), author),
        )
        .await;
    drop(writer);
    // Also after a failed commit: the GitHub backend commits per file, so some
    // may be gone.
    state.trajects.invalidate(traject_id).await;
    persisted.map_err(corpus_write_error("law"))?;

    // The files are gone by now, so a failure here must not answer an error:
    // the regelwerk can still be taken off the list the ordinary way.
    if let Err(e) = forget_pick(pool, traject_id, &law_id).await {
        tracing::warn!(error = %e, law_id = %law_id, "taking a removed copy off the list failed");
    }
    Ok(StatusCode::NO_CONTENT)
}

/// The files of `law_id` in the traject's own repository, in the order to
/// delete them; `None` when deleting them would lose work.
///
/// `own` is the locked backend of the traject's own source. The other sources
/// are locked one at a time while it is held, the one legal order.
async fn removable_files(
    traject: &TrajectCorpus,
    own: &dyn RepoBackend,
    law_id: &str,
    token: Option<&str>,
) -> Result<Option<Vec<PathBuf>>, CorpusError> {
    let Some(law_dir) = own_law_dir(traject, law_id) else {
        return Ok(None);
    };
    let mut files: Vec<PathBuf> = own
        .list_files_recursive_with_token(&law_dir, None, token)
        .await?
        .into_iter()
        .map(|entry| law_dir.join(entry.relative_path))
        .collect();
    if files.is_empty() {
        return Ok(None);
    }
    if let Some(added) = own.added_files_with_token(token).await? {
        let added: HashSet<PathBuf> = added.into_iter().map(PathBuf::from).collect();
        if !files.iter().all(|file| added.contains(file)) {
            return Ok(None);
        }
    }
    // A promote copies no notes, so notes here were written in the traject.
    if read_sidecar(own, law_id, token, LegacyFallback::Read)
        .await?
        .is_some()
    {
        return Ok(None);
    }
    for file in &files {
        let Some(content) = own.read_file_with_token(file, token).await? else {
            return Ok(None);
        };
        if !is_in_another_source(traject, file, &content).await?
            && !is_untouched_text(own, file, &content, token).await?
        {
            return Ok(None);
        }
    }
    // The versions last: when a commit fails halfway, the regelwerk is still
    // there to try again on.
    files.sort_by_key(|file| file.extension().is_some_and(|ext| ext == "yaml"));
    Ok(Some(files))
}

/// The directory in the traject's own source that holds `law_id` and nothing
/// else, or `None` when there is no such directory.
fn own_law_dir(traject: &TrajectCorpus, law_id: &str) -> Option<PathBuf> {
    let own_versions = || {
        traject
            .corpus
            .source_map
            .all_versions()
            .filter(|law| law.source_id == traject.writable_own_source_id)
    };
    let mut dirs = own_versions()
        .filter(|law| law.law_id == law_id)
        .map(|law| FsPath::new(&law.relative_path).parent());
    let dir = dirs.next()??;
    let one_dir = dirs.all(|other| other == Some(dir));
    let shared = own_versions()
        .any(|law| law.law_id != law_id && FsPath::new(&law.relative_path).starts_with(dir));
    (one_dir && !shared && dir.file_name().is_some()).then(|| dir.to_path_buf())
}

/// Whether `file` is a regelwerk without a model, as it was when it was added.
/// An approved proposal for a new regelwerk is one commit too, but its model is
/// work someone reviewed.
///
/// `content` must be what `own` last read of the file.
async fn is_untouched_text(
    own: &dyn RepoBackend,
    file: &FsPath,
    content: &str,
    token: Option<&str>,
) -> Result<bool, CorpusError> {
    let is_law = file.extension().is_some_and(|ext| ext == "yaml");
    Ok(is_law && is_text_without_model(content) && own.is_as_added_with_token(file, token).await?)
}

/// Whether `yaml` is a regelwerk in which no article has a model. A file that
/// cannot be read as one may hold a model, so it is not.
fn is_text_without_model(yaml: &str) -> bool {
    let Ok(doc) = serde_yaml_ng::from_str::<serde_yaml_ng::Value>(yaml) else {
        return false;
    };
    doc.get("articles")
        .and_then(serde_yaml_ng::Value::as_sequence)
        .is_some_and(|articles| {
            articles.iter().all(|article| {
                // `machine_readable: ~` is a key without a model.
                article
                    .get("machine_readable")
                    .is_none_or(serde_yaml_ng::Value::is_null)
            })
        })
}

/// Whether a source other than the traject's own has `content` at `file`.
async fn is_in_another_source(
    traject: &TrajectCorpus,
    file: &FsPath,
    content: &str,
) -> Result<bool, CorpusError> {
    for (source_id, entry) in &traject.corpus.backends {
        if *source_id == traject.writable_own_source_id {
            continue;
        }
        let found = entry.backend.lock().await.read_file(file).await?;
        if found.as_deref() == Some(content) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_readable_regelwerk_counts_as_a_text_without_a_model() {
        for text in [
            "articles:\n  - number: '1'\n    text: Tekst.\n",
            "articles:\n  - number: '1'\n    machine_readable: ~\n",
        ] {
            assert!(is_text_without_model(text), "{text}");
        }
        for other in [
            "articles:\n  - number: '1'\n    machine_readable: {}\n",
            "articles:\n  - text: Zonder nummer.\n    machine_readable: {}\n",
            "articles:\n  - number: '1'\n    number: '1'\n",
            "articles: [\n",
            "notes: []\n",
            "",
        ] {
            assert!(!is_text_without_model(other), "{other}");
        }
    }
}
