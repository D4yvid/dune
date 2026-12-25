//! The HTTP and WebSocket server behind `dune serve`.

mod commands;
mod connections;
mod http;
mod limits;
mod session;
mod slots;
mod ws;

use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use axum::Router;
use axum::middleware;
use axum::routing::{get, post};
use dune_store::{Reader, Store, StoreError, owner};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use crate::agents::{SessionManager, Spawner};
use crate::auth;
use crate::config::{ServerConfig, create_data_dir, database_path};
use crate::fixtures::{Fixtures, spawn_script};
use crate::hub::Hub;
use crate::limits::{FailureLimiter, KeyedBuckets, PasswordGate, Rate, TrustedProxies};
use crate::owner_env;
use connections::Connections;
use session::Keepalive;
use slots::{GoAwayOnDrop, Slots};

/// How long shutdown waits for sessions to finish their close handshakes.
const DRAIN_LIMIT: Duration = Duration::from_secs(3);

/// State shared by every request and connection.
pub(crate) struct AppState {
    pub store: Store,
    pub hub: Hub,
    pub login_failures: FailureLimiter,
    pub token_failures: FailureLimiter,
    pub http_buckets: KeyedBuckets,
    pub password_gate: PasswordGate,
    pub trusted_proxies: TrustedProxies,
    pub ipv6_prefix: u8,
    pub ws_commands: Rate,
    pub connections: Connections,
    pub slots: Slots,
    pub max_device_sessions: u32,
    pub keepalive: Keepalive,
    pub fixtures: Option<Fixtures>,
    pub allowed_origins: Vec<String>,
    pub insecure_http: bool,
    pub spawner: Option<Arc<dyn Spawner>>,
    pub sessions: Arc<SessionManager>,
}

pub(crate) type SharedState = Arc<AppState>;
pub(crate) use commands::{Failure, NOT_YET};

impl AppState {
    /// Runs `f` on a new read connection on the blocking pool, so SQLite
    /// never stalls an async worker.
    pub(crate) async fn read<T, F>(self: &Arc<Self>, f: F) -> anyhow::Result<T>
    where
        F: FnOnce(&Reader) -> Result<T, StoreError> + Send + 'static,
        T: Send + 'static,
    {
        let state = Arc::clone(self);
        let result =
            tokio::task::spawn_blocking(move || state.store.reader().and_then(|r| f(&r))).await?;

        Ok(result?)
    }
}

/// A bound server: its address, its event hub and the future that serves.
pub struct Bound<F> {
    pub addr: SocketAddr,
    pub hub: Hub,
    /// The live session tasks.
    pub sessions: Arc<SessionManager>,
    pub serve: F,
}

/// Opens the store, binds the listener and returns the bound address with
/// the future that serves until the process ends.
pub async fn bind(
    config: ServerConfig,
) -> anyhow::Result<(SocketAddr, impl Future<Output = anyhow::Result<()>>)> {
    let bound = start(config, std::future::pending()).await?;

    Ok((bound.addr, bound.serve))
}

/// Serves until `shutdown` resolves, then stops accepting and drains.
pub async fn run(
    config: ServerConfig,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    let bound = start(config, shutdown).await?;

    tracing::info!(addr = %bound.addr, "dune is listening");

    bound.serve.await
}

/// Opens the store and binds the listener; the returned future serves until
/// `shutdown` resolves. Dropping it unpolled stops the fixtures script.
pub async fn start(
    config: ServerConfig,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<Bound<impl Future<Output = anyhow::Result<()>>>> {
    let state = open_state(&config).await?;

    let listener = TcpListener::bind(config.listen)
        .await
        .with_context(|| format!("cannot listen on {}", config.listen))?;

    let addr = listener.local_addr()?;
    let hub = state.hub.clone();
    let sessions = Arc::clone(&state.sessions);
    let slots = state.slots.clone();
    // Created here, not in `serve`: dropping `serve` unpolled stops it too.
    let script = state
        .fixtures
        .clone()
        .map(|fixtures| AbortOnDrop(spawn_script(hub.clone(), fixtures, config.fixtures_tick)));

    let app = router(state).into_make_service_with_connect_info::<SocketAddr>();
    let stop = {
        let slots = slots.clone();

        async move {
            shutdown.await;
            slots.go_away();
        }
    };

    let serve = async move {
        let _script = script;
        let _going_away = GoAwayOnDrop(slots.clone());

        axum::serve(listener, app)
            .with_graceful_shutdown(stop)
            .await
            .context("server failed")?;
        // Sessions were told to close (1001); give them time to finish.
        slots.drain(DRAIN_LIMIT).await;

        Ok(())
    };

    Ok(Bound {
        addr,
        hub,
        sessions,
        serve,
    })
}

struct AbortOnDrop(JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

async fn open_state(config: &ServerConfig) -> anyhow::Result<SharedState> {
    let data_dir = config.data_dir.clone();
    // Creating the directory and opening the store (migrations, backup) block.
    let store = tokio::task::spawn_blocking(move || -> anyhow::Result<Store> {
        create_data_dir(&data_dir)
            .with_context(|| format!("cannot create data directory {}", data_dir.display()))?;

        Ok(Store::open(&database_path(&data_dir))?)
    })
    .await??;

    release_reservations(&store).await?;

    let has_owner = settle_owner(&store, config.owner_password.as_deref()).await?;

    if !has_owner {
        // Logins without an owner verify against this hash (constant time).
        tokio::task::spawn_blocking(auth::prepare_no_owner_hash);
        tracing::warn!(
            "no owner password is set; logins fail until `dune owner set-password` runs"
        );
    }

    warn_about_modes(config);
    let limits = &config.limits;

    Ok(Arc::new(AppState {
        store,
        hub: Hub::new(limits.resume_ring, auth::generate_run_id()?),
        login_failures: FailureLimiter::new(limits.login_failures),
        token_failures: FailureLimiter::new(limits.ws_token_failures),
        http_buckets: KeyedBuckets::new(limits.http),
        password_gate: PasswordGate::new(limits.password_checks, limits.password_wait),
        trusted_proxies: limits.trusted_proxies.clone(),
        ipv6_prefix: limits.ipv6_prefix,
        ws_commands: limits.ws_commands,
        connections: Connections::default(),
        slots: Slots::new(limits.max_sessions),
        max_device_sessions: limits.max_device_sessions,
        keepalive: Keepalive {
            hello_timeout: limits.hello_timeout,
            ping_interval: limits.ws_ping_interval,
            missed_pongs: limits.ws_missed_pongs,
        },
        fixtures: config.fixtures.then(Fixtures::v9),
        allowed_origins: config.allowed_origins.clone(),
        insecure_http: config.insecure_http,
        spawner: config.spawner.clone(),
        sessions: Arc::new(SessionManager::new(config.sessions)),
    }))
}

/// Deletes project names reserved by a run that died before making their folders.
async fn release_reservations(store: &Store) -> anyhow::Result<()> {
    let swept = store
        .write(dune_store::projects::delete_pending_projects)
        .await?;

    if swept > 0 {
        tracing::warn!(swept, "released project names reserved by an earlier run");
    }

    Ok(())
}

/// Applies the environment password, if any, then reports whether an owner
/// exists. In this order an owner set from the environment counts, so the
/// no-owner hash is only prepared when there is still no owner.
async fn settle_owner(store: &Store, password: Option<&str>) -> anyhow::Result<bool> {
    if let Some(password) = password {
        owner_env::apply(store, password).await?;
    }

    let hash = store.write(|tx| owner::password_hash(tx)).await?;

    Ok(hash.is_some())
}

fn warn_about_modes(config: &ServerConfig) {
    if config.fixtures {
        tracing::warn!("--fixtures: serving fake data; nothing here is real");
    }

    if config.insecure_http {
        tracing::warn!(
            "--insecure-http: the device cookie is sent without `Secure`; \
             use this only on a trusted private network"
        );
    }
}

fn router(state: SharedState) -> Router {
    Router::new()
        .route("/v1/health", get(http::health))
        .route("/v1/auth/login", post(http::login))
        .route("/v1/ws", get(ws::upgrade))
        .layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            limits::http_rate_limit,
        ))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_store() -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(&database_path(dir.path())).unwrap();

        (dir, store)
    }

    #[tokio::test]
    async fn an_environment_password_counts_as_an_owner_at_start() {
        let (_dir, store) = empty_store();

        assert!(settle_owner(&store, Some("env password")).await.unwrap());
    }

    #[tokio::test]
    async fn without_a_password_an_empty_store_has_no_owner() {
        let (_dir, store) = empty_store();

        assert!(!settle_owner(&store, None).await.unwrap());
    }
}
