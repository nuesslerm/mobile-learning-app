import { spawnSync } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { cruise } from 'dependency-cruiser';
import assert from 'node:assert/strict';
import { describe, it } from 'node:test';

const require = createRequire(import.meta.url);
const presets = require('../depcruise.presets.cts');
const planted = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'fixtures', 'planted');

async function violations(preset: string, variant: 'clean' | 'dirty', config: unknown, entries: string[]): Promise<string[]> {
  const cwd = path.join(planted, preset, variant);
  const before = process.cwd();
  process.chdir(cwd);
  try {
    const { forbidden, options } = config as { forbidden: unknown[]; options: Record<string, unknown> };
    const result = await cruise(entries, { ...options, tsConfig: 'tsconfig.json', ruleSet: { forbidden }, validate: true } as never);
    const output = result.output as { summary: { violations: { rule: { name: string } }[] } };
    return [...new Set(output.summary.violations.map((v) => v.rule.name))].sort();
  } finally {
    process.chdir(before);
  }
}

const CASES: { preset: string; config: unknown; rules: string[]; entries?: string[] }[] = [
  {
    preset: 'tsFeature',
    config: presets.tsFeature({ root: 'src' }),
    rules: [
      'data-imports-domain',
      'domain-imports-nothing',
      'domain-pulls-no-framework',
      'domain-pulls-no-node',
      'feature-does-not-import-the-shell',
      'module-in-a-ring',
      'no-circular',
      'only-di-reads-app-di',
      'production-does-not-import-testing',
      'query-library-only-in-state-and-di',
      'routes-imports-di-ui',
      'state-imports-domain',
      'ui-imports-domain-state',
    ],
  },
  {
    preset: 'tsFeatureWidgets',
    config: presets.tsFeature({ root: 'src', widgets: ['widget'], subFeatures: ['sub'] }),
    rules: ['module-in-a-ring', 'state-imports-domain', 'ui-imports-domain-state'],
  },
  {
    preset: 'contractsPackage',
    config: presets.contractsPackage({ root: 'src' }),
    rules: ['contracts-import-only-zod', 'contracts-no-node'],
  },
  {
    preset: 'pure',
    config: presets.pure(),
    rules: ['no-circular', 'pure-no-node', 'pure-no-workspace-package', 'pure-npm-allow-list'],
  },
  {
    preset: 'hexagonal',
    config: presets.hexagonal(),
    rules: ['adapters-import-core-and-ports', 'core-imports-core-and-ports', 'core-no-device-modules', 'core-no-node', 'library-does-not-import-the-app', 'ports-import-core'],
  },
  {
    preset: 'component',
    config: presets.component(),
    rules: ['lib-imports-nothing', 'theme-imports-lib', 'ui-imports-theme-primitives-icons-lib'],
  },
  {
    preset: 'harness',
    config: presets.harness(),
    rules: ['harness-imports-no-app-or-feature'],
  },
  {
    preset: 'appShell',
    config: presets.appShell(),
    entries: ['app', 'lib', 'features', 'components'],
    rules: ['features-do-not-import-the-shell', 'lib-only-for-the-shell', 'shell-uses-feature-barrels-only'],
  },
];

for (const { preset, config, rules, entries = ['src'] } of CASES) describe(preset, () => {
  it('Given the clean twin, When cruised with the real preset, Then nothing is reported', async () => {
    assert.deepEqual(await violations(preset, 'clean', config, entries), []);
  });
  it('Given the dirty tree with one offending import per rule, When cruised, Then exactly those rules are reported', async () => {
    assert.deepEqual(await violations(preset, 'dirty', config, entries), [...rules].sort());
  });
});

const kit = path.join(planted, '..', '..');
const frontend = path.join(kit, '..');

function oxlintRules(variant: 'clean' | 'dirty', fixture = 'oxlint', config = path.join(frontend, '.oxlintrc.json')): Record<string, string[]> {
  return lintedWith(config, (dir) => cpSync(path.join(planted, fixture, variant), dir, { recursive: true }));
}

function lintedWith(config: string, plant: (dir: string) => void): Record<string, string[]> {
  const dir = mkdtempSync(path.join(os.tmpdir(), 'oxlint-planted-'));
  try {
    plant(dir);
    const configText = readFileSync(config, 'utf8')
      .replace('./libraries/lint-rules', path.join(frontend, 'libraries', 'lint-rules'))
      .replace('"typeAware": true', '"typeAware": false');
    writeFileSync(path.join(dir, '.oxlintrc.json'), configText);
    const run = spawnSync(path.join(frontend, 'mla-tamagui', 'node_modules', '.bin', 'oxlint'), ['-c', '.oxlintrc.json', '--format=unix', '.'], { cwd: dir, encoding: 'utf8' });
    const found: Record<string, string[]> = {};
    for (const line of run.stdout.split('\n')) {
      const m = /^(.+?):\d+:\d+: .*\[(?:Error|Warning)\/eslint\(([\w-]+)\)\]/.exec(line);
      if (m) (found[m[1].replace(/^\.\//, '')] ??= []).push(m[2]);
    }
    return found;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

describe('oxlint arch overrides', () => {
  it('Given the clean twin, When linted with the real config, Then nothing is reported', () => {
    assert.deepEqual(oxlintRules('clean'), {});
  });
  it('Given one offending line per rule, When linted, Then each file reports exactly its rule', () => {
    assert.deepEqual(oxlintRules('dirty'), {
      'mla-tamagui/features/f/ui/Net.tsx': ['no-restricted-globals'],
      'mla-tamagui/features/f/ui/Store.tsx': ['no-restricted-imports'],
      'mla-tamagui/features/f/ui/Imperative.tsx': ['no-restricted-properties'],
      'libraries/gesture-geometry/src/p.ts': ['no-restricted-globals'],
      'libraries/gesture-geometry/src/g.ts': ['no-restricted-properties'],
      'libraries/gesture-geometry/src/f.ts': ['no-restricted-imports'],
      'libraries/gesture-geometry/src/b.ts': ['no-restricted-imports'],
      'mla-tamagui/tests/flow/spy.flow.test.tsx': ['no-restricted-properties'],
      'libraries/gesture-geometry/src/m.test.ts': ['no-restricted-properties'],
    });
  });
});

describe('the complexity limit of both lint configs', () => {
  const branches = (count: number) => `export const f = (a: number) => { ${'if (a > 1) a += 1; '.repeat(count)}return a; };\n`;
  const wideSwitch = `export function f(a: number) { switch (a) { ${Array.from({ length: 40 }, (_, i) => `case ${i}: return ${i};`).join(' ')} default: return a; } }\n`;
  for (const config of [path.join(frontend, '.oxlintrc.json'), path.join(frontend, '..', '.oxlintrc.json')]) {
    it(`Given functions at the limit, over it and in a test, When linted with ${path.relative(path.join(frontend, '..'), config)}, Then only the one over it is reported`, () => {
      const reported = lintedWith(config, (dir) => {
        for (const [file, code] of Object.entries({ 'atLimit.ts': branches(19), 'over.ts': branches(20), 'wideSwitch.ts': wideSwitch, 'over.test.ts': branches(20) })) writeFileSync(path.join(dir, file), code);
      });
      assert.deepEqual(reported, { 'over.ts': ['complexity'] });
    });
  }
});

describe('oxlint type-4 tool rules (.oxlintrc.arch.json)', () => {
  const arch = path.join(frontend, '..', '.oxlintrc.arch.json');
  it('Given a core that uses node:path, node:url and node:crypto, When linted, Then nothing is reported', () => {
    assert.deepEqual(oxlintRules('clean', 'oxlintArch', arch), {});
  });
  it('Given the offending lines, When linted, Then each file reports exactly its rule', () => {
    assert.deepEqual(oxlintRules('dirty', 'oxlintArch', arch), {
      'src/core/proc.mjs': ['no-restricted-globals'],
      'src/core/viaGlobal.mjs': ['no-restricted-properties'],
      'src/core/nodeFs.mjs': ['no-restricted-imports'],
      'src/core/bareFs.mjs': ['no-restricted-imports'],
      'src/core/react.mjs': ['no-restricted-imports'],
      'src/core/toAdapter.mjs': ['no-restricted-imports'],
      'src/ui/toAdapter.mjs': ['no-restricted-imports'],
    });
  });
});


describe('Node native TypeScript config loading', () => {
  it('Given a typed CommonJS config, When the real cruiser CLI reads it, Then the configured dependency rule is enforced', () => {
    const dir = mkdtempSync(path.join(os.tmpdir(), 'depcruise-cts-'));
    try {
      writeFileSync(path.join(dir, 'a.ts'), "export { value } from './b';\n");
      writeFileSync(path.join(dir, 'b.ts'), 'export const value = 1;\n');
      writeFileSync(path.join(dir, '.dependency-cruiser.cts'), "const name: string = 'typed-config'; module.exports = { forbidden: [{ name, severity: 'error', from: { path: 'a' }, to: { path: 'b' } }] };\n");
      const cli = path.join(kit, 'node_modules/dependency-cruiser/bin/dependency-cruise.mjs');

      const result = spawnSync(process.execPath, [cli, 'a.ts', '--config', '.dependency-cruiser.cts', '--output-type', 'err-long'], { cwd: dir, encoding: 'utf8' });

      assert.equal(result.status, 1, result.stdout + result.stderr);
      assert.match(result.stdout + result.stderr, /typed-config/);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
