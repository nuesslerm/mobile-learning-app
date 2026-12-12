import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    testTimeout: 0, hookTimeout: 0,
    globals: true,
    environment: 'node',
    include: ['src/**/*.test.ts'],
  },
});
