# syntax=docker/dockerfile:1
#
# `rca-exec` and the agent CLIs it drives (opencode, claude, codex) in one image, run by a small supervisor: the executor runs where the CLIs run. The
# binary is built from the repo root context with only its cargo closure; the CLIs are the versions the real-agent recordings pin.
# Dependencies first: cargo-chef compiles what the manifests and the lockfile name into an image layer, which `mode=max` exports and a recreated VM
# imports; a source change then rebuilds the workspace crates alone.
FROM docker.io/library/rust:1-bookworm AS chef
COPY --chmod=755 clis/deploy/docker/cargo-sccache.sh /usr/local/bin/cargo-sccache
RUN cargo-sccache --install
RUN --mount=type=cache,id=cargo-registry-rca-exec,target=/usr/local/cargo/registry \
    cargo install cargo-chef --locked --version 0.1.78
WORKDIR /src
# The shared libraries come from the mla registry (a public bucket, plain HTTPS); the lockfile pins their versions.
COPY .cargo/config.toml /src/.cargo/config.toml

FROM chef AS planner
COPY clis/Cargo.toml clis/Cargo.lock ./clis/
COPY clis/wf-kit ./clis/wf-kit
COPY clis/rca-exec ./clis/rca-exec
COPY clis/cdp ./clis/cdp
COPY clis/http ./clis/http
# The wire contracts are copied one crate at a time: `wf` hashes the image from the crates its Dockerfile names, and a whole-directory COPY
# would be dropped from the hash because that directory holds a workspace manifest. Their tests are not in the context (.dockerignore).
COPY libraries/agent-api/agent-api-proto ./libraries/agent-api/agent-api-proto
COPY libraries/agent-api/exec-browser ./libraries/agent-api/exec-browser
COPY libraries/agent-api/exec-fs ./libraries/agent-api/exec-fs
COPY libraries/agent-api/exec-git ./libraries/agent-api/exec-git
COPY libraries/agent-api/exec-hosted ./libraries/agent-api/exec-hosted
COPY libraries/agent-api/exec-preview ./libraries/agent-api/exec-preview
COPY libraries/agent-api/exec-proc ./libraries/agent-api/exec-proc
COPY libraries/agent-api/exec-proto ./libraries/agent-api/exec-proto
COPY libraries/agent-api/exec-pty ./libraries/agent-api/exec-pty
# The test kit is a dev-dependency cargo resolves but the build never compiles: its manifest and an empty library are all it needs here.
COPY libraries/agent-api/exec-testkit/Cargo.toml ./libraries/agent-api/exec-testkit/Cargo.toml
RUN mkdir -p libraries/agent-api/exec-testkit/src && : > libraries/agent-api/exec-testkit/src/lib.rs
WORKDIR /src/clis
RUN sed -i 's|^members = .*|members = ["wf-kit", "rca-exec", "cdp", "http"]|' Cargo.toml
# --bin: the recipe keeps this binary's crates only, so a sibling's manifest does not move it.
RUN --mount=type=cache,id=cargo-registry-rca-exec,target=/usr/local/cargo/registry \
    cargo chef prepare --recipe-path /recipe.json --bin rca-exec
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
RUN --mount=type=cache,id=cargo-registry-rca-exec,target=/usr/local/cargo/registry \
    --mount=type=cache,id=sccache,target=/var/cache/sccache,sharing=locked \
    --mount=type=secret,id=sccache-oidc \
    --mount=type=secret,id=sccache-client,env=AZURE_CLIENT_ID \
    --mount=type=secret,id=sccache-tenant,env=AZURE_TENANT_ID \
    --mount=type=secret,id=sccache-account,env=SCCACHE_AZURE_STORAGE_ACCOUNT \
    --mount=type=secret,id=sccache-container,env=SCCACHE_AZURE_BLOB_CONTAINER \
    cargo-sccache chef cook --release --recipe-path /recipe.json -p rca-exec
COPY --from=planner /src /src
# Every source must be newer than the stub the cook layer compiled, or cargo keeps the stub.
RUN --mount=type=cache,id=cargo-registry-rca-exec,target=/usr/local/cargo/registry \
    --mount=type=cache,id=sccache,target=/var/cache/sccache,sharing=locked \
    --mount=type=secret,id=sccache-oidc \
    --mount=type=secret,id=sccache-client,env=AZURE_CLIENT_ID \
    --mount=type=secret,id=sccache-tenant,env=AZURE_TENANT_ID \
    --mount=type=secret,id=sccache-account,env=SCCACHE_AZURE_STORAGE_ACCOUNT \
    --mount=type=secret,id=sccache-container,env=SCCACHE_AZURE_BLOB_CONTAINER \
    find /src/clis /src/libraries -not -path '/src/clis/target*' -name '*.rs' -exec touch {} + \
    && cargo-sccache build --release --locked -p rca-exec --bin rca-exec \
    && cp target/release/rca-exec /rca-exec

FROM node:22.14.0-slim AS runtime
RUN --mount=type=cache,target=/var/cache/apt,sharing=locked \
    --mount=type=cache,target=/var/lib/apt/lists,sharing=locked \
    apt-get update && apt-get install -y --no-install-recommends ca-certificates curl git util-linux \
    && useradd -m -u 1001 -s /bin/bash agent
# The versions tooling/mimic-drivers/provision/real-agents-pin.json records; opencode is the one `opencode serve` runs at in the real-backend tests.
ARG OPENCODE_VERSION=1.19.0
ARG CLAUDE_CODE_VERSION=2.1.327
ARG CODEX_VERSION=0.170.0
RUN --mount=type=cache,target=/root/.npm npm install -g opencode-ai@${OPENCODE_VERSION} @anthropic-ai/claude-code@${CLAUDE_CODE_VERSION} @openai/codex@${CODEX_VERSION}
COPY --from=builder /rca-exec /usr/local/bin/rca-exec
COPY --chmod=755 infra/rca-exec/rca-exec-run /usr/local/bin/rca-exec-run
COPY backend/remote-chat-agent/opencode-server/server-config.json /etc/opencode/server-config.json
RUN test -x /usr/local/bin/rca-exec && command -v opencode claude codex >/dev/null && mkdir -p /workspace && chown agent:agent /workspace
ENV OPENCODE_CONFIG=/etc/opencode/server-config.json \
    OPENCODE_WORKSPACE=/workspace \
    HOME=/home/agent
ARG GIT_COMMIT=unknown
ENV GIT_COMMIT=$GIT_COMMIT
WORKDIR /workspace
EXPOSE 4096
CMD ["rca-exec-run"]
