import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { defineConfig } from 'vitest/config';

const featuresDir = path.dirname(fileURLToPath(import.meta.url));
const shared = (file: string): string => path.join(featuresDir, file);

const stubAliases = [
  {
    find: /^react-native$/,
    replacement: shared('./vitest.react-native.stub.cjs'),
  },
  {
    find: /^lucide-react-native$/,
    replacement: shared('./vitest.lucide.stub.cjs'),
  },
];

// Unit tests for a `@feature/*` package, run from its directory; flow tests have their own config.
export function createFeatureVitestConfig(): ReturnType<typeof defineConfig> {
  return defineConfig({
    resolve: { alias: stubAliases },
    test: {
      testTimeout: 0,
      hookTimeout: 0,
      include: ['src/**/*.test.{ts,tsx}'],
      exclude: ['**/*.flow.test.*', '**/node_modules/**'],
      environment: 'node',
      setupFiles: [shared('./vitest.setup.ts')],
      alias: stubAliases,
      server: {
        deps: {
          inline: [
            /[\\/]node_modules[\\/](?:\.pnpm[\\/])?(?:@testing-library[+/]react-native|react-native|lucide-react-native)(?:[@\\/]|$)/,
          ],
        },
      },
    },
  });
}
