//! `dune serve` flags (and their variables) for the rate limits.

use std::time::Duration;

use clap::Args;

use crate::limits::{InvalidProxy, Limits, Rate, TrustedProxies};

/// Limits shared by every client; the defaults are those of [`Limits`].
#[derive(Debug, Args)]
pub struct LimitArgs {
    /// Proxy (IP or CIDR) whose `X-Forwarded-For` names the client; repeat
    /// or separate with commas.
    #[arg(
        long = "trusted-proxy",
        env = "DUNE_TRUSTED_PROXIES",
        value_delimiter = ','
    )]
    pub trusted_proxies: Vec<String>,
    /// IPv6 clients share one budget per prefix of this many bits.
    #[arg(long, env = "DUNE_IPV6_PREFIX", default_value_t = 64, value_parser = clap::value_parser!(u8).range(32..=128))]
    pub ipv6_prefix: u8,
    /// HTTP requests per IP allowed back to back (every route but health).
    #[arg(long, env = "DUNE_HTTP_RATE_BURST", default_value_t = 30, value_parser = at_least_one())]
    pub http_rate_burst: u32,
    /// HTTP requests per IP and second after the burst.
    #[arg(long, env = "DUNE_HTTP_RATE_PER_SEC", default_value_t = 2, value_parser = at_least_one())]
    pub http_rate_per_sec: u32,
    /// Static-file requests per IP allowed back to back (every path outside `/v1/`).
    #[arg(long, env = "DUNE_STATIC_RATE_BURST", default_value_t = 600, value_parser = at_least_one())]
    pub static_rate_burst: u32,
    /// Static-file requests per IP and second after the burst.
    #[arg(long, env = "DUNE_STATIC_RATE_PER_SEC", default_value_t = 100, value_parser = at_least_one())]
    pub static_rate_per_sec: u32,
    /// WebSocket commands per connection allowed back to back.
    #[arg(long, env = "DUNE_WS_COMMAND_BURST", default_value_t = 100, value_parser = at_least_one())]
    pub ws_command_burst: u32,
    /// WebSocket commands per connection and second after the burst.
    #[arg(long, env = "DUNE_WS_COMMAND_PER_SEC", default_value_t = 20, value_parser = at_least_one())]
    pub ws_command_per_sec: u32,
    /// Failed WebSocket token checks per IP within a minute.
    #[arg(long, env = "DUNE_WS_TOKEN_FAILURES", default_value_t = 10, value_parser = at_least_one())]
    pub ws_token_failures: u32,
    /// Failed logins per IP within a minute.
    #[arg(long, env = "DUNE_LOGIN_FAILURES", default_value_t = 5, value_parser = at_least_one())]
    pub login_failures: u32,
    /// Password checks (Argon2) running at once, across all clients.
    #[arg(long, env = "DUNE_PASSWORD_CHECKS", default_value_t = 4, value_parser = at_least_one())]
    pub password_checks: u32,
    /// Milliseconds a login waits for a password-check slot.
    #[arg(
        long,
        env = "DUNE_PASSWORD_WAIT_MS",
        default_value_t = 2000,
        hide = true,
        value_parser = clap::value_parser!(u64).range(0..=MAX_MS)
    )]
    pub password_wait_ms: u64,
    /// WebSocket sessions open at once, across all devices.
    #[arg(long, env = "DUNE_MAX_SESSIONS", default_value_t = 256, value_parser = at_least_one())]
    pub max_sessions: u32,
    /// WebSocket sessions open at once per device.
    #[arg(long, env = "DUNE_MAX_DEVICE_SESSIONS", default_value_t = 16, value_parser = at_least_one())]
    pub max_device_sessions: u32,
    /// Milliseconds a new WebSocket may take to send `hello`.
    #[arg(long, env = "DUNE_WS_HELLO_TIMEOUT_MS", default_value_t = 10_000, value_parser = at_least_one_ms())]
    pub ws_hello_timeout_ms: u64,
    /// Milliseconds between the server's WebSocket pings.
    #[arg(long, env = "DUNE_WS_PING_INTERVAL_MS", default_value_t = 30_000, value_parser = at_least_one_ms())]
    pub ws_ping_interval_ms: u64,
    /// Unanswered pings after which a connection is dropped as dead.
    #[arg(long, env = "DUNE_WS_MISSED_PONGS", default_value_t = 2, value_parser = at_least_one())]
    pub ws_missed_pongs: u32,
}

fn at_least_one() -> clap::builder::RangedI64ValueParser<u32> {
    clap::value_parser!(u32).range(1..)
}

/// The longest duration setting: one day, in milliseconds. Larger values
/// would only risk overflowing the clock when added to the current instant.
pub(crate) const MAX_MS: u64 = 86_400_000;

/// A duration in milliseconds, from 1 to [`MAX_MS`].
pub(crate) fn at_least_one_ms() -> clap::builder::RangedU64ValueParser<u64> {
    clap::value_parser!(u64).range(1..=MAX_MS)
}

impl LimitArgs {
    /// The limits these flags describe.
    pub fn into_limits(self) -> Result<Limits, InvalidProxy> {
        Ok(Limits {
            trusted_proxies: TrustedProxies::parse(&self.trusted_proxies)?,
            ipv6_prefix: self.ipv6_prefix,
            http: Rate {
                burst: self.http_rate_burst,
                per_sec: self.http_rate_per_sec,
            },
            static_files: Rate {
                burst: self.static_rate_burst,
                per_sec: self.static_rate_per_sec,
            },
            ws_commands: Rate {
                burst: self.ws_command_burst,
                per_sec: self.ws_command_per_sec,
            },
            ws_token_failures: self.ws_token_failures,
            login_failures: self.login_failures,
            password_checks: self.password_checks,
            password_wait: Duration::from_millis(self.password_wait_ms),
            max_sessions: self.max_sessions,
            max_device_sessions: self.max_device_sessions,
            hello_timeout: Duration::from_millis(self.ws_hello_timeout_ms),
            ws_ping_interval: Duration::from_millis(self.ws_ping_interval_ms),
            ws_missed_pongs: self.ws_missed_pongs,
            ..Limits::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use clap::{CommandFactory, Parser};

    use crate::cli::{Cli, CliCommand};
    use crate::limits::Limits;

    fn limits(args: &[&str]) -> Result<Limits, String> {
        let argv = ["dune", "serve"].iter().chain(args);
        let cli = Cli::try_parse_from(argv).map_err(|err| err.to_string())?;
        let CliCommand::Serve(serve) = cli.command else {
            panic!("not serve");
        };

        serve.limits.into_limits().map_err(|err| err.to_string())
    }

    #[test]
    fn defaults_match_the_documented_limits() {
        assert_eq!(limits(&[]).unwrap(), Limits::default());
    }

    #[test]
    fn flags_set_every_limit() {
        let parsed = limits(&[
            "--trusted-proxy",
            " 10.0.0.0/8, 192.168.1.1,",
            "--http-rate-burst=7",
            "--http-rate-per-sec=3",
            "--static-rate-burst=8",
            "--static-rate-per-sec=5",
            "--ws-command-burst=9",
            "--ws-command-per-sec=4",
            "--ws-token-failures=11",
            "--login-failures=6",
            "--password-checks=2",
            "--ipv6-prefix=56",
            "--max-sessions=12",
            "--max-device-sessions=3",
            "--ws-hello-timeout-ms=1500",
            "--ws-ping-interval-ms=2500",
            "--ws-missed-pongs=4",
        ])
        .unwrap();

        assert!(!parsed.trusted_proxies.is_empty());
        assert_eq!((parsed.http.burst, parsed.http.per_sec), (7, 3));
        assert_eq!(
            (parsed.static_files.burst, parsed.static_files.per_sec),
            (8, 5)
        );
        assert_eq!(
            (parsed.ws_commands.burst, parsed.ws_commands.per_sec),
            (9, 4)
        );
        assert_eq!(parsed.ws_token_failures, 11);
        assert_eq!(parsed.login_failures, 6);
        assert_eq!(parsed.password_checks, 2);
        assert_eq!(parsed.ipv6_prefix, 56);
        assert_eq!((parsed.max_sessions, parsed.max_device_sessions), (12, 3));
        assert_eq!(parsed.hello_timeout, Duration::from_millis(1500));
        assert_eq!(parsed.ws_ping_interval, Duration::from_millis(2500));
        assert_eq!(parsed.ws_missed_pongs, 4);
    }

    #[test]
    fn zero_limits_and_bad_proxies_are_refused() {
        assert!(limits(&["--http-rate-burst=0"]).is_err());
        assert!(limits(&["--password-checks=0"]).is_err());
        assert!(limits(&["--max-sessions=0"]).is_err());
        assert!(limits(&["--ws-ping-interval-ms=0"]).is_err());
        // Durations are capped at one day, so `Instant + duration` cannot
        // overflow.
        for flag in [
            "--ws-ping-interval-ms=86400001",
            "--ws-hello-timeout-ms=86400001",
            "--password-wait-ms=86400001",
        ] {
            assert!(limits(&[flag]).is_err(), "{flag}");
        }

        assert!(limits(&["--ws-hello-timeout-ms=86400000"]).is_ok());
        assert!(limits(&["--trusted-proxy=proxy.local"]).is_err());
        assert!(limits(&["--ipv6-prefix=31"]).is_err());
        assert!(limits(&["--ipv6-prefix=129"]).is_err());
    }

    #[test]
    fn every_limit_reads_its_variable() {
        let command = Cli::command();
        let serve = command.find_subcommand("serve").unwrap();
        let env_of = |id: &str| {
            serve
                .get_arguments()
                .find(|arg| arg.get_id() == id)
                .and_then(|arg| arg.get_env())
                .and_then(|env| env.to_str())
                .map(str::to_owned)
        };

        for (id, env) in [
            ("trusted_proxies", "DUNE_TRUSTED_PROXIES"),
            ("ipv6_prefix", "DUNE_IPV6_PREFIX"),
            ("http_rate_burst", "DUNE_HTTP_RATE_BURST"),
            ("http_rate_per_sec", "DUNE_HTTP_RATE_PER_SEC"),
            ("static_rate_burst", "DUNE_STATIC_RATE_BURST"),
            ("static_rate_per_sec", "DUNE_STATIC_RATE_PER_SEC"),
            ("ws_command_burst", "DUNE_WS_COMMAND_BURST"),
            ("ws_command_per_sec", "DUNE_WS_COMMAND_PER_SEC"),
            ("ws_token_failures", "DUNE_WS_TOKEN_FAILURES"),
            ("login_failures", "DUNE_LOGIN_FAILURES"),
            ("password_checks", "DUNE_PASSWORD_CHECKS"),
            ("max_sessions", "DUNE_MAX_SESSIONS"),
            ("max_device_sessions", "DUNE_MAX_DEVICE_SESSIONS"),
            ("ws_hello_timeout_ms", "DUNE_WS_HELLO_TIMEOUT_MS"),
            ("ws_ping_interval_ms", "DUNE_WS_PING_INTERVAL_MS"),
            ("ws_missed_pongs", "DUNE_WS_MISSED_PONGS"),
        ] {
            assert_eq!(env_of(id).as_deref(), Some(env), "{id}");
        }
    }
}
