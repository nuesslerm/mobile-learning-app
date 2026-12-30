import { globSync, readFileSync } from 'node:fs';
import { dirname, join, posix } from 'node:path';
import { describe, expect, inject, it } from 'vitest';

import { readersInRepository } from '../../testing/repository.ts';
import { REPO } from '../../testing/fixtures/sample.ts';

const graph = inject('repository');
const target = (id: string) => graph.targets.find((candidate) => candidate.id === id);
const owners = (name: string) => graph.targets.filter(({ id }) => id.endsWith(`:${name}`)).map(({ id }) => id.slice(0, -name.length - 1)).sort();
const readJson = (file: string) => JSON.parse(readFileSync(join(REPO, file), 'utf8'));

describe('what a cached target leaves behind', () => {
  it('Given the service binaries, When a chain test runs them, Then each is one cached output for this machine and the test is keyed by its sources', () => {
    const binaries = ['rca-service', 'rca-exec'];

    for (const binary of binaries) {
      const build = target(`crate-${binary}:cargo-build-native`);
      expect(build?.outputs).toEqual([`{workspaceRoot}/.agents/tmp/native-bins/${binary}`]);
      expect(build?.runtime.join()).toContain('process.arch');
    }
    for (const crate of ['crate-t3-serve', 'crate-orca-serve', 'crate-conductor-serve']) {
      const test = target(`${crate}:cargo-integration`);
      expect(test?.dependsOn, crate).toEqual(binaries.map((binary) => `crate-${binary}:cargo-build-native`));
      expect(readersInRepository('backend/remote-chat-agent/service/src/main.rs'), crate).toContain(`${crate}:cargo-integration`);
    }
  });

  it('Given every target, When its hash is asked for before anything is built, Then it reads no output of another target', () => {
    expect(graph.targets.filter(({ builds }) => builds.length > 0).map(({ id }) => id)).toEqual([]);
  });

  it('Given an Android target, When its hash is asked for, Then it names its device and not the commit', () => {
    const android = graph.targets.filter(({ id }) => id.endsWith(':e2e-android'));

    expect(android.length).toBeGreaterThan(0);
    for (const { id, metadata, runtime } of android) {
      expect(metadata.device, id).toMatch(/^android-/);
      expect(runtime.join(), id).not.toContain('SHA');
    }
  });

  it("Given wf's table of separate binaries, When they are built for a machine, and wf alone for CI, Then each has one owner that restores exactly its file", () => {
    const every = [...new Set([...Object.values<string>(readJson('clis/wf/src/infrastructure/external-binaries.json')), 'wf'])];

    for (const [name, dir, binaries] of [['cargo-build-deploy', '.agents/tmp/deploy-bins', ['wf']], ['cargo-build-release', 'clis/target/release', every]] as const) {
      expect(owners(name), name).toEqual(binaries.map((binary) => `crate-${binary}`).sort());
      for (const binary of binaries) {
        const build = target(`crate-${binary}:${name}`);
        expect(build?.outputs).toEqual([`{workspaceRoot}/${dir}/${binary}`]);
        expect(build?.command).toContain(`-p ${binary} --bin ${binary} `);
      }
    }
  });

  it('Given the tests that drive the pinned Orca source, When a job installs their tools, Then each of them gets that source', () => {
    const drivers = readersInRepository('tooling/mimic-drivers/src/adapters/orca-lib/pin.ts').filter((id) => /^crate-orca-serve:(cargo-integration|replay-)/.test(id));

    expect(drivers.length).toBeGreaterThan(5);
    expect(drivers.filter((id) => !target(id)?.metadata.tools?.includes('references'))).toEqual([]);
  });

  it('Given every cached target, When it does more than pass or fail, Then it declares the files it writes', () => {
    const verdict = /^(lint|test|check|cargo|e2e|replay)\b/;
    const silent = graph.targets.filter(({ id, outputs }) => outputs.length === 0 && !verdict.test(id.slice(id.indexOf(':') + 1))).map(({ id }) => id);

    expect(silent).toEqual([]);
  });

  it('Given a package whose integration script keeps run records, When its target is read, Then the same cleared folder is declared as an output', () => {
    const manifests = globSync('{backend,clis,libraries,frontend}/*/package.json', { cwd: REPO });
    const wrong = manifests.flatMap((file) => {
      const { name, scripts = {}, nx } = readJson(file);
      const script: string = scripts['test:integration'] ?? '';
      const outputs: string[] = nx?.targets?.['test:integration']?.outputs ?? [];
      const relative = /D="\$PWD\/([^"]+)"/.exec(script)?.[1];
      if (!relative) return outputs.some((output) => output.includes('.agents/tmp/test-output')) ? [`${name}: declares records its script does not write`] : [];
      const folder = posix.join(dirname(file), relative);
      const declared = outputs.includes(`{workspaceRoot}/${folder}`) && folder.startsWith('.agents/tmp/test-output/');
      const cleared = script.includes('rm -rf "$D"') && script.includes('WF_TEST_OUTPUT_DIR="$D"');
      return declared && cleared ? [] : [`${name}: ${folder}`];
    });

    expect(wrong).toEqual([]);
  });
});
