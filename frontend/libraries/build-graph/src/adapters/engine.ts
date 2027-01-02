import { execFile } from 'node:child_process';
import { promisify } from 'node:util';

import type { Graph } from '../core/graph.ts';

const run = promisify(execFile);

/** What every cached target of the workspace at `root` reads. `hash` adds each target's cache key, which takes longer. */
export async function loadGraph(root: string, { hash = false, env = {} }: { hash?: boolean; env?: NodeJS.ProcessEnv } = {}): Promise<Graph> {
  const args = ['--disable-warning=MODULE_TYPELESS_PACKAGE_JSON', 'tooling/build-engine/graph.ts', ...(hash ? ['--hash'] : [])];
  const { stdout } = await run(process.execPath, args, { cwd: root, env: { ...process.env, ...env }, maxBuffer: 256 * 1024 * 1024 });
  return JSON.parse(stdout) as Graph;
}
