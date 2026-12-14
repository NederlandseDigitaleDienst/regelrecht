# syntax=docker/dockerfile:1
# RegelHet (packages/regelhet): the server that runs one case on the cells of
# the chronolexografie method, with its screens (frontend-regelhet) beside
# its API. What it runs is in the manifest packages/regelhet/bron.yaml; the
# image takes that manifest along with the directories it names, at their
# place in the repository.
#
# Same layout as the other Rust images: cargo-chef for the dependencies, a
# deps stage that warm-buildcache.yml builds ahead, and a bare runtime.

# Stage 1: chef base.
# Rust version: keep in sync with rust-toolchain.toml (source of truth).
FROM rust:1.96-alpine@sha256:a41f7740f8b45d45795624eec13a8b42263cc700f19f7e4e86e04d3dda08a479 AS chef
RUN apk add --no-cache musl-dev curl xz
ARG TARGETARCH
ARG CARGO_CHEF_VERSION=0.1.77
ARG CARGO_CHEF_SHA256_AMD64=a3733ab416c3ffddd37914cd13919ca05fee1a1cf654f3016dcfe7f399d89cd1
ARG CARGO_CHEF_SHA256_ARM64=3bff2e7ff979db837c7e820dfd8d51d2d97b9c94283506c6e596ae4887ef178b
RUN set -eu; \
    case "${TARGETARCH:-}" in \
      amd64) arch=x86_64; sha="${CARGO_CHEF_SHA256_AMD64}" ;; \
      arm64) arch=aarch64; sha="${CARGO_CHEF_SHA256_ARM64}" ;; \
      *) echo "no pinned cargo-chef binary for TARGETARCH='${TARGETARCH:-}'" >&2; exit 1 ;; \
    esac; \
    dir="cargo-chef-${arch}-unknown-linux-musl"; \
    curl -fsSLo "/tmp/${dir}.tar.xz" \
      "https://github.com/LukeMathWalker/cargo-chef/releases/download/v${CARGO_CHEF_VERSION}/${dir}.tar.xz"; \
    echo "${sha}  /tmp/${dir}.tar.xz" | sha256sum -c -; \
    tar -xJf "/tmp/${dir}.tar.xz" -C /tmp; \
    install -m0755 "/tmp/${dir}/cargo-chef" /usr/local/bin/cargo-chef; \
    rm -rf "/tmp/${dir}.tar.xz" "/tmp/${dir}"; \
    cargo chef --version
WORKDIR /build

# Stage 2: plan the dependencies.
FROM chef AS planner
COPY packages/Cargo.lock packages/Cargo.toml ./
# Cut the members this image does not build, so chef need not find their
# sources. The grep assertion fails when the members array is ever put on one
# line; the sed would then pass it by without a word.
RUN grep -qE '^members = \[$' Cargo.toml && \
    sed -i '/"admin"/d; /"arch-extract"/d; /"editor-api"/d; /"harvester"/d; /"pipeline"/d; /"poc-napp"/d; /"poc-portal"/d; /"tui"/d; /"poc-wetsgeschiedenis"/d; /"site-api"/d' Cargo.toml
# The session keys, the security headers and `/auth/status` (src/login.rs).
COPY packages/auth/ auth/
COPY packages/cel/ cel/
COPY packages/corpus/ corpus/
# regelrecht-corpus depends on github optionally; RegelHet turns that feature
# off, but cargo reads the manifest of every path dependency.
COPY packages/github/ github/
COPY packages/engine/ engine/
COPY packages/law-model/ law-model/
COPY packages/poc-chronolexografie/ poc-chronolexografie/
COPY packages/shared/ shared/
COPY packages/regelhet/ regelhet/
RUN cargo chef prepare --recipe-path recipe.json

# Stage 3: the dependencies alone.
FROM chef AS deps
COPY packages/Cargo.lock ./
COPY --from=planner /build/Cargo.toml ./Cargo.toml
COPY --from=planner /build/recipe.json recipe.json
RUN cargo chef cook --release --recipe-path recipe.json

# Up to here only the dependencies, as a stage of its own: warm-buildcache.yml
# builds just this stage on every push to main, so the cook layer is in the
# cache before the next PR needs it.
FROM deps AS builder
# `cargo chef cook` writes the workspace Cargo.toml without
# `[workspace.lints]`, which breaks members with `[lints] workspace = true`.
COPY --from=planner /build/Cargo.toml ./Cargo.toml
COPY packages/auth/ auth/
COPY packages/cel/ cel/
COPY packages/corpus/ corpus/
COPY packages/github/ github/
COPY packages/engine/ engine/
COPY packages/law-model/ law-model/
COPY packages/poc-chronolexografie/ poc-chronolexografie/
COPY packages/shared/ shared/
COPY packages/regelhet/ regelhet/
COPY schema/ /schema/
RUN find . -name '*.rs' -exec touch {} + && \
    cargo build --release --bin regelrecht-regelhet --bin regelrecht-regelhet-poc

# Stage 4: the screens (frontend-regelhet), built in the npm workspace of
# the repository: one build per surface, in dist/burger, dist/backoffice and
# dist/all. The server serves the build of its REGELHET_SURFACE beside its
# API. Until the server keeps its chronicles in a database, only `all` shows
# the citizen and the back office one store (docs: components/regelhet.md).
FROM node:26-alpine@sha256:2d984a15c9b54fd0aeb608b8e0d0d83529eb34d2966db27a1fb4f1edc3d298a3 AS frontend
WORKDIR /app
# Workspace manifests first so `npm ci` is cached independently of source.
COPY package.json package-lock.json .npmrc ./
COPY packages/frontend-shared/package.json packages/frontend-shared/
COPY frontend-regelhet/package.json frontend-regelhet/
# --ignore-scripts: a hijacked release may not run its install hooks here; the
# build below needs none of them.
RUN npm ci --ignore-scripts
COPY packages/frontend-shared/ packages/frontend-shared/
COPY frontend-regelhet/ frontend-regelhet/
# With a relative base: each instance below serves the same build under its
# own path, and writes that path into the page (src/frontend.rs).
RUN POC_BASE=./ npm run build -w frontend-regelhet

# Stage 5: runtime.
FROM alpine:3.24@sha256:f59abe656b692d901e184be3445e084786602108599d2a51d229c0f5a48c71bf
RUN apk add --no-cache ca-certificates && \
    addgroup -S app && adduser -S app -G app

COPY --from=builder /build/target/release/regelrecht-regelhet /usr/local/bin/
COPY --from=builder /build/target/release/regelrecht-regelhet-poc /usr/local/bin/
COPY --from=frontend /app/frontend-regelhet/dist /app/frontend
# The manifest and the directories it names, at their place under /app as
# in the repository: `repo_root: ../..` from /app/packages/regelhet then
# points at /app. The whole corpus of the chronolexografie poc goes along, so
# a directory the manifest adds asks no change here; the server reads only
# what the manifest names.
COPY packages/regelhet/bron.yaml /app/packages/regelhet/bron.yaml
# The instances this image runs, each under its own path below /regelhet/.
COPY packages/regelhet/instanties.yaml /app/packages/regelhet/instanties.yaml
# The UI spec says which field of the application the login fills.
COPY packages/regelhet/ui_spec.yaml /app/packages/regelhet/ui_spec.yaml
COPY packages/regelhet/berichten.yaml /app/packages/regelhet/berichten.yaml
COPY packages/regelhet/berichtteksten.yaml /app/packages/regelhet/berichtteksten.yaml
COPY packages/poc-chronolexografie/corpus/ /app/packages/poc-chronolexografie/corpus/
# The regulation of the regelrecht corpus, for the laws the manifest names
# there, such as the one complete Awb; the server reads only those.
COPY corpus/regulation/ /app/corpus/regulation/

WORKDIR /app
# This build runs in test mode only, with the test login and the chronicles
# in memory (src/config.rs). The host of the PoC (regelrecht-regelhet-poc,
# src/bin/regelhet-poc) runs the servers of instanties.yaml in one process,
# each under its own path below /regelhet/, where the poc portal reaches
# them: the municipality and the GGD, linked over the loopback. The image
# also holds regelrecht-regelhet, the server a real deployment runs, one
# per cell. Each instance serves both sides (`all`): in memory, only `all`
# shares one store between the citizen and the back office. A deployment may
# override each of these; the host refuses REGELHET_BASE_PATH, REGELHET_CEL
# and the other per-server variables.
ENV REGELHET_MANIFEST=/app/packages/regelhet/bron.yaml \
    REGELHET_INSTANTIES=/app/packages/regelhet/instanties.yaml \
    REGELHET_FRONTEND=/app/frontend \
    REGELHET_PORT=8000 \
    REGELHET_MODE=test \
    REGELHET_STORE=memory \
    REGELHET_SURFACE=all
USER app
EXPOSE 8000
CMD ["regelrecht-regelhet-poc"]
