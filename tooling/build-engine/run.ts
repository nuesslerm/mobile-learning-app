// `node tooling/build-engine/run.ts <request.json>`, run in a workspace's root: runs exactly the targets the request names, after what they depend on, and
// replays the ones with a saved pass. `run-many` takes targets and projects apart, so a mixed list needs one graph load per combination there.
import { randomUUID } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

type Request = { targets: string[]; parallel: number; fresh: boolean; results: string };
type Result = { status: string; task: { hash?: string; startTime?: number; endTime?: number } };

const root = process.cwd();
const { targets, parallel, fresh, results }: Request = JSON.parse(readFileSync(process.argv[2], 'utf8'));
Object.assign(process.env, { NX_WORKSPACE_ROOT_PATH: root, NX_DAEMON: 'false', NX_NO_CLOUD: 'true', NX_TUI: 'false' });
process.env.NX_ISOLATE_PLUGINS ??= 'false';
const nx = createRequire(join(root, 'package.json'));
const { createProjectGraphAsync } = nx('nx/src/project-graph/project-graph');
const { readNxJson } = nx('nx/src/config/nx-json');
const { createTaskGraph } = nx('nx/src/tasks-runner/create-task-graph');
const { runTasksForCommand } = nx('nx/src/tasks-runner/run-command');

const split = (id: string): [string, string] => [id.slice(0, id.indexOf(':')), id.slice(id.indexOf(':') + 1)];
const graph = await createProjectGraphAsync({ exitOnError: true });
const unknown = targets.filter((id) => !graph.nodes[split(id)[0]]?.data.targets?.[split(id)[1]]);
if (unknown.length) throw new Error(`no target is called ${unknown.join(', ')}`);
const nxJson = readNxJson(root);
if (fresh) {
  // a value of its own among the inputs of what was asked for: that runs again, and what it builds on is still replayed
  process.env.WF_RUN_FRESH = randomUUID();
  for (const [project, target] of targets.map(split)) {
    const definition = graph.nodes[project].data.targets[target];
    definition.inputs = [...(definition.inputs ?? ['default', '^default']), { env: 'WF_RUN_FRESH' }];
  }
}
const taskGraph = { tasks: {}, dependencies: {}, continuousDependencies: {}, roots: [] as string[] };
const overrides = { __overrides_unparsed__: [] };
const byTarget = Map.groupBy(targets.map(split), ([, target]) => target);
for (const [target, pairs] of byTarget) {
  const part = createTaskGraph(graph, {}, pairs.map(([project]) => project), [target], undefined, overrides, false);
  for (const key of ['tasks', 'dependencies', 'continuousDependencies'] as const) Object.assign(taskGraph[key], part[key]);
  taskGraph.roots = [...new Set([...taskGraph.roots, ...part.roots])];
}
const nxArgs = { targets: [...byTarget.keys()], parallel, outputStyle: 'stream', specifiedOutputStyle: 'stream' };
const { taskResults, completed }: { taskResults: Record<string, Result>; completed: boolean } = await runTasksForCommand(
  { taskGraph, initiatingTaskIds: targets }, graph, { nxJson }, nxArgs, overrides, null, {}, { excludeTaskDependencies: false, loadDotEnvFiles: true },
);
const passed = ['success', 'local-cache', 'remote-cache', 'local-cache-kept-existing'];
const rows = Object.entries(taskResults).map(([id, { status, task }]) => ({
  id, hash: task.hash, startedMs: task.startTime ?? 0, endedMs: task.endTime ?? 0, outcome: status === 'success' || status === 'failure' ? 'ran' : status === 'skipped' ? 'skipped' : 'replayed', passed: passed.includes(status), ms: Math.max(0, (task.endTime ?? 0) - (task.startTime ?? 0)),
}));
writeFileSync(results, JSON.stringify(rows));
process.exit(completed && rows.every((row) => row.passed) ? 0 : 1);
