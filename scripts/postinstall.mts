#!/usr/bin/env node
// On a dev machine: build the Rust wf with cargo, sync the generated agent config, and link the slot registry.
// A backend Dockerfile's filtered install (DOCKER_BUILD=true) and CI (install-wf builds wf) skip all of it.
import { execFileSync } from 'node:child_process';
import {
  existsSync,
  lstatSync,
  mkdirSync,
  readFileSync,
  readlinkSync,
  symlinkSync,
  unlinkSync,
} from 'node:fs';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const repoRoot = fileURLToPath(new URL('../', import.meta.url));

// Upsert a symlink from repo-root/.local/registry.json to wf's machine-local
// slot registry ($XDG_STATE_HOME/wf-registry/registry.json, default
// ~/.local/state/wf-registry/registry.json), so the registry is always
// visible in-tree without guesswork. Non-fatal: a developer convenience, not
// required in CI.
function ensureRegistrySymlink() {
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
    process.stderr.write(`[ensure-registry-symlink] skipped: ${err instanceof Error ? err.message : String(err)}\n`);
  }
}

if (process.env.DOCKER_BUILD === 'true') {
  // Nothing: the image builds only its own service.
} else if (process.env.CI === 'true') {
  // A workflow gets wf from the wf-build artifact or .github/actions/install-wf; a cold release build here costs
  // 15 to 40 minutes per job.
  process.stderr.write('[postinstall] CI: the wf binary comes from install-wf, not built here\n');
} else {
  const manifest = new URL('../clis/wf/src/infrastructure/external-binaries.json', import.meta.url);
  const external: Record<string, string> = JSON.parse(readFileSync(manifest, 'utf8'));
  const packages = ['wf', ...new Set(Object.values(external))];
  const target = resolve(repoRoot, process.env.CARGO_TARGET_DIR ?? 'clis/target');
  const bootstrap = join(target, '.wf-cache-bootstrap');
  const launcher = join(target, 'debug', 'wf-lazy');
  const args = ['build', '--locked', '--manifest-path', 'clis/Cargo.toml', '--target-dir', target];
  const cache = ['cache', 'sccache', '--', 'cargo'];
  const opts = { cwd: repoRoot, stdio: 'inherit' as const };
  if (existsSync(bootstrap)) {
    execFileSync(bootstrap, [...cache, ...args, '-p', 'wf-lazy'], opts);
  } else {
    execFileSync('cargo', [...args, '-p', 'wf-lazy'], opts);
  }
  execFileSync(launcher, [...cache, ...args, '--release', ...packages.flatMap((name) => ['-p', name])], opts);
  execFileSync(join(target, 'release', 'wf'), ['agent-config', 'sync'], opts);
  ensureRegistrySymlink();
}
