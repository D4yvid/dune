//! The HTTP and WebSocket server behind `dune serve`.

mod commands;
mod connections;
mod http;
mod limits;
mod services;
mod session;
mod slots;
mod startup;
mod state;
mod web;
mod web_policy;
mod whoami;
mod ws;

use std::future::Future;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use axum::Router;
use axum::middleware;
use axum::routing::{any, get, post};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

use crate::agents::SessionManager;
use crate::config::ServerConfig;
use crate::fixtures::spawn_script;
use crate::hub::Hub;
use slots::GoAwayOnDrop;
use state::open_state;

/// How long shutdown waits for sessions to finish their close handshakes.
const DRAIN_LIMIT: Duration = Duration::from_secs(3);

pub(crate) use commands::{Failure, NOT_YET};
pub(crate) use state::{AppState, SharedState};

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

    if let Some(dir) = &config.services.web_dir {
        web::check_dir(dir).await?;
    }

    // Bound before the sessions reattach, so an agent that starts at once finds the socket.
    let background = services::start(&state)?;

    // Sessions whose holders outlived the last run go on where they were.
    tokio::spawn(crate::agents::reattach_all(Arc::clone(&state)));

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

    // Kept until the sessions have saved, so their tasks can still reach the store.
    let keep = Arc::clone(&state);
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
        let _background = background;
        let _going_away = GoAwayOnDrop(slots.clone());

        axum::serve(listener, app)
            .with_graceful_shutdown(stop)
            .await
            .context("server failed")?;
        // Sessions were told to close (1001); give them time to finish.
        slots.drain(DRAIN_LIMIT).await;
        keep.sessions.save_all().await;
        drop(keep);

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

fn router(state: SharedState) -> Router {
    let api = Router::new()
        .route("/v1/health", get(http::health))
        .route("/v1/auth/login", post(http::login))
        .route("/v1/auth/session", get(whoami::session))
        .route("/v1/ws", get(ws::upgrade))
        .route("/v1", any(http::unknown_route))
        .route("/v1/", any(http::unknown_route))
        .route("/v1/{*rest}", any(http::unknown_route));

    let app = match &state.services.web_dir {
        Some(dir) => api.merge(web::routes(dir)),
        None => api,
    };

    app.layer(middleware::from_fn_with_state(
        Arc::clone(&state),
        limits::http_rate_limit,
    ))
    .with_state(state)
}
