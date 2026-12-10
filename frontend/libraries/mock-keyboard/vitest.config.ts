import { defineConfig } from 'vitest/config';

export default defineConfig({ test: { testTimeout: 0, hookTimeout: 0, include: ['src/**/*.test.{ts,tsx}'], environment: 'node' } });
