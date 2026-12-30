import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, posix } from 'node:path';
import { describe, expect, inject, it } from 'vitest';

import { readersInRepository } from '../../testing/repository.ts';
import { REPO } from '../../testing/fixtures/sample.ts';

const graph = inject('repository');

const T3 = 'clis/t3-serve';
const chainReaders = (file: string) => readersInRepository(file).filter((id) => /^crate-t3-serve:(cargo-integration$|replay-t3-core-)/.test(id));

/** The slices of a replay (`replay-x:1`, `replay-x:2`) run again together. */
const replays = (project: string, file: string) =>
  [...new Set(readersInRepository(file).flatMap((id) => new RegExp(`^${project}:(replay-[^:]+)`).exec(id)?.[1] ?? []))].sort();

/** The files the chain's test code names relative to its crate, a directory standing for its first file. */
function namedByTests(): string[] {
  const sources = ['tests/integration', 'tests/flow/support'].flatMap((dir) => readdirSync(join(REPO, T3, dir)).map((name) => join(REPO, T3, dir, name)).filter((path) => statSync(path).isFile()));
  const named = sources.flatMap((path) => [...readFileSync(path, 'utf8').matchAll(/env!\("CARGO_MANIFEST_DIR"\), "([^"]+)"/g)].map(([, relative]) => posix.join(T3, relative)));
  return [...new Set(named)].map((path) => (statSync(join(REPO, path)).isDirectory() ? (graph.files.find((file) => file.startsWith(`${path}/`)) ?? path) : path));
}

describe('which chain tests read a file', () => {
  it.each([
    `${T3}/contracts/src/domain/payload.rs`, `${T3}/contracts/src/domain/scopes.rs`, `${T3}/http/src/lib.rs`, `${T3}/src/lib.rs`, `${T3}/Cargo.toml`,
    `${T3}/tests/integration.rs`, `${T3}/tests/integration/rig.rs`, `${T3}/tests/flow/support/mod.rs`,
    'docs/plans/rca-parity/coverage/t3-methods.json', 'tooling/t3-conformance/t3-pin.json',
  ])('Given the t3-serve chain, When %s changes, Then the chain runs again', (file) => {
    expect(chainReaders(file)).not.toEqual([]);
  });

  it.each([`${T3}/tests/flow.rs`, `${T3}/tests/flow/pairing.rs`, `${T3}/Dockerfile`, `${T3}/docker-compose.prod.yml`])(
    'Given the t3-serve chain, When only %s changes, Then the chain replays', (file) => {
      expect(chainReaders(file)).toEqual([]);
    });

  it('Given the files the chain\'s test code names, When any of them changes, Then the chain runs again', () => {
    const named = namedByTests();

    expect(named.length).toBeGreaterThanOrEqual(3);
    expect(named.filter((file) => chainReaders(file).length === 0)).toEqual([]);
  });
});

describe('which replays read a file', () => {
  const ORCA = ['replay-orca-core', 'replay-orca-map-accounts', 'replay-orca-map-git', 'replay-orca-map-terminal', 'replay-orca-map-workspace'];
  const T3_FEATURES = ['core_http', 'core_orchestration', 'core_server', 'pull_requests', 'terminal', 'vcs'].map((name) => `replay-t3-core-${name}`);
  const CORE = T3_FEATURES.filter((name) => name.includes('-core_'));

  it.each<[string, string, string[]]>([
    ['one mapping crate', 'clis/orca-serve/map-git/src/lib.rs', ['replay-orca-map-git']],
    ['a mapping crate others build on', 'clis/orca-serve/map-workspace/src/lib.rs', ['replay-orca-map-git', 'replay-orca-map-terminal', 'replay-orca-map-workspace']],
    ['a cassette', 'clis/orca-serve/cassettes/orca-v1.4.259-recorded/known-gaps.json', ORCA],
    ['the wiring', 'clis/orca-serve/src/infrastructure/wiring.rs', ORCA],
    ['the core', 'clis/orca-serve/core/src/lib.rs', ORCA],
  ])('Given %s of orca-serve, When %s changes, Then only the replays built on it run again', (_what, file, expected) => {
    expect(replays('crate-orca-serve', file).filter((name) => ORCA.includes(name))).toEqual(expected);
  });

  it.each<[string, string, string[]]>([
    ['the terminal use case', `${T3}/core/src/application/usecases/terminal.rs`, [...CORE, 'replay-t3-core-terminal']],
    ['a use case two features name', `${T3}/core/src/application/usecases/pr_checkout.rs`, [...CORE, 'replay-t3-core-pull_requests', 'replay-t3-core-vcs']],
    ['a file no feature names', `${T3}/core/src/application/rpc/mod.rs`, T3_FEATURES],
  ])('Given %s of t3-serve, When %s changes, Then the features that own it and the ones without files run again', (_what, file, expected) => {
    expect(replays('crate-t3-serve', file).filter((name) => T3_FEATURES.includes(name))).toEqual([...expected].sort());
  });
});

describe('which release builds read a file', () => {
  const releases = (file: string) => readersInRepository(file).filter((id) => id.endsWith(':cargo-build-release'));

  it('Given the released binaries, When a test or a nested TypeScript project changes, Then none is rebuilt', () => {
    expect(releases('clis/pipeline/tests/flow.rs')).toEqual([]);
    expect(releases('clis/harness-browser/plugins/device-frame-ui/src/index.ts')).toEqual([]);
  });

  it('Given the released binaries, When the browser harness changes, Then only wf is rebuilt', () => {
    expect(releases('clis/harness-browser/src/infrastructure/browser.rs')).toEqual(['crate-wf:cargo-build-release']);
  });
});
