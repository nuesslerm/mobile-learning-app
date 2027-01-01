import { featureScenarios } from '@lib/app-di';

import { createCourseProgress } from '../data/progress/courseProgress';
import { createFlashCardProgress } from '../data/progress/flashCards';
import { createSnapshotStorage } from '../data/progress/snapshotStorage';
import { TAMIL_WRITING_OVERRIDES } from '../di/TamilWritingContainer';
import type { TamilWritingPorts } from '../domain/ports';
import { createMemoryTamilStorage } from './memoryStorage';

/** A learner who starts today, in a silent room. */
function ready(): Partial<TamilWritingPorts> {
  const storage = createSnapshotStorage(createMemoryTamilStorage());
  return {
    flashCards: createFlashCardProgress(storage),
    courseProgress: createCourseProgress(storage),
    audio: { play: async (_exercise, _slow, onStarted) => onStarted?.(), stop: () => undefined },
  };
}

export const tamilWritingScenarios = featureScenarios(TAMIL_WRITING_OVERRIDES, {
  ready: {
    ports: ready,
    states: {
      '/tamil/lessons/[groupId] · base': { at: '/tamil/lessons/colors' },
      '/tamil/lessons/[groupId]/[taskId] · base': { at: '/tamil/lessons/colors/colors-8abf3c75826d019e1c99' },
      '/tamil/write/[subjectId] · base': { at: '/tamil/write/uyir-a' },
    },
  },
  noSound: {
    ports: () => ({ ...ready(), audio: { play: () => Promise.reject(new Error('No recording')), stop: () => undefined } }),
    states: {
      '/tamil/lessons/[groupId]/[taskId] · error · TaskPractice': { at: '/tamil/lessons/colors/colors-8abf3c75826d019e1c99', tap: [{ text: 'Play Tamil' }] },
      '/tamil/lessons/[groupId]/[taskId] · error · Prompt': { at: '/tamil/lessons/greetings/greetings-bf7a7abc4ce88462a93d', tap: ['TamilStartPractice', 'TamilPlayAudio'] },
    },
  },
});
