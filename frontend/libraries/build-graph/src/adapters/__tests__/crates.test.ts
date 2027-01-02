import { describe, expect, inject, it } from 'vitest';

import { readersInRepository } from '../../testing/repository.ts';

const graph = inject('repository');

const SERVICES = ['leetcode-auth-cookie-capture-rs', 'leetcode-backend-rs', 'rca-service', 'reporting-service-rs'];
const CRATES = ['agent-config-sync', 'cdp', 'cli-http', 'harness-flow', 'knowledge', 'rca-core', 'rca-ladder', 'wf', 'rca', 'wf-bench', 'build-cache', 'ci-database', 'wf-harness', 'wf-login', 'pipeline', 'secrets', 'deploy', 'wf-tailnet'];
const WATCHED = [...SERVICES, ...CRATES];

/** The watched crates whose flow tests read the file. */
function flowTestsReading(file: string): string[] {
  const projects = readersInRepository(file).flatMap((id) => /^crate-(.+?):flow/.exec(id)?.[1] ?? []);
  return [...new Set(projects)].filter((name) => WATCHED.includes(name)).sort();
}

const WF = ['deploy', 'wf'];
const BUILDS_SECRETS = ['agent-config-sync', 'harness-flow', 'rca', 'secrets', 'wf-bench', 'build-cache', 'ci-database', 'wf-harness', 'wf-login', 'wf-tailnet', 'pipeline', ...WF];
const BUILDS_KIT = ['knowledge', ...BUILDS_SECRETS];
const BUILDS_HARNESS = ['harness-flow', 'wf-harness', 'wf-bench', 'pipeline', ...WF];

describe('which flow tests read a file', () => {
  it.each<[string, string, string[]]>([
    ['the cache crate the planner builds on', 'clis/build-cache/src/infrastructure/cache_runs.rs', ['build-cache', 'pipeline', ...WF]],
    ['the CI database crate the publisher and the planner build on', 'clis/ci-database/src/infrastructure/ci_db.rs', ['build-cache', 'ci-database', ...BUILDS_HARNESS]],
    ['a crate the CLIs build, and the agent service through its own dependencies', 'clis/http/src/lib.rs', ['rca-service', 'cli-http', 'cdp', ...BUILDS_KIT]],
    ['the kit every wf crate builds, and the executor the agent service runs', 'clis/wf-kit/src/infrastructure/args.rs', ['rca-service', ...BUILDS_KIT]],
    ['the crate that publishes updates', 'clis/deploy/src/infrastructure/ship_eas.rs', WF],
    ['the crate that reads VM logs', 'clis/deploy/src/infrastructure/vm_logs.rs', WF],
    ['the login crate and the desktop listener', 'clis/wf-login/src/infrastructure/vnc/engine.rs', ['wf-login', 'wf']],
    ['the device harness', 'clis/harness-core/src/infrastructure/device/lua.rs', BUILDS_HARNESS],
    ['the VM crate', 'clis/wf-tailnet/src/infrastructure/tailnet.rs', ['wf-tailnet', 'rca', 'wf-login', ...BUILDS_HARNESS]],
    ['the crate that asks other models', 'clis/rca/src/infrastructure/dispatch.rs', ['rca', 'wf-bench', 'wf']],
    ['the benchmark crate', 'clis/wf-bench/src/infrastructure/bench.rs', ['wf-bench', 'wf']],
    ['the secrets crate', 'clis/secrets/src/infrastructure/secrets/util.rs', BUILDS_SECRETS],
    ['the list of secrets, which the test kit and the model ladder read too', 'clis/secrets/src/data/registry.json', ['rca-ladder', ...BUILDS_KIT]],
    ['a library no service builds into its flow tests', 'libraries/agent-api/agent-api-agent/src/domain/events.rs', []],
    ['the planner crate', 'clis/pipeline/src/infrastructure/ci_comment.rs', ['pipeline', ...WF]],
    ['wf itself', 'clis/wf/src/main.rs', ['wf']],
    ['a crate wf runs as a separate binary', 'clis/t3-serve/src/infrastructure/verbs.rs', []],
    ['a crate every service takes from the registry', 'backend/service-kit/src/infrastructure/heartbeat.rs', []],
    ['a library a CLI and a service take from the registry', 'libraries/rca-core/src/domain/opencode.rs', ['rca-core', 'rca-ladder']],
    ['doubles that flow tests share', 'clis/wf-testkit/src/testing/stubs.rs', BUILDS_KIT],
    ["one crate's flow test", 'clis/cdp/tests/flow.rs', ['cdp']],
    ['the flow test of a crate inside a service', 'backend/leetcode-backend/service/tests/flow.rs', ['leetcode-backend-rs']],
    ['another workspace\'s lockfile, whole', 'libraries/Cargo.lock', []],
    ['the service-kit lockfile, whole', 'backend/Cargo.lock', []],
    ['a TypeScript library', 'tooling/browser-harness/src/core/contracts.ts', []],
    ['the manifest of a service, which a check of the whole repository reads', 'backend/leetcode-backend/service/Cargo.toml', ['leetcode-backend-rs']],
    ['a doc', 'docs/plans/nx-cache/plan.md', []],
  ])('Given %s, When %s changes, Then exactly the flow tests that build or run it run again', (_what, file, expected) => {
    expect(flowTestsReading(file)).toEqual([...expected].sort());
  });

  it('Given a CLI lockfile, When a Rust target depends on part of it, Then the target reads its own entries and not the file', () => {
    const sliced = graph.targets.filter((target) => target.runtime.some((command) => command.includes('cargo-lock-slice.ts clis/Cargo.lock'))).map((target) => target.id);

    for (const crate of CRATES.filter((name) => !name.startsWith('rca-'))) {
      expect(sliced.some((id) => id.startsWith(`crate-${crate}:flow`)), crate).toBe(true);
    }
    expect(flowTestsReading('clis/Cargo.lock')).toEqual([]);
  });

  it('Given crates that split their end-to-end tests into modules, When one module changes, Then only its target and the lint of its crate run again', () => {
    const read = (file: string) => readersInRepository(file).filter((id) => id.includes(':e2e-'));
    const all = graph.targets.map((target) => target.id).filter((id) => id.startsWith('crate-wf-harness:e2e-'));

    expect(all.length).toBeGreaterThan(1);
    expect(read('clis/wf-harness/tests/e2e_units/testing/profiling.rs')).toEqual(['crate-wf-harness:e2e-profiling']);
    expect(read('clis/wf-harness/tests/e2e.rs')).toEqual(all);
    expect(read('clis/wf-kit/src/infrastructure/args.rs')).toEqual(expect.arrayContaining(all));
    expect(read('docs/plans/nx-cache/plan.md')).toEqual([]);
  });

  it('Given a flow test that reads another project, When that project changes, Then the lint of the crate does not run again', () => {
    const checked = (file: string) => readersInRepository(file).filter((id) => id === 'crate-wf:check');

    expect(checked('clis/wf/src/main.rs')).toHaveLength(1);
    expect(checked('frontend/mla-tamagui/features/tamil-writing/ui/TamilStack.tsx')).toEqual([]);
  });

  it.each([
    ['a fixture another crate compiles in', 'libraries/agent-api/agent-api-agent/tests/fixtures/thread-events.jsonl', 'crate-orca-map-agent:check'],
    ['a Markdown file a crate compiles in', '.opencode/agents/read-only.md', 'crate-knowledge:build-release'],
    ['a Markdown file a crate compiles in', '.opencode/agents/read-only.md', 'crate-knowledge:unit'],
  ])('Given %s, When %s changes, Then %s runs again', (_what, file, reader) => {
    expect(readersInRepository(file)).toContain(reader);
  });
});
