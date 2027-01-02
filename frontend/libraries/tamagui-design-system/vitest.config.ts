// Vitest config for the `@lib/tamagui-design-system` workspace package.
//
// Unit gates run from this package dir (e.g. `pnpm exec vitest run
// theme/__tests__/tokens.unit.test.ts`), so the repo root must be the vitest
// root for the repo-root include patterns to resolve.
import { defineConfig } from 'vitest/config';

export default defineConfig({
  root: '../../..',
  // Tamagui renders through react-native-web; the native entry is Flow source that vitest cannot parse.
  resolve: {
    alias: [
      { find: /^react-native$/, replacement: 'react-native-web' },
      { find: /^@react-native\/assets-registry\/registry$/, replacement: 'react-native-web/dist/modules/AssetRegistry/index.js' },
    ],
    // An ES module build keeps its react-native imports on the alias.
    mainFields: ['module', 'main'],
    extensions: ['.web.tsx', '.web.ts', '.web.js', '.tsx', '.ts', '.mjs', '.js', '.json'],
  },
  test: {
    testTimeout: 0, hookTimeout: 0,
    include: ['frontend/libraries/tamagui-design-system/**/*.test.{ts,tsx}'],
    environment: 'node',
    // Loaded by Node as they are, they would import the native entry past the alias above.
    server: { deps: { inline: [/react-native-svg/] } },
  },
});
