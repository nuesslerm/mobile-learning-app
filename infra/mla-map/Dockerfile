# syntax=docker/dockerfile:1
#
# `mla-map`: the three phone-protocol mappers (`t3-serve`, `orca-serve`, `conductor-serve`) in front of rca's agent API, built from the repo root
# context and run by one small supervisor (`mla-map`) that starts each mapper whose bearer is configured. Only the cargo closure of the three binaries is
# copied, and the clis workspace is trimmed to those members so the other clis crates cannot move this image.
FROM alpine:3.20 AS aptcerts
RUN apk add --no-cache ca-certificates

# Dependencies first: cargo-chef compiles what the manifests and the lockfile name into an image layer, which `mode=max` exports and a recreated VM
# imports; a source change then rebuilds the workspace crates alone.
FROM docker.io/library/rust:1-bookworm AS chef
COPY --chmod=755 clis/deploy/docker/cargo-sccache.sh /usr/local/bin/cargo-sccache
RUN cargo-sccache --install
RUN --mount=type=cache,id=cargo-registry-mla-map,target=/usr/local/cargo/registry \
    cargo install cargo-chef --locked --version 0.1.78
WORKDIR /src
# The shared libraries come from the mla registry (a public bucket, plain HTTPS); the lockfile pins their versions.
COPY .cargo/config.toml /src/.cargo/config.toml

FROM chef AS planner
COPY clis/Cargo.toml clis/Cargo.lock ./clis/
COPY clis/wf-kit ./clis/wf-kit
# The wire contracts are copied one crate at a time: `wf` hashes the image from the crates its Dockerfile names, and a whole-directory COPY
# would be dropped from the hash because that directory holds a workspace manifest. Their tests are not in the context (.dockerignore).
COPY clis/conductor-serve ./clis/conductor-serve
COPY clis/http ./clis/http
COPY clis/orca-serve ./clis/orca-serve
COPY clis/t3-serve ./clis/t3-serve
COPY clis/orca-serve/core ./clis/orca-serve/core
COPY clis/orca-serve/crypto ./clis/orca-serve/crypto
COPY clis/orca-serve/map-accounts ./clis/orca-serve/map-accounts
COPY clis/orca-serve/map-agent ./clis/orca-serve/map-agent
COPY clis/orca-serve/map-browser ./clis/orca-serve/map-browser
COPY clis/orca-serve/map-git ./clis/orca-serve/map-git
COPY clis/orca-serve/map-hosted ./clis/orca-serve/map-hosted
COPY clis/orca-serve/map-mobile ./clis/orca-serve/map-mobile
COPY clis/orca-serve/map-schedules ./clis/orca-serve/map-schedules
COPY clis/orca-serve/map-settings ./clis/orca-serve/map-settings
COPY clis/orca-serve/map-state ./clis/orca-serve/map-state
COPY clis/orca-serve/map-terminal ./clis/orca-serve/map-terminal
COPY clis/orca-serve/map-workspace ./clis/orca-serve/map-workspace
COPY clis/t3-serve/contracts ./clis/t3-serve/contracts
COPY clis/t3-serve/core ./clis/t3-serve/core
COPY clis/t3-serve/http ./clis/t3-serve/http
COPY clis/t3-serve/store ./clis/t3-serve/store
COPY libraries/agent-api/agent-api-accounts ./libraries/agent-api/agent-api-accounts
COPY libraries/agent-api/agent-api-agent ./libraries/agent-api/agent-api-agent
COPY libraries/agent-api/agent-api-attachments ./libraries/agent-api/agent-api-attachments
COPY libraries/agent-api/agent-api-browser ./libraries/agent-api/agent-api-browser
COPY libraries/agent-api/agent-api-catalog ./libraries/agent-api/agent-api-catalog
COPY libraries/agent-api/agent-api-client ./libraries/agent-api/agent-api-client
COPY libraries/agent-api/agent-api-git ./libraries/agent-api/agent-api-git
COPY libraries/agent-api/agent-api-hosted ./libraries/agent-api/agent-api-hosted
COPY libraries/agent-api/agent-api-preview ./libraries/agent-api/agent-api-preview
COPY libraries/agent-api/agent-api-proto ./libraries/agent-api/agent-api-proto
COPY libraries/agent-api/agent-api-schedules ./libraries/agent-api/agent-api-schedules
COPY libraries/agent-api/agent-api-service ./libraries/agent-api/agent-api-service
COPY libraries/agent-api/agent-api-state ./libraries/agent-api/agent-api-state
COPY libraries/agent-api/agent-api-terminal ./libraries/agent-api/agent-api-terminal
COPY libraries/agent-api/agent-api-workspace ./libraries/agent-api/agent-api-workspace
COPY libraries/agent-api/exec-browser ./libraries/agent-api/exec-browser
COPY libraries/agent-api/exec-fs ./libraries/agent-api/exec-fs
COPY libraries/agent-api/exec-git ./libraries/agent-api/exec-git
COPY libraries/agent-api/exec-hosted ./libraries/agent-api/exec-hosted
COPY libraries/agent-api/exec-preview ./libraries/agent-api/exec-preview
COPY libraries/agent-api/exec-proc ./libraries/agent-api/exec-proc
COPY libraries/agent-api/exec-proto ./libraries/agent-api/exec-proto
# The test kit is a dev-dependency cargo resolves but the build never compiles: its manifest and an empty library are all it needs here.
COPY libraries/agent-api/exec-testkit/Cargo.toml ./libraries/agent-api/exec-testkit/Cargo.toml
RUN mkdir -p libraries/agent-api/exec-testkit/src && : > libraries/agent-api/exec-testkit/src/lib.rs
WORKDIR /src/clis
RUN sed -i 's|^members = .*|members = ["wf-kit", "t3-serve", "t3-serve/contracts", "t3-serve/core", "t3-serve/store", "t3-serve/http", "orca-serve", "orca-serve/crypto", "orca-serve/core", "orca-serve/map-settings", "orca-serve/map-mobile", "orca-serve/map-workspace", "orca-serve/map-agent", "orca-serve/map-terminal", "orca-serve/map-git", "orca-serve/map-accounts", "orca-serve/map-state", "orca-serve/map-hosted", "orca-serve/map-schedules", "orca-serve/map-browser", "conductor-serve", "http"]|' Cargo.toml
# Prunes Cargo.lock to the trimmed members, so the build below can keep --locked.
RUN --mount=type=cache,id=cargo-registry-mla-map,target=/usr/local/cargo/registry \
    cargo metadata --format-version 1 >/dev/null
RUN --mount=type=cache,id=cargo-registry-mla-map,target=/usr/local/cargo/registry \
    cargo chef prepare --recipe-path /recipe.json
# The contract crates as the dependency layer sees them: each manifest and an empty library. Cargo needs their paths to exist, but the recipe
# does not hold them, so an edit to their sources must not reach the layer below.
RUN set -eu; for crate in /src/libraries/agent-api/*/; do \
      name="$(basename "$crate")"; mkdir -p "/skel/$name/src"; cp "$crate/Cargo.toml" "/skel/$name/Cargo.toml"; : > "/skel/$name/src/lib.rs"; \
    done

FROM chef AS builder
WORKDIR /src/clis
COPY --from=planner /recipe.json /recipe.json
COPY --from=planner /skel /src/libraries/agent-api
# No --locked: the recipe's lockfile is cut to this binary's packages; the build below checks the real one.
RUN --mount=type=cache,id=cargo-registry-mla-map,target=/usr/local/cargo/registry \
    --mount=type=cache,id=sccache,target=/var/cache/sccache,sharing=locked \
    --mount=type=secret,id=sccache-oidc \
    --mount=type=secret,id=sccache-client,env=AZURE_CLIENT_ID \
    --mount=type=secret,id=sccache-tenant,env=AZURE_TENANT_ID \
    --mount=type=secret,id=sccache-account,env=SCCACHE_AZURE_STORAGE_ACCOUNT \
    --mount=type=secret,id=sccache-container,env=SCCACHE_AZURE_BLOB_CONTAINER \
    cargo-sccache chef cook --release --recipe-path /recipe.json -p t3-serve -p orca-serve -p conductor-serve
COPY --from=planner /src /src
# Every source must be newer than the stub the cook layer compiled, or cargo keeps the stub.
RUN --mount=type=cache,id=cargo-registry-mla-map,target=/usr/local/cargo/registry \
    --mount=type=cache,id=sccache,target=/var/cache/sccache,sharing=locked \
    --mount=type=secret,id=sccache-oidc \
    --mount=type=secret,id=sccache-client,env=AZURE_CLIENT_ID \
    --mount=type=secret,id=sccache-tenant,env=AZURE_TENANT_ID \
    --mount=type=secret,id=sccache-account,env=SCCACHE_AZURE_STORAGE_ACCOUNT \
    --mount=type=secret,id=sccache-container,env=SCCACHE_AZURE_BLOB_CONTAINER \
    find /src/clis /src/libraries -not -path '/src/clis/target*' -name '*.rs' -exec touch {} + \
    && cargo-sccache build --release --locked -p t3-serve --bin t3-serve -p orca-serve --bin orca-serve -p conductor-serve --bin conductor-serve \
    && cp target/release/t3-serve target/release/orca-serve target/release/conductor-serve /

FROM debian:bookworm-slim AS runtime
COPY --from=aptcerts /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /t3-serve /orca-serve /conductor-serve /usr/local/bin/
COPY --chmod=755 infra/mla-map/mla-map /usr/local/bin/mla-map
RUN test -x /usr/local/bin/t3-serve && test -x /usr/local/bin/orca-serve && test -x /usr/local/bin/conductor-serve
ENV SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt \
    T3_BIND=0.0.0.0 \
    T3_PORT=8797 \
    T3_STATE_DIR=/data/t3 \
    ORCA_BIND=0.0.0.0 \
    ORCA_PORT=6768 \
    ORCA_STATE_DIR=/data/orca
ARG GIT_COMMIT=unknown
ENV GIT_COMMIT=$GIT_COMMIT
EXPOSE 8797 6768
CMD ["mla-map"]
