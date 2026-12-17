import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import type { CreateNodes, CreateNodesResult } from 'nx/src/project-graph/plugins';

type Project = NonNullable<CreateNodesResult['projects']>[string];
type Feature = {
  name: string;
  arch?: { type: string; subFeatures?: string[] };
  scripts?: Record<string, string>;
  targets?: Project['targets'];
  nx?: { targets?: Project['targets'] };
  devDependencies?: Record<string, string>;
};
type Owner = { layer: string; module: string; directories: string[]; files: string[] };
type FlowRuntime = { root: string; skins: string[]; shared: string };

const app = 'frontend/mla-tamagui';
const schema = 'clis/pipeline/data/package-types.json';
const quote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;
const slug = (value: string) => value.replace(/([a-z0-9])([A-Z])/g, '$1-$2').replaceAll('_', '-').toLowerCase();

function featureManifest(root: string, file: string): Feature {
  const manifest = JSON.parse(readFileSync(join(root, file), 'utf8')) as Feature;
  for (const names of [manifest.scripts, manifest.targets, manifest.nx?.targets]) {
    const manual = Object.keys(names ?? {}).find((name) => name === 'test:flow' || name.startsWith('test:flow:'));
    if (manual) throw new Error(`${file}: remove ${manual}; Nx infers feature flow targets from their source modules`);
  }
  return manifest;
}

function flowRuntime(root: string, dir: string, manifest: string, feature: Feature): FlowRuntime {
  if (!existsSync(join(root, dir, 'vitest.flow.config.ts'))) {
    return { root: app, skins: ['tamagui'], shared: manifest.endsWith('/package.json') ? 'sharedGlobals' : 'unitShared' };
  }
  const skins = Object.keys(feature.devDependencies ?? {}).sort().flatMap((name) => {
    const skin = /^@lib\/([a-z]+)-skin$/.exec(name)?.[1];
    return skin && existsSync(join(root, `frontend/libraries/${skin}-skin/package.json`)) ? [skin] : [];
  });
  if (!skins.length) throw new Error(`${manifest}: package-local flow tests require skin packages in devDependencies`);
  return { root: dir, skins, shared: 'sharedGlobals' };
}

function modules(dir: string, ringRoot: string, feature: Feature, files: readonly string[], triggers: Record<string, string[]>) {
  const owners = new Map<string, Owner>();
  for (const file of files) {
    const parts = relative(join(dir, ringRoot), file).split('/');
    const subFeature = feature.arch?.subFeatures?.includes(parts[0]) ? parts.shift() : undefined;
    const layer = parts.shift();
    if (!layer || !Object.hasOwn(triggers, layer)) throw new Error(`${file}: a flow test must belong to a ${feature.arch?.type} flow layer`);
    const capability = parts.slice(0, -1).find((part) => part !== '__tests__');
    const segments = ['test', 'flow', layer, subFeature, capability].filter((part): part is string => Boolean(part));
    const module = segments.join(':');
    const target = segments.map(slug).join(':');
    const directories = [...triggers[layer].map((ring) => join(ringRoot, ...(subFeature ? [subFeature] : []), ring)), join(ringRoot, 'testing')];
    const owner = owners.get(target) ?? { layer, module, directories, files: [] };
    if (owner.module !== module) throw new Error(`${file}: ${module} and ${owner.module} generate the same Nx target ${target}`);
    owner.files.push(file);
    owners.set(target, owner);
  }
  return owners;
}

function flowTarget(project: string, target: string, owner: Owner, runtime: FlowRuntime, skin: string): NonNullable<Project['targets']>[string] {
  const report = `.agents/tmp/test-output/flow/${encodeURIComponent(project)}/${encodeURIComponent(target)}`;
  const files = owner.files.map((file) => relative(runtime.root, file)).sort();
  const suiteInputs = runtime.root === app ? [
    `{workspaceRoot}/${app}/tests/flow/mascotRenderer.setup.ts`,
    `{workspaceRoot}/${app}/lib/webview/ReactNativeWebView.web.tsx`,
  ] : ['{projectRoot}/package.json', '{projectRoot}/tsconfig.json'];
  return {
    executor: 'nx:run-commands',
    cache: true,
    inputs: [
      ...owner.directories.map((directory) => `{projectRoot}/${directory}/**/*`),
      '!{projectRoot}/**/*.flow.test.ts',
      '!{projectRoot}/**/*.flow.test.tsx',
      ...owner.files.map((file) => `{workspaceRoot}/${file}`),
      runtime.shared,
      `{workspaceRoot}/${schema}`,
      `{workspaceRoot}/${runtime.root}/vitest.flow.config.ts`,
      ...suiteInputs,
      ...['skin', 'tamagui-skin', 'rn-skin', 'orca-skin', 'shadcn-skin', 'flow-test-harness']
        .map((library) => `{workspaceRoot}/frontend/libraries/${library}/**/*`),
      '^outerRings',
      '^native',
    ],
    outputs: [`{workspaceRoot}/${report}`],
    options: {
      cwd: runtime.root,
      command: `FLOW_SKIN=${skin} WF_FLOW_TEST_PATHS=${quote(JSON.stringify(files))} WF_TEST_OUTPUT_DIR="$PWD/${relative(runtime.root, report)}" vitest run --config vitest.flow.config.ts --configLoader runner`,
    },
    metadata: {
      tags: ['on:node', 'run:flow', `ring:${owner.layer}`, `package:${project}`, 'language:typescript'],
      flowFiles: owner.files,
    },
  };
}

export const createNodes: CreateNodes = [
  '**/{project.json,package.json,package-types.json,vitest.flow.config.ts,*.flow.test.ts,*.flow.test.tsx}',
  (files, _options, { workspaceRoot }) => {
    const features = `${app}/features`;
    const featureFiles = files.filter((file) => file.startsWith(`${features}/`));
    const tests = featureFiles.filter((file) => /\.flow\.test\.tsx?$/.test(file)).sort();
    if (!tests.length) return [];
    const { types } = JSON.parse(readFileSync(join(workspaceRoot, schema), 'utf8')) as {
      types: Record<string, { ringRoots: string[]; ringTrigger: { flow: Record<string, string[]> } }>;
    };
    const manifests = new Map<string, string>();
    for (const file of featureFiles.filter((file) => /\/(?:project|package)\.json$/.test(file))) {
      const dir = dirname(file);
      if (dirname(dir) !== features) continue;
      if (!manifests.has(dir) || file.endsWith('/package.json')) manifests.set(dir, file);
    }
    for (const test of tests) {
      const dir = join(features, relative(features, test).split('/')[0]);
      if (!manifests.has(dir)) throw new Error(`${test}: flow tests require an architecture project`);
    }
    return [...manifests].flatMap(([dir, file]) => {
      const ownedTests = tests.filter((test) => test.startsWith(`${dir}/`));
      if (!ownedTests.length) return [];
      const feature = featureManifest(workspaceRoot, file);
      const projectFile = join(dir, 'project.json');
      if (projectFile !== file && existsSync(join(workspaceRoot, projectFile))) featureManifest(workspaceRoot, projectFile);
      if (feature.arch?.type !== 'ts-feature') throw new Error(`${file}: in-app flow tests require the ts-feature architecture`);
      const { ringRoots, ringTrigger } = types[feature.arch.type];
      const ringRoot = ringRoots.find((candidate) => existsSync(join(workspaceRoot, dir, candidate)));
      if (!ringRoot) throw new Error(`${file}: missing the architecture layer root`);
      const owned = modules(dir, ringRoot, feature, ownedTests, ringTrigger.flow);
      const runtime = flowRuntime(workspaceRoot, dir, file, feature);
      const targets = Object.fromEntries([...owned].flatMap(([base, owner]) => runtime.skins.map((skin) => {
        const target = runtime.root === app ? base : `${base}:${skin}`;
        return [target, flowTarget(feature.name, target, owner, runtime, skin)];
      })));
      return [[file, { projects: { [dir]: { targets } } }]];
    });
  },
];
