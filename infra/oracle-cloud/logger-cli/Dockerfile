# Carrier image for the static `logger` binary (libraries/logging/rust's `logger` bin, the same line as `wf log emit`), extracted
# onto the host by cloud-init via `docker cp`. vm-ops-api and agent-shell call the VM's wf instead. Build from the repo
# root with docker buildx in agent-shell's own docker and push by hand (CI's deploy legs build no logger-cli).
FROM docker.io/library/rust:1-alpine AS builder
RUN apk add --no-cache musl-dev sccache
# The compile goes through sccache into the cache mount, like every Rust image of the repo.
ENV RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0 SCCACHE_DIR=/var/cache/sccache SCCACHE_CACHE_SIZE=2G
WORKDIR /src
COPY libraries/logging/rust ./libraries/logging/rust
RUN --mount=type=cache,id=cargo-registry-logger-cli,target=/usr/local/cargo/registry \
    --mount=type=cache,id=sccache,target=/var/cache/sccache,sharing=locked \
    cargo build --release --manifest-path libraries/logging/rust/Cargo.toml --features cli --bin logger \
    && cp libraries/logging/rust/target/release/logger /logger-bin

FROM scratch
COPY --from=builder /logger-bin /logger-bin
CMD ["/logger-bin"]
