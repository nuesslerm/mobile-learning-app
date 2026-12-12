import { defineConfig } from 'vitest/config';

// eslint-disable-next-line import/no-default-export
export default defineConfig({
  test: {
    testTimeout: 0, hookTimeout: 0,
    include: ['src/**/*.test.{ts,tsx}'],
    environment: 'node',
  },
});
