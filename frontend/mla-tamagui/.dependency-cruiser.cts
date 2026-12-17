// The shell and the in-app features, cruised in place by `pnpm run lint`. Presets: frontend/feature-kit/depcruise.presets.cts.
const { tsFeature, appShell } = require('../feature-kit/depcruise.presets.cts');
const { FEATURES }: { FEATURES: Record<string, { type: 'ts-feature'; widgets?: string[]; subFeatures?: string[] }> } = require('./features/feature-map.cts');

const PRESETS = { 'ts-feature': tsFeature };

const shell = appShell();

/** @type {import('dependency-cruiser').IConfiguration} */
module.exports = {
  forbidden: [
    ...Object.entries(FEATURES).flatMap(([name, { type, ...extra }]) =>
      PRESETS[type]({ root: `features/${name}`, ...extra }).forbidden.filter((rule: { name?: string }) => rule.name !== 'no-circular'),
    ),
    ...shell.forbidden,
  ],
  options: shell.options,
};
