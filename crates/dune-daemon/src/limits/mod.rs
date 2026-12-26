//! Abuse limits: failed-secret windows, token buckets, the Argon2 cap and
//! the client address they all key on.

mod bucket;
mod client_ip;
mod commands;
mod failures;
mod password;
mod table;

use std::time::Duration;

use crate::hub::DEFAULT_RING;

pub use bucket::{KeyedBuckets, Rate, TokenBucket, retry_after_secs};
pub use client_ip::{InvalidProxy, TrustedProxies, limit_key};
pub use commands::{CommandLimiter, MAX_REJECTED, REJECT_WINDOW, Verdict};
pub use failures::{Attempt, FailureLimiter, WINDOW};
pub use password::{Busy, PasswordGate};
pub use table::MAX_ENTRIES;

/// Every limit `dune serve` applies, with the documented defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// Proxies whose `X-Forwarded-For` names the client.
    pub trusted_proxies: TrustedProxies,
    /// IPv6 clients are counted per prefix of this length (32..=128).
    pub ipv6_prefix: u8,
    /// Per-IP bucket for every HTTP route except `/v1/health`.
    pub http: Rate,
    /// Per-IP bucket for the static files (every path outside `/v1/`).
    pub static_files: Rate,
    /// Per-connection bucket for WebSocket commands.
    pub ws_commands: Rate,
    /// Failed WebSocket token checks per IP within [`WINDOW`].
    pub ws_token_failures: u32,
    /// Failed logins per IP within [`WINDOW`].
    pub login_failures: u32,
    /// Password checks (Argon2) running at once, across all clients.
    pub password_checks: u32,
    /// How long a login waits for a password-check slot.
    pub password_wait: Duration,
    /// WebSocket sessions open at once, across all devices.
    pub max_sessions: u32,
    /// WebSocket sessions open at once per device.
    pub max_device_sessions: u32,
    /// How long a new WebSocket may take to send `hello`.
    pub hello_timeout: Duration,
    /// Time between the server's WebSocket pings.
    pub ws_ping_interval: Duration,
    /// Unanswered pings after which a connection is dropped as dead.
    pub ws_missed_pongs: u32,
    /// Envelopes kept for resume; also the live channel's capacity, so a
    /// session further behind than this is resynced.
    pub resume_ring: usize,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            trusted_proxies: TrustedProxies::default(),
            ipv6_prefix: 64,
            http: Rate {
                burst: 30,
                per_sec: 2,
            },
            static_files: Rate {
                burst: 600,
                per_sec: 100,
            },
            ws_commands: Rate {
                burst: 100,
                per_sec: 20,
            },
            ws_token_failures: 10,
            login_failures: 5,
            password_checks: 4,
            password_wait: Duration::from_secs(2),
            max_sessions: 256,
            max_device_sessions: 16,
            hello_timeout: Duration::from_secs(10),
            ws_ping_interval: Duration::from_secs(30),
            ws_missed_pongs: 2,
            resume_ring: DEFAULT_RING,
        }
    }
}
