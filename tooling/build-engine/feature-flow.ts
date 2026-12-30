import { execFile } from 'node:child_process';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { promisify } from 'node:util';
import type { CreateNodes, CreateNodesResult } from 'nx/src/project-graph/plugins';

type Project = NonNullable<CreateNodesResult['projects']>[string];
type FlowTarget = NonNullable<Project['targets']>[string];
type Feature = {
  name: string;
  arch?: { type: string; subFeatures?: string[] };
  scripts?: Record<string, string>;
  targets?: Project['targets'];
  nx?: { targets?: Project['targets'] };
  dependencies?: Record<string, string>;
  devDependencies?: Record<string, string>;
};
type Owner = { layer: string; module: string; directories: string[]; files: string[] };
type FlowRuntime = { root: string; skins: string[]; shared: string; sharedApp?: boolean };
type Architecture = { ringRoots: string[]; ringTrigger: { flow: Record<string, string[]> } };
type SkinCatalogs = Map<string, Set<string>>;

const app = 'frontend/mla-tamagui';
const appSuites = `${app}/tests/flow`;
const schema = 'clis/pipeline/data/package-types.json';
const collect = promisify(execFile);
const quote = (value: string) => `'${value.replaceAll("'", "'\\''")}'`;
const slug = (value: string) => value.replace(/([a-z0-9])([A-Z])/g, '$1-$2').replaceAll('_', '-').toLowerCase();

function manifestAt(root: string, file: string): Feature {
  const manifest = JSON.parse(readFileSync(join(root, file), 'utf8')) as Feature;
  for (const names of [manifest.scripts, manifest.targets, manifest.nx?.targets]) {
    const manual = Object.keys(names ?? {}).find((name) => name === 'test:flow' || name.startsWith('test:flow:'));
    if (manual) throw new Error(`${file}: remove ${manual}; Nx infers flow targets from their source modules`);
  }
  return manifest;
}

function skinPackages(root: string, dependencies: Record<string, string>) {
  return Object.keys(dependencies).sort().flatMap((name) => {
    const skin = /^@lib\/([a-z]+)-skin$/.exec(name)?.[1];
    if (!skin) return [];
    if (!existsSync(join(root, `frontend/libraries/${skin}-skin/package.json`))) throw new Error(`${name}: missing the skin package manifest`);
    return [skin];
  });
}

function flowRuntime(root: string, dir: string, manifest: string, feature: Feature, catalogs: SkinCatalogs): FlowRuntime {
  if (!existsSync(join(root, dir, 'vitest.flow.config.ts'))) {
    const shared = manifest.endsWith('/package.json') ? 'sharedGlobals' : 'unitShared';
    return { root: app, skins: ['tamagui', ...catalogs.keys()], shared, sharedApp: true };
  }
  const skins = skinPackages(root, feature.devDependencies ?? {});
  if (!skins.length) throw new Error(`${manifest}: package-local flow tests require skin packages in devDependencies`);
  return { root: dir, skins, shared: 'sharedGlobals' };
}

function modules(dir: string, testRoot: string, sourceRoot: string, feature: Feature, files: readonly string[], triggers: Record<string, string[]>) {
  const owners = new Map<string, Owner>();
  for (const file of files) {
    const parts = relative(join(dir, testRoot), file).split('/');
    const subFeature = feature.arch?.subFeatures?.includes(parts[0]) ? parts.shift() : undefined;
    const layer = parts.shift();
    if (!layer || !Object.hasOwn(triggers, layer)) throw new Error(`${file}: a flow test must belong to a ${feature.arch?.type} flow layer`);
    const capability = parts.slice(0, -1).find((part) => part !== '__tests__');
    if (dir === app && !capability) throw new Error(`${file}: app flow tests require a capability directory under their layer`);
    const segments = ['test', 'flow', layer, subFeature, capability].filter((part): part is string => Boolean(part));
    const module = segments.join(':');
    const target = segments.map(slug).join(':');
    const directories = [
      ...triggers[layer].map((ring) => join(sourceRoot, ...(subFeature ? [subFeature] : []), ring)),
      dir === app ? testRoot : join(sourceRoot, 'testing'),
    ];
    const owner = owners.get(target) ?? { layer, module, directories, files: [] };
    if (owner.module !== module) throw new Error(`${file}: ${module} and ${owner.module} generate the same Nx target ${target}`);
    owner.files.push(file);
    owners.set(target, owner);
  }
  return owners;
}

function flowTarget(project: string, target: string, owner: Owner, runtime: FlowRuntime, skin: string): FlowTarget {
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
      `{workspaceRoot}/${runtime.root}/vitest.flow.config.ts`,
      ...suiteInputs,
      ...['skin', 'tamagui-skin', 'rn-skin', 'orca-skin', 'shadcn-skin', 'flow-test-harness']
        .map((library) => `{workspaceRoot}/frontend/libraries/${library}/**/*`),
      '!{workspaceRoot}/frontend/libraries/skin/figma/**',
      '^outerRings',
      '^native',
    ],
    outputs: [`{workspaceRoot}/${report}`],
    options: {
      cwd: runtime.root,
      command: `FLOW_SKIN=${skin} WF_FLOW_TEST_PATHS=${quote(JSON.stringify(files))} WF_TEST_OUTPUT_DIR="$PWD/${relative(runtime.root, report)}" vitest run --config vitest.flow.config.ts --configLoader runner`,
    },
    metadata: {
      suite: 'flow',
      tools: [],
      tags: [`ring:${owner.layer}`, `package:${project}`, 'language:typescript', `skin:${skin}`],
      flowFiles: owner.files,
    },
  };
}

function targetsFor(feature: Feature, owned: Map<string, Owner>, runtime: FlowRuntime, catalogs: SkinCatalogs) {
  const entries = [...owned].flatMap(([base, owner]) => runtime.skins.flatMap<[string, FlowTarget]>((skin) => {
    const target = runtime.sharedApp && skin === 'tamagui' ? base : `${base}:${skin}`;
    let files = owner.files;
    if (runtime.root === app && skin !== 'tamagui') {
      const catalog = catalogs.get(skin);
      if (!catalog) throw new Error(`${feature.name}: missing the Vitest catalog for ${skin}`);
      files = owner.files.filter((file) => catalog.has(file));
    }
    return files.length ? [[target, flowTarget(feature.name, target, { ...owner, files }, runtime, skin)]] : [];
  }));
  const targets = Object.fromEntries(entries);
  if (Object.keys(targets).length !== entries.length) throw new Error(`${feature.name}: flow modules and skin variants must have unique Nx target names`);
  return targets;
}

async function appCatalogs(workspaceRoot: string, skins: readonly string[]): Promise<SkinCatalogs> {
  const catalogs = await Promise.all(skins.filter((skin) => skin !== 'tamagui').map(async (skin) => {
    const { stdout } = await collect(process.execPath, ['--disable-warning=MODULE_TYPELESS_PACKAGE_JSON', 'tooling/build-engine/flow-catalog.ts'], {
      cwd: workspaceRoot, timeout: 60_000,
      env: { ...process.env, NODE_ENV: 'test', TEST: 'true', VITEST: 'true', FLOW_SKIN: skin, WF_FLOW_TEST_PATHS: '' },
    });
    const files = JSON.parse(stdout) as string[];
    if (files.length !== new Set(files).size) throw new Error(`${skin}: Vitest selected the same app flow file more than once`);
    return [skin, new Set(files.map((file) => join(app, file)))] as const;
  }));
  return new Map(catalogs);
}

export const createNodes: CreateNodes = [
  '**/{project.json,package.json,package-types.json,vitest.flow.config.ts,*.flow.test.ts,*.flow.test.tsx}',
  async (files, _options, { workspaceRoot }) => {
    const features = `${app}/features`;
    const featureFiles = files.filter((file) => file.startsWith(`${features}/`));
    const tests = featureFiles.filter((file) => /\.flow\.test\.tsx?$/.test(file)).sort();
    const appTests = files.filter((file) => file.startsWith(`${app}/`) && !file.startsWith(`${features}/`) && /\.flow\.test\.tsx?$/.test(file)).sort();
    const misplaced = appTests.find((file) => !file.startsWith(`${appSuites}/`));
    if (misplaced) throw new Error(`${misplaced}: app flow tests belong under ${appSuites}/`);
    if (!tests.length && !appTests.length) return [];
    const { types } = JSON.parse(readFileSync(join(workspaceRoot, schema), 'utf8')) as {
      types: Record<string, Architecture>;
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
    const appFile = `${app}/package.json`;
    const appManifest = appTests.length ? manifestAt(workspaceRoot, appFile) : null;
    const appSkins = appManifest ? skinPackages(workspaceRoot, appManifest.dependencies ?? {}) : [];
    const catalogs = appManifest ? await appCatalogs(workspaceRoot, appSkins) : new Map<string, Set<string>>();
    const appFiles = new Set(appTests);
    const result: Awaited<ReturnType<CreateNodes[1]>> = [...manifests].flatMap(([dir, file]) => {
      const ownedTests = tests.filter((test) => test.startsWith(`${dir}/`));
      if (!ownedTests.length) return [];
      const feature = manifestAt(workspaceRoot, file);
      const projectFile = join(dir, 'project.json');
      if (projectFile !== file && existsSync(join(workspaceRoot, projectFile))) manifestAt(workspaceRoot, projectFile);
      if (feature.arch?.type !== 'ts-feature') throw new Error(`${file}: in-app flow tests require the ts-feature architecture`);
      const { ringRoots, ringTrigger } = types[feature.arch.type];
      const ringRoot = ringRoots.find((candidate) => existsSync(join(workspaceRoot, dir, candidate)));
      if (!ringRoot) throw new Error(`${file}: missing the architecture layer root`);
      const owned = modules(dir, ringRoot, ringRoot, feature, ownedTests, ringTrigger.flow);
      const runtime = flowRuntime(workspaceRoot, dir, file, feature, catalogs);
      if (runtime.sharedApp) for (const test of ownedTests) appFiles.add(test);
      const targets = targetsFor(feature, owned, runtime, catalogs);
      return [[file, { projects: { [dir]: { targets } } }]];
    });
    if (appManifest) {
      if (appManifest.arch?.type !== 'ts-app') throw new Error(`${appFile}: root flows require the ts-app architecture`);
      if (!appSkins.includes('tamagui')) throw new Error(`${appFile}: app flow tests require the Tamagui skin package`);
      for (const [skin, catalog] of catalogs) {
        const unowned = [...catalog].find((test) => !appFiles.has(test));
        if (unowned) throw new Error(`${unowned}: ${skin} selected an app flow without a module owner`);
      }
      const owned = modules(app, relative(app, appSuites), '.', appManifest, appTests, types['ts-app'].ringTrigger.flow);
      const targets = targetsFor(appManifest, owned, { root: app, skins: appSkins, shared: 'sharedGlobals' }, catalogs);
      result.push([appFile, { projects: { [app]: { targets } } }]);
    }
    return result;
  },
];
