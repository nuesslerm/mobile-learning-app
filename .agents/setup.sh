#!/usr/bin/env bash
# Tool-agnostic bootstrap: fresh checkout -> working state (mise toolchain, wf/rtk/opencode, deps, agent
# config, tailnet). Claude: SessionStart hook; Codex cloud: environment setup script `bash .agents/setup.sh`.
set -euo pipefail

REPO_ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
cd "$REPO_ROOT"
BIN="$HOME/.local/bin"
RTK_VERSION=0.47.0
CUA_DRIVER_VERSION=0.73.1
mkdir -p "$BIN"
case ":$PATH:" in *":$BIN:"*) ;; *) export PATH="$BIN:$PATH" ;; esac

log() { echo "[setup] $*"; }
warn() { echo "[setup] WARN: $*" >&2; }
os() { uname -s | tr '[:upper:]' '[:lower:]'; }
arch() { case "$(uname -m)" in aarch64 | arm64) echo arm64 ;; *) echo x64 ;; esac; }
pin() { sed -n "s/^$1 = \"\(.*\)\"/\1/p" mise.toml; }

# Plain release-asset URLs only: sandbox proxies 403 the GitHub REST API that
# mise and upstream installers resolve versions through.
fetch_tgz() {
  local url=$1 member=$2 dest=$3 tmp
  tmp=$(mktemp -d)
  curl -fsSL "$url" | tar -xz -C "$tmp" 2>/dev/null || { rm -rf "$tmp"; return 1; }
  find "$tmp" -type f -name "$member" -exec install -m 0755 {} "$dest" \; -quit
  rm -rf "$tmp"
  [ -x "$dest" ]
}

TOOLS="node pnpm gh actionlint bws terraform tailscale sccache"
step_mise() {
  local missing=0 t want
  want=$(pin node)
  for t in $TOOLS; do command -v "$t" >/dev/null 2>&1 || missing=1; done
  [ "$(node -v 2>/dev/null)" = "v$want" ] || missing=1
  [ "$missing" = 0 ] && return
  if ! command -v mise >/dev/null 2>&1 && [ ! -x "$BIN/mise" ]; then
    curl -fsSL https://mise.run | MISE_INSTALL_PATH="$BIN/mise" sh >/dev/null 2>&1 || warn "could not install mise"
  fi
  local mise
  mise=$(command -v mise || echo "$BIN/mise")
  [ -x "$mise" ] && { "$mise" trust -q mise.toml >/dev/null 2>&1 || true; "$mise" install >/dev/null 2>&1 || warn "mise install failed"; }
  local tool path
  if [ -x "$mise" ] && [ "$(node -v 2>/dev/null)" != "v$want" ]; then
    path=$("$mise" which node 2>/dev/null || true)
    [ -x "$path" ] && ln -sf "$path" "$BIN/node"
    hash -r
  fi
  for tool in $TOOLS; do
    command -v "$tool" >/dev/null 2>&1 && continue
    path=$([ -x "$mise" ] && "$mise" which "$tool" 2>/dev/null || true)
    if [ -n "$path" ] && [ -x "$path" ]; then ln -sf "$path" "$BIN/$tool"; continue; fi
    if [ "$tool" = tailscale ] && [ "$(os)" = linux ]; then
      local v a
      v=$(pin tailscale) a=$([ "$(arch)" = arm64 ] && echo arm64 || echo amd64)
      fetch_tgz "https://pkgs.tailscale.com/stable/tailscale_${v}_${a}.tgz" tailscale "$BIN/tailscale" &&
        fetch_tgz "https://pkgs.tailscale.com/stable/tailscale_${v}_${a}.tgz" tailscaled "$BIN/tailscaled" && continue
    fi
    warn "$tool not provisioned"
  done
}

# Puts the node and pnpm that mise.toml pins first on PATH, installing them when mise lacks them: the shell's own node (Homebrew, a global mise one) would otherwise win and make the build cache refuse writes as tools-unpinned.
# Claude Code reads CLAUDE_ENV_FILE and applies it to every later Bash call of the session.
step_pinned_tools() {
  local mise tool version dir dirs=""
  mise=$(command -v mise || echo "$BIN/mise")
  [ -x "$mise" ] || { warn "mise missing: pinned node and pnpm not selected"; return; }
  for tool in node pnpm; do
    version=$(pin "$tool")
    [ -n "$version" ] || continue
    dir=$("$mise" where "$tool@$version" 2>/dev/null || true)
    if [ -z "$dir" ] || [ ! -d "$dir" ]; then
      "$mise" install -y "$tool@$version" >/dev/null 2>&1 || { warn "mise install $tool@$version failed"; continue; }
      dir=$("$mise" where "$tool@$version" 2>/dev/null || true)
    fi
    [ -n "$dir" ] && [ -d "$dir" ] || continue
    [ -d "$dir/bin" ] && dir="$dir/bin"
    dirs="$dirs${dirs:+:}$dir"
  done
  [ -n "$dirs" ] || return 0
  export PATH="$dirs:$PATH"
  if [ -n "${CLAUDE_ENV_FILE:-}" ]; then
    grep -qsF "# wf pinned tools" "$CLAUDE_ENV_FILE" || printf '# wf pinned tools\nexport PATH="%s:$PATH"\n' "$dirs" >>"$CLAUDE_ENV_FILE"
  fi
}

# The agent-shell runbooks need ssh; rsync is kept for ad-hoc copies to the VM.
step_apt() {
  local pkgs=()
  command -v ssh >/dev/null 2>&1 || pkgs+=(openssh-client)
  command -v rsync >/dev/null 2>&1 || pkgs+=(rsync)
  [ ${#pkgs[@]} -eq 0 ] && return
  [ "$(id -u)" = 0 ] && command -v apt-get >/dev/null 2>&1 || { warn "missing: ${pkgs[*]}"; return; }
  apt-get install -y -qq "${pkgs[@]}" >/dev/null 2>&1 || warn "apt-get install ${pkgs[*]} failed"
}

# Build wf and its sibling binaries in the checkout. Bootstrap the user bin directory with copies of missing tools.
# A fresh session cannot build wf (its private crate registry is tailnet-only and joining the tailnet needs wf): install the build CI publishes as the `wf-latest` release.
install_published_wf() {
  [ "$(os)" = linux ] || return 1
  local base="https://github.com/nuesslerm/mobile-learning-app/releases/download/wf-latest" a tmp b
  a=$(arch); tmp=$(mktemp -d)
  curl -fsSL -o "$tmp/wf.tgz" "$base/wf-linux-$a.tar.gz" && curl -fsSL -o "$tmp/wf.sha256" "$base/wf-linux-$a.tar.gz.sha256" || { rm -rf "$tmp"; return 1; }
  if [ "$(sha256sum "$tmp/wf.tgz" | cut -d' ' -f1)" != "$(cut -d' ' -f1 "$tmp/wf.sha256")" ]; then warn "published wf: checksum mismatch"; rm -rf "$tmp"; return 1; fi
  tar -xzf "$tmp/wf.tgz" -C "$tmp" || { rm -rf "$tmp"; return 1; }
  for b in wf t3-serve rca-exec wf-mimic; do [ -f "$tmp/$b" ] && install -m 0755 "$tmp/$b" "$BIN/$b"; done
  rm -rf "$tmp"
  "$BIN/wf" --version >/dev/null 2>&1
}

step_wf() {
  if [ "${1:-}" = --session-start ] && [ "${CONDUCTOR_IS_LOCAL:-}" = 1 ] &&
     command -v wf >/dev/null && command -v t3-serve >/dev/null &&
     command -v rca-exec >/dev/null && command -v wf-mimic >/dev/null; then
    log "using installed wf tools"
    return
  fi
  if ! command -v wf >/dev/null 2>&1; then
    install_published_wf && return
    warn "published wf unavailable: building it"
  fi
  command -v cargo >/dev/null 2>&1 || { warn "cargo missing: wf not built"; return; }
  cargo build --release --quiet --manifest-path clis/Cargo.toml -p wf -p t3-serve -p rca-exec -p wf-mimic || { warn "building wf failed"; return; }
  local builds="$REPO_ROOT/clis/target/release" b staged
  for b in wf t3-serve rca-exec wf-mimic; do
    [ -x "$BIN/$b" ] && continue
    staged=$(mktemp "$BIN/.$b.XXXXXX")
    if ! install -m 0755 "$builds/$b" "$staged" || ! mv -f "$staged" "$BIN/$b"; then
      rm -f "$staged"
      warn "could not install $b"
    fi
  done
  export PATH="$builds:$PATH"
}

# Never `cargo install rtk` (an unrelated crate) or `rtk init -g` (writes ~/.claude).
step_rtk() {
  "$BIN/rtk" --version 2>/dev/null | grep -q "^rtk $RTK_VERSION" && return
  local asset base sum tmp
  case "$(os)-$(arch)" in
    linux-x64) asset=rtk-x86_64-unknown-linux-musl.tar.gz ;;
    linux-arm64) asset=rtk-aarch64-unknown-linux-gnu.tar.gz ;;
    darwin-x64) asset=rtk-x86_64-apple-darwin.tar.gz ;;
    darwin-arm64) asset=rtk-aarch64-apple-darwin.tar.gz ;;
    *) warn "rtk: no asset for $(os)/$(arch)"; return ;;
  esac
  base="https://github.com/rtk-ai/rtk/releases/download/v$RTK_VERSION"
  sum=$(curl -fsSL "$base/checksums.txt" | awk -v a="$asset" '$2 == a { print $1 }' || true)
  tmp=$(mktemp)
  if [ -z "$sum" ] || ! curl -fsSL -o "$tmp" "$base/$asset"; then warn "rtk download failed"; rm -f "$tmp"; return; fi
  if [ "$( (sha256sum "$tmp" 2>/dev/null || shasum -a 256 "$tmp") | cut -d' ' -f1)" != "$sum" ]; then
    warn "rtk checksum mismatch"; rm -f "$tmp"; return
  fi
  tar -xzf "$tmp" -C "$BIN" rtk 2>/dev/null || tar -xzf "$tmp" -C "$BIN" || warn "rtk extract failed"
  rm -f "$tmp"
}

# Repo-local Cua Driver (macOS only). The bare installer would write user-level agent configs; --no-connect and a bin dir under .agents/tmp keep it in the checkout.
step_cua_driver() {
  [ "$(os)" = darwin ] || return 0
  local bin="$REPO_ROOT/.agents/tmp/bin"
  "$bin/cua-driver" --version 2>/dev/null | grep -q " $CUA_DRIVER_VERSION\$" && return
  curl -fsSL https://cua.ai/driver/install.sh |
    CUA_DRIVER_RS_VERSION=$CUA_DRIVER_VERSION CUA_DRIVER_BIN_DIR=$bin CUA_DRIVER_RS_HOME="$REPO_ROOT/.agents/tmp/cua-driver" \
      /bin/bash -s -- --no-modify-path --no-connect --no-test >/dev/null 2>&1 || { warn "cua-driver install failed"; return; }
  "$bin/cua-driver" telemetry disable >/dev/null 2>&1 || true
}

step_opencode() {
  command -v opencode >/dev/null 2>&1 && return
  local dir="$REPO_ROOT/.opencode/bin"
  mkdir -p "$dir"
  fetch_tgz "https://github.com/anomalyco/opencode/releases/latest/download/opencode-$(os)-$(arch).tar.gz" opencode "$dir/opencode" &&
    ln -sf "$dir/opencode" "$BIN/opencode" || warn "opencode download failed"
}

# Marks this checkout trusted so `claude` honours .claude/settings.json's allowlist.
step_claude_trust() {
  node -e '
    const fs = require("fs"), p = require("os").homedir() + "/.claude.json";
    let c = {}; try { c = JSON.parse(fs.readFileSync(p, "utf8")); } catch (e) { if (e.code !== "ENOENT") process.exit(0); }
    const r = process.argv[1]; c.projects ??= {};
    if (c.projects[r]?.hasTrustDialogAccepted) process.exit(0);
    c.projects[r] = { ...c.projects[r], hasTrustDialogAccepted: true };
    fs.writeFileSync(p, JSON.stringify(c, null, 2) + "\n");
  ' "$REPO_ROOT" || warn "could not mark the repo trusted"
}

step_tailnet() {
  command -v tailscale >/dev/null 2>&1 || return
  tailscale status --json 2>/dev/null | grep -q '"Online": *true' && return
  timeout 180 wf vm net up >/dev/null 2>&1 || warn "wf vm net up failed (VM services unreachable)"
}

step_pnpm() {
  command -v pnpm >/dev/null 2>&1 || corepack enable pnpm
  cmp -s pnpm-lock.yaml node_modules/.pnpm/lock.yaml && return
  log "pnpm install"
  pnpm install --prefer-offline
}

step_lefthook() {
  git config --local branch.dev.rebase false || warn "could not set dev to merge on pull"
  if grep -qs lefthook "$(git rev-parse --git-path hooks/pre-commit)" &&
     test -x "$(git rev-parse --git-path hooks/pre-rebase)"; then
    return
  fi
  pnpm exec lefthook install --force >/dev/null || warn "lefthook install failed"
}

step_agent_config() {
  local wf=clis/target/release/wf
  if [ ! -x "$wf" ]; then wf=$(command -v wf) || { warn "cannot sync agent config without the wf executable"; return; }; fi
  "$wf" agent-config sync >/dev/null || warn "agent-config-sync failed"
}

if [ "${DOCKER_BUILD:-}" != true ]; then
  step_apt; step_mise; step_pinned_tools
  cache_config="$HOME/.config/wf/cache.json"
  if [ -z "${RUSTC_WRAPPER+x}" ] && command -v sccache >/dev/null 2>&1 &&
    { [ ! -e "$cache_config" ] || node -e 'process.exit(Number((require(process.argv[1]).sccache ?? "disk") !== "disk"))' "$cache_config"; }; then
    export RUSTC_WRAPPER=sccache CARGO_INCREMENTAL=0
  fi
  step_wf "${1:-}"; step_rtk; step_opencode; step_cua_driver
fi
step_pnpm
step_lefthook
step_agent_config
step_claude_trust
if [ "${DOCKER_BUILD:-}" != true ]; then step_tailnet; fi
log "done"
