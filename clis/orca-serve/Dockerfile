# syntax=docker/dockerfile:1
#
# `orca-serve serve`: the Orca-compatible host in front of rca's agent API, one Rust binary built from the repo root context. Only the cargo
# closure of the binary is copied (wf-kit, the orca-* crates, the agent-api crates it speaks to rca with), and the clis workspace is trimmed to
# those members so the other clis crates cannot move this image. The runtime holds the binary and a CA bundle.
FROM alpine:3.20 AS aptcerts
RUN apk add --no-cache ca-certificates

# Dependencies first: cargo-chef compiles what the manifests and the lockfile name into an image layer, which `mode=max` exports and a recreated VM
# imports; a source change then rebuilds the workspace crates alone.
FROM docker.io/library/rust:1-bookworm AS chef
COPY --chmod=755 clis/deploy/docker/cargo-sccache.sh /usr/local/bin/cargo-sccache
RUN cargo-sccache --install
RUN --mount=type=cache,id=cargo-registry-orca-serve,target=/usr/local/cargo/registry \
    cargo install cargo-chef --locked --version 0.1.78
WORKDIR /src
# The shared libraries come from the mla registry (a public bucket, plain HTTPS); the lockfile pins their versions.
COPY .cargo/config.toml /src/.cargo/config.toml

FROM chef AS planner
COPY clis/Cargo.toml clis/Cargo.lock ./clis/
COPY clis/wf-kit ./clis/wf-kit
COPY clis/orca-serve ./clis/orca-serve
# The wire contracts (agent-api, exec) are registry dependencies, not copied; the test kit is the one path crate left under libraries/agent-api.
# The test kit is a dev-dependency cargo resolves but the build never compiles: its manifest and an empty library are all it needs here.
COPY libraries/agent-api/exec-testkit/Cargo.toml ./libraries/agent-api/exec-testkit/Cargo.toml
RUN mkdir -p libraries/agent-api/exec-testkit/src && : > libraries/agent-api/exec-testkit/src/lib.rs
WORKDIR /src/clis
RUN sed -i 's|^members = .*|members = ["wf-kit", "orca-serve", "orca-serve/crypto", "orca-serve/core", "orca-serve/map-settings", "orca-serve/map-mobile", "orca-serve/map-workspace", "orca-serve/map-agent", "orca-serve/map-terminal", "orca-serve/map-git", "orca-serve/map-accounts", "orca-serve/map-state", "orca-serve/map-hosted", "orca-serve/map-schedules", "orca-serve/map-browser"]|' Cargo.toml
# --bin: the recipe keeps this binary's crates only, so a sibling's manifest does not move it.
RUN --mount=type=cache,id=cargo-registry-orca-serve,target=/usr/local/cargo/registry \
    cargo chef prepare --recipe-path /recipe.json --bin orca-serve
# The test kit as the dependency layer sees it: its manifest and an empty library; an edit to its sources must not reach the layer below.
RUN set -eu; for crate in /src/libraries/agent-api/*/; do \
      name="$(basename "$crate")"; mkdir -p "/skel/$name/src"; cp "$crate/Cargo.toml" "/skel/$name/Cargo.toml"; : > "/skel/$name/src/lib.rs"; \
    done

FROM chef AS builder
WORKDIR /src/clis
COPY --from=planner /recipe.json /recipe.json
COPY --from=planner /skel /src/libraries/agent-api
# No --locked: the recipe's lockfile is cut to this binary's packages; the build below checks the real one.
RUN --mount=type=cache,id=cargo-registry-orca-serve,target=/usr/local/cargo/registry \
    --mount=type=cache,id=sccache,target=/var/cache/sccache,sharing=locked \
    --mount=type=secret,id=sccache-oidc \
    --mount=type=secret,id=sccache-client,env=AZURE_CLIENT_ID \
    --mount=type=secret,id=sccache-tenant,env=AZURE_TENANT_ID \
    --mount=type=secret,id=sccache-account,env=SCCACHE_AZURE_STORAGE_ACCOUNT \
    --mount=type=secret,id=sccache-container,env=SCCACHE_AZURE_BLOB_CONTAINER \
    cargo-sccache chef cook --release --recipe-path /recipe.json -p orca-serve
COPY --from=planner /src /src
# Every source must be newer than the stub the cook layer compiled, or cargo keeps the stub.
RUN --mount=type=cache,id=cargo-registry-orca-serve,target=/usr/local/cargo/registry \
    --mount=type=cache,id=sccache,target=/var/cache/sccache,sharing=locked \
    --mount=type=secret,id=sccache-oidc \
    --mount=type=secret,id=sccache-client,env=AZURE_CLIENT_ID \
    --mount=type=secret,id=sccache-tenant,env=AZURE_TENANT_ID \
    --mount=type=secret,id=sccache-account,env=SCCACHE_AZURE_STORAGE_ACCOUNT \
    --mount=type=secret,id=sccache-container,env=SCCACHE_AZURE_BLOB_CONTAINER \
    find /src/clis /src/libraries -not -path '/src/clis/target*' -name '*.rs' -exec touch {} + \
    && cargo-sccache build --release --locked -p orca-serve --bin orca-serve \
    && cp target/release/orca-serve /orca-serve

FROM debian:bookworm-slim AS runtime
COPY --from=aptcerts /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /orca-serve /usr/local/bin/orca-serve
RUN test -x /usr/local/bin/orca-serve
ENV SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt \
    ORCA_BIND=0.0.0.0 \
    ORCA_PORT=6768 \
    ORCA_STATE_DIR=/data
ARG GIT_COMMIT=unknown
ENV GIT_COMMIT=$GIT_COMMIT
EXPOSE 6768
CMD ["orca-serve", "serve"]
