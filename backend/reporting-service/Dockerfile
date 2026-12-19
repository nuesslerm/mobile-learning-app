# syntax=docker/dockerfile:1
#
# Built from the REPO ROOT context (the service's Cargo workspace is backend/reporting-service). The service is one Rust binary
# (backend/reporting-service/service) the runtime image holds nothing else but a CA bundle for the telemetry export.

# Source of the CA bundle the runtime carries.
FROM alpine:3.20 AS aptcerts
RUN apk add --no-cache ca-certificates

# Dependencies first: cargo-chef compiles what the manifests and the lockfile name into an image layer, which `mode=max`
# exports and a recreated VM imports; a source change then rebuilds the workspace crates alone.
FROM docker.io/library/rust:1-bookworm AS chef
COPY --chmod=755 clis/deploy/docker/cargo-sccache.sh /usr/local/bin/cargo-sccache
RUN cargo-sccache --install
# Every cargo of the image compiles through sccache into the cache mount (the repo-root .cargo/config.toml copied below names it too).
ENV RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0 SCCACHE_DIR=/var/cache/sccache SCCACHE_CACHE_SIZE=2G
RUN --mount=type=cache,id=cargo-registry-reporting-service,target=/usr/local/cargo/registry \
    --mount=type=cache,id=sccache,target=/var/cache/sccache,sharing=locked \
    cargo install cargo-chef --locked --version 0.1.78
WORKDIR /src
# The shared libraries come from the mla registry (a public bucket, plain HTTPS); the lockfile pins their versions.
COPY .cargo/config.toml /src/.cargo/config.toml

FROM chef AS planner
# This service is its own Cargo workspace (backend/reporting-service/Cargo.toml and Cargo.lock): no sibling service is copied, and a
# dependency change in another service cannot move this image. The manifest and lockfile are copied as files, not as a directory, so
# the image hash reads them (clis/pipeline/src/infrastructure/image_hash.rs).
COPY backend/reporting-service/Cargo.toml backend/reporting-service/Cargo.lock ./backend/reporting-service/
COPY backend/reporting-service/core ./backend/reporting-service/core
COPY backend/reporting-service/service ./backend/reporting-service/service
WORKDIR /src/backend/reporting-service
RUN --mount=type=cache,id=cargo-registry-reporting-service,target=/usr/local/cargo/registry \
    cargo chef prepare --recipe-path /recipe.json --bin reporting-service-rs

FROM chef AS builder
WORKDIR /src/backend/reporting-service
COPY --from=planner /recipe.json /recipe.json
# No --locked: the recipe's lockfile is this service's own; the build below checks the real one.
RUN --mount=type=cache,id=cargo-registry-reporting-service,target=/usr/local/cargo/registry \
    --mount=type=cache,id=sccache,target=/var/cache/sccache,sharing=locked \
    cargo chef cook --recipe-path /recipe.json --profile deploy -p reporting-service-rs
COPY --from=planner /src /src
# Every source must be newer than the stub the cook layer compiled, or cargo keeps the stub.
RUN --mount=type=cache,id=cargo-registry-reporting-service,target=/usr/local/cargo/registry \
    --mount=type=cache,id=sccache,target=/var/cache/sccache,sharing=locked \
    find /src/backend -not -path '/src/backend/reporting-service/target*' -name '*.rs' -exec touch {} + \
    && cargo build --profile deploy --locked -p reporting-service-rs \
    && cp target/deploy/reporting-service-rs /reporting-service-rs

FROM debian:bookworm-slim AS runtime
COPY --from=aptcerts /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=builder /reporting-service-rs /usr/local/bin/reporting-service-rs
ENV SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt
ARG GIT_COMMIT=unknown
ENV GIT_COMMIT=$GIT_COMMIT
EXPOSE 8791
CMD ["reporting-service-rs"]
