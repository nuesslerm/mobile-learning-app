import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: { hookTimeout: 0, include: ['src/**/*.test.{ts,mjs}'], testTimeout: 0 },
});