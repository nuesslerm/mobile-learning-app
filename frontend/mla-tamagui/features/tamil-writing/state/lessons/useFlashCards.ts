import { Logger } from '@lib/logging';
import { queryOptions, useQuery, useQueryClient } from '@tanstack/react-query';
import { useRef, useState } from 'react';

import type { Task } from '../../domain/lessons/course';
import { preview, selectCards, type Direction, type ratings } from '../../domain/lessons/flashCards';
import { useTamilWriting, type TamilWritingUseCases } from '../useCases';

import { useDueClock } from './dueClock';

const cardIds = (task: Task) => task.exercises.map((exercise) => exercise.id);

const flashSessionQuery = (run: TamilWritingUseCases, task: Task) => queryOptions({
  queryKey: ['tamil-writing', 'flash-session', task.id] as const,
  queryFn: async () => {
    try {
      return await run({ kind: 'LoadFlashCards', cardIds: cardIds(task) });
    } catch (cause) {
      Logger.withError(cause).error('tamil.flash_cards.load_failed');
      throw cause;
    }
  },
});

export function useFlashCards(task: Task) {
  const run = useTamilWriting();
  const client = useQueryClient();
  const options = flashSessionQuery(run, task);
  const { data, isError, isPending: loading, refetch } = useQuery(options);
  const [playedId, setPlayedId] = useState<string>();
  const [revealed, setRevealed] = useState(false);
  const [pending, setPending] = useState(false);
  const [error, setError] = useState<string>();
  const busy = useRef(false);

  const loaded = data && selectCards(task.exercises, data.reviews, data.at);
  const tick = useDueClock(loaded && !loaded.current ? loaded.nextDue : undefined);
  const session = data && { direction: data.direction, reviews: data.reviews, now: Math.max(data.at, tick) };
  const queue = session && selectCards(task.exercises, session.reviews, session.now);
  const current = queue?.current;
  const review = current && session?.reviews[current.id];

  async function protect(action: () => Promise<void>) {
    if (busy.current) return;
    busy.current = true;
    setPending(true);
    setError(undefined);
    try {
      await action();
    } catch (cause) {
      Logger.withError(cause).error('tamil.flash_cards.action_failed');
      setError('Couldn’t finish that action. Try again.');
    } finally {
      busy.current = false;
      setPending(false);
    }
  }

  function load(selected?: Direction) {
    if (!selected) return refetch().then(() => undefined);
    return protect(async () => {
      const turned = await run({ kind: 'TurnFlashCards', cardIds: cardIds(task), direction: selected });
      setRevealed(false);
      client.setQueryData(options.queryKey, turned);
    });
  }

  async function rate(grade: typeof ratings[number]) {
    if (!current || !session || !revealed) return;
    await protect(async () => {
      const rated = await run({ kind: 'RateFlashCard', cardId: current.id, direction: session.direction, reps: review?.card.reps ?? 0, grade });
      setRevealed(false);
      client.setQueryData(options.queryKey, { direction: session.direction, reviews: { ...session.reviews, [current.id]: rated.review }, at: rated.at });
    });
  }

  return {
    session, queue, current, revealed, load, rate,
    pending: pending || loading,
    error: isError ? 'Couldn’t finish that action. Try again.' : error,
    reveal: () => setRevealed(true),
    options: revealed && session && preview(review, new Date(session.now)),
    played: Boolean(current && current.id === playedId),
    play: () => protect(async () => { if (current) await run({ kind: 'PlayRecording', exerciseId: current.id, slow: false, onStarted: () => setPlayedId(current.id) }); }),
  };
}
