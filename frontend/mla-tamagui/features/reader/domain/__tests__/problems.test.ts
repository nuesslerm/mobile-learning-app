import { expect, it } from 'vitest';
import {
  applyEvent,
  destination,
  parseStream,
  project,
  readingKey,
  readingVersion,
  snapshot,
  type RemoteAnswer,
  type Snapshot,
} from '../problems';
import { empty, sequence, solution, visit } from '../journal';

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
  const state = {
    ...initial,
    answers: [first, optimized, count, trace, sibling],
  };
  const book = project(state, empty);
  expect(book.paths.map((path) => sequence(path).map((x) => x.turn))).toEqual([
    ['q1', 'sibling'],
    ['q1', 'q2'],
    ['q1', 'q2', 'q3'],
  ]);
  expect(book.paths[1].parent).toEqual({ turn: 'q1', option: 'optimized' });
  expect(destination(state, book.turns.q1, 'optimized')?.id).toBe('links');
  expect(book.turns.q1.code?.[0].pseudo).toContain('RETURN paths');
  const read = applyEvent(state, {
    type: 'problem.selected',
    seq: 2,
    id: 'links',
    question: 'q1',
  });
  expect(read.answers.map((a) => a.read)).toEqual([true, true, false, false, false]);
  expect(project(read, visit(book, 'q3')).active).toBe('q3');
});

it('Given an older completion and a newer revision, when a late result arrives, then the corrected text remains selected until deletion', () => {
  const correction = {
    ...answer('correction', 'q1', 'original', 'naive'),
    previous: 'naive',
  };
  const state = applyEvent(initial, {
    type: 'problem.answer',
    seq: 2,
    answer: correction,
  });
  const late = applyEvent(state, {
    type: 'problem.answer',
    seq: 3,
    answer: first,
  });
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

it('Given corrections to one optimization, when viewing Sources, then only its own revisions and evidence appear', () => {
  const optimized = answer('opt', 'q1', 'fast', null, 1);
  const revised = {
    ...answer('next', 'q1', 'fast', 'opt', 1),
    previous: 'opt',
    sources: [...optimized.sources, { id: 'two', kind: 'image' as const, text: 'Extra constraint', at: 12 }],
  };
  const book = project({ ...initial, answers: [first, optimized, revised] }, empty);
  const active = solution(book, { turn: 'q1', option: 'fast' });
  expect(active.revision).toBe('next');
  expect(active.sources).toHaveLength(2);
  expect(active.revisions?.map((r) => r.id)).toEqual(['opt', 'next']);
  const base = solution(book, { turn: 'q1' });
  expect(base.sources).toHaveLength(1);
  expect(base.revisions?.map((r) => r.id)).toEqual(['naive']);
});

it('Given invalid Focus metadata, when reopening a solution, then the code survives without an invalid range', () => {
  const broken = {
    ...first,
    steps: [{ id: 'bogus', start: 0, end: 10, emphasis: [15] }],
  };
  const book = project({ ...initial, answers: [broken] }, empty);
  expect(book.turns.q1.code?.[0].lines).toEqual(['return paths']);
  expect(book.turns.q1.code?.[0].step).toBe('solution');
});

it('Given a retry and a new child in a recovery snapshot, when the old attempt finishes, then the newer text and child remain', () => {
  const fixed = { ...first, generation: 2, text: first.text + '\nCurrent' };
  const child = answer('next', 'q2', 'child', 'naive');
  const next = applyEvent(initial, {
    type: 'problem.snapshot',
    answers: [fixed, child],
    seq: 10,
    selected: fixed.id,
  });
  const restored = applyEvent(next, {
    type: 'problem.answer',
    answer: first,
    seq: 11,
  });
  expect(restored.answers).toEqual([fixed, child]);
  expect(project(restored, empty).paths).toHaveLength(2);
});

it('Given a held optimization, when a new revision arrives during relaunch, then Sources and questions still refer to the displayed code', () => {
  const pos = { turn: 'q1', option: 'fast' };
  const optimized = answer('opt', 'q1', 'fast', null, 1);
  const local = project({ ...initial, answers: [first, optimized] }, empty);
  const saved = JSON.parse(JSON.stringify({ ...local, held: { [readingKey(pos)]: optimized.id } }));
  const updated = {
    ...answer('newer', 'q1', 'fast', 'opt', 1),
    previous: 'opt',
    sources: [...optimized.sources, { id: 'two', kind: 'image' as const, text: 'Correction', at: 12 }],
  };
  const state = { ...initial, answers: [first, optimized, updated] };
  const restored = project(state, saved);
  const { answer: visible, update } = readingVersion(restored, pos);
  expect(visible.explanation?.answer).toBe('opt');
  expect(visible.sources.map((s) => s.id)).toEqual(['one']);
  expect(destination(state, visible, pos.option)?.id).toBe(optimized.id);
  expect(update).toBe(updated.id);
  expect(readingVersion(restored, { turn: 'q1' }).update).toBeUndefined();
  expect(readingVersion(project(state, local), pos).answer.revision).toBe(updated.id);
  expect(project({ ...state, answers: [] }, restored).held).toBeUndefined();
});

it('Given a live answer with a table, when projected, then the numbers stay readable and code retains its syntax', () => {
  const live = parseStream(
    '## Answer\nCheck `seen`\n## Example\n| Value | Seen |\n|---:|:---|\n| `7` | Yes |\n## Code\n~~~python\nx = 2 ** 3\n~~~'
  );
  expect(live.explanation?.answer).toBe('Check seen');
  expect(live.explanation?.examples[0]).toBe('Value  ·  Seen\n7  ·  Yes');
  expect(live.explanation?.examples[0]).not.toContain('|');
  expect(live.code?.[0].lines).toEqual(['x = 2 ** 3']);
});

it('Given a real improvement with section metadata, when focusing, then only its emphasized sections qualify and the base remains whole', () => {
  const faster = {
    ...answer('faster', 'q1', 'fast', null, 1),
    base: first.id,
    text: first.text.replace('return paths', 'paths = []\nreturn paths'),
    steps: [
      { id: 'init', start: 0, end: 0, emphasis: [] },
      { id: 'result', start: 1, end: 1, emphasis: [1] },
    ],
  };
  const book = project({ ...initial, answers: [first, faster] }, empty);
  expect(solution(book, { turn: 'q1' }).focusSteps).toEqual([]);
  expect(solution(book, { turn: 'q1', option: 'fast' }).focusSteps).toEqual(['result']);
});

it('Given a preferred solution, when returning after navigation and sync, then the choice survives only on its own path until reset', () => {
  const optimized = answer('links', 'q1', 'optimized', null, 1);
  const next = answer('count', 'q2', 'original', 'naive');
  const fork = answer('other', 'branch', 'fork', 'naive');
  const state = { ...initial, answers: [first, optimized, next, fork] };
  const book = project(state, empty);
  const choice = { turn: 'q1', option: 'optimized' };
  const chosen = visit(book, 'original', choice);
  const saved = visit(chosen, 'original', { turn: 'q2' });
  const restored = project(state, JSON.parse(JSON.stringify(saved)));
  expect(sequence(restored.paths[0])[0]).toEqual(choice);
  expect(sequence(restored.paths[1])[0]).toEqual({ turn: 'q1' });
  const reset = visit(restored, 'original', { turn: 'q1' });
  expect(sequence(project(state, reset).paths[0])[0].option).toBeUndefined();
  expect(sequence(project({ ...state, answers: [first, next] }, saved).paths[0])[0].option).toBeUndefined();
});

it('Given desktop captures, when Reader reconnects, then each source keeps its original inputs together', () => {
  const ax = {
    scope: 'document',
    blocks: [{ role: 'AXStaticText', text: '  B is closed.\n  B is closed.' }],
  };
  for (const kind of ['image', 'ax']) {
    const source = {
      id: 'naive',
      at: 100,
      text: 'Route map',
      kind,
      desktop: { requested: 'hybrid', sequence: 7, ax },
      uri: kind === 'image' ? 'file:///map.png' : undefined,
    };
    const state = snapshot.parse({
      ...initial,
      answers: [{ ...first, sources: [source] }],
    });
    const turn = project(state, empty).turns.q1;
    expect(turn.sources).toEqual([source]);
    expect(turn.revisions?.[0].sources).toEqual([source]);
  }
});

it('Given a streaming root alongside older answers, when a text delta arrives, then it matches full replay and leaves old turns untouched', () => {
  const older = answer('old', 'old', 'prior');
  const draft = {
    ...first,
    problem: 'active',
    status: 'working' as const,
    text: '## Question\nCount routes',
  };
  const start = { ...initial, answers: [older, draft] };
  const book = project(start, empty);
  const state = {
    ...start,
    answers: [older, { ...draft, text: draft.text + '\n## Answer\nVisit neighbors' }],
  };
  const visible = project(state, book, draft.id);
  expect(visible.turns).toEqual(project(state, book).turns);
  expect(visible.paths).toBe(book.paths);
  expect(visible.turns.old).toBe(book.turns.old);
  expect(visible.turns.q1.explanation?.answer).toBe('Visit neighbors');
});

it('Given math in a follow-up, when opening History, then the question keeps its own expression and an accessible label', () => {
  const followup = answer('reply', 'q2', 'fork', first.id);
  followup.text = String.raw`## Question
Why does this work?
$$a \lor b \land c$$
## Answer
Use the second option.
$$x \in S$$`;
  const book = project({ ...initial, answers: [first, followup] }, empty);
  expect(book.turns.q2.question).toBe('Why does this work?\na ∨ b ∧ c');
  expect(book.turns.q2.questionFormula).toEqual({
    cue: 'Why does this work?',
    expression: String.raw`a \lor b \land c`,
  });
});

it('Given a separate Sources section, when streaming a proposal, then the details stay with the full problem', () => {
  const cue = 'Model shared workers';
  const bullets = '- The browser loads scripts\n- The caller selects a type';
  const draft = '## Question\n' + cue + '\n## Answer\n' + bullets + '\n## Sources\nClassic is the default.';
  const first = parseStream(draft);
  expect(first.explanation?.answer).toBe('• The browser loads scripts\n• The caller selects a type');
  expect(first.question).toBe(cue + '\n\nClassic is the default.');
  const completed = parseStream(draft + '\n## Code\n~~~python\nmode = "classic"\n~~~\n## Takeaway\nOpt in explicitly');
  expect(completed.question).toBe(first.question);
  expect(completed.explanation?.takeaway).toBe('Opt in explicitly');
});

it('Given a design example added after the diagram, when reading it, then the call belongs only in pseudocode', () => {
  const draft = '## Answer\nAssign shifts\n## Code\n~~~python\nclass Roster: ...\n~~~';
  const example = '\n## Example\n~~~mermaid\nflowchart LR\nRoster --> Shift\n~~~';
  const result = parseStream(draft + example + '\n~~~pseudocode\nRoster(shifts=[])\n~~~');
  expect(result.code?.[0].pseudo).toEqual(['Roster(shifts=[])']);
  expect(result.code?.[0].lines).toEqual(['class Roster: ...']);
  expect(result.explanation?.examples).toEqual(parseStream(draft + example).explanation?.examples);
});

it('Given a single-line chat follow-up, when opening History, then the equation is separate from the question', () => {
  const followup = answer('reply', 'q2', 'fork', first.id);
  const expression = String.raw`dp[i] = \bigvee_{0 \le j < i} (dp[j] \land s[j:i] \in D)`;
  followup.text = '## Question\nWhy are both parts required? $$' + expression + '$$\n\n## Answer\nCheck both pieces.';
  const book = project({ ...initial, answers: [first, followup] }, empty);
  expect(book.turns.q2.questionFormula).toEqual({ cue: 'Why are both parts required?', expression });
  expect(book.turns.q2.question).toContain('Why are both parts required?');
});

it('Given prices or a partial equation, when a question streams, then History keeps its text label', () => {
  for (const question of ['Is $3 less than $5?', 'What about $$x', 'Compare $$a$$ and $$b$$']) {
    expect(parseStream('## Question\n' + question).questionFormula).toBeUndefined();
  }
});
