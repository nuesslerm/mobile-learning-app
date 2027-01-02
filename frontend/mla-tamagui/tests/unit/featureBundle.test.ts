import { expect, it } from 'vitest';

import { assertFeatureBundle } from '../../featureBundle';

const bundleOf = (feature: string) => [
  `${feature}-app/_layout.tsx`,
  `features/${feature}/routes/index.tsx`,
  'features/shell/src/ui/skin/SkinRoot.tsx',
  '../libraries/skin/src/index.ts',
];

it.each(['reader', 'dashboards'])('Given only %s and its providers, When Metro serializes, Then it can ship', (feature) => {
  expect(() => assertFeatureBundle(bundleOf(feature), feature)).not.toThrow();
});

it.each([
  'app?ctx=123',
  'dashboards-app?ctx=123',
  'dashboards-app/_layout.tsx',
  'app/leetcode/[id].tsx',
  'features/leetcode/ui/Editor.tsx',
  'features/coding-agent/src/ui/AgentDock.tsx',
  'features/shell/src/ui/AppDrawerContent.tsx',
  'features/dashboards/routes/index.tsx',
  'features/tamil-writing/routes/index.tsx',
])('Given an accidental dependency on %s, When serializing the reader, Then identify the offending module', (file) => {
  expect(() => assertFeatureBundle([...bundleOf('reader'), file], 'reader')).toThrow(file);
});
