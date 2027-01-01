const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const { withTamagui } = require('@tamagui/metro-plugin');
const { getDefaultConfig } = require('expo/metro-config');

type BaseContext = import('metro-resolver').ResolutionContext;
type ResolutionContext = BaseContext & {
  resolveRequest: (context: BaseContext, moduleName: string, platform: string | null) => unknown;
};

const config = getDefaultConfig(__dirname, { isCSSEnabled: true });
config.transformer.assetPlugins = [
  require.resolve('./buoyIconAsset.ts'),
  ...(config.transformer.assetPlugins ?? []),
];

// The transform cache does not key on inlined EXPO_PUBLIC_* values: an export reused modules folded with the
// last build's values (the lab flag, the backend token). Hashed, as some values are credentials.
const onlyFeature = process.env.MLA_ONLY_FEATURE;
const publicEnv = Object.keys(process.env)
  .filter((key) => key.startsWith('EXPO_PUBLIC_'))
  .sort()
  .map((key) => `${key}=${process.env[key]}`)
  .join('\n');
config.cacheVersion = `${config.cacheVersion ?? ''}|only:${onlyFeature ?? ''}|public-env:${crypto.createHash('sha256').update(publicEnv).digest('hex')}|tamagui-compiler:${process.env.TAMAGUI_COMPILER ?? 'on'}`;

// Metro's default store is os.tmpdir(), which is gone on a container recreate; under node_modules a kept checkout
// starts warm.
const { FileStore } = require('@expo/metro-config/build/binary-file-store');
config.cacheStores = [new FileStore({ root: path.join(__dirname, 'node_modules', '.cache', 'app-build', onlyFeature ? `metro-${onlyFeature}` : 'metro') })];

// pnpm links workspace packages as symlinks; Metro must follow them.
config.resolver.unstable_enableSymlinks = true;
config.resolver.unstable_enablePackageExports = true;

// Pyodide ships as assets: the interpreter and its library archive, and two text files renamed .bin so they are not bundled as source.
config.resolver.assetExts = [...config.resolver.assetExts, 'wasm', 'bin'];

// Shrinks Metro's crawl/watch surface for this monorepo -- see
// mobile-learning-app/metro.config.ts's matching block for the full
// rationale (why `dist/**` and nested node_modules are deliberately left
// unblocked) and the `fs.inotify` pressure this addresses.
// Anchored deliberately. An unanchored /\/ios\/.*/ matches any path with an
// `ios` segment, and react-native-screens 4.26 (Expo SDK 57's pin) keeps real
// sources in `src/components/gamma/stack/header/ios/`, so the broad form
// blocked a library's own files and the iOS/Android bundle failed outright
// with "Unable to resolve module ./ios/StackHeaderItemSpacer.ios". Web never
// noticed, which is exactly the browser-passes/Expo-Go-fails shape. The block
// still has to cover a package's TOP-LEVEL ios/ and android/ trees, though --
// @shopify/react-native-skia's android/ alone is enough fs.inotify pressure to
// make `expo start` die on startup -- so match those by position instead.
const escapeForRegExp = (value: string) => value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
const sep = escapeForRegExp(path.sep);
const ownDir = escapeForRegExp(__dirname + path.sep);
config.resolver.blockList = [
  new RegExp(`^${ownDir}ios${sep}.*`),
  new RegExp(`^${ownDir}android${sep}.*`),
  new RegExp(`${sep}node_modules${sep}(@[^${sep}]+${sep})?[^${sep}]+${sep}(ios|android)${sep}.*`),
  /\/\.git\/.*/,
];
// Expo watches the whole monorepo root by default; the app resolves workspace packages only from these roots (the pnpm
// store lives in the root node_modules), so cargo output, agent scratch and docs never enter Metro's file map.
const repoRoot = path.resolve(__dirname, '..', '..');
config.watchFolders = ['frontend', 'libraries', 'dbs/ci-store/ts', 'dbs/perf-store/ts', 'node_modules'].map((dir) =>
  path.join(repoRoot, dir)
);
config.maxWorkers = process.env.METRO_MAX_WORKERS
  ? Number(process.env.METRO_MAX_WORKERS)
  : Math.min(4, os.cpus().length);

/**
 * Workspace ESM packages import source TypeScript with `.js` extensions
 * (e.g. `./logger/Logger.js` from `libraries/logging/ts/src/index.ts`). Metro
 * does not map `.js` to `.ts` on its own, so try the TypeScript extensions
 * when the import comes from a workspace source file.
 *
 * Ported from mobile-learning-app's metro.config.ts. Omitting it is not a
 * subtle degradation: any import of @lib/logging fails to bundle outright.
 */
function resolveJsToTs(context: ResolutionContext, moduleName: string) {
  if (
    !moduleName.endsWith('.js') ||
    !context.originModulePath ||
    context.originModulePath.includes('node_modules')
  ) {
    return undefined;
  }
  const candidatePath = path.resolve(path.dirname(context.originModulePath), moduleName);
  for (const ext of ['.ts', '.tsx', '.web.ts', '.web.tsx']) {
    const withExt = candidatePath.replace(/\.js$/, ext);
    if (fs.existsSync(withExt)) return { type: 'sourceFile', filePath: withExt };
  }
  return undefined;
}

/**
 * Metro's condition resolution picks Tamagui's `.mjs` build over its
 * `.native.js` one on native, which surfaces as a runtime failure a web
 * bundle can never show -- i.e. exactly the difference between "works in the
 * browser" and "works in Expo Go". Web keeps the default conditions.
 */
/**
 * Packages that hold process-wide singletons must resolve to ONE copy. pnpm
 * gives the feature packages in features/ an expo-router whose peer hash
 * differs from the app's, so Metro bundled two copies and a feature's
 * `router.push` hit a store whose navigationRef was never attached
 * ("Cannot read properties of undefined (reading 'isReady')").
 */
const SINGLETON_MODULES = ['expo-router'];
function isSingleton(moduleName: string) {
  return SINGLETON_MODULES.some((name) => moduleName === name || moduleName.startsWith(name + '/'));
}

// @quidone/react-native-wheel-picker's index also exports a DatePicker, and its date-fns barrel is 304 modules (7% of
// the graph, on every platform). The app only uses WheelPicker, so the picker's own date-fns import resolves to nothing.
const WHEEL_PICKER_DIR = `${path.sep}@quidone${path.sep}react-native-wheel-picker${path.sep}`;

type ModuleRequest = { context: ResolutionContext; moduleName: string; platform: string | null };
const sourceFile = (filePath: string) => ({ type: 'sourceFile' as const, filePath });
/** Resolves `target` as if the app itself had imported it. */
const fromApp = ({ context, platform }: ModuleRequest, target: string) =>
  context.resolveRequest({ ...context, originModulePath: path.join(__dirname, 'package.json') }, target, platform);

/** Whether the bundle carries every skin, for the skin picker, or only the one EXPO_PUBLIC_SKIN names. */
function carriesEverySkin(platform: string | null): boolean {
  const { NODE_ENV, EXPO_PUBLIC_APP_ENV, EXPO_PUBLIC_DEVICE_LAB, EXPO_PUBLIC_SINGLE_SKIN } = process.env;
  const deviceLab = EXPO_PUBLIC_DEVICE_LAB === '1';
  // Production releases keep the single EXPO_PUBLIC_SKIN statically resolved for the Tamagui compiler.
  // Native staging previews carry every skin so the Buoy picker can switch between them.
  const stagingPreview = (platform === 'ios' || platform === 'android') && EXPO_PUBLIC_APP_ENV === 'staging';
  // EXPO_PUBLIC_SINGLE_SKIN=1 keeps a dev build on its one EXPO_PUBLIC_SKIN, so the compiler sees the screens (no skin picker).
  const singleSkinDev = EXPO_PUBLIC_SINGLE_SKIN === '1' && !deviceLab;
  return !onlyFeature && !singleSkinDev && (NODE_ENV !== 'production' || deviceLab || stagingPreview);
}

function buoyRouterStore({ context, moduleName, platform }: ModuleRequest) {
  const asked = platform !== 'web' && moduleName === 'expo-router/build/global-state/router-store';
  if (!asked || !context.originModulePath.includes(`${path.sep}@buoy-gg${path.sep}route-events${path.sep}`)) return undefined;
  return sourceFile(require.resolve('@lib/app-platform/buoyRouterStore'));
}

const SKIN_DIR = path.join(__dirname, 'features/shell/src/ui/skin');

function labSkins({ context, moduleName, platform }: ModuleRequest) {
  const asked =
    moduleName === '@feature/shell/labSkins' ||
    (moduleName.startsWith('.') &&
      path.resolve(path.dirname(context.originModulePath), `${moduleName.replace(/\.tsx?$/, '')}.ts`) === path.join(SKIN_DIR, 'labSkins.ts'));
  return asked && !carriesEverySkin(platform) ? sourceFile(path.join(SKIN_DIR, 'labSkins.empty.ts')) : undefined;
}

function skinModule(request: ModuleRequest) {
  const { moduleName, platform } = request;
  const ui = moduleName === '@lib/skin/ui';
  if (!ui && moduleName !== '@lib/skin/layout') return undefined;
  if (carriesEverySkin(platform)) return fromApp(request, `@feature/shell/${ui ? 'multiUi' : 'multiLayout'}`);
  const buildSkin = ['orca', 'rn', 'shadcn'].find((skin) => skin === process.env.EXPO_PUBLIC_SKIN) ?? 'tamagui';
  // The full shell wraps headers with drawer destinations. A build of one feature has no drawer.
  if (ui && !onlyFeature) return fromApp(request, `@feature/shell/single${buildSkin[0]!.toUpperCase()}${buildSkin.slice(1)}Ui`);
  return fromApp(request, moduleName.replace('@lib/skin', `@lib/${buildSkin}-skin`));
}

function wheelPickerDates({ context, moduleName }: ModuleRequest) {
  return moduleName === 'date-fns' && context.originModulePath.includes(WHEEL_PICKER_DIR) ? { type: 'empty' as const } : undefined;
}

function singleton(request: ModuleRequest) {
  const outside = !request.context.originModulePath.startsWith(__dirname + path.sep);
  return isSingleton(request.moduleName) && outside ? fromApp(request, request.moduleName) : undefined;
}

// Native react-native-webview renders a red unsupported-platform placeholder
// on web, so the CodeMirror editor would be an empty box there. Route web to
// an iframe shim and leave iOS/Android on the native package.
function webWebView({ moduleName, platform }: ModuleRequest) {
  return platform === 'web' && moduleName === 'react-native-webview'
    ? sourceFile(path.join(__dirname, 'lib/webview/ReactNativeWebView.web.tsx'))
    : undefined;
}

const REPLACEMENTS = [buoyRouterStore, labSkins, skinModule, wheelPickerDates, singleton, webWebView];

config.resolver.resolveRequest = (context: ResolutionContext, moduleName: string, platform: string | null) => {
  for (const replace of REPLACEMENTS) {
    const replaced = replace({ context, moduleName, platform });
    if (replaced) return replaced;
  }

  try {
    if (platform !== 'web') {
      return context.resolveRequest(
        { ...context, unstable_conditionNames: ['react-native', 'require', 'default'] },
        moduleName,
        platform
      );
    }
    // the static render resolves the app's transpiled imports as requires: Tamagui loaded as CJS and ESM, two contexts,
    // and a screen built from a package's ESM half found no TamaguiProvider, so the server left it to the client
    const tamagui = moduleName === 'tamagui' || moduleName.startsWith('@tamagui/');
    return context.resolveRequest(tamagui ? { ...context, isESMImport: true } : context, moduleName, platform);
  } catch (error) {
    const tsResolution = resolveJsToTs(context, moduleName);
    if (tsResolution) return tsResolution;
    throw error;
  }
};

// Expo's default evaluates every module in the bundle at start-up (`inlineRequires: false`). With it on, a module
// runs on first use, so the shell no longer builds reanimated, skia, charts and markdown before they are needed.
config.transformer.getTransformOptions = async () => ({
  transform: { experimentalImportSupport: true, inlineRequires: true },
});

// Tamagui's compiler runs for iOS and Android only. On the web the Metro plugin of 3.3.3 flattens an element to class
// names and drops the CSS for them (it ignores `disableExtraction`), so a web bundle keeps the plain transformer.
const plain = { transformer: config.transformer.babelTransformerPath, options: config.transformer.getTransformOptions };
// The plugin keeps its lowering plans by file content, so a changed list, theme, layout or skin would keep the old plans: the cache lives under a key of what the plans depend on.
const COMPONENTS = ['tamagui', '@tamagui/stacks', '@lib/tamagui-design-system/primitives'];
const themeDir = path.dirname(require.resolve('@lib/tamagui-design-system/theme/tamagui.config'));
const PLAN_SOURCES = [
  ...fs.readdirSync(themeDir).sort().filter((name: string) => name.endsWith('.ts')).map((name: string) => path.join(themeDir, name)),
  ...['tamagui', 'orca', 'rn', 'shadcn'].map((skin) => require.resolve(`@lib/${skin}-skin/layout`)),
  path.join(__dirname, 'metro.config.ts'),
];
const compilerCacheKey = crypto.createHash('sha256')
  .update(JSON.stringify(COMPONENTS))
  .update(carriesEverySkin('ios') ? 'every skin' : `${process.env.EXPO_PUBLIC_SKIN}`)
  .update(PLAN_SOURCES.map((file) => fs.readFileSync(file, 'utf8')).join('\n'))
  .digest('hex')
  .slice(0, 12);
/** Metro and its compiler load a transformer by path, so one made here travels as a generated module. */
function generatedModule(name: string, source: string): string {
  const file = path.join(__dirname, 'node_modules', '.cache', 'app-build', `${name}.cjs`);
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, source);
  return file;
}
// The compiler also keeps what each file's imports resolved to, in a second cache keyed by this path: without it a build took the last one's skin.
config.transformer.babelTransformerPath = generatedModule(`transformer-${compilerCacheKey}`, `module.exports = require(${JSON.stringify(plain.transformer)});\n`);
// Tamagui scans every project source before Metro resolves routes. Keep the restricted build on plain Expo.
const compiled = onlyFeature ? config : withTamagui(config, {
  compilerCacheRoot: path.join(__dirname, 'node_modules', '.cache', 'tamagui', compilerCacheKey),
  // The compiler flattens an element only when it knows where its component comes from. The design system takes its stacks from
  // `@tamagui/stacks` through its own `primitives` entry, so both are named: without them 146 stacks stayed on the runtime
  // path, with them 100 (214 hoisted styles instead of 168). Naming the whole design-system barrel breaks the compile (native modules).
  components: COMPONENTS,
  config: './tamagui.config.ts',
  outputCSS: './tamagui-web.css',
  // TAMAGUI_COMPILER=off bundles without the compiler, to measure what it buys.
  disable: process.env.TAMAGUI_COMPILER === 'off',
});
const compiledOptions = compiled.transformer.getTransformOptions;
compiled.transformer.getTransformOptions = (entries: unknown, options: { platform?: string }, getDependencies: unknown) =>
  (options.platform === 'web' ? plain.options : compiledOptions)(entries, options, getDependencies);

const platforms = JSON.stringify({ web: plain.transformer, native: compiled.transformer.babelTransformerPath });
const bridge = `module.exports = require(${JSON.stringify(require.resolve('./tamaguiPlatformTransformer.ts'))})(${platforms});\n`;
const bridgeHash = crypto.createHash('sha256').update(bridge).digest('hex').slice(0, 16);
compiled.transformer.babelTransformerPath = generatedModule(`tamagui-platform-${bridgeHash}`, bridge);

// Inspect the whole graph, including dependencies restored from the transform cache.
const graphFile = process.env.MLA_METRO_GRAPH;
if (onlyFeature || graphFile) {
  const prior = compiled.serializer.experimentalSerializerHook;
  compiled.serializer.experimentalSerializerHook = (graph: { dependencies: Map<string, unknown> }, delta: unknown) => {
    prior?.(graph, delta);
    const files = Array.from(graph.dependencies.keys(), (file) => path.relative(__dirname, file)).sort();
    if (graphFile) fs.appendFileSync(graphFile, JSON.stringify(files) + '\n');
    if (onlyFeature) require('./featureBundle.ts').assertFeatureBundle(files, onlyFeature);
  };
}

module.exports = compiled;
