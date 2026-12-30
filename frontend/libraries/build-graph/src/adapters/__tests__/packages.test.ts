import { describe, expect, inject, it } from 'vitest';

import { readersInRepository } from '../../testing/repository.ts';
import { REPO } from '../../testing/fixtures/sample.ts';

const graph = inject('repository');
const [HARNESS, FRAME, AGENT, BACKEND] = ['@tooling/browser-harness', '@tooling/device-frame-ui', '@app/remote-chat-agent', '@app/leetcode-backend'];

/** The typecheck, lint and unit targets of these packages that read the file. */
const checks = (packages: string[], file: string) =>
  readersInRepository(file).filter((id) => packages.some((name) => ['typecheck', 'lint', 'test:unit'].some((target) => id === `${name}:${target}`))).sort();
const of = (name: string, ...targets: string[]) => targets.map((target) => `${name}:${target}`);

describe('which package checks read a file', () => {
  it.each<[string, string, string[]]>([
    ['a library both build on', 'tooling/browser-harness/src/core/contracts.ts', [...of(HARNESS, 'typecheck', 'lint', 'test:unit'), ...of(FRAME, 'typecheck', 'test:unit')]],
    ['the frame whose page the harness builds', 'clis/harness-browser/plugins/device-frame-ui/src/adapters/App.tsx', [...of(FRAME, 'typecheck', 'lint', 'test:unit'), ...of(HARNESS, 'typecheck', 'test:unit')]],
    ['an unrelated library', 'frontend/libraries/gesture-geometry/src/index.ts', []],
    ['a doc', 'docs/plans/nx-cache/plan.md', []],
  ])('Given %s, When %s changes, Then exactly the checks of its users run again', (_what, file, expected) => {
    expect(checks([HARNESS, FRAME], file)).toEqual([...expected].sort());
  });

  it.each<[string, string, string[]]>([
    ["the agent's Dockerfile", 'backend/remote-chat-agent/Dockerfile', []],
    ["the executor image's Dockerfile", 'infra/rca-exec/Dockerfile', []],
    ["the agent's compose file", 'backend/remote-chat-agent/docker-compose.prod.yml', []],
    ["the backend's Dockerfile", 'backend/leetcode-backend/Dockerfile', []],
    ["the backend's compose file", 'backend/leetcode-backend/docker-compose.yml', []],
    ['a source of a crate the agent runs', 'backend/remote-chat-agent/core/src/lib.rs', of(AGENT, 'typecheck', 'test:unit')],
  ])('Given %s, When %s changes, Then only checks that can notice run again', (_what, file, expected) => {
    expect(checks([AGENT, BACKEND], file)).toEqual([...expected].sort());
  });

  it("Given the app, When a doc its unit test reads or its own source changes, Then the export runs again only for the source", () => {
    const app = (file: string) => readersInRepository(file).filter((id) => ['mla-tamagui:test:unit', 'mla-tamagui:export:web'].includes(id)).sort();

    expect(app('docs/solutions/workflow/eas-publishing.md')).toEqual(['mla-tamagui:test:unit']);
    expect(app('frontend/mla-tamagui/app/_layout.tsx')).toEqual(['mla-tamagui:export:web', 'mla-tamagui:test:unit']);
  });

  it('Given the list of TypeScript files, When it changes, Then no Rust target runs again', () => {
    expect(readersInRepository('tsconfig.json').filter((id) => id.includes(':cargo-'))).toEqual([]);
  });
});

describe('which toolchain a target reads', () => {
  const runtimeOf = (id: string) => graph.targets.find((target) => target.id === id)?.runtime ?? [];

  it('Given a TypeScript check, When it is keyed, Then Node and pnpm versions count and Rust does not', () => {
    const runtime = runtimeOf(`${HARNESS}:typecheck`);

    expect(runtime).toEqual(expect.arrayContaining(['node --version', 'pnpm --version']));
    expect(runtime.join()).not.toContain('rustc');
  });

  it('Given a Rust check, When it is keyed, Then the Rust version counts and Node and pnpm do not', () => {
    const runtime = runtimeOf('crate-cdp:cargo-clippy');

    expect(runtime).toContain('rustc --version');
    expect(runtime).not.toContain('node --version');
    expect(runtime).not.toContain('pnpm --version');
  });

  it('Given any target, When it is keyed, Then no input names a path of this checkout', () => {
    expect([...graph.files, ...graph.targets.flatMap((target) => [...target.runtime, target.command])].filter((input) => input.includes(REPO))).toEqual([]);
  });
});
