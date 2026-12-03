import { Logger } from '@lib/logging';
import { queryOptions } from '@tanstack/react-query';

import type { Task } from '../../domain/lessons/course';
import type { FlashCardProgressPort } from '../../domain/lessons/flashCards';
import type { CourseProgressPort, CurriculumPort } from '../../domain/lessons/ports';

export const courseQuery = (curriculum: CurriculumPort, courseProgress: CourseProgressPort) => queryOptions({
  queryKey: ['tamil-writing', 'course'] as const,
  queryFn: async () => {
    try {
      const [sections, progress] = await Promise.all([curriculum.listSections(), courseProgress.read()]);
      return { sections, progress };
    } catch (cause) {
      Logger.withError(cause).error('tamil.course.load_failed');
      throw cause;
    }
  },
});

export const flashSessionQuery = (flashCards: FlashCardProgressPort, task: Task) => queryOptions({
  queryKey: ['tamil-writing', 'flash-session', task.id] as const,
  queryFn: async () => {
    try {
      const direction = await flashCards.readDirection();
      const reviews = await flashCards.read(task.exercises.map((exercise) => exercise.id), direction);
      return { direction, reviews, at: Date.now() };
    } catch (cause) {
      Logger.withError(cause).error('tamil.flash_cards.load_failed');
      throw cause;
    }
  },
});
