//! The sessions: where they live (in memory, or in the table
//! `regelhet.sessions` beside the chronicles in Postgres), how long they
//! last, and the mark of the surface each was made on, so that an instance
//! reads a session of another surface as no session at all
//! ([`SurfaceSessions`]).

use std::collections::BTreeSet;
use std::time::Duration;

use async_trait::async_trait;
use axum::Router;
use regelrecht_auth::SESSION_KEY_ROLES;
use serde_json::{Value, json};
use sqlx::PgPool;
use tower_sessions::cookie::time::Duration as CookieDuration;
use tower_sessions::session::{Id, Record};
use tower_sessions::{ExpiredDeletion, Expiry, SessionManagerLayer, SessionStore, session_store};

use crate::app::StartupError;
use crate::store::postgres::{MIGRATION_LOCK_KEY, SCHEMA};
use crate::surface::Surface;

/// The key in a session's data under which it carries its surface.
pub const SESSION_KEY_SURFACE: &str = "regelhet.surface";

/// The table the sessions live in, in the schema of the store.
pub const SESSION_TABLE: &str = "sessions";

/// A session store that marks every session with the surface it was made
/// on, and gives no session back that carries another mark or none.
/// With this a cookie taken from one side is no session on the other,
/// whatever roles it holds, also when the two sides share a session store.
///
/// It also stores in a session only the roles its surface admits
/// ([`Surface::admitted_roles`]), whatever the login or a refresh of the
/// token wrote: a stored session on the instance for citizens never holds
/// an employee's role. A refresh writes the token's roles into the live
/// session first, so the response of that one request may still show them
/// (`/auth/status`); what a request may do is decided by the principal,
/// which filters once more when it reads the session.
#[derive(Debug, Clone)]
pub struct SurfaceSessions<S> {
    inner: S,
    surface: Surface,
}

impl<S> SurfaceSessions<S> {
    /// The sessions of `inner` that belong to `surface`.
    pub fn new(inner: S, surface: Surface) -> Self {
        Self { inner, surface }
    }

    /// Mark `record` with the surface, and keep only the roles it admits.
    fn mark(&self, record: &mut Record) {
        record
            .data
            .insert(SESSION_KEY_SURFACE.into(), Value::from(self.surface.name()));
        if let Some(roles) = record.data.get_mut(SESSION_KEY_ROLES) {
            let held: BTreeSet<String> = roles
                .as_array()
                .map(|r| {
                    r.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            *roles = json!(self.surface.admitted_roles(held));
        }
    }

    fn is_ours(&self, record: &Record) -> bool {
        record.data.get(SESSION_KEY_SURFACE).and_then(Value::as_str) == Some(self.surface.name())
    }
}

#[async_trait]
impl<S: SessionStore + Clone> SessionStore for SurfaceSessions<S> {
    async fn create(&self, record: &mut Record) -> session_store::Result<()> {
        self.mark(record);
        self.inner.create(record).await
    }

    /// The session layer saves only a session it created or loaded, and
    /// [`SurfaceSessions::load`] gives none of another surface, so a save
    /// never reaches a session of another surface.
    async fn save(&self, record: &Record) -> session_store::Result<()> {
        let mut record = record.clone();
        self.mark(&mut record);
        self.inner.save(&record).await
    }

    async fn load(&self, id: &Id) -> session_store::Result<Option<Record>> {
        let record = self.inner.load(id).await?;
        Ok(record.filter(|r| {
            let ours = self.is_ours(r);
            if !ours {
                tracing::warn!(surface = %self.surface, "a session of another surface was offered");
            }
            ours
        }))
    }

    async fn delete(&self, id: &Id) -> session_store::Result<()> {
        // Only a session of this surface may be ended from here.
        match self.inner.load(id).await? {
            Some(r) if self.is_ours(&r) => self.inner.delete(id).await,
            _ => Ok(()),
        }
    }
}

/// How long a session lasts without a request, as the editor's.
const SESSION_INACTIVITY_HOURS: i64 = 8;

/// How often expired sessions are removed from Postgres.
const SESSION_CLEANUP_INTERVAL: Duration = Duration::from_secs(60);

/// `app` with its sessions in `store`, under the cookie of `surface` and
/// marked with it. The cookie goes only to `path`, the path the server is
/// mounted under, so the other apps on the same host never see it.
///
/// The cookie is always `Secure`. Behind the poc portal the server sees
/// plain HTTP while the browser is on HTTPS, so it cannot tell from its own
/// requests. Chrome and Firefox keep a `Secure` cookie on
/// `http://localhost` too, where a developer runs it.
pub(crate) fn with_sessions<St: SessionStore + Clone>(
    app: Router,
    store: St,
    surface: Surface,
    path: &str,
) -> Router {
    let layer = SessionManagerLayer::new(SurfaceSessions::new(store, surface))
        .with_name(surface.session_cookie())
        .with_expiry(Expiry::OnInactivity(CookieDuration::hours(
            SESSION_INACTIVITY_HOURS,
        )))
        .with_same_site(tower_sessions::cookie::SameSite::Lax)
        .with_http_only(true)
        .with_secure(true)
        .with_path(path.to_owned());
    app.layer(layer)
}

/// The session store in the table [`SESSION_TABLE`] of the schema
/// [`SCHEMA`], made if it is not there, with a task that removes expired
/// sessions. The table is made under the advisory lock of the schema's
/// migrations, so two instances that start at once on a new database do not
/// both make it.
///
/// # Errors
///
/// [`StartupError::Sessions`] when the table cannot be made.
pub(crate) async fn postgres_sessions(
    pool: PgPool,
) -> Result<tower_sessions_sqlx_store::PostgresStore, StartupError> {
    let store = tower_sessions_sqlx_store::PostgresStore::new(pool.clone())
        .with_schema_name(SCHEMA)
        .and_then(|s| s.with_table_name(SESSION_TABLE))
        .map_err(StartupError::Sessions)?;
    migrate_sessions(&pool, &store)
        .await
        .map_err(StartupError::Sessions)?;
    let cleaner = store.clone();
    tokio::spawn(async move {
        if let Err(e) = cleaner
            .continuously_delete_expired(SESSION_CLEANUP_INTERVAL)
            .await
        {
            tracing::error!(error = %e, "removing expired sessions stopped");
        }
    });
    Ok(store)
}

/// Make the sessions table of `store`, holding the migrations' advisory
/// lock on a connection of `pool` while it does.
async fn migrate_sessions(
    pool: &PgPool,
    store: &tower_sessions_sqlx_store::PostgresStore,
) -> Result<(), String> {
    let mut conn = pool.acquire().await.map_err(|e| e.to_string())?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(MIGRATION_LOCK_KEY)
        .execute(&mut *conn)
        .await
        .map_err(|e| e.to_string())?;
    let migrated = store.migrate().await.map_err(|e| e.to_string());
    let unlocked = sqlx::query("SELECT pg_advisory_unlock($1)")
        .bind(MIGRATION_LOCK_KEY)
        .execute(&mut *conn)
        .await;
    if let Err(e) = unlocked {
        // A connection that may still hold the lock goes back to no pool:
        // closing it ends its session, and the lock with it.
        if let Err(close) = conn.close().await {
            tracing::warn!(error = %close, "closing the connection that held the migration lock");
        }
        return Err(match migrated {
            Ok(()) => format!("releasing the migration lock: {e}"),
            Err(m) => format!("{m}; releasing the migration lock: {e}"),
        });
    }
    migrated
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::access::CITIZEN;

    fn record(id: i128) -> Record {
        Record {
            id: Id(id),
            data: std::collections::HashMap::new(),
            expiry_date: tower_sessions::cookie::time::OffsetDateTime::now_utc()
                + tower_sessions::cookie::time::Duration::hours(1),
        }
    }

    #[tokio::test]
    async fn a_session_keeps_only_the_roles_its_surface_admits() {
        let shared = tower_sessions_memory_store::MemoryStore::default();
        let citizens = SurfaceSessions::new(shared.clone(), Surface::Citizen);
        let mut r = record(3);
        r.data.insert(
            SESSION_KEY_ROLES.into(),
            json!([CITIZEN, "regelhet-admin", "regelhet-beslisser"]),
        );
        citizens.create(&mut r).await.unwrap();
        let stored = shared.load(&r.id).await.unwrap().unwrap();
        assert_eq!(stored.data[SESSION_KEY_ROLES], json!([CITIZEN]));
        // A refresh that writes the token's roles again is filtered as well.
        r.data
            .insert(SESSION_KEY_ROLES.into(), json!([CITIZEN, "regelhet-admin"]));
        citizens.save(&r).await.unwrap();
        let stored = shared.load(&r.id).await.unwrap().unwrap();
        assert_eq!(stored.data[SESSION_KEY_ROLES], json!([CITIZEN]));
    }

    #[tokio::test]
    async fn a_session_of_one_surface_is_no_session_on_another() {
        let shared = tower_sessions_memory_store::MemoryStore::default();
        let citizens = SurfaceSessions::new(shared.clone(), Surface::Citizen);
        let backoffice = SurfaceSessions::new(shared.clone(), Surface::Backoffice);
        let mut r = record(1);
        r.data
            .insert(SESSION_KEY_ROLES.into(), json!(["regelhet-admin"]));
        backoffice.create(&mut r).await.unwrap();
        let id = r.id;
        assert!(backoffice.load(&id).await.unwrap().is_some());
        assert_eq!(citizens.load(&id).await.unwrap(), None);
        // The other side cannot end it.
        citizens.delete(&id).await.unwrap();
        assert!(backoffice.load(&id).await.unwrap().is_some());
        // A session without a mark, as made before the split, is none either.
        let unmarked = record(2);
        shared.save(&unmarked).await.unwrap();
        assert_eq!(backoffice.load(&unmarked.id).await.unwrap(), None);
    }
}
