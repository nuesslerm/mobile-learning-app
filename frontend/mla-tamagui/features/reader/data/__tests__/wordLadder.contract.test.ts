import { afterEach, expect, it, vi } from 'vitest';

import type { ReaderAnswer } from '../../domain/answer';
import { wordLadder } from '../wordLadder';

afterEach(() => { vi.useRealTimers(); });

it('Given a new capture, When alternatives arrive, Then the base is complete and all highlighted lines exist', () => {
  vi.useFakeTimers();
  const answer: ReaderAnswer = {};
  wordLadder.start((part) => {
    if (part.alternatives) {
      expect(answer.code?.length).toBeGreaterThan(0);
      expect(answer.explanation?.cost).toContain('O(');
    }
    Object.assign(answer, part);
  });
  expect(answer.question).toContain('shortest');
  expect(answer.code).toBeUndefined();
  vi.runAllTimers();
  const alternatives = answer.alternatives ?? [];
  expect(new Set(alternatives.map(({ id }) => id)).size).toBe(2);
  for (const approach of alternatives) {
    const ids = approach.code.map(({ step }) => step);
    expect(ids).toEqual(expect.arrayContaining([...approach.focusSteps]));
    expect(approach.explanation.cost).toContain('O(');
    for (const section of approach.code) {
      for (const line of section.highlighted) expect(section.lines[line]?.trim()).toBeTruthy();
    }
  }
});

it('Given a closed reader, When work completes, Then nothing else is delivered', () => {
  vi.useFakeTimers();
  const received: ReaderAnswer[] = [];
  const stop = wordLadder.start((part) => received.push(part));
  stop();
  vi.runAllTimers();
  expect(received).toHaveLength(1);
});
