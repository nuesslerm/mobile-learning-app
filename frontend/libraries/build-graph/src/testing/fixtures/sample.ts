import { execFile } from 'node:child_process';
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';

export const REPO = resolve(import.meta.dirname, '../../../../../..');

/** This process's environment without what an Nx run around the test set: it names the real workspace, and the sample would run that. */
const outsideNx = () => Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('NX_')));

const json = (value: unknown) => JSON.stringify(value, null, 2);
const crate = (name: string, dependencies = '', metadata = '') =>
  `[package]\nname = "${name}"\nversion = "0.1.0"\nedition = "2021"\n\n[dependencies]\n${dependencies}${metadata}`;
const workspace = (...members: string[]) => `[workspace]\nmembers = ${JSON.stringify(members)}\nresolver = "2"\n`;
const TEST = '#[test]\nfn runs() {}\n';
const UNIT_TESTED = 'pub fn one() -> u8 {\n    1\n}\n\n#[cfg(test)]\nmod tests {}\n';

type Locked = { name: string; checksum?: string; needs?: string[] };
function lockfile(...entries: Locked[]): string {
  const blocks = entries.map(({ name, checksum, needs = [] }) => [
    '[[package]]',
    `name = "${name}"`,
    `version = "${checksum ? '1.0.0' : '0.1.0'}"`,
    ...(checksum ? ['source = "registry+https://github.com/rust-lang/crates.io-index"', `checksum = "${checksum}"`] : []),
    ...(needs.length ? [`dependencies = ${JSON.stringify(needs)}`] : []),
  ].join('\n'));
  return `version = 4\n\n${blocks.join('\n\n')}\n`;
}

/** Only comments and strings of this crate name a CPU, and its code names only the OS. */
const QUOTED_CPU = `// #[cfg(target_arch = "x86_64")]
/* cfg!(target_endian = "little") /* nested */ */
pub const A: &str = "cfg!(target_arch = \\"arm\\")";
pub const B: &str = r#"#[cfg(target_pointer_width = "32")]"#;
pub const C: &str = "#![cfg(unix)]";
#[cfg(unix)]
pub fn os() {}
#[cfg(target_os = "linux")]
pub fn linux() {}
`;

const logged = (name: string, original: string) => `echo '@fx/svc ${name}' >> "$RAN_LOG" # ${original}`;
const RECORDS = '.agents/tmp/test-output/svc/test-integration';

/** `clis`: kit; tool, whose flow tests own three modules and run helper; assets-gen and tool-alpha, nested in what tool reads; chain, whose
 *  integration tests run svc and helper. `libraries`: helper, with helper-plugin nested in it. `backend/svc`: a package that runs its own
 *  crates. `tiers`: crates that differ only in how they depend on the CPU. */
const FILES: Record<string, string> = {
  'package.json': json({ name: 'fx-root', private: true }),
  'pnpm-workspace.yaml': 'packages:\n  - backend/*\n',
  'pnpm-lock.yaml': "lockfileVersion: '9.0'\n\nsettings:\n  autoInstallPeers: true\n  excludeLinksFromLockfile: false\n\nimporters:\n\n  .: {}\n\n  backend/svc: {}\n\npackages: {}\n\nsnapshots: {}\n",

  'clis/Cargo.toml': workspace('kit', 'assets/gen', 'tool', 'tool/alpha', 'chain'),
  'clis/Cargo.lock': lockfile(
    { name: 'assets-gen' }, { name: 'chain' }, { name: 'kit', needs: ['lite-serde'] }, { name: 'lite-rand', checksum: 'aaa' },
    { name: 'lite-serde', checksum: 'bbb' }, { name: 'tool', needs: ['kit', 'tool-alpha'] }, { name: 'tool-alpha', needs: ['lite-rand'] },
  ),
  'clis/kit/Cargo.toml': crate('kit', 'lite-serde = "1"\n'),
  'clis/kit/src/lib.rs': UNIT_TESTED,
  'clis/kit/tests/flow.rs': TEST,
  'clis/assets/logo.txt': 'logo\n',
  'clis/assets/gen/Cargo.toml': crate('assets-gen'),
  'clis/assets/gen/src/lib.rs': 'pub fn gen() {}\n',
  'clis/tool/Cargo.toml': crate(
    'tool', 'kit = { path = "../kit" }\ntool-alpha = { path = "alpha" }\n',
    '\n[package.metadata.arch]\ntype = "rust-cli"\n[package.metadata.flow]\ninputs = ["../assets/**"]\nuses = ["helper"]\n',
  ),
  'clis/tool/src/main.rs': 'fn main() {}\n',
  'clis/tool/tests/flow.rs': `#[path = "flow/support/mod.rs"]\nmod support;\n${['alpha', 'beta', 'misc'].map((name) => `#[path = "flow_units/testing/${name}.rs"]\nmod ${name};\n`).join('')}`,
  'clis/tool/tests/flow_units/testing/alpha.rs': TEST,
  'clis/tool/tests/flow_units/testing/beta.rs': TEST,
  'clis/tool/tests/flow_units/testing/misc.rs': TEST,
  'clis/tool/tests/flow/support/mod.rs': 'pub fn tool() {}\n',
  'clis/tool/alpha/Cargo.toml': crate('tool-alpha', 'lite-rand = "1"\n'),
  'clis/tool/alpha/src/lib.rs': 'pub fn alpha() {}\n',
  'clis/chain/Cargo.toml': crate('chain', '', `
[package.metadata.integration]
inputs = ["../rows/**"]
uses = ["svc", "helper"]

[package.metadata.integration.groups]
north = { filter = "sets::north::", files = ["tests/sets/north/**"] }
south = { filter = "sets::south::", files = ["tests/sets/south/**"] }
`),
  'clis/chain/src/main.rs': 'fn main() {}\n',
  'clis/chain/tests/flow.rs': TEST,
  'clis/chain/tests/integration.rs': TEST,
  'clis/chain/tests/sets/north/case.json': '{}\n',
  'clis/chain/tests/sets/south/case.json': '{}\n',
  'clis/rows/table.json': '{}\n',

  'libraries/Cargo.toml': workspace('helper', 'helper/plugin'),
  'libraries/.cargo/config.toml': '[build]\ntarget-dir = "../target"\n',
  'libraries/Cargo.lock': lockfile(
    { name: 'helper', needs: ['lite-clock'] }, { name: 'helper-plugin', needs: ['lite-json'] },
    { name: 'lite-clock', checksum: 'ccc' }, { name: 'lite-json', checksum: 'ddd' },
  ),
  'libraries/helper/Cargo.toml': crate('helper', 'lite-clock = "1"\n'),
  'libraries/helper/src/main.rs': 'fn main() {}\n',
  'libraries/helper/tests/flow.rs': TEST,
  'libraries/helper/plugin/Cargo.toml': crate('helper-plugin', 'lite-json = "1"\n'),
  'libraries/helper/plugin/src/lib.rs': 'pub fn plug() {}\n',

  'backend/svc/package.json': json({
    name: '@fx/svc',
    private: true,
    scripts: {
      'test:flow': logged('test:flow', 'cargo test --locked -p svc --test flow --manifest-path Cargo.toml'),
      'test:integration': `D="$PWD/../../${RECORDS}" && rm -rf "$D" && mkdir -p "$D" && echo '{}' > "$D/trace.json" && ${logged('test:integration', 'cargo test --locked -p svc --test integration --manifest-path Cargo.toml')}`,
    },
    nx: {
      cargoCrates: true,
      targets: {
        'test:flow': { inputs: ['cargoFlow', '^rustProduction', { externalDependencies: [] }] },
        'test:integration': { inputs: ['cargoIntegration', '^rustProduction', { externalDependencies: [] }], outputs: [`{workspaceRoot}/${RECORDS}`] },
      },
    },
  }),
  'backend/svc/Cargo.toml': workspace('core', 'rs'),
  'backend/svc/.cargo/config.toml': '[build]\ntarget-dir = "../target"\n',
  'backend/svc/Cargo.lock': lockfile({ name: 'lite-time', checksum: 'eee' }, { name: 'svc', needs: ['svc-core'] }, { name: 'svc-core', needs: ['lite-time'] }),
  'backend/svc/core/Cargo.toml': crate('svc-core', 'lite-time = "1"\n'),
  'backend/svc/core/src/lib.rs': UNIT_TESTED,
  'backend/svc/rs/Cargo.toml': crate('svc', 'svc-core = { path = "../core" }\n', '\n[package.metadata.flow]\ninputs = ["../tests/fixtures/**"]\nuses = ["helper"]\n'),
  'backend/svc/rs/src/main.rs': 'fn main() {}\n',
  'backend/svc/rs/tests/flow.rs': TEST,
  'backend/svc/rs/tests/integration.rs': TEST,
  'backend/svc/tests/fixtures/session.json': '{}\n',
  'backend/svc/tests/e2e/app.test.ts': 'export {};\n',
  'backend/svc/Dockerfile': 'FROM scratch\n',

  'tiers/Cargo.toml': workspace('plain', 'flagged', 'detected', 'quoted', 'waived', 'leaning'),
  'tiers/Cargo.lock': lockfile({ name: 'detected' }, { name: 'flagged' }, { name: 'leaning', needs: ['flagged'] }, { name: 'plain' }, { name: 'quoted' }, { name: 'waived' }),
};

const TIERS: Record<string, { source: string; dependencies?: string; metadata?: string }> = {
  plain: { source: UNIT_TESTED },
  flagged: { source: 'pub fn id() {}\n', metadata: '\n[package.metadata.flow]\nplatform = true\n' },
  detected: { source: 'pub fn wide() -> bool {\n    cfg!(target_pointer_width = "64")\n}\n' },
  quoted: { source: QUOTED_CPU },
  waived: { source: '#[cfg(target_arch = "wasm32")]\npub fn id() {}\n', metadata: '\n[package.metadata.flow]\nplatform = false\n' },
  leaning: { source: 'pub fn id() {}\n', dependencies: 'flagged = { path = "../flagged" }\n' },
};
for (const [name, { source, dependencies, metadata }] of Object.entries(TIERS)) {
  FILES[`tiers/${name}/Cargo.toml`] = crate(name, dependencies, metadata);
  FILES[`tiers/${name}/src/lib.rs`] = source;
  FILES[`tiers/${name}/tests/flow.rs`] = TEST;
}

/** Logs `<subcommand> <crate> <test binary or unit> <filters>`, fails when `$FAIL` names it, leaves a trace where an integration task asks for
 *  one, and refuses `metadata`: the graph is built where there is no Rust toolchain. */
const CARGO = `#!/bin/sh
[ "$1" = metadata ] && { echo 'the graph must not need cargo' >&2; exit 1; }
sub="$1"; shift; crate=""; kind=""; rest=""; own=""
while [ $# -gt 0 ]; do case "$1" in -p) crate="$2"; shift;; --test) kind=" $2"; shift;; --lib|--bins) kind=" unit";; --manifest-path) shift;; --) own=1;; --skip) rest="$rest !$2"; shift;; -*) ;; *) rest="$rest $1";; esac; shift; done
[ "$sub" = test ] || rest=""
line="$sub $crate$kind$rest"
echo "$line" >> "$RAN_LOG"
[ -n "$WF_TEST_OUTPUT_DIR" ] && mkdir -p "$WF_TEST_OUTPUT_DIR/suite/set" && echo "$line" > "$WF_TEST_OUTPUT_DIR/suite/set/trace.json"
[ "$line" != "$FAIL" ]
`;

export type Sample = {
  root: string;
  /** Puts `file` in the state `edit` returns while `check` runs. */
  edited<T>(file: string, edit: (text: string) => string, check: () => Promise<T>): Promise<T>;
  /** Runs targets through the build engine and says which really ran, whether all passed, and what was printed. */
  run(targets: string[], env?: NodeJS.ProcessEnv): Promise<{ ran: string[]; passed: boolean; said: string }>;
  remove(): void;
};

/** A workspace of a few files that uses the repository's own target definitions and build engine, with a cargo that only logs. */
export function createSample(): Sample {
  const home = mkdtempSync(join(tmpdir(), 'build-graph-'));
  const [root, bin, log] = [join(home, 'workspace'), join(home, 'bin'), join(home, 'ran.log')];
  const put = (file: string, text: string) => {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), text);
  };
  for (const [file, text] of Object.entries(FILES)) put(file, text);
  const definitions = ['nx.json', 'clis/arch-rules/nx-contract-module-owns-only-its-tests.yml', 'clis/pipeline/data/package-types.json', ...readdirSync(join(REPO, 'tooling/nx')).map((file) => `tooling/nx/${file}`)];
  for (const file of definitions) {
    mkdirSync(dirname(join(root, file)), { recursive: true });
    copyFileSync(join(REPO, file), join(root, file));
  }
  symlinkSync(join(REPO, 'node_modules'), join(root, 'node_modules'));
  mkdirSync(bin);
  writeFileSync(join(bin, 'cargo'), CARGO);
  chmodSync(join(bin, 'cargo'), 0o755);

  return {
    root,
    async edited(file, edit, check) {
      const before = readFileSync(join(root, file), 'utf8');
      const after = edit(before);
      if (after === before) throw new Error(`${file}: the edit changes nothing`);
      writeFileSync(join(root, file), after);
      try {
        return await check();
      } finally {
        writeFileSync(join(root, file), before);
      }
    },
    run(targets, env = {}) {
      rmSync(log, { force: true });
      const args = ['run-many', '-t', targets.join(','), '--parallel=4', '--outputStyle=stream'];
      const options = { cwd: root, env: { ...outsideNx(), PATH: `${bin}:${process.env.PATH}`, HOME: home, RAN_LOG: log, NX_DAEMON: 'false', NX_ISOLATE_PLUGINS: 'false', NX_NO_CLOUD: 'true', pnpm_config_verify_deps_before_run: 'false', ...env } };
      return new Promise((done) => {
        execFile(join(root, 'node_modules/.bin/nx'), args, options, (error, stdout, stderr) =>
          done({ ran: existsSync(log) ? readFileSync(log, 'utf8').trim().split('\n').sort() : [], passed: !error, said: `${stdout}\n${stderr}` }));
      });
    },
    remove: () => rmSync(home, { recursive: true, force: true }),
  };
}
