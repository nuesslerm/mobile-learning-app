// Screen-level flow tests (`src/**/*.flow.test.tsx`): whole screens rendered
// through react-native-web in jsdom by @lib/flow-test-harness and run by the node-flow lane.
import { fileURLToPath } from 'node:url';
import path from 'node:path';

import { flowTestConfig } from '@lib/flow-test-harness/vitest';

export default flowTestConfig({
  packageDir: path.dirname(fileURLToPath(import.meta.url)),
});
