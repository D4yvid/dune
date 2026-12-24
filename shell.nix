let
  pkgs = import <nixpkgs> { config.allowUnfree = true; };
in
pkgs.mkShell {
  packages = [
    # Agents and GitHub
    pkgs.claude-code
    pkgs.gh
    pkgs.git

    # Rust (rustup reads rust-toolchain.toml)
    pkgs.rustup
    pkgs.cargo-nextest
    pkgs.cargo-machete
    pkgs.pkg-config
    pkgs.sqlite

    # Web track and jscpd
    pkgs.bun
    pkgs.nodejs

    # Docker client (set DOCKER_HOST=ssh://<devbox> to use a remote daemon)
    pkgs.docker-client
    pkgs.docker-compose

    # Misc tools used by scripts
    pkgs.curl
    pkgs.jq
    pkgs.wl-clipboard
  ];
}
