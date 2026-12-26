# Base images are pinned by the digest of their multi-arch index (amd64 and
# arm64), so a rebuild uses the same bytes until the pin is moved on purpose.
# To update one, resolve the tag's current index digest and replace it here:
#   docker buildx imagetools inspect rust:alpine | grep -m1 Digest
#   docker buildx imagetools inspect nixos/nix:latest | grep -m1 Digest
#   docker buildx imagetools inspect oven/bun:1.4.5 | grep -m1 Digest
# then rebuild and run scripts/smoke-docker.sh.

# Stage 1: a static (musl) dune binary. The Nix image has no FHS glibc, so a
# glibc-linked binary would not start there.
FROM rust:alpine@sha256:1906bb6dd3d6de828a5b0707f06fb35c1f1de4e79c3bceb0193df54e7caa6d32 AS build
RUN apk add --no-cache build-base
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
RUN cargo build --release --locked -p dune-daemon

# Stage 2: the PWA, built once for the live daemon. The version shown in the
# app comes from ../Cargo.toml, so the workspace manifest is copied too.
FROM oven/bun:1.4.5@sha256:3aa040e5445efa09d75bb428a64ba50db13e2b3ac9b6b0c7f145615f62b2ee18 AS web
WORKDIR /src/web
COPY Cargo.toml /src/Cargo.toml
COPY web/package.json web/bun.lock ./
RUN bun install --frozen-lockfile
COPY web ./
RUN VITE_DUNE_ADAPTER=live bun run build

# Stage 3: the official Nix image. Nix runs as a multi-user daemon so the
# `dune-agent` user can own a Nix profile (engine installs come later).
FROM nixos/nix:latest@sha256:c6d705b3a31501522d4492c4c136d785618a593ea0f30a6be1cbf3e5d8e0fc90

# nixos/nix ships a nixpkgs channel for root; point every user at it. This is
# the channel inside the pinned image (unstable at the time it was built).
ENV PATH=/usr/local/bin:/nix/var/nix/profiles/default/bin:/root/.nix-profile/bin \
    NIX_PATH=/nix/var/nix/profiles/per-user/root/channels \
    NIX_REMOTE=daemon \
    NIXPKGS_ALLOW_UNFREE=1 \
    NIXPKGS_CONFIG=/etc/nixpkgs/config.nix \
    DUNE_LISTEN=0.0.0.0:7420 \
    DUNE_DATA_DIR=/var/lib/dune \
    DUNE_PROJECTS_ROOT=/work \
    DUNE_WEB_DIR=/usr/share/dune/web

# Unfree packages (claude-code and others) for every user and every entry point.
RUN printf '%s\n' \
      'experimental-features = nix-command flakes' \
      'trusted-users = root' \
      >> /etc/nix/nix.conf \
 && mkdir -p /etc/nixpkgs \
 && echo '{ allowUnfree = true; }' > /etc/nixpkgs/config.nix

# Tools on the system-wide profile (root's own profile is not readable by
# other users), so both `dune` and `dune-agent` find them on PATH:
# - the core packages agents and the harness may always rely on (DESIGN
#   §25.3): ripgrep, jq, git, curl, coreutils and findutils; curl also serves
#   the healthcheck. The base image already has git (git-minimal), curl,
#   coreutils-full and findutils in this profile; listing the same package
#   names keeps the set explicit (nix-env replaces them in place) instead of
#   adding conflicting variants;
# - setpriv (util-linux) drops privileges and usermod (shadow) maps the agent
#   user's uid/gid in the entrypoint;
# - bwrap (bubblewrap) runs each agent in its own sandbox (docs/adr/0001).
# Build steps run Nix directly on the store: no daemon is up during the build.
RUN NIX_REMOTE= nix-env --profile /nix/var/nix/profiles/default -iA \
      nixpkgs.ripgrep nixpkgs.jq nixpkgs.gitMinimal nixpkgs.curl \
      nixpkgs.coreutils-full nixpkgs.findutils \
      nixpkgs.util-linux nixpkgs.bubblewrap nixpkgs.shadow

# `dune` serves (system uid/gid 900); `dune-agent` runs agents with no login
# shell and no ssh keys. The entrypoint maps `dune-agent` to DUNE_UID/DUNE_GID
# (default 1000) so files in the /work bind mount belong to the host user.
# /etc/{passwd,group,shadow} are read-only store symlinks in this image: make
# them real files so useradd-style tools and the entrypoint can edit them.
RUN for f in passwd group shadow; do \
      cp --remove-destination "$(readlink -f /etc/$f)" /etc/$f && chmod 644 /etc/$f; \
    done \
 && chmod 600 /etc/shadow \
 && touch /etc/gshadow \
 && echo 'dune:x:900:' >> /etc/group \
 && echo 'dune-agent:x:1000:' >> /etc/group \
 && echo 'dune:x:900:900::/var/lib/dune:/sbin/nologin' >> /etc/passwd \
 && echo 'dune-agent:x:1000:1000::/home/dune-agent:/sbin/nologin' >> /etc/passwd \
 && mkdir -p /var/lib/dune /work /home/dune-agent \
      /nix/var/nix/profiles/per-user /nix/var/nix/gcroots/per-user \
 && chmod 1777 /nix/var/nix/profiles/per-user /nix/var/nix/gcroots/per-user \
 && chown 900:900 /var/lib/dune \
 && chmod 700 /var/lib/dune \
 && chown 1000:1000 /home/dune-agent /work \
 # The base image has no /run: `dune` must reach the launcher socket in
 # /run/dune (that folder is root:dune 750 and agents cannot enter it).
 && install -d -m 755 /run

COPY --from=build /src/target/release/dune /usr/local/bin/dune
COPY --from=web /src/web/build /usr/share/dune/web
COPY docker/entrypoint.sh /usr/local/bin/dune-entrypoint
RUN chmod 755 /usr/local/bin/dune-entrypoint

EXPOSE 7420
HEALTHCHECK --interval=15s --timeout=3s --start-period=20s --retries=3 \
  # The port follows DUNE_LISTEN.
  CMD curl -fsS "http://127.0.0.1:${DUNE_LISTEN##*:}/v1/health" || exit 1

ENTRYPOINT ["/usr/local/bin/dune-entrypoint"]
