import { expect, it } from 'vitest';
import { applyEvent, destination, parseStream, project, type RemoteAnswer, type Snapshot } from '../problems';
import { empty, sequence, visit } from '../journal';

function answer(
  id: string,
  question = id,
  thread = 'original',
  parent: string | null = null,
  level = 0
): RemoteAnswer {
  return {
    id,
    question,
    thread,
    parent,
    level,
    problem: 'word',
    previous: null,
    read: false,
    status: 'complete',
    generation: 1,
    archived: false,
    sources: [{ id: 'one', text: 'Task', kind: 'image', at: 10 }],
    text:
      '## Question\nAll paths\n## Answer\n' +
      id +
      '\n## Code\n~~~python\nreturn paths\n~~~\n~~~text\nRETURN paths\n~~~',
  };
}
const first = answer('naive', 'q1');
const initial: Snapshot = { seq: 1, answers: [first], selected: 'naive' };

it('Given a partial diagram with Unicode, when a duplicated frame and a stale attempt arrive, then replay appends exactly once and a gap is detected', () => {
  const text = '## Question\nA → B\n## Answer\nUse BFS\n## Example\n~~~mermaid\ngraph LR\nA--';
  const state = { ...initial, answers: [{ ...first, text }] };
  const frame = {
    type: 'problem.delta',
    id: first.id,
    seq: 2,
    generation: 1,
    offset: new TextEncoder().encode(text).length,
    text: '>B\n~~~',
  };
  const updated = applyEvent(state, frame);
  expect(applyEvent(updated, frame)).toBe(updated);
  expect(applyEvent(updated, { ...frame, seq: 3, generation: 0 }).answers[0].text).toBe(text + frame.text);
  expect(parseStream(updated.answers[0].text).explanation?.examples[0]).toContain('A-->B');
  expect(() => applyEvent(state, { ...frame, seq: 4 })).toThrow('Missing reader event');
  expect(() => applyEvent(state, { ...frame, offset: 8 })).toThrow('Missing answer text');
});

it('Given Q1 with an optimization, when Q2 and Q3 fork from that choice, then siblings stay separate and Q1 is read once', () => {
  const optimized = answer('links', 'q1', 'optimized', null, 1);
  const count = answer('count', 'q2', 'counting', 'links', 1);
  const trace = answer('trace', 'q3', 'tracing', 'count', 1);
  const sibling = answer('another', 'sibling', 'original', 'naive');
  const state = { ...initial, answers: [first, optimized, count, trace, sibling] };
  const book = project(state, empty);
  expect(book.paths.map((path) => sequence(path).map((x) => x.turn))).toEqual([
    ['q1', 'sibling'],
    ['q1', 'q2'],
    ['q1', 'q2', 'q3'],
  ]);
  expect(book.paths[1].parent).toEqual({ turn: 'q1', option: 'optimized' });
  expect(destination(state, book.turns.q1, 'optimized')?.id).toBe('links');
  expect(book.turns.q1.code?.[0].pseudo).toContain('RETURN paths');
  const read = applyEvent(state, { type: 'problem.selected', seq: 2, id: 'links', question: 'q1' });
  expect(read.answers.map((a) => a.read)).toEqual([true, true, false, false, false]);
  expect(project(read, visit(book, 'q3')).active).toBe('q3');
});

it('Given an older completion and a newer revision, when a late result arrives, then the corrected text remains selected until deletion', () => {
  const correction = { ...answer('correction', 'q1', 'original', 'naive'), previous: 'naive' };
  const state = applyEvent(initial, { type: 'problem.answer', seq: 2, answer: correction });
  const late = applyEvent(state, { type: 'problem.answer', seq: 3, answer: first });
  expect(late.selected).toBe('correction');
  expect(project(late, empty).turns.q1.explanation?.answer).toBe('correction');
  const deleted = applyEvent(late, {
    type: 'problem.lifecycle',
    seq: 4,
    problem: 'word',
    deleted: true,
    archived: false,
  });
  expect(project(deleted, empty)).toEqual(empty);
});
