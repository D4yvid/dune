# dune

dune is a personal AI harness for software development. It runs any ACP agent
(Claude Code, Codex, and others) as coordinated teams on a remote devbox.

It has a real-time channel between the daemon and its clients, and a SvelteKit
PWA frontend.

## Build

```sh
nix-shell
scripts/verify.sh
cargo run -p dune-daemon -- owner set-password
cargo run -p dune-daemon -- serve
```

Logins fail until the owner password is set: run `dune owner set-password`
once (as above), or start `dune serve` with `DUNE_SERVER_PASSWORD` set. For
Docker, see [docs/install/docker.md](docs/install/docker.md).

`scripts/verify.sh` is the single verification command: format, lints, file
length, unused dependencies, duplication, and tests.

## License

AGPL-3.0-only. See [LICENSE](LICENSE).
