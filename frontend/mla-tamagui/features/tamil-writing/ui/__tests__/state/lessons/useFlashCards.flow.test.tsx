import { act, renderHook, waitFor } from '@lib/flow-test-harness';
import { Rating } from 'ts-fsrs';
import { afterEach, expect, it, vi } from 'vitest';

import { createCourseProgress, createFlashCardProgress, createMemoryTamilStorage, tamilTestCurriculum, tamilWritingWrapper } from '../../../../testing';
import { useFlashCards } from '../../../../state/lessons/useFlashCards';

afterEach(() => vi.useRealTimers());

it('Given a revealed card, when a double tap meets a failed save, then one retry records one review and advances', async () => {
  const now = new Date('2026-01-10T12:00:00Z');
  vi.useFakeTimers({ toFake: ['Date'] });
  vi.setSystemTime(now);
  const [section] = await tamilTestCurriculum.listSections();
  const [task] = section.topics[0].tasks;
  const [first, second] = task.exercises;
  const storage = createMemoryTamilStorage();
  let failWrite: (cause: Error) => void = () => { throw new Error('The write has not started'); };
  const failure = new Promise<void>((_, reject) => { failWrite = reject; });
  const setItem = vi.fn(storage.setItem).mockImplementationOnce(() => failure);
  const flashCards = createFlashCardProgress({ ...storage, setItem });
  const ports = {
    flashCards, curriculum: tamilTestCurriculum, courseProgress: createCourseProgress(storage),
    audio: { play: async () => {}, stop() {} },
  };
  const { result } = renderHook(() => useFlashCards(task), { wrapper: tamilWritingWrapper(ports) });
  await waitFor(() => expect(result.current.current?.id).toBe(first.id));
  act(() => result.current.reveal());
  let rating: Promise<void>;
  act(() => {
    rating = result.current.rate(Rating.Good);
    void result.current.rate(Rating.Good);
  });
  await waitFor(() => expect(setItem).toHaveBeenCalledTimes(1));
  await act(async () => { failWrite(new Error('Disk full')); await rating; });
  expect(result.current.revealed).toBe(true);
  expect(result.current.current?.id).toBe(first.id);
  expect(await flashCards.read([first.id], 'english-first')).toEqual({});

  await act(async () => { await Promise.all([result.current.rate(Rating.Good), result.current.rate(Rating.Good)]); });
  expect(result.current.current?.id).toBe(second.id);
  expect(result.current.revealed).toBe(false);
  const saved = (await flashCards.read([first.id], 'english-first'))[first.id];
  expect(saved.history.map((review) => [review.rating, new Date(review.review).toISOString()])).toEqual([[Rating.Good, now.toISOString()]]);
  expect(await flashCards.read([first.id], 'tamil-first')).toEqual({});
});

it('Given the only card rated and scheduled for later, when its due time passes, then the card is offered again and the recording was stopped on rating', async () => {
  vi.useFakeTimers({ toFake: ['Date', 'setTimeout', 'clearTimeout'], shouldAdvanceTime: true });
  vi.setSystemTime(new Date('2026-01-10T12:00:00Z'));
  const [section] = await tamilTestCurriculum.listSections();
  const [whole] = section.topics[0].tasks;
  const task = { ...whole, exercises: whole.exercises.slice(0, 1) };
  const storage = createMemoryTamilStorage();
  const stop = vi.fn();
  const ports = {
    flashCards: createFlashCardProgress(storage), curriculum: tamilTestCurriculum, courseProgress: createCourseProgress(storage),
    audio: { play: async () => {}, stop },
  };
  const { result } = renderHook(() => useFlashCards(task), { wrapper: tamilWritingWrapper(ports) });
  await waitFor(() => expect(result.current.current?.id).toBe(task.exercises[0].id));
  act(() => result.current.reveal());
  stop.mockClear();
  await act(async () => { await result.current.rate(Rating.Good); });
  expect(stop).toHaveBeenCalledTimes(1);
  await waitFor(() => expect(result.current.current).toBeUndefined());
  const nextDue = result.current.queue?.nextDue;
  expect(nextDue).toBeGreaterThan(Date.now());

  await act(async () => { await vi.advanceTimersByTimeAsync((nextDue ?? 0) - Date.now() + 1); });
  await waitFor(() => expect(result.current.current?.id).toBe(task.exercises[0].id));
});
