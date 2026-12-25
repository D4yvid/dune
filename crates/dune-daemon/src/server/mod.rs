//! The HTTP and WebSocket server behind `dune serve`.

mod commands;
mod connections;
mod http;
mod limits;
mod session;
mod ws;

use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Context;
use axum::Router;
use axum::middleware;
use axum::routing::{get, post};
use dune_store::{Store, owner};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use crate::auth;
use crate::config::{ServerConfig, create_data_dir, database_path};
use crate::fixtures::{Fixtures, spawn_script};
use crate::hub::{DEFAULT_RING, Hub};
use crate::limits::{FailureLimiter, KeyedBuckets, PasswordGate, Rate, TrustedProxies};
use crate::owner_env;
use connections::Connections;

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
    pub fixtures: Option<Fixtures>,
    pub allowed_origins: Vec<String>,
    pub insecure_http: bool,
}

pub(crate) type SharedState = Arc<AppState>;

/// Opens the store, binds the listener and returns the bound address with
/// the future that serves until the process ends.
pub async fn bind(
    config: ServerConfig,
) -> anyhow::Result<(SocketAddr, impl Future<Output = anyhow::Result<()>>)> {
    bind_with_shutdown(config, std::future::pending()).await
}

/// Serves until `shutdown` resolves, then stops accepting and drains.
pub async fn run(
    config: ServerConfig,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<()> {
    let (addr, serve) = bind_with_shutdown(config, shutdown).await?;

    tracing::info!(%addr, "dune is listening");

    serve.await
}

async fn bind_with_shutdown(
    config: ServerConfig,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> anyhow::Result<(SocketAddr, impl Future<Output = anyhow::Result<()>>)> {
    let state = open_state(&config)?;

    if let Some(password) = &config.owner_password {
        owner_env::apply(&state.store, password).await?;
    }

    let listener = TcpListener::bind(config.listen)
        .await
        .with_context(|| format!("cannot listen on {}", config.listen))?;
    let addr = listener.local_addr()?;
    let script = state
        .fixtures
        .clone()
        .map(|fixtures| spawn_script(state.hub.clone(), fixtures, config.fixtures_tick));
    let app = router(state).into_make_service_with_connect_info::<SocketAddr>();
    let serve = async move {
        // Stops the fixtures script when the server ends or is dropped.
        let _script = script.map(AbortOnDrop);

        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown)
            .await
            .context("server failed")
    };

    Ok((addr, serve))
}

struct AbortOnDrop(JoinHandle<()>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn open_state(config: &ServerConfig) -> anyhow::Result<SharedState> {
    create_data_dir(&config.data_dir)
        .with_context(|| format!("cannot create data directory {}", config.data_dir.display()))?;
    let store = Store::open(&database_path(&config.data_dir))?;
    let reader = store.reader()?;
    let has_owner = owner::password_hash(&reader)?.is_some();

    drop(reader);

    if !has_owner && config.owner_password.is_none() {
        tracing::warn!(
            "no owner password is set; logins fail until `dune owner set-password` runs"
        );
    }

    warn_about_modes(config);
    let limits = &config.limits;

    Ok(Arc::new(AppState {
        store,
        hub: Hub::new(DEFAULT_RING, auth::generate_run_id()?),
        login_failures: FailureLimiter::new(limits.login_failures),
        token_failures: FailureLimiter::new(limits.ws_token_failures),
        http_buckets: KeyedBuckets::new(limits.http),
        password_gate: PasswordGate::new(limits.password_checks, limits.password_wait),
        trusted_proxies: limits.trusted_proxies.clone(),
        ipv6_prefix: limits.ipv6_prefix,
        ws_commands: limits.ws_commands,
        connections: Connections::default(),
        fixtures: config.fixtures.then(Fixtures::v9),
        allowed_origins: config.allowed_origins.clone(),
        insecure_http: config.insecure_http,
    }))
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
