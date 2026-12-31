import { bindUseCases } from '@lib/use-case';
import { traceUseCases } from '@lib/use-case/testing';
import { Rating } from 'ts-fsrs';
import { describe, expect, it } from 'vitest';

import type { TamilWritingPorts } from '../../domain/ports';
import { createCourseProgress, createFlashCardProgress, createMemoryTamilStorage, tamilTestCurriculum } from '../../testing';
import { tamilWritingHandlers } from '../useCases';

function setup() {
  const storage = createMemoryTamilStorage();
  const told: string[] = [];
  const ports: TamilWritingPorts = {
    flashCards: createFlashCardProgress(storage),
    curriculum: tamilTestCurriculum,
    courseProgress: createCourseProgress(storage),
    audio: {
      play: async (id, _, onStarted) => { told.push('play ' + id); onStarted?.(); },
      stop: () => void told.push('stop'),
    },
    font: { loaded: () => false, load: async () => { throw new Error('no font'); } },
  };
  return { told, trace: traceUseCases(), run: bindUseCases(tamilWritingHandlers, ports) };
}

describe('the use cases of Tamil writing', () => {
  it('given bound use cases, when each is run, then each is in the trace under its own name', async () => {
    // Given the use cases and the first task of the course
    const { run, trace } = setup();
    const { sections, progress } = await run({ kind: 'LoadCourse' });
    const topic = sections[0].topics[0];
    const [task] = topic.tasks;
    const [{ id: exerciseId }] = task.exercises;

    // When the others are run, and the font cannot be loaded
    await run({ kind: 'OpenTask', topicId: topic.id, task, progress });
    await run({ kind: 'CheckAnswer', taskId: task.id, exerciseId, answer: 'x' });
    await run({ kind: 'SaveCourseProgress', update: { kind: 'complete', topicId: topic.id, taskId: task.id } });
    await run({ kind: 'LoadFlashCards', cardIds: [exerciseId] });
    await run({ kind: 'TurnFlashCards', cardIds: [exerciseId], direction: 'tamil-first' });
    await run({ kind: 'RateFlashCard', cardId: exerciseId, direction: 'tamil-first', reps: 0, grade: Rating.Good });
    await run({ kind: 'PlayRecording', exerciseId, slow: false, onStarted: () => undefined });
    run({ kind: 'StopRecording' });
    await run({ kind: 'LoadTamilFont' }).catch(() => undefined);

    // Then the trace names every handler, and only the failed one as an error
    const answered = trace.answered();
    expect(Object.keys(answered)).toEqual(Object.keys(tamilWritingHandlers).sort());
    expect(Object.entries(answered).filter(([, outcomes]) => outcomes.join() !== 'ok')).toEqual([['LoadTamilFont', ['error']]]);
  });

  it('given a playing recording, when the deck is turned or a card rated, then the recording stops and the deck keeps what was chosen', async () => {
    // Given a card whose recording plays
    const { run, told } = setup();
    const cardId = (await run({ kind: 'LoadCourse' })).sections[0].topics[0].tasks[0].exercises[0].id;
    await run({ kind: 'PlayRecording', exerciseId: cardId, slow: true, onStarted: () => void told.push('heard') });

    // When the deck is turned and the card rated
    await run({ kind: 'TurnFlashCards', cardIds: [cardId], direction: 'tamil-first' });
    await run({ kind: 'RateFlashCard', cardId, direction: 'tamil-first', reps: 0, grade: Rating.Good });

    // Then each stopped the recording, and the next session has the direction and the review
    expect(told).toEqual(['play ' + cardId, 'heard', 'stop', 'stop']);
    const session = await run({ kind: 'LoadFlashCards', cardIds: [cardId] });
    expect([session.direction, session.reviews[cardId]?.card.reps]).toEqual(['tamil-first', 1]);
  });
});
