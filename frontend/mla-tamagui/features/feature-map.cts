// The features the app lints: in-app features are cruised in place, feature packages lint themselves and the app's oxlint skips them.
// The region below is generated from each feature's `arch` key by `wf check --layout --write`; a new feature directory needs no script edit.
// BEGIN generated:feature-map
const FEATURES = {
  about: { type: 'ts-feature' },
  appearance: { type: 'ts-feature' },
  dashboards: { type: 'ts-feature' },
  leetcode: { type: 'ts-feature', subFeatures: ['plan'] },
  notifications: { type: 'ts-feature' },
  'perf-recorder': { type: 'ts-feature' },
  profile: { type: 'ts-feature' },
  reader: { type: 'ts-feature' },
  storage: { type: 'ts-feature' },
  'tamil-writing': { type: 'ts-feature' },
};
const PACKAGES = ['coding-agent', 'shell'];
// END generated:feature-map

const cruisePaths = Object.keys(FEATURES).map((name) => `features/${name}`);
const oxlintIgnore = (names: string[]) => names.map((name) => `--ignore-pattern=features/${name}/**`);
const oxlintIgnores = oxlintIgnore(PACKAGES);

module.exports = { FEATURES, PACKAGES, cruisePaths, oxlintIgnores };

if (require.main === module) {
  const { existsSync } = require('node:fs');
  const { join } = require('node:path');
  const scoped = Object.keys(FEATURES).filter((name) => {
    const manifest = join(__dirname, name, 'project.json');
    return existsSync(manifest) && require(manifest).metadata?.layerChecks;
  });
  const lists: Record<string, string[]> = { cruise: cruisePaths, 'oxlint-ignore': oxlintIgnores, 'oxlint-ignore-scoped': oxlintIgnore([...PACKAGES, ...scoped]) };
  process.stdout.write(`${(lists[process.argv[2]] ?? []).join(' ')}\n`);
}
