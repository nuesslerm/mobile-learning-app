import type { IConfiguration, IRegularForbiddenRuleType } from 'dependency-cruiser' with { 'resolution-mode': 'import' };

type RingExtras = { widgets?: string[]; subFeatures?: string[] };
type Preset = { forbidden: IRegularForbiddenRuleType[]; options: IConfiguration['options'] };

// The dependency-cruiser presets per package type: docs/solutions/architecture/hexagonal-architecture-by-package-type.md.
// Each returns an IConfiguration whose rules are all `error`, `no-circular` included. A package cruises its own `src`
// (`root: 'src'`); the app cruises an in-app feature in place (`root: 'features/<name>'`).
const { version: typescriptVersion }: { version: string } = require('typescript');
if (Number(typescriptVersion.split('.')[0]) >= 7) throw new Error(`dependency-cruiser needs the typescript API below 7, got ${typescriptVersion}`);

const TESTS = ['(/__tests__/|\\.test\\.tsx?$)'];
const NODE_BUILTINS: IRegularForbiddenRuleType['to'] = { dependencyTypes: ['core'] };
const APP_DI = '(^|/)(frontend/libraries/)?app-di/';
const NON_SOURCE_NPM: NonNullable<IRegularForbiddenRuleType['to']['dependencyTypes']> = ['npm', 'npm-dev', 'npm-peer', 'npm-optional', 'npm-bundled'];
const EXTERNAL: NonNullable<IRegularForbiddenRuleType['to']['dependencyTypes']> = [...NON_SOURCE_NPM, 'npm-no-pkg', 'npm-unknown', 'unknown'];

// The ring names and edges of each feature type; generated from clis/pipeline/data/package-types.json by `wf check --layout --write`.
// BEGIN generated:rings
const RINGS = {
  'ts-feature': { domain: [], data: ['domain'], state: ['domain'], ui: ['domain', 'state'], di: ['domain', 'data', 'state'], routes: ['di', 'ui'] },
  'ts-lib': { ports: [], core: ['ports'], adapters: ['core', 'ports'], ui: ['core', 'ports'] },
  'ts-design-system': { ports: [], core: ['ports'], adapters: ['core', 'ports'], atoms: ['core', 'ports'], molecules: ['atoms', 'core', 'ports'], organisms: ['molecules', 'atoms', 'core', 'ports'] },
  'db-ts': { schema: [] },
  'ts-tool': { core: [], adapters: ['core'] },
  'ts-app': { app: ['lib'], lib: [] },
  'config': {  },
};
// END generated:rings

// What each feature type allows inside its rings (`ringContent`): the rings that may hold `.tsx` files and those that may import an I/O library.
// BEGIN generated:ring-content
const RING_CONTENT = {
  'ts-feature': { tsx: ['data', 'state', 'ui', 'di', 'routes', 'testing'], io: ['data', 'state'], ioLibraries: ['expo-file-system', 'react-native-fs', 'expo-secure-store', '@react-native-async-storage/async-storage', 'axios', 'ky'] },
  'db-ts': { tsx: [], io: [], ioLibraries: [] },
};
// END generated:ring-content

// Two files read a file from the device where they run: the recorder's upload in the terminal composer and the shell's boot skin choice. A data/ ring does not fit either yet.
const IO_IN_PLACE = ['/ui/workspaceTabs/TerminalMedia\\.tsx$', '/ui/skin/bootSkin\\.native\\.ts$'];

const options = (): IConfiguration['options'] => ({
  doNotFollow: { path: 'node_modules' },
  tsPreCompilationDeps: true,
  tsConfig: { fileName: 'tsconfig.json' },
  enhancedResolveOptions: { extensions: ['.ts', '.tsx', '.js', '.json'] },
});

// A resolved package path ends in `node_modules/<pkg>/…`; one the cruise could not resolve is the bare specifier.
const pkgPath = (alternatives: string) => `(^|/)node_modules/(${alternatives})(/|$)|^(${alternatives})(/|$)`;
/** `src` is a directory under the cruise cwd, or '.' when the package keeps its rings at its root. */
const pfx = (src: string) => (src === '.' ? '' : `${src}/`);
const rule = (name: string, comment: string, from: IRegularForbiddenRuleType['from'], to: IRegularForbiddenRuleType['to']): IRegularForbiddenRuleType => ({ name, comment, severity: 'error', from, to });
const noCircular = () => rule('no-circular', 'a cycle is an error', {}, { circular: true });
const dirs = (names: string[]) => `(${names.join('|')})`;

/** The directories that count as `ring`: the ring itself, a widget for `ui`, and `<sub-feature>/<ring>` for every sub-feature. */
const ringDirs = (ring: string, { widgets = [], subFeatures = [] }: RingExtras = {}) => [
  ring,
  ...(ring === 'ui' ? widgets : []),
  ...subFeatures.map((sub) => `${sub}/${ring}`),
];

/** One rule per ring: `ring` may import only the rings in `may` (and itself). */
function ringRules(root: string, rings: Record<string, string[]>, extra: RingExtras = {}, testsFree = true) {
  const names = Object.keys(rings);
  return names.map((ring) => {
    const may = rings[ring];
    const banned = names.filter((other) => other !== ring && !may.includes(other)).flatMap((other) => ringDirs(other, extra));
    return rule(
      `${ring}-imports-${may.length ? may.join('-') : 'nothing'}`,
      `${ring} may import ${may.length ? may.join(', ') : 'no other ring'}`,
      { path: `^${root}/${dirs(ringDirs(ring, extra))}/`, ...(testsFree ? { pathNot: TESTS } : {}) },
      { path: banned.length ? `^${root}/${dirs(banned)}/` : '^$' },
    );
  });
}

/** @param {{ root: string, appPrefix?: string, widgets?: string[], subFeatures?: string[] }} o root: 'src' or 'features/<name>'; appPrefix: where `app/` and `lib/` sit relative to the cruise cwd; widgets: self-contained directories that count as ui; subFeatures: directories that repeat the ring names inside themselves */
function tsFeature({ root = 'src', appPrefix = '', widgets = [], subFeatures = [] }: RingExtras & { root?: string; appPrefix?: string } = {}): Preset {
  const extra = { widgets, subFeatures };
  const inApp = root.startsWith('features/');
  const own = inApp ? root.split('/')[1] : '';
  const rings = RINGS['ts-feature'];
  const production = { pathNot: TESTS };
  const notTesting = Object.keys(rings);
  const content = RING_CONTENT['ts-feature'];
  const withRing = (names: string[]) => names.flatMap((ring) => ringDirs(ring, extra));
  const nonIo = notTesting.filter((ring) => !content.io.includes(ring));
  return {
    forbidden: [
      rule(
        'module-in-a-ring',
        'every module sits in domain, data, state, ui, di, routes or testing, or is the barrel',
        {
          path: `^${root}/`,
          pathNot: [
            `^${root}/${dirs([...notTesting, ...widgets, 'testing'])}/`,
            ...subFeatures.map((sub) => `^${root}/${sub}/((domain|data|state|ui)/|index\\.tsx?$)`),
            `^${root}/index\\.tsx?$`,
            '\\.(json|md)$',
            ...TESTS,
          ],
        },
        {},
      ),
      rule(
        'tsx-only-in-ui-routes-di-testing',
        `a .tsx file sits in ${content.tsx.join(', ')}, a test, or is the barrel`,
        { path: `^${root}/.*\\.tsx$`, pathNot: [`^${root}/${dirs([...withRing(content.tsx), ...widgets])}/`, `^${root}/index\\.tsx$`, ...TESTS] },
        {},
      ),
      rule(
        'io-library-only-in-data',
        `${content.ioLibraries.join(', ')} are imported from ${content.io.join(', ')} only`,
        { path: `^${root}/${dirs([...withRing(nonIo), ...widgets])}/`, pathNot: [...TESTS, ...IO_IN_PLACE] },
        { path: pkgPath(content.ioLibraries.map((lib) => lib.replace(/[/@]/g, '\\$&')).join('|')) },
      ),
      ...ringRules(root, rings, extra),
      rule('production-does-not-import-testing', 'no production ring imports testing/', { path: `^${root}/${dirs([...notTesting, ...widgets])}/`, ...production }, { path: `^${root}/testing/` }),
      rule('only-di-reads-app-di', 'di/ is the only reader of @lib/app-di', { path: `^${root}/${dirs(['domain', 'data', 'state', 'ui', 'routes', ...widgets])}/`, ...production }, { path: APP_DI }),
      rule(
        'domain-pulls-no-framework',
        'domain/ imports no React, React Native, Expo or tamagui',
        { path: `^${root}/domain/`, ...production },
        { path: pkgPath('react|react-native|react-dom|expo[^/]*|@expo|@react-native|tamagui|@tamagui') },
      ),
      rule('domain-pulls-no-node', 'domain/ imports no node built-in', { path: `^${root}/domain/`, ...production }, NODE_BUILTINS),
      rule(
        'query-library-only-in-state-and-di',
        'TanStack Query is named in state/ (query hooks) and di/ (the client) only',
        { path: `^${root}/${dirs(['domain', 'data', 'ui', 'routes', ...widgets])}/`, ...production },
        { path: pkgPath('@tanstack/[^/]+') },
      ),
      rule(
        'feature-is-a-leaf',
        'a feature imports no other feature',
        { path: `^${root}/` },
        inApp ? { path: `^features/(?!${own}/)[^/]+/` } : { path: '^\\.\\./[^/]+/src/' },
      ),
      rule(
        'feature-does-not-import-the-shell',
        'nothing under a feature imports app/ or lib/ of the shell',
        { path: `^${root}/` },
        { path: `^${appPrefix.replace(/\./g, '\\.')}(app|lib)/` },
      ),
      noCircular(),
    ],
    options: options(),
  };
}

/** A flat `src/` of schemas: zod is the only dependency. */
function contractsPackage({ root = 'src' }: { root?: string } = {}): Preset {
  return {
    forbidden: [
      rule('contracts-import-only-zod', 'zod is the only dependency', { path: `^${root}/`, pathNot: TESTS }, { dependencyTypes: EXTERNAL, pathNot: pkgPath('zod') }),
      rule('contracts-no-node', 'no node built-ins', { path: `^${root}/`, pathNot: TESTS }, NODE_BUILTINS),
      noCircular(),
    ],
    options: options(),
  };
}

/** The shell: `app/` and `lib/` reach features only through a barrel, `routes/*` or `testing`. */
function appShell({ shell = ['app'], lib = 'lib' }: { shell?: string[]; lib?: string } = {}): Preset {
  const shellDirs = dirs(shell);
  return {
    forbidden: [
      rule('shell-uses-feature-barrels-only', 'a feature is reached through its barrel, routes/* or testing', { path: `^${dirs([...shell, lib])}/` }, { path: '^features/[^/]+/(domain|data|state|ui|di)/' }),
      rule('features-do-not-import-the-shell', 'nothing under features/ imports the shell', { path: '^features/' }, { path: `^${dirs([...shell, lib])}/` }),
      rule('lib-only-for-the-shell', 'lib/ is imported only by app/', { path: `^(?!${shellDirs}/|${lib}/)`, pathNot: ['^node_modules/', '^features/', '^tests/', ...TESTS] }, { path: `^${lib}/` }),
      noCircular(),
    ],
    options: options(),
  };
}

/** Flat `src/`: relative modules and an allow-list of pure dependencies only. */
function pure({ allow = ['zod'], src = 'src' }: { allow?: string[]; src?: string } = {}): Preset {
  return {
    forbidden: [
      rule('pure-no-node', 'no node built-ins', { path: `^${pfx(src)}`, pathNot: TESTS }, NODE_BUILTINS),
      rule('pure-npm-allow-list', `only ${allow.join(', ')}`, { path: `^${pfx(src)}`, pathNot: TESTS }, { dependencyTypes: EXTERNAL, pathNot: pkgPath(allow.map((a) => a.replace(/[/@]/g, '\\$&')).join('|')) }),
      rule('pure-no-workspace-package', 'no workspace package', { path: `^${pfx(src)}`, pathNot: TESTS }, { path: '^\\.\\./', pathNot: '(^|/)node_modules/' }),
      noCircular(),
    ],
    options: options(),
  };
}

/** Core, ports, adapters, testing: a library's folder names mapped to roles. */
function hexagonal({ core = ['core'], ports = ['ports'], adapters = ['adapters'], testing = ['testing'], coreNpm = [], libraries = [], src = 'src' }: Partial<Record<'core' | 'ports' | 'adapters' | 'testing' | 'coreNpm' | 'libraries', string[]>> & { src?: string } = {}): Preset {
  const group = (names: string[]) => `^${pfx(src)}${dirs(names)}/`;
  const prod = { pathNot: TESTS };
  const libs = ['logging', ...libraries].join('|');
  const libraryPaths = libraries.length ? `(^|/)frontend/libraries/(${libraries.join('|')})/|^\\.\\./(${libraries.join('|')})/src/` : '^$';
  return {
    forbidden: [
      rule('core-imports-core-and-ports', 'core imports core and ports only', { path: group(core), ...prod }, { path: `${group(adapters)}|${group(testing)}` }),
      rule('ports-import-core', 'ports import core only', { path: group(ports), ...prod }, { path: `${group(adapters)}|${group(testing)}` }),
      rule('adapters-import-core-and-ports', 'adapters import core and ports; never testing', { path: group(adapters), ...prod }, { path: group(testing) }),
      rule('core-no-node', 'core imports no node built-in', { path: group(core), ...prod }, NODE_BUILTINS),
      rule(
        'core-no-device-modules',
        'only adapters import Expo, React Native or AsyncStorage',
        { path: `${group(core)}|${group(ports)}`, ...prod },
        { path: pkgPath('expo[^/]*|@expo|react-native|@react-native|@react-native-async-storage'), pathNot: coreNpm.length ? pkgPath(coreNpm.join('|')) : '^$' },
      ),
      rule('library-does-not-import-the-app', 'no library imports frontend/mla-tamagui', { path: `^${pfx(src)}` }, { path: '(^|/)mla-tamagui/' }),
      rule('library-imports-only-logging', `a hexagonal library may import ${libs.replace(/\|/g, ', ')} only`, { path: `^${pfx(src)}` }, { path: `(^|/)frontend/libraries/(?!(?:${libs})/)|^\\.\\./(?!(?:${libs})/)[^/]+/src/` }),
      ...(libraries.length ? [rule('only-adapters-import-libraries', `only adapters and testing import ${libraries.join(', ')}`, { path: `${group(core)}|${group(ports)}`, ...prod }, { path: libraryPaths })] : []),
      noCircular(),
    ],
    options: options(),
  };
}

/** theme -> primitives, icons -> ui -> composites; lib is a leaf. */
function component({ src = 'src', where = {} }: { src?: string; where?: Record<string, string> } = {}): Preset {
  const rings: Record<string, string[]> = { theme: ['lib'], primitives: ['theme', 'lib'], icons: ['lib'], ui: ['theme', 'primitives', 'icons', 'lib'], composites: ['theme', 'primitives', 'icons', 'ui', 'lib'], lib: [] };
  return {
    forbidden: [
      ...Object.entries(rings).map(([ring, may]) => {
        const banned = Object.keys(rings).filter((o) => o !== ring && !may.includes(o));
        const at = (name: string) => where[name] ?? name;
        return rule(`${ring}-imports-${may.length ? may.join('-') : 'nothing'}`, `${ring} may import ${may.join(', ') || 'no other layer'}`, { path: `^${pfx(src)}${at(ring)}(/|\\.tsx?$)`, pathNot: TESTS }, { path: `^${pfx(src)}${dirs(banned.map(at))}(/|\\.tsx?$)` });
      }),
      rule('library-does-not-import-the-app', 'no library imports frontend/mla-tamagui', { path: `^${pfx(src)}` }, { path: '(^|/)mla-tamagui/' }),
      noCircular(),
    ],
    options: options(),
  };
}

/** A test harness is feature-agnostic: it imports no app or feature code. */
function harness({ src = 'src' }: { src?: string } = {}): Preset {
  return {
    forbidden: [
      rule('harness-imports-no-app-or-feature', 'never imports app or feature code', { path: `^${pfx(src)}` }, { path: '(^|/)mla-tamagui/|(^|/)features/' }),
      noCircular(),
    ],
    options: options(),
  };
}

module.exports = { tsFeature, contractsPackage, appShell, pure, hexagonal, component, harness };
