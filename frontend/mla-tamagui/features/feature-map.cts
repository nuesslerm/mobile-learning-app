// The in-app features, whose import rules the app's dependency-cruiser config makes, and the feature packages.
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

module.exports = { FEATURES, PACKAGES };
