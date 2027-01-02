import { featureScenarios, overrideKey } from '@lib/app-di';

import { createFixturePorts } from '../data/fixturePorts';
import type { LeetCodePorts } from '../domain/ports';

export const leetCodeScenarios = featureScenarios(overrideKey<LeetCodePorts>('leetcode'), {
  ready: {
    ports: createFixturePorts,
    states: {
      '/leetcode/[id] · base': { at: '/leetcode/two-sum' },
      '/leetcode/[id]/description · base': { at: '/leetcode/two-sum/description' },
      '/leetcode/[id]/history · base': { at: '/leetcode/two-sum', tap: ['ProblemEditorMenuButton', 'ProblemEditorMenuHistory'] },
      '/leetcode/[id]/problem · base': { at: '/leetcode/two-sum/problem' },
      '/leetcode/[id]/rename · base': { at: '/leetcode/two-sum/rename' },
      '/leetcode/[id]/reset-code · base': { at: '/leetcode/two-sum/reset-code' },
      '/leetcode/[id]/unsaved · base': { at: '/leetcode/two-sum/unsaved' },
      '/leetcode/[id]/problem · tab = lesson · ProblemDetailScreen': { at: '/leetcode/two-sum/problem', tap: ['ProblemTab-lesson'] },
      '/leetcode/[id]/problem · tab ≠ lesson · ProblemDetailScreen': { at: '/leetcode/two-sum/problem' },
    },
  },
});
