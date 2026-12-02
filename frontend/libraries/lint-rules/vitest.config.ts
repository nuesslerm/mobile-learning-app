import path from 'path';
import { defineConfig } from 'vitest/config';

export default defineConfig({
  resolve: { alias: { '@': path.resolve(__dirname, './src') } },
  test: { globals: true, environment: 'node', include: ['src/**/__tests__/**/*.test.ts'], testTimeout: 30_000 },
});
