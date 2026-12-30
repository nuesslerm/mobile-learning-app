import { describe, expect, inject, it } from 'vitest';

import { fileReaders } from '../../core/graph.ts';

const graph = inject('sample');

const KIT = 'crate-kit:cargo-flow';
const HELPER = 'crate-helper:cargo-flow';
const CHAIN = 'crate-chain:cargo-flow';
const SVC = 'crate-svc:cargo-flow';
const [ALPHA, BETA, MISC] = ['alpha', 'beta', 'misc'].map((module) => `crate-tool:cargo-flow-${module}`);
const TOOL = [ALPHA, BETA, MISC];
const HELPER_USERS = [HELPER, SVC, ...TOOL];

const [NORTH, SOUTH] = ['north', 'south'].map((group) => `crate-chain:cargo-integration-${group}`);
const CHAIN_INTEGRATION = ['crate-chain:cargo-integration', NORTH, SOUTH];
const SVC_INTEGRATION = 'crate-svc:cargo-integration';
const INTEGRATION = [SVC_INTEGRATION, ...CHAIN_INTEGRATION];

const clippy = (...crates: string[]) => crates.map((name) => `crate-${name}:cargo-clippy`);
const unit = (...crates: string[]) => crates.map((name) => `crate-${name}:cargo-unit`);

const kinds = {
  flow: /:cargo-flow/,
  integration: /:cargo-integration/,
  check: /:cargo-(clippy|unit)$/,
};
const readers = (kind: keyof typeof kinds, file: string) => fileReaders(graph, file).filter((id) => kinds[kind].test(id)).sort();

type Case = [what: string, file: string, expected: string[]];

describe('which flow tests of the sample read a file', () => {
  it.each<Case>([
    ["one module's test", 'clis/tool/tests/flow_units/testing/alpha.rs', [ALPHA]],
    ["another module's test", 'clis/tool/tests/flow_units/testing/beta.rs', [BETA]],
    ['the third module', 'clis/tool/tests/flow_units/testing/misc.rs', [MISC]],
    ['the support every module shares', 'clis/tool/tests/flow/support/mod.rs', TOOL],
    ['the list of modules', 'clis/tool/tests/flow.rs', TOOL],
    ["the crate's source", 'clis/tool/src/main.rs', TOOL],
    ["the crate's manifest", 'clis/tool/Cargo.toml', TOOL],
    ['a nested crate it builds', 'clis/tool/alpha/src/lib.rs', TOOL],
    ['a crate it builds', 'clis/kit/src/lib.rs', [KIT, ...TOOL]],
    ["that crate's own flow test", 'clis/kit/tests/flow.rs', [KIT]],
    ['a data file it declares', 'clis/assets/logo.txt', TOOL],
    ['a crate nested in the declared directory, which it does not build', 'clis/assets/gen/src/lib.rs', []],
    ['a crate whose binary it runs', 'libraries/helper/src/main.rs', HELPER_USERS],
    ["that crate's manifest", 'libraries/helper/Cargo.toml', HELPER_USERS],
    ["that crate's workspace manifest", 'libraries/Cargo.toml', HELPER_USERS],
    ["that workspace's cargo config", 'libraries/.cargo/config.toml', HELPER_USERS],
    ["that crate's own flow test", 'libraries/helper/tests/flow.rs', [HELPER]],
    ['a crate nested in it, which it does not build', 'libraries/helper/plugin/src/lib.rs', []],
    ["the chain's source", 'clis/chain/src/main.rs', [CHAIN]],
    ["the chain's flow test", 'clis/chain/tests/flow.rs', [CHAIN]],
    ["the table only the chain's integration tests name", 'clis/rows/table.json', []],
    ["the service's source", 'backend/svc/rs/src/main.rs', [SVC]],
    ['a crate the service builds', 'backend/svc/core/src/lib.rs', [SVC]],
    ["the service's flow test", 'backend/svc/rs/tests/flow.rs', [SVC]],
    ["the service's other test file", 'backend/svc/rs/tests/log_lines.rs', [SVC]],
    ['the fixtures it declares', 'backend/svc/tests/fixtures/session.json', [SVC]],
    ["the service workspace's cargo config", 'backend/svc/.cargo/config.toml', [SVC]],
    ["the service workspace's manifest", 'backend/svc/Cargo.toml', [SVC]],
    ['a TypeScript test of the package', 'backend/svc/tests/e2e/app.test.ts', []],
    ["the package's Dockerfile", 'backend/svc/Dockerfile', []],
  ])('Given %s, When %s changes, Then exactly the tests that read it run again', (_what, file, expected) => {
    expect(readers('flow', file)).toEqual([...expected].sort());
  });
});

describe('which integration tests of the sample read a file', () => {
  it.each<Case>([
    ["the chain's source", 'clis/chain/src/main.rs', CHAIN_INTEGRATION],
    ["the chain's integration test", 'clis/chain/tests/integration.rs', CHAIN_INTEGRATION],
    ['the table its rows come from', 'clis/rows/table.json', CHAIN_INTEGRATION],
    ['the files of one group', 'clis/chain/tests/sets/north/case.json', [NORTH]],
    ['the files of another group', 'clis/chain/tests/sets/south/case.json', [SOUTH]],
    ['the service it runs, from another workspace', 'backend/svc/rs/src/main.rs', INTEGRATION],
    ['a crate that service builds', 'backend/svc/core/src/lib.rs', INTEGRATION],
    ["that service's workspace manifest", 'backend/svc/Cargo.toml', INTEGRATION],
    ["that workspace's cargo config", 'backend/svc/.cargo/config.toml', INTEGRATION],
    ["the service's integration test", 'backend/svc/rs/tests/integration.rs', [SVC_INTEGRATION]],
    ["fixtures only the service's flow tests declare", 'backend/svc/tests/fixtures/session.json', []],
    ['a TypeScript test of the package', 'backend/svc/tests/e2e/app.test.ts', []],
    ['the helper both run, from a third workspace', 'libraries/helper/src/main.rs', INTEGRATION],
    ["the helper's workspace manifest", 'libraries/Cargo.toml', INTEGRATION],
    ["the helper's cargo config", 'libraries/.cargo/config.toml', INTEGRATION],
  ])('Given %s, When %s changes, Then exactly the tests that read it run again', (_what, file, expected) => {
    expect(readers('integration', file)).toEqual([...expected].sort());
  });
});

describe('which Rust checks of the sample read a file', () => {
  it.each<Case>([
    ['a crate nested in a declared directory', 'clis/assets/gen/src/lib.rs', clippy('assets-gen')],
    ['a crate others only run', 'libraries/helper/src/main.rs', clippy('helper')],
    ['a crate the service builds', 'backend/svc/core/src/lib.rs', [...unit('svc-core'), ...clippy('svc-core', 'svc')]],
    ['a flow test, which clippy lints', 'backend/svc/rs/tests/flow.rs', clippy('svc')],
    ['fixtures a flow test declares', 'backend/svc/tests/fixtures/session.json', []],
    ["a workspace's cargo config", 'backend/svc/.cargo/config.toml', [...unit('svc-core'), ...clippy('svc-core', 'svc')]],
  ])('Given %s, When %s changes, Then exactly the checks that build it run again', (_what, file, expected) => {
    expect(readers('check', file)).toEqual([...expected].sort());
  });
});

describe('which crates of the sample depend on the CPU', () => {
  it('Given crates that differ only in how they name a CPU, When the CPU changes, Then only the one that says so and the one whose code asks run again', () => {
    const tiers = ['plain', 'flagged', 'detected', 'quoted', 'waived', 'leaning'];
    const onCpu = graph.targets.filter((target) => target.runtime.some((command) => command.includes('process.arch'))).map((target) => target.id);
    const checks = (crate: string) => [`crate-${crate}:cargo-clippy`, `crate-${crate}:cargo-flow`];

    expect(onCpu.filter((id) => tiers.flatMap(checks).includes(id)).sort()).toEqual([...checks('detected'), ...checks('flagged')].sort());
  });
});
