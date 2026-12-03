import { Logger } from '@lib/logging';
import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';

import { openUpdate, type CourseUpdate, type Task } from '../../domain/lessons/course';
import { useTamilWritingPorts } from '../ports';

import { courseQuery } from './courseQueries';

export function useCourse() {
  const { curriculum, courseProgress } = useTamilWritingPorts();
  const client = useQueryClient();
  const options = courseQuery(curriculum, courseProgress);
  const { data: course, isError: error, refetch: reload } = useQuery(options);
  const { mutateAsync: save } = useMutation({
    mutationFn: (update: CourseUpdate) => courseProgress.update(update),
    onSuccess: (progress) => {
      client.setQueryData(options.queryKey, (current) => current && { ...current, progress });
    },
  });

  // resolves once the task is recorded as the topic's active one; the task screen then reads it on mount
  async function open(topicId: string, task: Task) {
    if (!course) return;
    try {
      await courseProgress.update(openUpdate(topicId, task, course.progress));
    } catch (cause) {
      Logger.withError(cause).error('tamil.task.open_failed');
    }
  }

  return { course, error, reload, save, open };
}
