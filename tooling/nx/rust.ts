// The repo's cargo workspaces as Nx projects, each task keyed by exactly the crate sources it builds from. A crate inside a pnpm
// package is that package's files unless it sets `"nx": {"cargoCrates": true}`; every other crate, and each workspace, is a project.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { expandNamedInput, extractPatternsFromFileSets } from 'nx/src/hasher/task-hasher';
import { buildPackageJsonPatterns, buildPackageJsonWorkspacesMatcher } from 'nx/src/plugins/package-json/create-nodes';
import type { CreateNodes, CreateNodesContext, CreateNodesResult, CreateNodesResultArray } from 'nx/src/project-graph/plugins';
import { readJsonFile } from 'nx/src/utils/fileutils';
import { parse } from 'smol-toml';

type ProjectConfiguration = NonNullable<CreateNodesResult['projects']>[string];

// A task input as Nx reads it: a named input, a file set, a runtime command, the external dependencies, or another project's named input
type Input = string | { fileset: string } | { runtime: string } | { env: string } | { externalDependencies: string[] } | { input: string; projects: string[] };

interface RustTask {
  dependsOn?: string[];
  executor: string;
  cache: boolean;
  inputs: Input[];
  outputs: string[];
  options: { cwd: string; command: string };
  metadata?: { tags?: string[]; job?: string; deploymentProbe?: { crate: string; dir: string; owner: string } };
}

type IntegrationGroups = Record<string, { filter: string; files: string[] }>;
interface Replay {
  sets?: string[];
  rows?: string[];
  slices?: number;
  [feature: string]: unknown;
}
interface E2e {
  inputs?: string[];
  uses?: string[];
  prerequisites?: string[];
}
interface Metadata {
  arch?: { type: string };
  flow?: { platform?: boolean; inputs?: string[]; uses?: string[] };
  integration?: { inputs?: string[]; uses?: string[]; sources?: string[]; groups?: IntegrationGroups; replay?: Replay };
  e2e?: E2e;
}
type Dependencies = Record<string, string | { workspace?: boolean; path?: string }>;
interface Manifest {
  package?: { name: string; metadata?: Metadata };
  bin?: { name: string }[];
  workspace?: { members?: string[]; dependencies?: Record<string, { path?: string }> };
  dependencies?: Dependencies;
  'dev-dependencies'?: Dependencies;
  'build-dependencies'?: Dependencies;
  target?: Record<string, { dependencies?: Dependencies; 'dev-dependencies'?: Dependencies; 'build-dependencies'?: Dependencies }>;
}

interface Feature {
  name: string | null;
  rows: string[];
  files: string[];
  // how many Nx tasks `replay-<id>:<i>` the feature's rows are cut into (each runs `REPLAY_SHARD=<i>/<n>`); 1 is one task `replay-<id>`
  slices: number;
}
interface Crate {
  name: string;
  binaries: string[];
  architecture: string | undefined;
  dir: string;
  manifest: string;
  deps: string[];
  buildDeps: string[];
  e2e: E2e | null;
  platform: boolean | null;
  flow: { inputs: string[]; uses: string[] };
  integration: { inputs: string[]; uses: string[]; sources: string[]; groups: IntegrationGroups };
  replay: { sets: string[]; features: Feature[] };
}
type Tests = 'flow' | 'integration' | 'e2e' | false;

// Read from the manifests, not `cargo metadata`: the graph is built in every CI job, and only some of them have a toolchain
const toml = (root: string, file: string) => parse(readFileSync(join(root, file), 'utf8')) as unknown as Manifest;

function crates(root: string, manifest: string): Crate[] {
  const ws = toml(root, manifest);
  const wsDir = dirname(manifest);
  // `members` is read literally, without globs: a new crate is no project until the workspace manifest lists it
  const dirs = [
    ...(ws.package ? [wsDir] : []),
    ...(ws.workspace?.members ?? []).map((m) => join(wsDir, m)),
  ];
  return dirs.map((dir) => {
    const m = toml(root, join(dir, 'Cargo.toml'));
    const pkg = m.package!;
    const targetDependencies = Object.values(m.target ?? {});
    const production = [
      m.dependencies,
      m['build-dependencies'],
      ...targetDependencies.flatMap((t) => [t.dependencies, t['build-dependencies']]),
    ];
    const pathDependencies = (sections: (Dependencies | undefined)[]) => sections
      .flatMap((deps) => Object.entries(deps ?? {}))
      .map(([key, spec]) => {
        const fromWorkspace =
          typeof spec !== 'string' && spec.workspace === true ? ws.workspace?.dependencies?.[key] : null;
        if (fromWorkspace?.path) return join(wsDir, fromWorkspace.path);
        return typeof spec !== 'string' && spec.path ? join(dir, spec.path) : null;
      })
      .filter((d): d is string => Boolean(d))
      .map((d) => toml(root, join(relative(root, resolve(root, d)), 'Cargo.toml')).package!.name);
    const buildDeps = [...new Set(pathDependencies(production))];
    const deps = [...new Set([...buildDeps, ...pathDependencies([m['dev-dependencies'], ...targetDependencies.map((t) => t['dev-dependencies'])])])];
    const flow = pkg.metadata?.flow ?? {};
    const integration = pkg.metadata?.integration ?? {};
    if (pkg.metadata && 'contract' in pkg.metadata) {
      throw new Error(`${join(dir, 'Cargo.toml')}: contract targets are discovered from tests/nx_contract, remove the contract metadata`);
    }
    if ('groups' in flow || 'shared' in flow) {
      throw new Error(`${join(dir, 'Cargo.toml')}: flow targets are discovered from tests/flow_units, remove flow.groups and flow.shared`);
    }
    const e2e = pkg.metadata?.e2e;
    if (e2e && Object.keys(e2e).some((key) => !['inputs', 'uses', 'prerequisites'].includes(key))) {
      throw new Error(`${join(dir, 'Cargo.toml')}: e2e targets are discovered from tests/e2e_units; remove hand-authored groups and file partitions`);
    }
    if (e2e?.prerequisites?.some((task) => !/^[\w@/.-]+:[\w.-]+$/.test(task))) {
      throw new Error(`${join(dir, 'Cargo.toml')}: e2e prerequisites must name an exact project:target`);
    }
    return {
      name: pkg.name,
      binaries: (m.bin ?? []).map(({ name }) => name),
      architecture: pkg.metadata?.arch?.type,
      dir: relative(root, resolve(root, dir)),
      manifest,
      deps,
      buildDeps,
      e2e: e2e ?? null,
      // `[package.metadata.flow] platform`: true opts in to the platform tier, false opts out of the scan's verdict, absent leaves it to the scan
      platform: typeof flow.platform === 'boolean' ? flow.platform : null,
      // Files and binaries the flow tests read beyond the crate.
      flow: {
        inputs: flow.inputs ?? [],
        uses: flow.uses ?? [],
      },
      // what only the integration tests read: a chain that runs other crates' binaries and the files that name its rows
      integration: {
        inputs: integration.inputs ?? [],
        uses: integration.uses ?? [],
        // when set, the crate files the integration task is keyed by (from the crate dir) instead of every file of the crate
        sources: integration.sources ?? [],
        groups: integration.groups ?? {},
      },
      // `[package.metadata.integration.replay]`: `sets` (a candidate's recorded sets, replayed by feature), `rows` (a mapping crate that is one
      // feature) and one table of `rows` and `files` (from the crate dir) per named feature of a larger crate
      replay: replayOf(integration.replay ?? {}),
    };
  });
}

function replayOf(replay: Replay): Crate['replay'] {
  const features: Feature[] = [
    ...(replay.rows ? [{ name: null, rows: replay.rows, files: [], slices: replay.slices ?? 1 }] : []),
    ...Object.entries(replay)
      .filter(([, v]) => v && typeof v === 'object' && !Array.isArray(v))
      .map(([name, v]) => {
        const table = v as { rows?: string[]; files?: string[]; slices?: number };
        return { name, rows: table.rows ?? [], files: table.files ?? [], slices: table.slices ?? 1 };
      }),
  ];
  return { sets: replay.sets ?? [], features };
}

// the pnpm package a directory sits in, if any
function packageOf(root: string, dir: string): string | null {
  for (let d = dir; d && d !== '.'; d = dirname(d)) {
    if (existsSync(join(root, d, 'package.json'))) return d;
  }
  return null;
}

// What a crate adds to the flow and e2e tests that build it (`^native` in nx.json): its Rust toolchain. The platform is no part of it:
// a crate's tasks take the `platform` input only in the platform tier (below). No other project defines `native`.
const NATIVE: Record<string, string[]> = { native: ['nativeToolchain'] };

// Rust source with comments and string and char literals blanked, so a scan sees code only (a `cfg(unix)` in a test string is no cfg)
function rustCode(text: string): string {
  const char = /'(?:\\[^']+|[^\\'])'/y;
  const raw = /b?r(#*)"/y;
  let out = '';
  let i = 0;
  while (i < text.length) {
    const c = text[i];
    raw.lastIndex = i;
    const rawOpen =
      (c === 'r' || c === 'b') && !/\w/.test(text[i - 1] ?? ' ')
        ? raw.exec(text)
        : null;
    char.lastIndex = i;
    if (c === '/' && text[i + 1] === '/') {
      while (i < text.length && text[i] !== '\n') i++;
    } else if (c === '/' && text[i + 1] === '*') {
      i += 2;
      for (let depth = 1; depth && i < text.length; ) {
        if (text.startsWith('/*', i)) {
          depth++;
          i += 2;
        } else if (text.startsWith('*/', i)) {
          depth--;
          i += 2;
        } else i++;
      }
      out += ' ';
    } else if (rawOpen) {
      const close = text.indexOf(`"${rawOpen[1]}`, raw.lastIndex);
      i = close < 0 ? text.length : close + 1 + rawOpen[1].length;
      out += ' ';
    } else if (c === '"') {
      for (
        i++;
        i < text.length && text[i] !== '"';
        i += text[i] === '\\' ? 2 : 1
      );
      i++;
      out += ' ';
    } else if (c === "'" && char.test(text)) {
      i = char.lastIndex;
      out += ' ';
    } else {
      out += c;
      i++;
    }
  }
  return out;
}

// The text inside the parens that open at `open`
const balanced = (code: string, open: number) => {
  let depth = 0;
  for (let i = open; i < code.length; i++) {
    if (code[i] === '(') depth++;
    else if (code[i] === ')' && --depth === 0) return code.slice(open + 1, i);
  }
  return code.slice(open + 1);
};

// A cfg that tells CPUs apart: `cfg!(..)`, `#[cfg(..)]`, `#![cfg(..)]` or `cfg_attr(..)` naming the architecture, pointer width or endianness.
// Not the OS or `unix`: every machine that writes the cache is Linux.
const CPU_CFG = /\btarget_(?:arch|pointer_width|endian)\b/;
const hasCpuCfg = (text: string) => {
  if (!CPU_CFG.test(text)) return false;
  const code = rustCode(text);
  return [...code.matchAll(/(?<![\w.])cfg(?:_attr)?\s*!?\s*\(/g)].some((m) =>
    CPU_CFG.test(balanced(code, m.index! + m[0].length - 1))
  );
};

// The files that `include_str!` and its kin compile into a crate's code, or only into its tests, and that its own file sets leave out:
// those of other folders, and Markdown
type Embedded = { code: string[]; tests: string[] };
const embeddedIn = (root: string, dir: string, sources: string[]): Embedded => {
  const found = { code: new Set<string>(), tests: new Set<string>() };
  for (const source of sources) {
    for (const [, named] of readFileSync(source, 'utf8').matchAll(/\binclude(?:_str|_bytes)?!\(\s*"([^"]+)"/g)) {
      const file = relative(root, resolve(dirname(source), named));
      if (!under(file, dir) || file.endsWith('.md')) found[source.startsWith(join(root, dir, 'src/')) ? 'code' : 'tests'].add(file);
    }
  }
  return { code: [...found.code].sort(), tests: [...found.tests].sort() };
};

// The scan of one crate (its src, tests and benches and build.rs), once per graph build
const scanned = new Map<string, { cpu: boolean; embedded: Embedded }>();
const scan = (root: string, dir: string) => {
  const key = join(root, dir);
  if (!scanned.has(key)) {
    const files = ['src', 'tests', 'benches'].flatMap((d) =>
      existsSync(join(key, d))
        ? readdirSync(join(key, d), { recursive: true, encoding: 'utf8' })
            .filter((f) => f.endsWith('.rs'))
            .map((f) => join(key, d, f))
        : []
    );
    if (existsSync(join(key, 'build.rs'))) files.push(join(key, 'build.rs'));
    scanned.set(key, { cpu: files.some((f) => hasCpuCfg(readFileSync(f, 'utf8'))), embedded: embeddedIn(root, dir, files) });
  }
  return scanned.get(key)!;
};

// A crate is in the platform tier when its manifest says so (`[package.metadata.flow] platform = true`) or, unless it says `false`, the scan finds CPU-dependent code.
// Only the crate's own flag counts: a dependent of a platform crate keeps the default tier.
const platformTier = (root: string, c: Crate) => c.platform ?? scan(root, c.dir).cpu;

const PACKAGE_TYPES = 'clis/pipeline/data/package-types.json';
type TestModule = { name: string; layer: string; file: string };

function testModules(root: string, { dir, architecture }: Crate, binary: 'nx_contract' | 'flow' | 'e2e', units: string): TestModule[] {
  const modules = join(root, dir, 'tests', units);
  const suite = join(dir, 'tests', `${binary}.rs`);
  if (!existsSync(modules)) {
    if (binary === 'flow' || !existsSync(join(root, suite))) return [];
    throw new Error(`${suite}: expected independently cached modules in tests/${units}`);
  }
  const source = readFileSync(join(root, suite), 'utf8');
  const { types } = JSON.parse(readFileSync(join(root, PACKAGE_TYPES), 'utf8')) as {
    types: Record<string, { ecosystem: string; rings: Record<string, string[]>; ringTests: Record<string, string> }>;
  };
  const type = architecture && types[architecture];
  if (!type || type.ecosystem !== 'rust') throw new Error(`${dir}/Cargo.toml: cached test modules require a Rust package type`);
  const entries = readdirSync(modules, { withFileTypes: true }).flatMap((entry) => {
    const layer = entry.name;
    if (!entry.isDirectory() || !(Object.hasOwn(type.rings, layer) || Object.hasOwn(type.ringTests, layer))) {
      throw new Error(`${dir}/tests/${units}/${layer}: expected a layer declared by the ${architecture} architecture`);
    }
    return readdirSync(join(modules, layer), { withFileTypes: true }).map((file) => {
      if (!file.isFile() || !/^[a-z][a-z0-9_]*\.rs$/.test(file.name)) {
        throw new Error(`${dir}/tests/${units}/${layer}/${file.name}: expected a Rust test module file`);
      }
      return { name: file.name.slice(0, -3), layer, file: `${units}/${layer}/${file.name}` };
    });
  }).sort((a, b) => a.name.localeCompare(b.name));
  const names = entries.map(({ name }) => name);
  if (new Set(names).size !== names.length) throw new Error(`${suite}: module names must be unique across layers`);
  if (names.length === 0) throw new Error(`${suite}: expected at least one test module in tests/${units}`);
  for (const name of names) {
    const overlap = names.find((other) => other !== name && other.endsWith(name));
    if (overlap) throw new Error(`${suite}: the Rust test filter ${name}:: also matches ${overlap}::`);
  }
  const missing = new Map(entries.map(({ name, file }) => [name, file]));
  const supportPaths = { flow: 'flow/support', nx_contract: 'nx_contract_support|flow/support', e2e: 'e2e_support|flow/support' }[binary];
  const declarations = new RegExp(String.raw`^(#\[allow\(dead_code\)\]\s*)?#\[path\s*=\s*"((?:${units}/[a-z][a-z0-9_]*|${supportPaths})/[a-z][a-z0-9_]*\.rs)"\]\s*mod\s+([a-z][a-z0-9_]*)\s*;`, 'gm');
  if (source.replace(declarations, '').replace(/^\s*\/\/[^\n]*/gm, '').trim()) {
    throw new Error(`${suite}: expected only path declarations for test and support modules`);
  }
  for (const [, allow, file, name] of source.matchAll(declarations)) {
    if (file.startsWith(`${units}/`) && (allow || file !== missing.get(name) || !missing.delete(name))) {
      throw new Error(`${suite}: mod ${name} must declare a matching test module file exactly once`);
    }
  }
  if (missing.size > 0) {
    throw new Error(`${suite}: missing module declarations for ${[...missing.keys()].join(', ')}`);
  }
  const rule = 'clis/arch-rules/nx-contract-module-owns-only-its-tests.yml';
  const check = (args: string[]) => {
    const result = spawnSync(join(root, 'node_modules/.bin/ast-grep'), args, { cwd: root, encoding: 'utf8' });
    if (result.status !== 0) {
      throw new Error(`${suite}: cache ownership check failed\n${result.error ?? ''}${result.stdout}${result.stderr}`);
    }
    return result.stdout;
  };
  check(['scan', '--rule', rule, modules]);
  const support = supportPaths.split('|').map((path) => join(dir, 'tests', path)).filter((path) => existsSync(join(root, path)));
  const attributes = JSON.parse(check(['run', '--lang', 'rust', '--kind', 'attribute_item', '--json=compact', modules, ...support])) as { file: string; text: string }[];
  const tests = attributes.filter(({ text }) => /^#\[\s*(?:[\w]+\s*::\s*)*test\s*[(\]]/.test(text));
  const owning = new Set(entries.map(({ file }) => join(dir, 'tests', file)));
  const tested = new Set(tests.map(({ file }) => relative(root, resolve(root, file))));
  for (const file of tested) {
    if (!owning.has(file)) throw new Error(`${file}: move tests into an independently cached test module`);
  }
  for (const file of owning) {
    if (!tested.has(file)) throw new Error(`${file}: a test module must contain a test`);
  }
  return entries;
}

// Inline unit tests: a `#[cfg(test)]` module anywhere under the crate's src
const hasUnitTests = (root: string, dir: string) => {
  const src = join(root, dir, 'src');
  return (
    existsSync(src) &&
    readdirSync(src, { recursive: true, encoding: 'utf8' }).some(
      (f) => f.endsWith('.rs') && readFileSync(join(src, f), 'utf8').includes('#[cfg(test)]')
    )
  );
};

// a runnable doctest: a fenced block in a doc comment that is not `text`, `json`, `ignore` or another language
const hasDocTests = (root: string, dir: string) => {
  const src = join(root, dir, 'src');
  return (
    existsSync(join(src, 'lib.rs')) &&
    readdirSync(src, { recursive: true, encoding: 'utf8' }).some(
      (f) =>
        f.endsWith('.rs') &&
        /^\s*\/\/[/!]\s*```(rust|no_run|should_panic|compile_fail|edition\d+)?\s*$/m.test(
          readFileSync(join(src, f), 'utf8')
        )
    )
  );
};

const packageJson = (root: string, dir: string): { name: string; scripts?: Record<string, string>; dependencies?: Record<string, string>; devDependencies?: Record<string, string>; nx?: { cargoCrates?: boolean } } =>
  JSON.parse(readFileSync(join(root, dir, 'package.json'), 'utf8'));

// a Rust task runs no npm package; the npm graph differs by CPU, so naming none keeps the key the same in the sandbox and on the VM
const OWN: Input[] = ['rust', '^rustProduction', { externalDependencies: [] }];

// What every build in a workspace reads besides the crates: its manifest and cargo config
const workspaceFiles = (manifest: string) => [manifest, join(dirname(manifest), '.cargo/config.toml')];

// The workspace's lockfile entries the crates reach, an input and not a dependency: another workspace building them has its own
const lockSlice = (manifest: string, names: string[]): Input => ({
  runtime: `node --disable-warning=MODULE_TYPELESS_PACKAGE_JSON tooling/nx/cargo-lock-slice.ts ${join(dirname(manifest), 'Cargo.lock')} ${[...new Set(names)].sort().join(' ')}`,
});

// the directory part of a glob, under which everything it matches lies
const globBase = (glob: string) => {
  const parts = glob.split('/');
  const wild = parts.findIndex((p) => /[*?[{]/.test(p));
  return (wild < 0 ? parts : parts.slice(0, wild)).join('/');
};
const under = (dir: string, parent: string) => parent === '' || dir.startsWith(`${parent}/`);

const unique = (inputs: Input[]) => [...new Map(inputs.map((i) => [JSON.stringify(i), i])).values()];

// Where a task that runs integration tests leaves its run records (`<suite>/report.json`, `<suite>/trace.json`): a folder of its own in the
// workspace, so its Nx outputs carry them and a cache hit restores what the run wrote (a shard that replays everything still publishes them)
const RECORDS = '.agents/tmp/test-output';
const rustTask = (inputs: Input[], command: string, records?: string): RustTask => {
  // `{workspaceRoot}` is valid only at the start of an option, and the tests run in their crate's directory: the command takes the absolute path from its cwd
  const dir = records ? `${RECORDS}/${records}` : null;
  return {
    executor: 'nx:run-commands',
    cache: true,
    inputs,
    outputs: dir ? [`{workspaceRoot}/${dir}`] : [],
    options: { cwd: '{workspaceRoot}', command: dir ? `D="$PWD/${dir}" && rm -rf "$D" && WF_TEST_OUTPUT_DIR="$D" ${command}` : command },
  };
};

// The CI lane tags of a cargo task (`on:` the toolchain, `run:` the kind): a lane is the set of tags a task carries, named by `wf ci layout`
const ciTags = (target: string): string[] | null => {
  if (target === 'cargo-clippy' || target === 'cargo-unit') return ['on:rust', 'run:checks'];
  if (target.startsWith('cargo-flow') || target.startsWith('cargo-contract')) return ['on:rust', 'run:flow'];
  if (target.startsWith('cargo-e2e')) return ['run:cli-e2e'];
  if (target.startsWith('cargo-integration') || target.startsWith('replay-')) return ['run:integration'];
  return null;
};
const RCA_SERVICE = 'rca-service';
const RCA_EXEC = 'rca-exec';
const RCA_BINS = '.agents/tmp/rca-bins';
const RCA_BINARIES = [RCA_SERVICE, RCA_EXEC];
const NATIVE_BUILD = 'cargo-build-native';
const DEPLOY_BUILD = 'cargo-build-deploy';
const RELEASE_BUILD = 'cargo-build-release';
const DEPLOY_BINS = '.agents/tmp/deploy-bins';
const WF_EXTERNAL = 'clis/wf/src/infrastructure/external-binaries.json';
const withModuleTags = (project: string, module: TestModule, task: RustTask): RustTask => ({
  ...task,
  metadata: { tags: [`ring:${module.layer}`, `package:${project}`, 'language:rust'] },
});
const withCiTags = (targets: Record<string, RustTask | undefined>): Record<string, RustTask | undefined> =>
  Object.fromEntries(
    Object.entries(targets).map(([name, task]) => [
      name,
      task && ciTags(name) ? { ...task, metadata: { ...task.metadata, tags: [...ciTags(name)!, ...(task.metadata?.tags ?? [])] } } : task,
    ])
  );

// Nx re-runs the plugin when a matched file changes. Package scripts declare crate dependencies and contract modules declare targets.
export const createNodes: CreateNodes = [
  '**/{Cargo.toml,package.json,project.json,pnpm-workspace.yaml,wf/src/infrastructure/external-binaries.json,tests/deployed_verification.rs,tests/e2e.rs,tests/e2e_units/**/*,tests/e2e_support/**/*,tests/flow.rs,tests/flow_units/**/*,tests/flow/support/**/*,tests/nx_contract.rs,tests/nx_contract/**/*,tests/nx_contract_support/**/*,arch-rules/nx-contract-module-owns-only-its-tests.yml,pipeline/data/package-types.json}',
  (files: readonly string[], _options: unknown, context: CreateNodesContext) => {
    const root = context.workspaceRoot;
    const workspaces = files.filter(
      (f) =>
        f.endsWith('Cargo.toml') &&
        !f.startsWith('references/') &&
        readFileSync(join(root, f), 'utf8').includes('[workspace]')
    );
    // path dependencies cross workspaces (service-kit builds libraries/logging/rust, the vnc listener clis/wf-kit and clis/wf-login),
    // so every crate is known first
    const all = new Map(
      workspaces.flatMap((m) => crates(root, m)).map((c) => [c.name, c])
    );
    const crateDirs = [...all.values()].map((c) => c.dir);
    const workspacePackage = buildPackageJsonWorkspacesMatcher(buildPackageJsonPatterns(root, readJsonFile));
    const nativeInputOwners = [...new Set([
      ...crateDirs,
      ...files
        .filter((file) => !file.startsWith('references/'))
        .filter((file) => file.endsWith('/project.json') || workspacePackage(file))
        .map(dirname),
    ])].sort();
    const packageDirs = new Map(files.filter((file) => !file.startsWith('references/') && file.endsWith('package.json') && workspacePackage(file)).map((file) => [packageJson(root, dirname(file)).name, dirname(file)]));
    const productionFiles = extractPatternsFromFileSets(expandNamedInput('rustProduction', context.nxJsonConfiguration.namedInputs ?? {}));
    if (!productionFiles.length || productionFiles.some((file) => !file.replace(/^!/, '').startsWith('{projectRoot}/'))) {
      throw new Error('rustProduction must name project-owned file sets');
    }
    const optedIn = (pkg: string) => packageJson(root, pkg).nx?.cargoCrates === true;
    // the package whose files a crate is, when it sits in one that did not opt in
    const heldBy = (c: Crate) => {
      const pkg = packageOf(root, c.dir);
      return pkg && !optedIn(pkg) ? pkg : null;
    };
    const suiteOwners = new Set(files.filter((file) => !file.startsWith('references/')).flatMap((file) => {
      const owner = file.match(/^(.*?)\/?tests\/(?:nx_contract(?:\.rs$|(?:_support)?\/)|flow_units\/|e2e(?:\.rs$|_units\/))/);
      return owner ? [owner[1]] : [];
    }));
    for (const dir of suiteOwners) {
      const crate = [...all.values()].find((c) => c.dir === dir);
      if (!crate || heldBy(crate)) throw new Error(`${dir}/tests: independently cached tests require a Rust project in the Nx graph`);
    }
    const projectOf = (c: Crate): string => {
      const held = heldBy(c);
      return held ? packageJson(root, held).name : `crate-${c.name}`;
    };
    const named = (where: string) => (name: string): Crate => {
      const found = all.get(name);
      if (found) return found;
      const reason = `${where} names "${name}", which is no crate of the repository's cargo workspaces (their \`members\`)`;
      // `run-many` shows a plugin's error only under --verbose, so the reason goes out first (`wf test run` runs plugins in process:
      // an isolated worker's stderr can be lost when Nx exits)
      process.stderr.write(`tooling/nx/rust.ts: ${reason}\n`);
      throw new Error(reason);
    };
    const deployBins = new Set<string>();
    if (all.has('wf')) {
      const external = JSON.parse(readFileSync(join(root, WF_EXTERNAL), 'utf8')) as Record<string, string>;
      for (const name of ['wf', ...Object.values(external)]) {
        const crate = named(WF_EXTERNAL)(name);
        if (heldBy(crate) || !crate.binaries.includes(name)) {
          throw new Error(`${WF_EXTERNAL}: ${name} requires its own Nx crate and a matching Cargo binary`);
        }
        deployBins.add(name);
      }
    }
    // the crates given and every crate they reach through path dependencies
    const closure = (start: Crate[], dependencies = (c: Crate) => c.deps): Crate[] => {
      const seen = new Map<string, Crate>();
      const visit = (c: Crate) => {
        if (seen.has(c.name)) return;
        seen.set(c.name, c);
        dependencies(c).filter((d) => all.has(d)).forEach((d) => visit(all.get(d)!));
      };
      start.forEach(visit);
      return [...seen.values()];
    };
    // Repository-relative globs as file sets. A crate nested under a declared glob is a project of its own and is left out; Nx applies
    // a task's `!` sets to all its file sets, so a crate whose own directory a set names stays in. A repo-wide pattern (`**/x`) names
    // files of every directory, the crates' among them, so it leaves none out.
    const fileSets = (declared: string[], fixed: string[], owners = crateDirs): Input[] => {
      const bases = [...declared, ...fixed].filter((g) => !g.startsWith('!')).map(globBase);
      const nested = owners.filter(
        (d) =>
          declared.some((g) => !g.startsWith('!') && globBase(g) !== '' && under(d, globBase(g))) &&
          !bases.some((b) => b === d || under(b, d))
      );
      return unique(
        [...fixed, ...declared, ...nested.map((d) => `!${d}/**`)].map((g) => ({
          fileset: g.startsWith('!') ? `!{workspaceRoot}/${g.slice(1)}` : `{workspaceRoot}/${g}`,
        }))
      );
    };
    // What a task of `c` reads beyond the crate projects: its workspace's files and lockfile slice, and `declared`. Its `flow` tests add
    // `[package.metadata.flow] inputs` and `uses`, its `integration` tests `[package.metadata.flow] uses` and `[package.metadata.integration]`
    // `inputs` and `uses`; each used crate's sources, workspace files and lockfile slice are inputs of the task that runs its binary.
    const extra = (c: Crate, declared: string[], tests: Tests): Input[] => {
      const usesOf = (key: string, list: string[]) => list.map(named(`${c.name}: [package.metadata.${key}] uses`));
      const used = tests
        ? [
            ...usesOf('flow', c.flow.uses),
            ...(tests === 'integration' ? usesOf('integration', c.integration.uses) : []),
            ...(tests === 'e2e' ? usesOf('e2e', c.e2e?.uses ?? []) : []),
          ]
        : [];
      const slices = new Map<string, string[]>([[c.manifest, [c.name]]]);
      for (const u of used) slices.set(u.manifest, [...(slices.get(u.manifest) ?? []), u.name]);
      const embedded = [...closure(used).flatMap(embeddedCode), ...embeddedInTests(c)];
      const sources = closure(used).flatMap((u) => [
        `${u.dir}/**`,
        ...['tests/**', 'benches/**', 'target/**', '**/*.md'].map((g) => `!${u.dir}/${g}`),
      ]);
      const read = tests === 'flow' ? c.flow.inputs : tests === 'integration' ? c.integration.inputs : tests === 'e2e' ? c.e2e?.inputs ?? [] : [];
      const inputs = read.map((f) => join(c.dir, f));
      return [
        ...fileSets([...declared, ...inputs, ...sources], [...[...slices.keys()].flatMap(workspaceFiles), ...embedded]),
        ...[...slices].map(([m, names]) => lockSlice(m, names)),
      ];
    };
    const embeddedCode = (c: Crate) => scan(root, c.dir).embedded.code;
    const embeddedInTests = (c: Crate) => scan(root, c.dir).embedded.tests;
    // What building a crate's binary reads. A test that runs the binary lists the same, so its key is known before the binary is built.
    const binaryReads = (c: Crate): Input[] => {
      const sources = closure([c], (crate) => crate.buildDeps);
      return [
        'nativeToolchain',
        'platform',
        { runtime: 'rustc -vV' },
        { runtime: 'cc --version' },
        { externalDependencies: [] },
        ...['RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CC', 'CFLAGS'].map((env) => ({ env })),
        ...fileSets([], ['.cargo/config.toml', 'rust-toolchain.toml', ...sources.flatMap((crate) => [...workspaceFiles(crate.manifest), ...embeddedCode(crate)])]),
        ...fileSets(sources.flatMap(({ dir }) => productionFiles.map((file) => file.replace('{projectRoot}', dir))), [], nativeInputOwners),
        lockSlice(c.manifest, [c.name]),
      ];
    };
    // What the Vite build of a package reads, for a test that runs what it built
    const viteReads = (task: string): Input[] => {
      const [name, target] = task.split(':');
      const closureOf = [name];
      const npm = new Set<string>();
      for (const reached of closureOf) {
        const dir = packageDirs.get(reached);
        if (!dir || target !== 'build') throw new Error(`e2e prerequisites: ${task} is no Vite build of a workspace package`);
        const { dependencies = {}, devDependencies = {} } = packageJson(root, dir);
        const tools = Object.fromEntries(Object.entries(devDependencies).filter(([tool]) => tool === 'vite' || tool.startsWith('@vitejs/')));
        for (const [dependency, version] of Object.entries({ ...dependencies, ...(reached === name ? tools : {}) })) {
          if (!version.startsWith('workspace:')) npm.add(dependency);
          else if (!closureOf.includes(dependency)) closureOf.push(dependency);
        }
      }
      return [{ input: 'production', projects: closureOf }, { input: 'viteBuild', projects: [name] }, { externalDependencies: [...npm].sort() }];
    };
    const workspaceProject = (manifest: string) =>
      packageOf(root, dirname(manifest))
        ? null
        : `cargo-${dirname(manifest).replaceAll('/', '-')}`;
    const byManifest = new Map<string, Record<string, ProjectConfiguration>>(workspaces.map((m) => [m, {}]));
    for (const m of workspaces) {
      if (workspaceProject(m))
        byManifest.get(m)![dirname(m)] = {
          name: workspaceProject(m)!,
          tags: ['rust'],
          namedInputs: NATIVE,
          targets: {},
        };
    }
    const packageDeps: Record<string, Set<string>> = {};
    const packageProbes: Record<string, Record<string, RustTask>> = {};
    const packageProbeInputs: Record<string, Record<string, Input[]>> = {};
    const addTo = (pkg: string, deps: (string | null)[]) =>
      deps
        .filter((d): d is string => Boolean(d))
        .forEach((d) => (packageDeps[pkg] ??= new Set()).add(d));
    for (const c of all.values()) {
      const pkg = packageOf(root, c.dir);
      const deps = c.deps.filter((d) => all.has(d)).map((d) => all.get(d)!);
      const probeTargets: Record<string, RustTask> = {};
      const probeInputs: Record<string, Input[]> = {};
      if (existsSync(join(root, c.dir, 'tests/deployed_verification.rs'))) {
        const owner = pkg ? packageJson(root, pkg).name : projectOf(c);
        const sources = closure([c], (crate) => crate === c ? crate.deps : crate.buildDeps);
        const production = sources.flatMap(({ dir }) => [
          `${dir}/**`,
          ...['target/**', 'tests/**', 'benches/**', '**/*.md'].map((glob) => `!${dir}/${glob}`),
        ]);
        const sourceInput = `deploymentProbeSources-${c.name}`;
        probeInputs[sourceInput] = fileSets(production, ['.cargo/config.toml', 'rust-toolchain.toml', 'clis/pipeline/src/infrastructure/deployment_probe.rs', ...sources.flatMap((source) => [...workspaceFiles(source.manifest), ...embeddedCode(source)])]);
        const inputs: Input[] = [
          'platform',
          { runtime: 'rustc -vV' },
          { runtime: 'cc --version' },
          { externalDependencies: [] },
          ...['RUSTFLAGS', 'CARGO_ENCODED_RUSTFLAGS', 'CC', 'CFLAGS'].map((env) => ({ env })),
          { input: sourceInput, projects: [projectOf(c)] },
          ...fileSets([`${c.dir}/tests/deployed_verification.rs`, `${c.dir}/tests/deployed_verification/**/*`], []),
          lockSlice(c.manifest, [c.name]),
        ];
        probeTargets[`cargo-build-deployment-probe-${c.name}`] = {
          ...rustTask(inputs, `wf test prepare-deployment-probe --crate ${c.name} --manifest ${c.manifest}`),
          outputs: [`{workspaceRoot}/.agents/tmp/deployment-probes/${c.name}`],
          metadata: {
            tags: ['run:deployment-verification', 'ring:testing', `package:${projectOf(c)}`, 'language:rust'],
            deploymentProbe: { crate: c.name, dir: c.dir, owner },
          },
        };
      }
      if (heldBy(c)) {
        addTo(pkg!, [workspaceProject(c.manifest), ...deps.filter((d) => heldBy(d) !== pkg).map(projectOf)]);
        if (Object.keys(probeTargets).length) {
          Object.assign(packageProbes[pkg!] ??= {}, probeTargets);
          Object.assign(packageProbeInputs[pkg!] ??= {}, probeInputs);
        }
        continue;
      }
      // an opted-in package's crates are its dependencies, with their checks here and their tests in the package's scripts
      if (pkg) addTo(pkg, [`crate-${c.name}`]);
      const tier = platformTier(root, c) ? ['platform'] : [];
      const checks = [...OWN, ...tier, ...extra(c, [], false)];
      const unit = hasUnitTests(root, c.dir)
        ? { 'cargo-unit': rustTask(checks, `cargo test --locked -p ${c.name} ${existsSync(join(root, c.dir, 'src', 'lib.rs')) ? '--lib' : '--bins'} --manifest-path ${c.manifest}${hasDocTests(root, c.dir) ? ` && cargo test --locked -p ${c.name} --doc --manifest-path ${c.manifest}` : ''}`) }
        : {};
      const clippy = {
        'cargo-clippy': rustTask([...checks, 'archRules'], `cargo clippy --locked -p ${c.name} --all-targets --manifest-path ${c.manifest} -- -D warnings`),
      };
      const own = (f: string) => join(c.dir, f);
      const testTarget = (file: string, command: string, inputs: Input[], records?: string): RustTask | null =>
        !pkg && existsSync(join(root, c.dir, 'tests', file)) ? rustTask(inputs, command, records) : null;
      const flowCommand = `cargo test --locked -p ${c.name} --test flow --manifest-path ${c.manifest}`;
      const flowUnits = testModules(root, c, 'flow', 'flow_units');
      if (pkg && flowUnits.length) throw new Error(`${c.dir}/tests/flow_units: a split flow suite must belong to a Cargo project`);
      const flow = flowUnits.length ? null : testTarget('flow.rs', flowCommand, [...OWN, ...tier, ...extra(c, [], 'flow')]);
      // the built binaries as a black box with every dependency a fake, one test at a time on a port of its own, after the services are deployed
      const integrationCommand = `cargo test --locked -p ${c.name} --test integration --manifest-path ${c.manifest} -- --test-threads=1`;
      // `[package.metadata.integration.groups]` (`{<group> = {filter, files}}`): a slow part of the suite (`filter`, a libtest filter) is one
      // `cargo-integration-<group>` task keyed by its own `files` (from the crate dir); neither it nor `cargo-integration`, which skips
      // every group's filter, is keyed by the files of the other groups.
      // when `sources` is set (F36) the task is keyed by those crate files, not by every file of the crate
      const narrowed = c.integration.sources.length > 0;
      // a `!{projectRoot}` set with no `{projectRoot}` set beside it makes Nx hash the whole project, so a narrowed task names its files by `{workspaceRoot}` alone
      const integrationGroups = Object.keys(c.integration.groups);
      const groupFiles = (g: string) => c.integration.groups[g].files.map(own);
      // `rust` and the crate's declared inputs name its files as `{projectRoot}` and `{workspaceRoot}` sets, and a `!` set takes only its own kind
      const withoutGroups = (except: string | null): Input[] =>
        integrationGroups
          .filter((g) => g !== except)
          .flatMap((g) =>
            c.integration.groups[g].files.flatMap((f) => [...(narrowed ? [] : [{ fileset: `!{projectRoot}/${f}` }]), { fileset: `!{workspaceRoot}/${own(f)}` }])
          );
      const baseInputs: Input[] = narrowed ? ['nativeToolchain', '^rustProduction', OWN[2]] : OWN;
      const sourceFiles = narrowed ? ['Cargo.toml', ...c.integration.sources].map(own) : [];
      const integration = testTarget(
        'integration.rs',
        [integrationCommand, ...integrationGroups.map((g) => `--skip ${c.integration.groups[g].filter}`), ...(c.replay.sets.length ? ['--skip replay_features::'] : [])].join(' '),
        [...baseInputs, ...tier, ...extra(c, sourceFiles, 'integration'), ...withoutGroups(null)],
        `${c.name}/cargo-integration`
      );
      const integrationTargets = integration
        ? Object.fromEntries(
            integrationGroups.map((g) => [
              `cargo-integration-${g}`,
              rustTask([...baseInputs, ...tier, ...extra(c, [...sourceFiles, ...groupFiles(g)], 'integration'), ...withoutGroups(g)], `${integrationCommand} ${c.integration.groups[g].filter}`, `${c.name}/cargo-integration-${g}`),
            ])
          )
        : {};
      // A candidate's replay by feature (`[package.metadata.integration.replay]`): each mapping crate under it is a task `replay-<crate>` (a named
      // feature of a larger crate `replay-<crate>-<feature>`) keyed by the candidate's wiring, the cassettes, the deps no mapping crate names and the
      // crate's own closure, so an edit to one mapping crate reruns its rows alone; a named feature is keyed by its crate's files beside the other
      // features' (a file of another feature alone does not move it).
      const mappers = c.replay.sets.length ? [...all.values()].filter((m) => m.dir.startsWith(`${c.dir}/`) && m.replay.features.length) : [];
      const mapperNames = new Set(mappers.map((m) => m.name));
      const replayTargets = Object.fromEntries(
        mappers.flatMap((m) =>
          m.replay.features.flatMap((f) => {
            const id = f.name ? `${m.name}-${f.name}` : m.name;
            const scoped = m.replay.features.some((x) => x.files.length);
            // a feature without files holds the crate's every file; one with files leaves out the files of the others
            const others = f.files.length ? m.replay.features.filter((x) => x !== f).flatMap((x) => x.files).filter((g) => !f.files.includes(g)) : [];
            const closureRoots = [...deps.filter((d) => d.name !== c.name && !mapperNames.has(d.name)), ...(scoped ? m.deps.filter((d) => all.has(d)).map((d) => all.get(d)!) : [m])];
            const reached = closure(closureRoots).filter((d) => d.name !== c.name && !(scoped && d.name === m.name));
            const mFiles = scoped ? [join(m.dir, 'Cargo.toml'), join(m.dir, 'src/**'), ...others.map((g) => `!${join(m.dir, g)}`)] : [];
            const inputs = [
              ...(narrowed ? ['nativeToolchain'] : [OWN[0]]),
              { externalDependencies: [] },
              ...tier,
              { input: 'rustProduction', projects: [...new Set(reached.map(projectOf))] },
              ...extra(c, [...sourceFiles, ...mFiles], 'integration'),
            ];
            const filter = `${integrationCommand} replay_features::${id.replaceAll('-', '_')}::`;
            // a long feature is `slices` tasks `replay-<id>:<i>`, each a round-robin share of its rows (`REPLAY_SHARD=<i>/<n>`)
            if (f.slices > 1) {
              return Array.from({ length: f.slices }, (_, k) => [
                `replay-${id}:${k + 1}`,
                rustTask(inputs, `REPLAY_SHARD=${k + 1}/${f.slices} ${filter}`, `${c.name}/replay-${id}-${k + 1}`),
              ]);
            }
            return [[`replay-${id}`, rustTask(inputs, filter, `${c.name}/replay-${id}`)]];
          })
        )
      );
      // the Nx cache's contract, proved against the real Nx on a copy of the repository: minutes of work, so a task of its own that
      // `wf ci plan tests` selects only when a file that can move the contract changed. What decides a task's inputs is an input of it.
      // Private test modules in tests/nx_contract each own a target. Shared fixtures live outside that directory.
      const contractGroups = testModules(root, c, 'nx_contract', 'nx_contract');
      const contractCommand = `cargo test --locked -p ${c.name} --test nx_contract --manifest-path ${c.manifest}`;
      const withoutContractGroups = (except: string): Input[] =>
        contractGroups
          .filter(({ name }) => name !== except)
          .map(({ file }) => `tests/${file}`)
          .flatMap((f) => [{ fileset: `!{projectRoot}/${f}` }, { fileset: `!{workspaceRoot}/${own(f)}` }]);
      // The same rule as `outside_the_contract` in `test_plan.rs`: only the modules that drive Nx or plan its tasks, the contract's own tests and their
      // support can move it. Every other module of the crate is not an input, so a change to one replays the suite from the cache.
      const drivingModules = ['nx.rs', 'e2e_tests.rs', 'task_config.rs', 'test_plan.rs', 'verify.rs', 'lib.rs', 'main.rs'];
      const contractDriving: Input[] = [
        { fileset: '{projectRoot}/Cargo.*' },
        ...drivingModules.map((m) => ({ fileset: `{projectRoot}/src/**/${m}` })),
        { fileset: '{projectRoot}/src/bin/**/*' },
        { fileset: '{projectRoot}/tests/*' },
        { fileset: '{projectRoot}/tests/nx_contract/**/*' },
        { fileset: '{projectRoot}/tests/nx_contract_support/**/*' },
        { fileset: '{projectRoot}/tests/flow/support/**/*' },
      ];
      const contractInputs: Input[] = [
        '^rustProduction',
        { externalDependencies: [] },
        ...tier,
        ...extra(c, [], false),
        ...contractDriving,
        { fileset: '{workspaceRoot}/nx.json' },
        { fileset: `{workspaceRoot}/${PACKAGE_TYPES}` },
        { fileset: '{workspaceRoot}/.nxignore' },
        { fileset: '{workspaceRoot}/tooling/nx/**/*' },
        { fileset: '{workspaceRoot}/clis/arch-rules/nx-contract-module-owns-only-its-tests.yml' },
        { fileset: '{workspaceRoot}/**/project.json' },
        { fileset: '{workspaceRoot}/**/package.json' },
      ];
      const contractTargets = Object.fromEntries(contractGroups.map((module) => [
        `cargo-contract-${module.name}`,
        withModuleTags(projectOf(c), module, rustTask([...contractInputs, ...withoutContractGroups(module.name)], `${contractCommand} ${module.name}::`)),
      ]));
      const e2eUnits = testModules(root, c, 'e2e', 'e2e_units');
      const e2eCommand = `cargo test --locked -p ${c.name} --test e2e --manifest-path ${c.manifest} -- --test-threads=1`;
      const e2eTargets = Object.fromEntries(e2eUnits.map((module) => {
        const files = ['Cargo.toml', 'tests/e2e.rs', 'tests/e2e_support/**', 'tests/flow/support/**', `tests/${module.file}`];
        const dependsOn = c.e2e?.prerequisites ?? [];
        const externals = dependsOn.length ? dependsOn.flatMap(viteReads) : [OWN[2]];
        return [
          `cargo-e2e-${module.name}`,
          withModuleTags(projectOf(c), module, { ...rustTask(
            ['rustProduction', '^rustProduction', 'platform', 'browser', ...externals, ...tier, ...extra(c, files.map(own), 'e2e')],
            `${e2eCommand} ${module.name}::`,
          ), dependsOn }),
        ];
      }));
      const flowTargets = Object.fromEntries(flowUnits.map((module) => {
        const files = ['Cargo.toml', 'tests/flow.rs', 'tests/flow/support/**', `tests/${module.file}`];
        const production = closure(deps).filter((d) => d.name !== c.name).map(projectOf);
        const dependencyInputs: Input[] = production.length ? [{ input: 'rustProduction', projects: [...new Set(production)] }] : [];
        return [
          `cargo-flow-${module.name}`,
          withModuleTags(projectOf(c), module, rustTask(
            ['rustProduction', ...tier, ...dependencyInputs, OWN[2], { fileset: `{workspaceRoot}/${PACKAGE_TYPES}` }, ...extra(c, files.map(own), 'flow')],
            `${flowCommand} ${module.name}::`
          )),
        ];
      }));
      const buildNative: Record<string, RustTask> = {};
      const buildsRca = RCA_BINARIES.includes(c.name);
      const buildsDeploy = deployBins.has(c.name);
      if (buildsRca || buildsDeploy) {
        const sources = closure([c], (crate) => crate.buildDeps);
        if (c.name === 'wf') {
          const linked = sources.slice(1).filter(({ name }) => deployBins.has(name));
          if (linked.length) {
            throw new Error(`${c.manifest}: wf links its separately deployed binaries: ${linked.map(({ name }) => name).join(', ')}`);
          }
        }
        const inputs = binaryReads(c);
        const artifact = (dir: string, binary: string, command: string[], extraInputs: Input[], job: string): RustTask => {
          const output = `${dir}/${c.name}`;
          const commands = [...command, `mkdir -p ${dir}`, `install -m 755 "${binary}" ${output}`];
          return {
            ...rustTask([...inputs, ...extraInputs], commands.join(' && ')),
            outputs: [`{workspaceRoot}/${output}`],
            metadata: { job, tags: ['ring:bin', `package:${projectOf(c)}`, 'language:rust'] },
          };
        };
        const binary = `-p ${c.name} --bin ${c.name} --manifest-path ${c.manifest}`;
        if (buildsRca) {
          buildNative[NATIVE_BUILD] = artifact(RCA_BINS, `$target/$host/debug/${c.name}`, [
            "host=$(rustc -vV | sed -n 's/^host: //p')",
            'test -n "$host"',
            `target="$PWD/${dirname(c.manifest)}/target"`,
            `cargo build --locked --target "$host" --target-dir "$target" ${binary}`,
          ], [], 'build');
        }
        if (buildsDeploy) {
          buildNative[RELEASE_BUILD] = {
            ...rustTask(inputs, `unset CARGO_TARGET_DIR && cargo build --locked --release --target-dir "$PWD/clis/target" ${binary}`),
            outputs: [`{workspaceRoot}/clis/target/release/${c.name}`],
            metadata: { job: 'wf-build', tags: ['ring:bin', `package:${projectOf(c)}`, 'language:rust'] },
          };
          buildNative[DEPLOY_BUILD] = artifact(DEPLOY_BINS, `$CARGO_TARGET_DIR/$WF_CLI_DEPLOY_TARGET/deploy/${c.name}`, [
            'test -n "$WF_CLI_DEPLOY_TARGET" && test -n "$CARGO_TARGET_DIR"',
            'build_sha=$(git rev-parse HEAD)',
            'started=$(date +%s%3N)',
            `WF_BUILD_SHA="$build_sha" cargo build --locked --profile deploy --timings --target "$WF_CLI_DEPLOY_TARGET" ${binary}`,
            'timings="$CARGO_TARGET_DIR/cli-deploy-timings"',
            'mkdir -p "$timings"',
            `cp "$CARGO_TARGET_DIR/cargo-timings/cargo-timing.html" "$timings/${c.name}.html"`,
            `printf '%s\\n' "$started" > "$timings/${c.name}.start"`,
          ], [
            { runtime: 'musl-gcc --version' },
            ...['WF_CLI_DEPLOY_TARGET', 'CC_x86_64_unknown_linux_musl', 'CFLAGS_x86_64_unknown_linux_musl', 'CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER', 'CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS'].map((env) => ({ env })),
          ], 'wf-build');
        }
      }
      const usesRca = RCA_BINARIES.every((name) => c.integration.uses.includes(name));
      const withRcaBins = (t: RustTask): RustTask =>
        usesRca
          ? {
              ...t,
              dependsOn: RCA_BINARIES.map((name) => `${projectOf(named(`${c.name} integration binary`)(name))}:${NATIVE_BUILD}`),
              inputs: unique([...t.inputs, ...RCA_BINARIES.flatMap((name) => binaryReads(named(`${c.name} integration binary`)(name)))]),
              options: { ...t.options, command: t.options.command.replace('cargo test', `RCA_SERVICE_BIN="$PWD/${RCA_BINS}/${RCA_SERVICE}" RCA_EXEC_BIN="$PWD/${RCA_BINS}/${RCA_EXEC}" cargo test`) },
            }
          : t;
      const targets = {
        ...(flow ? { 'cargo-flow': flow } : {}),
        ...flowTargets,
        ...(integration ? { 'cargo-integration': withRcaBins(integration) } : {}),
        ...Object.fromEntries(Object.entries(integrationTargets).map(([k, t]) => [k, withRcaBins(t)])),
        ...(integration ? Object.fromEntries(Object.entries(replayTargets).map(([k, t]) => [k, withRcaBins(t)])) : {}),
        ...probeTargets,
        ...contractTargets,
        ...e2eTargets,
      };
      byManifest.get(c.manifest)![c.dir] = {
        name: `crate-${c.name}`,
        tags: ['rust'],
        namedInputs: { ...NATIVE, embedded: embeddedCode(c).map((file) => `{workspaceRoot}/${file}`), ...probeInputs },
        implicitDependencies: [...new Set(deps.map(projectOf))],
        targets: withCiTags({ ...clippy, ...targets, ...unit, ...buildNative }) as ProjectConfiguration['targets'],
      };
    }
    // a pnpm package whose scripts run `cargo ... -p <crate>` for a crate outside it builds that crate too
    for (const file of files.filter(
      (f) => f.endsWith('package.json') && !f.startsWith('references/')
    )) {
      const scripts = Object.values(
        (JSON.parse(readFileSync(join(root, file), 'utf8')) as { scripts?: Record<string, string> }).scripts ?? {}
      ).filter((s) => s.includes('cargo '));
      const pkg = dirname(file);
      for (const name of scripts.flatMap((s) =>
        [...s.matchAll(/ -p ([\w-]+)/g)].map((m) => m[1])
      )) {
        const c = all.get(name);
        if (c && packageOf(root, c.dir) !== pkg)
          addTo(pkg, [projectOf(c), workspaceProject(c.manifest)]);
      }
    }
    // An opted-in package's test:flow and test:integration list `cargoFlow` / `cargoIntegration` in its package.json: targetDefaults beat
    // a plugin's target inputs, and a named input takes no `projects`, so the suite's crate dir and flow inputs are file sets here.
    const suite = (pkg: string, script: string, tests: Tests): Input[] => {
      const text = packageJson(root, pkg).scripts?.[script] ?? '';
      const run = [...text.matchAll(/ -p ([\w-]+)/g)]
        .map((m) => all.get(m[1]))
        .filter((c): c is Crate => Boolean(c) && packageOf(root, c!.dir) === pkg);
      if (!run.length) return ['default'];
      return unique([
        'nativeToolchain',
        ...(run.some((c) => platformTier(root, c)) ? ['platform'] : []),
        '{projectRoot}/package.json',
        ...run.flatMap((c) => extra(c, [...embeddedCode(c), `${c.dir}/**`, `!${c.dir}/target/**`, `!${c.dir}/**/*.md`], tests)),
      ]);
    };
    const results: CreateNodesResultArray = workspaces.map((m) => [m, { projects: byManifest.get(m) }] as const);
    const packages = Object.fromEntries([...new Set([...Object.keys(packageDeps), ...Object.keys(packageProbes)])].map((pkg) => {
      const inputs = {
        ...packageProbeInputs[pkg],
        ...(optedIn(pkg) ? { cargoFlow: suite(pkg, 'test:flow', 'flow'), cargoIntegration: suite(pkg, 'test:integration', 'integration') } : {}),
      };
      return [pkg, {
        implicitDependencies: [...(packageDeps[pkg] ?? [])],
        ...(packageProbes[pkg] ? { targets: packageProbes[pkg] } : {}),
        ...(Object.keys(inputs).length ? { namedInputs: inputs } : {}),
      }];
    }));
    if (results.length) Object.assign(results[0][1].projects!, packages);
    return results;
  },
];
