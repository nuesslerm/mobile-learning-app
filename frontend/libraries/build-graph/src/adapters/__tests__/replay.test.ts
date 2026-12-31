import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, type TestContext } from 'vitest';

import type { Graph } from '../../core/graph.ts';
import { createSample, type Sample } from '../../testing/fixtures/sample.ts';
import { loadGraph } from '../engine.ts';

type Test = Pick<TestContext, 'onTestFinished'>;
function sample({ onTestFinished }: Test): Sample {
  const created = createSample();
  onTestFinished(created.remove);
  return created;
}

const pin = (root: string, playwright: string | null) =>
  writeFileSync(join(root, 'pnpm-lock.yaml'), `lockfileVersion: '9.0'\n\npackages:\n${playwright ? `\n  playwright-core@${playwright}:\n    resolution: {integrity: sha512-x}\n` : ''}`);
function installed(root: string, machine: string, build: string): string {
  const browsers = join(root, `browsers-${machine}`);
  mkdirSync(join(browsers, build), { recursive: true });
  return browsers;
}

const FLOW = ['flow', 'flow-alpha', 'flow-beta', 'flow-misc'];
const TOOL = ['alpha', 'beta', 'misc'].map((module) => `test tool flow ${module}::`);
const moved = (before: Graph, after: Graph) => after.targets.filter((target) => before.targets.find(({ id }) => id === target.id)?.hash !== target.hash).map(({ id }) => id).sort();

describe.concurrent('a target that already passed', () => {
  it('Given flow tests that passed, When nothing or one file changes, Then nothing or only its readers really run', async (test) => {
    const workspace = sample(test);
    const first = await workspace.run(FLOW);
    expect(first.passed, first.said).toBe(true);
    expect(first.ran).toEqual(expect.arrayContaining(['test kit flow', 'test chain flow', 'test helper flow', 'test svc flow log_lines', ...TOOL]));

    expect((await workspace.run(FLOW)).ran).toEqual([]);
    const edited = await workspace.edited('clis/tool/tests/flow_units/testing/alpha.rs', (text) => `${text}// edited\n`, () => workspace.run(FLOW));
    expect(edited.ran).toEqual(['test tool flow alpha::']);
    expect((await workspace.run(FLOW)).ran, 'the file is back').toEqual([]);
  });

  it('Given a test that failed, When it runs again unchanged, Then it really runs, and its pass is what is saved', async (test) => {
    const workspace = sample(test);
    const failed = await workspace.run(['flow'], { FAIL: 'test kit flow' });
    expect(failed.passed).toBe(false);

    expect((await workspace.run(['flow'])).ran).toContain('test kit flow');
    expect((await workspace.run(['flow'])).ran).toEqual([]);
  });

  it('Given an integration test that left run records, When it is replayed in a clean checkout, Then the same records are back', async (test) => {
    const workspace = sample(test);
    const targets = ['integration', 'integration-north', 'integration-south'];
    const first = await workspace.run(targets);
    expect(first.passed, first.said).toBe(true);
    const records = join(workspace.root, '.agents/tmp/test-output');
    const north = join(records, 'chain/integration-north/suite/set/trace.json');
    expect(readFileSync(north, 'utf8')).toContain('sets::north::');

    rmSync(records, { recursive: true });
    expect((await workspace.run(targets)).ran).toEqual([]);

    expect(readFileSync(north, 'utf8')).toContain('sets::north::');
    expect(existsSync(join(records, 'svc/integration/suite/set/trace.json'))).toBe(true);
  });
});

describe.concurrent('the key a target is saved under', () => {
  it('Given the same files in two checkouts, When both are keyed, Then every key is the same', async (test) => {
    const [here, there] = await Promise.all([sample(test), sample(test)].map(({ root }) => loadGraph(root, { hash: true })));

    expect(here.targets.length).toBeGreaterThan(30);
    expect(moved(here, there)).toEqual([]);
  });

  it.for<[string, string, string, string, string[]]>([
    ['a package only one crate reaches', 'clis/Cargo.lock', '"aaa"', '"aab"', ['tool', 'tool-alpha']],
    ['a package two crates reach', 'clis/Cargo.lock', '"bbb"', '"bbc"', ['kit', 'tool']],
    ['a package nothing reaches from outside', 'libraries/Cargo.lock', '"ddd"', '"dde"', ['helper-plugin']],
    ['a lockfile that no longer parses', 'clis/Cargo.lock', '[[package]]', '[[package', ['assets-gen', 'chain', 'kit', 'tool', 'tool-alpha']],
    ['a comment', 'clis/Cargo.lock', 'version = 4', 'version = 4 # edited', []],
  ])('Given %s, When it changes in the lockfile, Then only the crates that reach it get new keys', async ([_what, file, from, to, crates], test) => {
    const workspace = sample(test);
    const before = await loadGraph(workspace.root, { hash: true });
    const after = await workspace.edited(file, (text) => text.replace(from, to), () => loadGraph(workspace.root, { hash: true }));

    const linted = moved(before, after).filter((id) => id.endsWith(':check'));
    expect(linted).toEqual(crates.map((crate) => `crate-${crate}:check`).sort());
  });

  it('Given a pinned Playwright, When two machines have different Chromium builds, Then the browser key follows the pin, and the installed build only without one', (test) => {
    const { root } = sample(test);
    const chromium = () => execFileSync(process.execPath, ['--disable-warning=MODULE_TYPELESS_PACKAGE_JSON', 'tooling/build-engine/chromium-build.ts'], { cwd: root, encoding: 'utf8', env: { ...process.env, PLAYWRIGHT_BROWSERS_PATH: browsers } }).trim();
    let browsers = installed(root, 'one', 'chromium-1234');
    pin(root, '1.62.1');
    const first = chromium();
    browsers = installed(root, 'two', 'chromium-1243');
    expect(chromium()).toBe(first);

    pin(root, '1.63.0');
    expect(chromium()).not.toBe(first);
    pin(root, null);
    expect(chromium()).toBe('chromium-1243');
  });
});

describe.concurrent('a mistake in a manifest', () => {
  it.for<[string, string, string, string, string]>([
    ['a flow test that runs an unknown crate', 'clis/tool/Cargo.toml', 'uses = ["helper"]', 'uses = ["helpr"]', 'tool: [package.metadata.flow] uses names "helpr"'],
    ['groups written by hand', 'clis/tool/Cargo.toml', 'uses = ["helper"]', 'uses = ["helper"]\ngroups = { legacy = [] }', 'remove flow.groups and flow.shared'],
    ['an integration test that runs an unknown crate', 'clis/chain/Cargo.toml', '"svc"', '"svcs"', 'chain: [package.metadata.integration] uses names "svcs"'],
    ['a package script that tests a crate', 'backend/svc/package.json', '"dev"', '"test:unit"', '`test:unit` runs cargo'],
    ['a test outside the modules', 'clis/tool/tests/flow/support/mod.rs', 'pub fn tool() {}', 'pub fn tool() {}\n#[tokio::test]\nasync fn unowned() {}', 'flow/support/mod.rs'],
  ])('Given %s, When the graph is loaded, Then it is refused by name', async ([_what, file, from, to, named], test) => {
    const workspace = sample(test);

    await expect(workspace.edited(file, (text) => text.replace(from, to), () => loadGraph(workspace.root))).rejects.toThrow(named);
  });

  it('Given a target that reads a crate inside its package as its own, When the graph is loaded, Then that pattern is listed and one for its own files is not', async (test) => {
    const workspace = sample(test);
    const check = { cache: true, command: 'true', inputs: ['{projectRoot}/core/src/**', { fileset: '!{projectRoot}/core/src/lib.rs' }, '{projectRoot}/tests/**', '{workspaceRoot}/backend/svc/core/src/**'] };

    const graph = await workspace.edited('backend/svc/package.json', (text) => JSON.stringify({ ...JSON.parse(text), nx: { targets: { check } } }), () => loadGraph(workspace.root));

    expect(graph.targets.find(({ id }) => id === '@fx/svc:check')?.nested).toEqual(['{projectRoot}/core/src/**', '!{projectRoot}/core/src/lib.rs']);
  });
});
