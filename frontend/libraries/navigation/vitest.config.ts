import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { defineConfig } from 'vitest/config';

const alias = [{ find: /^expo-router$/, replacement: path.join(path.dirname(fileURLToPath(import.meta.url)), 'src/testing/expoRouter.ts') }];

export default defineConfig({
  resolve: { alias },
  test: {
    testTimeout: 0, hookTimeout: 0,
    alias,
    environment: 'node',
  },
});
