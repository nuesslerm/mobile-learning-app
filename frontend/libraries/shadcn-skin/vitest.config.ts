import path from 'node:path';
import { fileURLToPath } from 'node:url';

import { defineConfig } from 'vitest/config';

const kit = path.join(path.dirname(fileURLToPath(import.meta.url)), '../../feature-kit');
const alias = [{ find: /^react-native$/, replacement: path.join(kit, 'vitest.react-native.stub.cjs') }, { find: /^react-native-svg$/, replacement: path.join(kit, 'vitest.svg.stub.cjs') }, { find: /^expo-router$/, replacement: path.join(kit, 'vitest.expo-router.stub.cjs') }, { find: /^react-native-safe-area-context$/, replacement: path.join(kit, 'vitest.safe-area.stub.cjs') }, { find: /^lucide-react-native$/, replacement: path.join(kit, 'vitest.lucide.stub.cjs') }];

export default defineConfig({
  resolve: { alias },
  test: {
    testTimeout: 0, hookTimeout: 0,
    alias,
    environment: 'node',
  },
});
