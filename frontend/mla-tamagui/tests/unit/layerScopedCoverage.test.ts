import { execFile } from 'node:child_process';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

import { expect, it } from 'vitest';

const run = promisify(execFile);
const app = fileURLToPath(new URL('../../', import.meta.url));
const require = createRequire(import.meta.url);
const vitest = join(dirname(require.resolve('vitest/package.json')), 'vitest.mjs');

type Project = {
  metadata?: { layerChecks?: object };
  targets: Record<string, { options?: { command?: string } }>;
};

async function filesIn(command: string | undefined): Promise<string[]> {
  const args = command?.split(' ');
  if (args?.[0] !== 'vitest' || args[1] !== 'run') {
    throw new Error(`Expected a Vitest unit target, got ${command}`);
  }
  const { stdout } = await run(process.execPath, [vitest, 'list', ...args.slice(2), '--filesOnly', '--json'], {
    cwd: app,
    maxBuffer: 64 * 1024 * 1024,
  });
  return (JSON.parse(stdout) as { file: string }[]).map(({ file }) => file);
}

it('covers every unit test in each layer-scoped feature exactly once', async () => {
  // Given the in-app projects that declare layer checks (a package keeps its own targets and runs Vitest from its own directory)
  for (const feature of readdirSync(join(app, 'features'))) {
    const path = join(app, 'features', feature, 'project.json');
    if (!existsSync(path) || existsSync(join(app, 'features', feature, 'package.json'))) continue;
    const { metadata, targets } = JSON.parse(readFileSync(path, 'utf8')) as Project;
    if (!metadata?.layerChecks) continue;

    // When Vitest lists the files of the full feature target and its layer targets
    const [full, ...layers] = await Promise.all([
      filesIn(targets['test:unit']?.options?.command),
      ...Object.entries(targets).filter(([name]) => name.startsWith('test:unit:')).map(([, target]) => filesIn(target.options?.command)),
    ]);
    const scoped = layers.flat();

    // Then both inventories match, with duplicates in scoped counted separately.
    expect(full.length, `${feature} must have unit tests`).toBeGreaterThan(0);
    expect(scoped.sort(), feature).toEqual(full.sort());
  }
  // A `vitest list` process per target, feature after feature: about 12 s alone, past 20 s beside the pre-commit hook's other jobs.
}, 90_000);
