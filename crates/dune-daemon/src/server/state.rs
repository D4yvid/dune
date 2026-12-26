//! The state shared by every request and connection, and how it opens.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use dune_launcher::EngineSlot;
use dune_store::{Reader, Store, StoreError};

use super::connections::Connections;
use super::session::Keepalive;
use super::slots::Slots;
use super::startup::{release_reservations, settle_owner, warn_about_modes};
use crate::agents::init::InitLocks;
use crate::agents::{EnvLocks, SessionManager, Spawner};
use crate::auth;
use crate::config::{ServerConfig, ServiceConfig, create_data_dir, database_path};
use crate::fixtures::Fixtures;
use crate::hub::Hub;
use crate::limits::{FailureLimiter, KeyedBuckets, PasswordGate, Rate, TrustedProxies};
use crate::quota::QuotaBook;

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
    pub services: ServiceConfig,
    /// Where the MCP socket is (or would be): the configured path, else in the data directory.
    pub mcp_socket: PathBuf,
    /// The accounts' limits and sleeps.
    pub quota: QuotaBook,
    /// One engine operation runs at a time.
    pub engine_slot: EngineSlot,
    /// One build or remove of a project's env link at a time.
    pub env_locks: EnvLocks,
    /// The `/init` runs' locks.
    pub init: InitLocks,
}

pub(crate) type SharedState = Arc<AppState>;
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

pub(super) async fn open_state(config: &ServerConfig) -> anyhow::Result<SharedState> {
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
        services: config.services.clone(),
        mcp_socket: config.services.socket_path(&config.data_dir),
        quota: QuotaBook::default(),
        engine_slot: EngineSlot::default(),
        env_locks: EnvLocks::default(),
        init: InitLocks::default(),
    }))
}
