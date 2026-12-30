// Every e2e test (`e2e/<name>.lua` with a header) as an Nx project with one cached target per platform, keyed by the test's
// own files and the feature code it drives (owner, 18 Oct): a test runs again only when one of those changed.
import { existsSync, readFileSync } from 'node:fs';
import { basename, join } from 'node:path';
import type { CreateNodesV2, CreateNodesResult } from 'nx/src/project-graph/plugins';

type ProjectConfiguration = NonNullable<CreateNodesResult['projects']>[string];
type TargetConfiguration = NonNullable<ProjectConfiguration['targets']>[string];

const APP = 'frontend/mla-tamagui';

// the device harness that drives a test (A5, 20 Oct): the runner, Lua binder, command table, dispatcher, selectors and golden
// compare both platforms share, and each platform's driver
const HARNESS: Record<string, string[]> = {
  shared: [
    'clis/harness-core/src/infrastructure/run.rs',
    'clis/harness-core/src/infrastructure/platform.rs',
    'clis/harness-core/src/infrastructure/device/mod.rs',
    'clis/harness-core/src/infrastructure/device/lua.rs',
    'clis/device-api/src/domain/device_api.rs',
    'clis/harness-core/src/infrastructure/device/commands.rs',
    'clis/harness-core/src/infrastructure/device/sel.rs',
    'clis/harness-core/src/infrastructure/device/golden.rs',
    'clis/harness-core/src/infrastructure/golden.rs',
    'clis/harness-core/src/domain/pixelmatch.rs',
  ],
  android: ['e2e/support/native-ready.lua', 'clis/wf-harness/ios_simulator.py', 'clis/harness-android/src/**/*.rs', 'clis/harness-android/src/*.json', 'clis/harness-android/assets/**'],
  ios: ['e2e/support/native-ready.lua', 'clis/wf-harness/ios_simulator.py', 'clis/wf-harness/src/infrastructure/ios*', 'clis/wf-harness/src/infrastructure/ios/**'],
  browser: [
    '.github/actions/chromium/install.sh',
    'clis/harness-browser/src/**/*.rs',
    '!clis/harness-browser/src/**/figma*',
    '!clis/harness-browser/src/infrastructure/help_table.rs',
    'clis/harness-browser/src/**/*.js',
    'clis/harness-browser/src/**/*.json',
    'clis/cdp/src/**',
    // serve the export the page loads from: its rewrites decide which html a route gets, the listener each response's headers
    'clis/pipeline/src/infrastructure/export_site.rs',
    'clis/harness-core/src/infrastructure/staticd.rs',
  ],
};

const BROWSER_SHELL = [
  ['@tooling/device-frame-ui', 'clis/harness-browser/plugins/device-frame-ui'],
  ['@tooling/browser-harness', 'tooling/browser-harness'],
  ['@lib/device-frame', 'frontend/libraries/device-frame'],
] as const;

function header(text: string): Record<string, string> | null {
  if (!text.startsWith('--[[---\n')) return null;
  const end = text.indexOf('\n---]]');
  if (end < 0) return null;
  const fields: Record<string, string> = {};
  for (const line of text.slice(8, end).split('\n')) {
    const at = line.indexOf(':');
    if (at > 0) fields[line.slice(0, at).trim()] = line.slice(at + 1).trim();
  }
  return fields;
}

const list = (value: string | undefined) =>
  (value ?? '')
    .split(',')
    .map((s) => s.trim())
    .filter(Boolean);

// `features: leetcode` names a feature under the app: an in-app one (its own project, see its project.json) or a package
function featureProject(root: string, name: string): string {
  const dir = join(root, APP, 'features', name);
  if (existsSync(join(dir, 'package.json')))
    return (JSON.parse(readFileSync(join(dir, 'package.json'), 'utf8')) as { name: string }).name;
  if (existsSync(join(dir, 'project.json'))) return `feature-${name}`;
  throw new Error(
    `e2e feature "${name}" has no project.json or package.json in ${APP}/features/${name}`
  );
}

// `deal: units` makes each `units:` entry a test of its own, named as `unit_test_name` in the catalog names it (`skin-gallery--skin-tamagui`)
function dealtUnits(fields: Record<string, string>): string[][] {
  const units = (fields.units ?? '')
    .split(';')
    .map((entry) => entry.trim().split(/\s+/).filter(Boolean))
    .filter((pairs) => pairs.length > 0);
  return fields.deal === 'units' && units.length > 1 ? units : [];
}

const unitName = (test: string, pairs: string[]) =>
  `${test}--${pairs.map((a) => a.replace(/[=/ ]/g, '-')).join('-')}`;

// What the Android tests run on: part of a target's definition, so of its hash, and another device runs them all again
const ANDROID_DEVICE = 'android-34-default-x86_64-expo58';

// What CI must have built before a test of the platform runs, and the machine it runs on
const PLATFORMS: Record<string, { after?: string; machine?: string }> = { browser: { after: 'web-export' }, android: { after: 'eas-update' }, ios: { machine: 'macos' } };

function project(root: string, file: string, fields: Record<string, string>, name?: string): ProjectConfiguration & { root: string } {
  const test = name ?? basename(file, '.lua');
  // `features: *` is the whole app: the app project, which every feature and library hangs off
  const dependsOn =
    fields.features === '*'
      ? ['mla-tamagui']
      : list(fields.features).map((f) => featureProject(root, f));
  const targets: Record<string, TargetConfiguration> = {};
  for (const platform of list(fields.platform || 'android')) {
    const inputs: NonNullable<TargetConfiguration["inputs"]> = [
      // the test case: its script and the data it reads
      { fileset: `{workspaceRoot}/${file}` },
      { fileset: `{workspaceRoot}/docs/runbooks/goldens/${platform}/**/*` },
      ...(platform === 'android'
        ? [{ fileset: '{workspaceRoot}/e2e/warm-app.lua' }]
        : []),
      ...[...HARNESS.shared, ...(HARNESS[platform] ?? [])].map((glob) => ({ fileset: glob.replace(/^!?/, '$&{workspaceRoot}/') })),
      // the feature code it drives and what that code imports: libraries, and npm packages at their locked (patched) version
      ...(platform === 'ios' || platform === 'android' ? [
        { fileset: '{workspaceRoot}/clis/pipeline/src/infrastructure/e2e_run.rs' },
        { fileset: '{workspaceRoot}/clis/pipeline/src/infrastructure/device_run.rs' },
        { fileset: '{workspaceRoot}/e2e/support/native-learner.lua' },
        ...(test === 'leetcode-native' ? [{ fileset: '{workspaceRoot}/e2e/support/native-editor.lua' }] : []),
      ] : []),
      // an inner-ring change (domain, data, state) never reruns a browser or device test: the unit tests are the net for those rings
      '^outerRings',
      // the app shell every screen runs in: the app's own routes, layouts and components, not the features or libraries
      { input: 'production', projects: ['mla-tamagui'] },
      // only the npm packages the features import (above), not every package of the lockfile
      { externalDependencies: [] },
      // the browser build and platform the page renders on (the device an Android test drives is the VM's alone)
      ...(platform === 'browser' ? ['browser'] : []),
    ];
    const out = `.e2e-results/${platform}/${test}.json`;
    targets[`e2e-${platform}`] = {
      executor: 'nx:run-commands',
      cache: true,
      parallelism: false,
      metadata: {
        ...PLATFORMS[platform],
        tools: [],
        tags: ['language:lua'],
        // focus alone picks what CI runs (owner, 18 Oct)
        ...(fields.focus === 'true' ? { suite: 'e2e' } : { local: 'its header does not set focus' }),
        ...(platform === 'android' ? { device: ANDROID_DEVICE } : {}),
      },
      inputs,
      outputs: [`{workspaceRoot}/${out}`],
      options: {
        cwd: '{workspaceRoot}',
        // `wf ci run` names itself, the commit and the folder its report reads (Nx puts node_modules/.bin, which has another wf, first on PATH)
        command: [
          `out="\${WF_E2E_OUT:-.agents/tmp/device-runs}/${test}"`,
          `"\${WF_E2E_BIN:-wf}" test run ${test} --platform ${platform} \${WF_E2E_SHA:+--sha "$WF_E2E_SHA"} --out "$out"`,
          `mkdir -p .e2e-results/${platform}`,
          `cp "$out/summary.json" ${out}`,
        ].join(' && '),
      },
    };
  }
  return {
    // no files live here: a test's files are named in its inputs, so one test's edit leaves the others cached
    root: `e2e/.nx/${test}`,
    name: `e2e-${test}`,
    tags: ['e2e'],
    // not the services it calls: their own deployment verification tests cover them (owner, 18 Oct)
    // a browser test renders in the shell page (the frame, its keyboard and the harness page), so a change there affects it
    implicitDependencies: list(fields.platform || 'android').includes('browser') ? [...dependsOn, ...BROWSER_SHELL.filter(([, dir]) => existsSync(join(root, dir, 'package.json'))).map(([name]) => name)] : dependsOn,
    targets,
  };
}

// the manifests and feature project files it reads are matched too, so Nx re-runs it when one of them changes
export const createNodesV2: CreateNodesV2 = [
  '{e2e/*.lua,frontend/mla-tamagui/features/*/{project,package}.json}',
  (files, _options, context) =>
    files
      .filter((file) => file.endsWith('.lua'))
      .flatMap((file) => {
        const fields = header(
          readFileSync(join(context.workspaceRoot, file), 'utf8')
        );
        if (!fields || !fields.platform) return [];
        const dealt = dealtUnits(fields);
        const parts = dealt.length
          ? dealt.map((pairs) => project(context.workspaceRoot, file, fields, unitName(basename(file, '.lua'), pairs)))
          : [project(context.workspaceRoot, file, fields)];
        return [[file, { projects: Object.fromEntries(parts.map((p) => [p.root, p])) }]];
      }),
];
