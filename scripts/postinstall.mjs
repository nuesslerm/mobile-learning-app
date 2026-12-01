#!/usr/bin/env node
// On a dev machine: build the Rust wf with cargo, sync the generated agent config, and link the slot registry.
// A backend Dockerfile's filtered install (DOCKER_BUILD=true) and CI (install-wf builds wf) skip all of it.
import { execSync, spawnSync } from 'node:child_process';
import {
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  readlinkSync,
  symlinkSync,
  unlinkSync,
} from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

function run(cmd, env) {
  execSync(cmd, { stdio: 'inherit', env });
}

function diskSccache() {
  try {
    const config = JSON.parse(readFileSync(join(process.env.HOME ?? '', '.config/wf/cache.json'), 'utf8'));
    return (config.sccache ?? 'disk') === 'disk';
  } catch (error) {
    if (error.code === 'ENOENT') return true;
    process.stderr.write('[postinstall] could not read the wf cache config\n');
    return false;
  }
}

// Upsert a symlink from repo-root/.local/registry.json to wf's machine-local
// slot registry ($XDG_STATE_HOME/wf-registry/registry.json, default
// ~/.local/state/wf-registry/registry.json), so the registry is always
// visible in-tree without guesswork. Non-fatal: a developer convenience, not
// required in CI.
function ensureRegistrySymlink() {
  const repoRoot = join(fileURLToPath(import.meta.url), '..', '..');
  const localDir = join(repoRoot, '.local');
  const linkPath = join(localDir, 'registry.json');
  const xdg = process.env.XDG_STATE_HOME;
  const base = xdg ?? join(process.env.HOME || '~', '.local', 'state');
  const target = join(base, 'wf-registry', 'registry.json');

  try {
    mkdirSync(localDir, { recursive: true });

    try {
      const stat = lstatSync(linkPath);
      if (stat.isSymbolicLink() && readlinkSync(linkPath) === target) return; // already correct
      unlinkSync(linkPath);
    } catch {
      // doesn't exist, fine
    }

    symlinkSync(target, linkPath, 'file');
  } catch (err) {
    console.warn('[ensure-registry-symlink] skipped:', err.message);
  }
}

if (process.env.DOCKER_BUILD === 'true') {
  // Nothing: the image builds only its own service.
} else if (process.env.CI === 'true') {
  // A workflow gets wf from the wf-build artifact or .github/actions/install-wf; a cold release build here costs
  // 15 to 40 minutes per job.
  console.warn('[postinstall] CI: the wf binary comes from install-wf, not built here');
} else {
  // The wf CLI is a Rust binary: cargo builds it once (and again when a source changed), with the t3-serve, rca-exec and wf-mimic
  // binaries it runs beside it. A machine without a toolchain keeps whatever binaries are already there and says so.
  try {
    execSync('cargo --version', { stdio: 'ignore' });
    const useSccache = process.env.RUSTC_WRAPPER === undefined
      && diskSccache()
      && spawnSync('sccache', ['--version'], { stdio: 'ignore' }).status === 0;
    const env = useSccache ? { ...process.env, RUSTC_WRAPPER: 'sccache', CARGO_INCREMENTAL: '0' } : process.env;
    run('cargo build --release -p wf -p t3-serve -p rca-exec -p wf-mimic --manifest-path clis/Cargo.toml', env);
  } catch {
    console.warn('[postinstall] no cargo on PATH: the wf binary was not built');
  }
  // The sync lives in the Rust wf binary; a fresh clone has none until cargo builds it.
  if (existsSync(new URL('../clis/target/release/wf', import.meta.url))) {
    run('pnpm run sync:agent-config');
  }
  ensureRegistrySymlink();
}
