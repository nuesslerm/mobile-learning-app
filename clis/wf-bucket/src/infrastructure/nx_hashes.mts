// The drift report uses Nx's own hasher. Its contract exercises these internal imports against the pinned Nx version.
import { createRequire } from 'node:module';
import { execSync } from 'node:child_process';
import type { ProjectGraph } from 'nx/src/config/project-graph';
import type { TaskGraph } from 'nx/src/config/task-graph';

const [root, targets, projects] = process.argv.slice(2);
process.chdir(root);
process.env.NX_DAEMON = 'false';
process.env.NX_NO_CLOUD = 'true';
const nx = createRequire(`${root}/package.json`);
const { readNxJson } = nx('nx/src/config/nx-json');
const { createProjectGraphAsync } = nx('nx/src/project-graph/project-graph');
const { createTaskGraph } = nx('nx/src/tasks-runner/create-task-graph');
const { createTaskHasher } = nx('nx/src/hasher/create-task-hasher');
const { hashTasks } = nx('nx/src/hasher/hash-task');

const nxJson = readNxJson(root);
const graph: ProjectGraph = await createProjectGraphAsync({ exitOnError: true });
const names = projects ? projects.split(',') : Object.keys(graph.nodes);
const available = new Set(names.flatMap((name) => Object.keys(graph.nodes[name]?.data.targets ?? {})));
const selected = new Set(targets.split(',').flatMap((target) =>
  target.endsWith('*') ? [...available].filter((name) => name.startsWith(target.slice(0, -1))) : [target]
));
const taskGraph: TaskGraph = createTaskGraph(graph, nxJson.targetDependencies ?? {}, names, [...selected], undefined, {}, true);
const tasks = Object.values(taskGraph.tasks);
await hashTasks(createTaskHasher(graph, nxJson, {}), graph, taskGraph, Object.fromEntries(tasks.map((t) => [t.id, process.env])), null);

const table: Record<string, { hash: string; inputs: Record<string, string> }> = {};
const commands = new Set<string>();
for (const task of tasks.sort((a, b) => a.id.localeCompare(b.id))) {
  if (!task.hash || !task.hashDetails) throw new Error(`Nx did not hash ${task.id}`);
  const { command, nodes, implicitDeps, runtime } = task.hashDetails;
  const inputs = { command, ...nodes, ...implicitDeps, ...runtime };
  for (const input of Object.keys(inputs)) if (input.startsWith('runtime:')) commands.add(input.slice('runtime:'.length));
  table[task.id] = { hash: task.hash, inputs };
}

// the value behind each runtime input's hash, so a report can say node 24.13.1 against 22.22.0 rather than two numbers
const values: Record<string, string> = {};
for (const command of [...commands].sort()) {
  try {
    values[command] = execSync(command, { cwd: root, encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }).trim();
  } catch (error) {
    const detail = error instanceof Error ? (error as Error & { status?: number }).status ?? error.message : String(error);
    values[command] = `failed: ${detail}`;
  }
}
process.stdout.write(`${JSON.stringify({ schema: 1, runtime: values, tasks: table })}\n`);
