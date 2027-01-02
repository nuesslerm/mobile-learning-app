import { act, renderHook, waitFor } from '@lib/flow-test-harness';
import { expect, it, vi } from 'vitest';

import { createCourseProgress, createFlashCardProgress, createMemoryTamilStorage, tamilTestCurriculum, tamilWritingWrapper } from '../../../../testing';
import { useCourse } from '../../../../state/lessons/useCourse';
import { useTaskPractice } from '../../../../state/lessons/useTaskPractice';

async function setup() {
  const storage = createMemoryTamilStorage();
  const courseProgress = createCourseProgress(storage);
  const stop = vi.fn();
  const ports = {
    flashCards: createFlashCardProgress(storage), curriculum: tamilTestCurriculum, courseProgress,
    audio: { play: async () => {}, stop },
  };
  const [section] = await tamilTestCurriculum.listSections();
  const topic = section.topics[0];
  return { ports, courseProgress, stop, topic, task: topic.tasks[0] };
}

it('Given saved progress that cannot be read, when the learner retries, then the course loads', async () => {
  const { ports, courseProgress } = await setup();
  const read = vi.fn(courseProgress.read).mockRejectedValueOnce(new Error('Disk unavailable'));
  const { result } = renderHook(() => useCourse(), { wrapper: tamilWritingWrapper({ ...ports, courseProgress: { ...courseProgress, read } }) });
  await waitFor(() => expect(result.current.error).toBe(true));
  expect(result.current.course).toBeUndefined();

  void result.current.reload();
  await waitFor(() => expect(result.current.course?.sections.length).toBeGreaterThan(0));
  expect(result.current.error).toBe(false);
});

it('Given a loaded course, when an answer is saved, then every reader of the course sees the new progress', async () => {
  const { ports, topic, task } = await setup();
  const wrapper = tamilWritingWrapper(ports);
  const writer = renderHook(() => useCourse(), { wrapper });
  const reader = renderHook(() => useCourse(), { wrapper });
  await waitFor(() => expect(reader.result.current.course).toBeDefined());

  await act(async () => {
    await writer.result.current.save({ kind: 'answer', topicId: topic.id, taskId: task.id, exerciseId: task.exercises[0].id, outcome: 'correct' });
  });
  await waitFor(() => expect(reader.result.current.course?.progress.tasks[task.id]?.answers).toEqual({ [task.exercises[0].id]: 'correct' }));
});

it('Given a task in the list, when it is opened, then it is the topic’s active task before the screen changes', async () => {
  const { ports, courseProgress, topic, task } = await setup();
  const { result } = renderHook(() => useCourse(), { wrapper: tamilWritingWrapper(ports) });
  await waitFor(() => expect(result.current.course).toBeDefined());

  await act(async () => { await result.current.open(topic.id, task); });
  expect((await courseProgress.read()).active).toEqual({ [topic.id]: task.id });
});

it('Given a task every exercise of which was answered, when it is opened, then it is recorded as complete', async () => {
  const { ports, courseProgress, topic, task } = await setup();
  for (const exercise of task.exercises) {
    await courseProgress.update({ kind: 'answer', topicId: topic.id, taskId: task.id, exerciseId: exercise.id, outcome: 'correct' });
  }
  const { result } = renderHook(() => useCourse(), { wrapper: tamilWritingWrapper(ports) });
  await waitFor(() => expect(result.current.course).toBeDefined());

  await act(async () => { await result.current.open(topic.id, task); });
  expect((await courseProgress.read()).tasks[task.id]?.completed).toBe(true);
});

it('Given a prompt with a recording, when the learner skips to the next prompt, then the recording stops', async () => {
  const { ports, courseProgress, stop, topic, task } = await setup();
  const saved = await courseProgress.read();
  const { result } = renderHook(() => useTaskPractice(topic.id, task, saved, courseProgress.update), { wrapper: tamilWritingWrapper(ports) });
  act(() => result.current.begin());
  await waitFor(async () => expect((await courseProgress.read()).active).toEqual({ [topic.id]: task.id }));
  stop.mockClear();

  await act(async () => { await result.current.skip(); });
  expect(stop).toHaveBeenCalledTimes(1);
  expect(result.current.exercise?.id).toBe(task.exercises[1].id);
});
