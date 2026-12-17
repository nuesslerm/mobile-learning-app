import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import type { CreateNodes, CreateNodesResult } from 'nx/src/project-graph/plugins';

type Project = NonNullable<CreateNodesResult['projects']>[string];
type Feature = { name: string; arch?: { type: string; subFeatures?: string[] }; scripts?: Record<string, string> };
type Owner = { layer: string; directories: string[]; files: string[] };

const app = 'frontend/mla-tamagui';
const schema = 'clis/pipeline/data/package-types.json';
const quote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;
const slug = (value: string) => value.replace(/([a-z0-9])([A-Z])/g, '$1-$2').replaceAll('_', '-').toLowerCase();

function modules(dir: string, ringRoot: string, feature: Feature, files: readonly string[], triggers: Record<string, string[]>) {
  const owners = new Map<string, Owner>();
  for (const file of files) {
    const parts = relative(join(dir, ringRoot), file).split('/');
    const subFeature = feature.arch?.subFeatures?.includes(parts[0]) ? parts.shift() : undefined;
    const layer = parts.shift();
    if (!layer || !Object.hasOwn(triggers, layer)) throw new Error(`${file}: a flow test must belong to a ${feature.arch?.type} flow layer`);
    const capability = parts.slice(0, -1).find((part) => part !== '__tests__');
    const target = ['test', 'flow', layer, subFeature, capability].filter(Boolean).map((part) => slug(part!)).join(':');
    const directories = triggers[layer].map((ring) => join(ringRoot, ...[subFeature, ring].filter((part): part is string => Boolean(part))));
    const owner = owners.get(target) ?? { layer, directories, files: [] };
    owner.files.push(file);
    owners.set(target, owner);
  }
  return owners;
}

function flowTarget(project: string, target: string, owner: Owner, shared: string): NonNullable<Project['targets']>[string] {
  const report = `.agents/tmp/test-output/flow/${encodeURIComponent(project)}/${encodeURIComponent(target)}`;
  const files = owner.files.map((file) => relative(app, file)).sort();
  return {
    executor: 'nx:run-commands',
    cache: true,
    inputs: [
      ...owner.directories.map((directory) => `{projectRoot}/${directory}/**/*`),
      '{projectRoot}/testing/**/*',
      '!{projectRoot}/**/*.flow.test.ts',
      '!{projectRoot}/**/*.flow.test.tsx',
      ...owner.files.map((file) => `{workspaceRoot}/${file}`),
      shared,
      `{workspaceRoot}/${schema}`,
      `{workspaceRoot}/${app}/vitest.flow.config.ts`,
      `{workspaceRoot}/${app}/tests/flow/mascotRenderer.setup.ts`,
      `{workspaceRoot}/${app}/lib/webview/ReactNativeWebView.web.tsx`,
      ...['skin', 'tamagui-skin', 'rn-skin', 'orca-skin', 'shadcn-skin', 'flow-test-harness']
        .map((library) => `{workspaceRoot}/frontend/libraries/${library}/**/*`),
      '^outerRings',
      '^native',
    ],
    outputs: [`{workspaceRoot}/${report}`],
    options: {
      cwd: app,
      command: `FLOW_SKIN=tamagui WF_FLOW_TEST_PATHS=${quote(JSON.stringify(files))} WF_TEST_OUTPUT_DIR="$PWD/../../${report}" vitest run --config vitest.flow.config.ts --configLoader runner`,
    },
    metadata: {
      tags: ['on:node', 'run:flow', `ring:${owner.layer}`, `package:${project}`, 'language:typescript'],
      flowFiles: owner.files,
    },
  };
}

export const createNodes: CreateNodes = [
  '**/{project.json,package.json,package-types.json,*.flow.test.ts,*.flow.test.tsx}',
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
      if (existsSync(join(workspaceRoot, dir, 'vitest.flow.config.ts'))) return [];
      const feature = JSON.parse(readFileSync(join(workspaceRoot, file), 'utf8')) as Feature;
      const ownedTests = tests.filter((test) => test.startsWith(`${dir}/`));
      if (!ownedTests.length) return [];
      if (feature.arch?.type !== 'ts-feature') throw new Error(`${file}: in-app flow tests require the ts-feature architecture`);
      if (feature.scripts?.['test:flow']) throw new Error(`${file}: Nx infers the app-runtime flow targets; remove the test:flow script`);
      const { ringRoots, ringTrigger } = types[feature.arch.type];
      const ringRoot = ringRoots.find((candidate) => existsSync(join(workspaceRoot, dir, candidate)));
      if (!ringRoot) throw new Error(`${file}: missing the architecture layer root`);
      const owned = modules(dir, ringRoot, feature, ownedTests, ringTrigger.flow);
      const shared = file.endsWith('/package.json') ? 'sharedGlobals' : 'unitShared';
      const targets = Object.fromEntries([...owned].map(([target, owner]) => [target, flowTarget(feature.name, target, owner, shared)]));
      return [[file, { projects: { [dir]: { targets } } }]];
    });
  },
];
