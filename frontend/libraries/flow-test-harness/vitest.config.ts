import { fileURLToPath } from 'node:url';
import path from 'node:path';

import { flowTestConfig } from './src/adapters/vitest/flowTestConfig';

export default flowTestConfig({
  packageDir: path.dirname(fileURLToPath(import.meta.url)),
  overrides: { test: { testTimeout: 0, hookTimeout: 0, include: ['src/**/*.test.{ts,tsx}'] } },
});
