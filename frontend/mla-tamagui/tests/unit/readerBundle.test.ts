import { expect, it } from 'vitest';

import { assertReaderBundle } from '../../readerBundle';

const reader = [
  'reader-app/_layout.tsx',
  'reader-app/reader.tsx',
  'features/reader/routes/reader.tsx',
  'features/shell/src/ui/skin/SkinRoot.tsx',
  '../libraries/skin/src/index.ts',
];

it('Given only the reader and its providers, When Metro serializes, Then the reader can ship', () => {
  expect(() => assertReaderBundle(reader)).not.toThrow();
});

it.each([
  'app?ctx=123',
  'app/leetcode/[id].tsx',
  'features/leetcode/ui/Editor.tsx',
  'features/coding-agent/src/ui/AgentDock.tsx',
  'features/shell/src/ui/AppDrawerContent.tsx',
  'features/dashboards/routes/index.tsx',
  'features/tamil-writing/routes/index.tsx',
])('Given an accidental dependency on %s, When serializing the reader, Then identify the offending module', (file) => {
  expect(() => assertReaderBundle([...reader, file])).toThrow(file);
});
