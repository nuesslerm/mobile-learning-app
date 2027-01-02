import type { Handler, Message } from '@lib/use-case';

import { openUpdate, type Answer, type CourseProgress, type CourseUpdate, type Section, type Task, type Verdict } from '../../domain/lessons/course';
import type { CourseProgressPort, CurriculumPort } from '../../domain/lessons/ports';

/** The sections and how far the learner is in them. */
export type LoadCourse = Message<'LoadCourse', Promise<{ sections: readonly Section[]; progress: CourseProgress }>>;
export const loadCourseHandler: Handler<LoadCourse, { curriculum: CurriculumPort; courseProgress: CourseProgressPort }> = async (_, { curriculum, courseProgress }) => {
  const [sections, progress] = await Promise.all([curriculum.listSections(), courseProgress.read()]);
  return { sections, progress };
};

/** Makes a task its topic's active one; one whose every exercise is answered becomes complete. */
export type OpenTask = Message<'OpenTask', Promise<CourseProgress>> & { topicId: string; task: Task; progress: CourseProgress };
export const openTaskHandler: Handler<OpenTask, { courseProgress: CourseProgressPort }> = ({ topicId, task, progress }, { courseProgress }) => courseProgress.update(openUpdate(topicId, task, progress));

export type SaveCourseProgress = Message<'SaveCourseProgress', Promise<CourseProgress>> & { update: CourseUpdate };
export const saveCourseProgressHandler: Handler<SaveCourseProgress, { courseProgress: CourseProgressPort }> = ({ update }, { courseProgress }) => courseProgress.update(update);

export type CheckAnswer = Message<'CheckAnswer', Promise<Verdict>> & { taskId: string; exerciseId: string; answer: Answer };
export const checkAnswerHandler: Handler<CheckAnswer, { curriculum: CurriculumPort }> = ({ taskId, exerciseId, answer }, { curriculum }) => curriculum.check(taskId, exerciseId, answer);
