// `node tooling/build-engine/graph.ts [--hash]`, run in a workspace's root: every cached target with what it runs and what it reads, as one JSON
// document. `files` and `packages` are listed once and each target holds positions in them: 970 targets name 550,000 files between them.
import { createRequire } from 'node:module';
import { existsSync } from 'node:fs';
import { join } from 'node:path';

const root = process.cwd();
process.env.NX_WORKSPACE_ROOT_PATH = root;
process.env.NX_DAEMON = 'false';
process.env.NX_ISOLATE_PLUGINS ??= 'false';
const nx = createRequire(join(root, 'package.json'));
const { createProjectGraphAsync } = nx('nx/src/project-graph/project-graph');
const { HashPlanInspector } = nx('nx/src/hasher/hash-plan-inspector');
const { readNxJson } = nx('nx/src/config/nx-json');
const { cacheDir } = nx('nx/src/utils/cache-directory');

type Definition = { cache?: boolean; inputs?: (string | { dependentTasksOutputFiles?: string; fileset?: string })[]; outputs?: string[]; dependsOn?: unknown[]; parallelism?: boolean; options?: { command?: string }; metadata?: { suite?: string; local?: string; machine?: string; tools?: string[]; after?: string; job?: string; deploymentProbe?: unknown; tags?: string[] } };
type Reads = { files: string[]; runtime: string[]; environment: string[]; external: string[] };

function positions() {
  const at = new Map<string, number>();
  return { names: () => [...at.keys()], of: (name: string) => at.get(name) ?? (at.set(name, at.size), at.size - 1) };
}

/** What the target is to a person who asks for one: a build, a check, a test, or a probe of what is deployed. */
function kindOf(target: string, { metadata }: Definition): 'build' | 'check' | 'test' | 'deployment' {
  if (metadata?.deploymentProbe) return 'deployment';
  if (metadata?.job || /^(build|export)\b/.test(target)) return 'build';
  return /^(typecheck|lint|check)\b/.test(target) ? 'check' : 'test';
}

const patternsOf = (inputs: NonNullable<Definition['inputs']>) => inputs.map((input) => (typeof input === 'string' ? input : (input.fileset ?? '')));

/** The patterns of the target itself, not of a named input, that search the whole repository. */
function everywhere({ inputs = [] }: Definition): string[] {
  return patternsOf(inputs).filter((pattern) => pattern.startsWith('{workspaceRoot}/**'));
}

/** The patterns of the target itself for files of a package inside its own folder. They match nothing: a file belongs to the innermost package. */
function nested({ inputs = [] }: Definition, dir: string, dirs: string[]): string[] {
  const own = '{projectRoot}/';
  const inside = dirs.filter((other) => other.startsWith(`${dir}/`));
  return patternsOf(inputs).filter((pattern) => {
    const path = pattern.replace(/^!/, '');
    return path.startsWith(own) && inside.some((other) => `${dir}/${path.slice(own.length)}`.startsWith(`${other}/`));
  });
}

async function hashes(graph: unknown, ids: string[][]): Promise<Record<string, string>> {
  const { createTaskHasher } = nx('nx/src/hasher/create-task-hasher');
  const { createTaskGraph } = nx('nx/src/tasks-runner/create-task-graph');
  const taskGraph = createTaskGraph(graph, {}, [...new Set(ids.map(([project]) => project))], [...new Set(ids.map(([, target]) => target))], undefined, {}, true);
  const tasks = Object.values<{ id: string }>(taskGraph.tasks);
  const hashed: { value: string }[] = await createTaskHasher(graph, readNxJson(root)).hashTasks(tasks, taskGraph, process.env);
  return Object.fromEntries(tasks.map((task, i) => [task.id, hashed[i].value]));
}

const graph = await createProjectGraphAsync({ exitOnError: true });
const inspector = new HashPlanInspector(graph, root, readNxJson(root));
await inspector.init();
const [files, packages] = [positions(), positions()];
const cached = Object.entries<{ data: { root: string; targets?: Record<string, Definition> } }>(graph.nodes).flatMap(([project, node]) =>
  Object.entries(node.data.targets ?? {}).filter(([, definition]) => definition.cache).map(([target, definition]) => ({ project, dir: node.data.root, target, definition }))
);
const hashOf = process.argv.includes('--hash') ? await hashes(graph, cached.map(({ project, target }) => [project, target])) : {};
const dirs = Object.values<{ data: { root: string } }>(graph.nodes).map((node) => node.data.root);
const targets = cached.map(({ project, dir, target, definition }) => {
  const id = `${project}:${target}`;
  const reads: Reads = inspector.inspectTaskInputs({ project, target }, {}, {}, true)[id];
  return {
    id,
    package: project,
    dir,
    kind: kindOf(target, definition),
    suite: definition.metadata?.suite,
    local: definition.metadata?.local,
    inputs: Boolean(definition.inputs?.length),
    everywhere: everywhere(definition),
    nested: nested(definition, dir, dirs),
    tags: definition.metadata?.tags ?? [],
    machine: definition.metadata?.machine ?? 'linux',
    tools: definition.metadata?.tools,
    after: definition.metadata?.after,
    alone: definition.parallelism === false,
    deployment: definition.metadata?.deploymentProbe,
    command: definition.options?.command ?? '',
    outputs: definition.outputs ?? [],
    dependsOn: definition.dependsOn ?? [],
    metadata: definition.metadata ?? {},
    files: reads.files.map(files.of),
    packages: reads.external.map(packages.of),
    runtime: reads.runtime,
    environment: reads.environment,
    builds: (definition.inputs ?? []).flatMap((input) => (typeof input === 'object' && input.dependentTasksOutputFiles) || []),
    hash: hashOf[id],
    saved: Boolean(hashOf[id]) && existsSync(join(cacheDir, hashOf[id])),
  };
});
process.stdout.write(JSON.stringify({ files: files.names(), packages: packages.names(), targets }), () => process.exit(0));
