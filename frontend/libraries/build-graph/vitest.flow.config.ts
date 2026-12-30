import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: { testTimeout: 0, hookTimeout: 0, include: ['src/adapters/**/*.test.ts'], environment: 'node', globalSetup: './src/testing/setup.ts' },
});
