import { it, expect } from 'vitest';
import { append, start, empty, sequence, visit, hasFork, type Turn } from '../journal';
import { interpret, parseAnswer } from '../response';

function turn(id: string, order: number): Turn {
  return { id, order, path: id, seen: false, revision: id, sources: [] };
}
const origin = { path: 'a', at: { turn: 'a' }, fork: false };
it('Given simultaneous questions, When an earlier answer arrives last and is replayed, Then capture order and the active question survive', () => {
  const first = start(empty, turn('a', 1));
  const third = append(first, origin, turn('c', 3));
  const reading = visit(third, 'a', { turn: 'c' });
  const second = append(reading, origin, turn('b', 2));
  expect(sequence(second.paths[0]).map((p) => p.turn)).toEqual(['a', 'b', 'c']);
  expect(second.paths[0].cursor.turn).toBe('c');
  expect(append(second, origin, turn('b', 2))).toBe(second);
  expect(second.turns.b.seen).toBe(false);
});
it('Given an older answer, When nesting an alternative and switching problems before delivery, Then the answer stays with its captured branch', () => {
  let book = start(empty, turn('a', 1));
  book = append(book, origin, turn('b', 2));
  book = append(book, { ...origin, fork: true }, turn('fork', 3));
  book = start(visit(book, 'fork'), turn('other', 4));
  book = append(book, { path: 'fork', at: { turn: 'fork', option: 'fast' }, fork: true }, turn('deep', 5));
  expect(book.active).toBe('other');
  expect(sequence(book.paths[3])).toEqual([
    { turn: 'a' },
    { turn: 'fork', option: 'fast' },
    { turn: 'deep' },
  ]);
  expect(hasFork(book, { turn: 'fork', option: 'fast' })).toBe(true);
  expect(hasFork(book, { turn: 'b' })).toBe(false);
  expect(visit(book, 'fork').paths[1].cursor).toEqual({ turn: 'fork' });
});
it('Given an RCA response, When prose surrounds the JSON, Then parse the question but reject incomplete implementations', () => {
  expect(interpret('Question follows. {"question":"Find a sum","kind":"problem"}').question).toBe(
    'Find a sum'
  );
  expect(() => parseAnswer('{"title":"No code"}')).toThrow();
});

it('Given a photo with a single result, When the summary invents an all-results task, Then the visible request and constraints govern generation', () => {
  const wrong = {
    kind: 'problem',
    question: 'Return every pair',
    problemTitle: 'Two Sum',
    strategies: ['Collect all pairs'],
  };
  const evidence = {
    request: 'Return the indices of two different numbers whose sum is the target.',
    constraints: ['Exactly one pair exists.'],
    example: '[3, 5, 6, 9], target 11 → [1, 2]',
  };
  const result = interpret(JSON.stringify({ ...wrong, evidence }), true);
  expect(result.problemTitle).toBe('Two Sum');
  expect(result.question).toBe([evidence.request, ...evidence.constraints, evidence.example].join('\n'));
  const combined = { ...evidence, request: evidence.request + ' Exactly one pair exists.' };
  expect(interpret(JSON.stringify({ ...wrong, evidence: combined }), true).question).toBe(
    combined.request + '\n' + evidence.example
  );
  expect(result.strategies).toEqual([]);
  expect(() => interpret(JSON.stringify(wrong), true)).toThrow();
});

it('Given a complete screenshot transcription, When fragments repeat phrases, Then only the distinct constraints are added', () => {
  const request = 'Return the indices of two different numbers. Exactly one pair exists. target = 11. Expected output [1, 2]';
  const evidence = {
    request,
    constraints: ['Exactly one pair exists', 'Return the indices', 'two different numbers', 'target = 1', 'target = -11'],
    example: 'target = 11 → Expected output [1, 2]',
  };
  const raw = JSON.stringify({ question: 'Choose a pair', kind: 'problem', evidence });
  expect(interpret(raw, true).question).toBe([request, 'target = 1', 'target = -11'].join('\n'));
});
