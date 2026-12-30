import { describe, expect, inject, it } from 'vitest';

import { packageReaders } from '../../core/graph.ts';
import { readersInRepository } from '../../testing/repository.ts';

const graph = inject('repository');

const BROWSER = ['app-routes', 'editor-typing', 'tamil-writing', 'voice-edit'];
const ANDROID = ['tamil-native'];
const NONE = { browser: [], android: [] };
const EVERY = { browser: BROWSER, android: ANDROID };

/** The watched runbooks among these targets. A runbook dealt in parts (`e2e-editor-typing--part-1`) counts once. */
function runbooks(ids: string[]) {
  const on = (platform: string, watched: string[]) =>
    watched.filter((name) => ids.some((id) => id === `e2e-${name}:e2e-${platform}` || (id.startsWith(`e2e-${name}--`) && id.endsWith(`:e2e-${platform}`))));
  return { browser: on('browser', BROWSER), android: on('android', ANDROID) };
}

describe('which runbooks read a file', () => {
  it.each<[string, string, { browser: string[]; android: string[] }]>([
    ['the app shell', 'frontend/mla-tamagui/app/_layout.tsx', EVERY],
    ['a library every feature imports', 'frontend/libraries/tamagui-design-system/src/organisms/collapsing-header.tsx', EVERY],
    ['a library the app tooling imports outside the features', 'libraries/browser-client/src/index.mjs', { browser: ['app-routes'], android: [] }],
    ['the backend a runbook calls', 'backend/remote-chat-agent/service/src/api/app.rs', NONE],
    ['a crate that backend builds', 'libraries/rca-core/src/domain/run_log.rs', NONE],
    ['a service no runbook calls', 'backend/leetcode-backend/service/src/main.rs', NONE],
    ["the browser's page finder", 'clis/harness-browser/src/infrastructure/browser_find.js', { browser: BROWSER, android: [] }],
    ['the server of the web export', 'clis/pipeline/src/infrastructure/export_site.rs', { browser: BROWSER, android: [] }],
    ['the HTTP listener that server answers through', 'clis/harness-core/src/infrastructure/staticd.rs', { browser: BROWSER, android: [] }],
    ['the browser protocol crate', 'clis/cdp/src/infrastructure/attached.rs', { browser: BROWSER, android: [] }],
    ['the browser driver', 'clis/harness-browser/src/infrastructure/browser_launch.rs', { browser: BROWSER, android: [] }],
    ['the Figma half of the browser crate', 'clis/harness-browser/src/infrastructure/figma.rs', NONE],
    ['the record of what Figma last showed', 'frontend/libraries/skin/figma/fingerprints.json', NONE],
    ['the workflow that runs them', '.github/workflows/e2e-tests.yml', NONE],
    ['the Android driver', 'clis/harness-android/src/infrastructure/driver.rs', { browser: [], android: ANDROID }],
    ['the Lua API both drivers serve', 'clis/harness-core/src/infrastructure/device/lua.rs', EVERY],
    ['the command dispatcher both drivers serve', 'clis/harness-core/src/infrastructure/device/commands.rs', EVERY],
    ['the rest of wf', 'clis/wf/src/main.rs', NONE],
    ['the runner that picks each target', 'clis/pipeline/src/infrastructure/e2e_run.rs', { browser: [], android: ANDROID }],
    ['the resolver of the update an Android test loads', 'clis/pipeline/src/infrastructure/device_run.rs', { browser: [], android: ANDROID }],
    ["a CLI's own tests", 'clis/pipeline/tests/flow.rs', NONE],
    ['the package lockfile, no package changed', 'pnpm-lock.yaml', NONE],
    ['a patch file alone', 'patches/sonner-native@0.26.4.patch', NONE],
    ["a feature's unit test", 'frontend/mla-tamagui/features/leetcode/data/__tests__/webBridgeClient.test.ts', NONE],
    ['a doc', 'docs/plans/nx-cache/plan.md', NONE],
    ["a feature's outer ring", 'frontend/mla-tamagui/features/tamil-writing/ui/TamilCourseScreen.tsx', { browser: ['app-routes', 'tamil-writing'], android: ANDROID }],
    ["a feature's inner ring, which unit tests cover", 'frontend/mla-tamagui/features/tamil-writing/data/lessons/curriculum.ts', NONE],
    ["the leetcode feature's code", 'frontend/mla-tamagui/features/leetcode/ui/LoginScreen.tsx', { browser: ['app-routes', 'editor-typing', 'voice-edit'], android: [] }],
    ["a feature package's code", 'frontend/mla-tamagui/features/coding-agent/src/ui/DispatchRunScreen.tsx', { browser: ['app-routes', 'voice-edit'], android: [] }],
    ['a feature package no runbook names', 'frontend/mla-tamagui/features/shell/src/index.ts', { browser: ['app-routes'], android: [] }],
    ["one runbook's script", 'e2e/editor-typing.lua', { browser: ['editor-typing'], android: [] }],
    ['the warm-up every Android runbook starts with', 'e2e/warm-app.lua', { browser: [], android: ANDROID }],
    ['a browser golden', 'docs/runbooks/goldens/browser/web-home.json', { browser: BROWSER, android: [] }],
  ])('Given %s, When %s changes, Then exactly the runbooks that load it run again', (_what, file, expected) => {
    expect(runbooks(readersInRepository(file))).toEqual(expected);
  });

  it('Given a package only the leetcode feature imports, When it changes or is patched, Then the runbooks that open leetcode run again', () => {
    const [sonner] = graph.packages.filter((name) => name.startsWith('npm:sonner-native')).map((name) => name.slice('npm:'.length));

    expect(runbooks(packageReaders(graph, sonner))).toEqual({ browser: ['app-routes', 'editor-typing', 'voice-edit'], android: [] });
  });

  it('Given a built export and screenshots a flow run left, When targets are asked what they read, Then neither is an input', () => {
    const products = graph.files.filter((file) => file.startsWith('frontend/mla-tamagui/dist/') || file.includes('/.flow-goldens'));

    expect(products).toEqual([]);
  });

  it('Given browser runbooks, When the pinned Chromium changes, Then they run again and Android ones do not', () => {
    const ids = graph.targets.filter((target) => target.runtime.some((command) => command.includes('chromium-build.ts'))).map((target) => target.id);

    expect(runbooks(ids)).toEqual({ browser: BROWSER, android: [] });
  });
});
