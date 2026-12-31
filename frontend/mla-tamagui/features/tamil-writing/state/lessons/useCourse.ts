import { Logger } from '@lib/logging';
import { queryOptions, useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import type { CourseUpdate, Task } from '../../domain/lessons/course';
import { useTamilWriting, type TamilWritingUseCases } from '../useCases';

const courseQuery = (run: TamilWritingUseCases) => queryOptions({
  queryKey: ['tamil-writing', 'course'] as const,
  queryFn: async () => {
    try {
      return await run({ kind: 'LoadCourse' });
    } catch (cause) {
      Logger.withError(cause).error('tamil.course.load_failed');
      throw cause;
    }
  },
});

export function useCourse() {
  const run = useTamilWriting();
  const client = useQueryClient();
  const options = courseQuery(run);
  const { data: course, isError: error, refetch: reload } = useQuery(options);
  const { mutateAsync: save } = useMutation({
    mutationFn: (update: CourseUpdate) => run({ kind: 'SaveCourseProgress', update }),
    onSuccess: (progress) => {
      client.setQueryData(options.queryKey, (current) => current && { ...current, progress });
    },
  });

  // resolves once the task is recorded as the topic's active one; the task screen then reads it on mount
  async function open(topicId: string, task: Task) {
    if (!course) return;
    try {
      await run({ kind: 'OpenTask', topicId, task, progress: course.progress });
    } catch (cause) {
      Logger.withError(cause).error('tamil.task.open_failed');
    }
  }

  return { course, error, reload, save, open };
}
