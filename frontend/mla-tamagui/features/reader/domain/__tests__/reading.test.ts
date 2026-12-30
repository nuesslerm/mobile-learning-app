import { branchingExample } from '../answer';
import { it, expect } from 'vitest';
import { mapViewport, layout, readingRow, rowsFor, defaults } from '../reading';
import { amend, orderedSources, start, empty, type Turn } from '../journal';
import { discussionAnswer } from '../discussion';
import { parseAnswer } from '../response';
const sample = {
  step: 'search',
  lines: ['def solve():', '  # A single route.', '  return 1'],
  highlighted: [2],
  pseudo: ['FUNCTION Solve', '  RETURN 1', 'END FUNCTION'],
  note: 'Stop at the shortest route.',
};
const base: Turn = {
  id: 'a',
  path: 'a',
  order: 1,
  seen: true,
  revision: 'a',
  sources: [],
  code: [sample],
};
it('Given a short excerpt and a long answer, When switching Auto and manual columns, Then both use identical pages with no phantom destinations', () => {
  const rows = rowsFor([sample], defaults);
  const plan = (r: typeof rows, columns = 'Auto') => layout(r, { ...defaults, columns }, 844, 390, 11, 47);
  expect(plan(rows).available).toEqual(['1']);
  const long = rowsFor(
    Array.from({ length: 35 }, (_, i) => ({ ...sample, step: 'search' + i })),
    defaults
  );
  const auto = plan(long);
  expect(auto.available).toEqual(['1', '2', '3']);
  expect(auto.pages).toEqual(plan(long, String(auto.n)).pages);
  expect(auto.pages.flat()).toEqual(long);
  expect(auto.pages.every((p) => p.length > 0 && p.length <= auto.capacity)).toBe(true);
});
it('Given a reflow, When the saved line or step disappears, Then reading resumes in that step or at the next visible line and clamps at the end', () => {
  const rows = rowsFor([sample, { ...sample, step: 'result' }], {
    ...defaults,
    density: 'Hidden',
  });
  expect(readingRow(rows, { step: 'search', line: 5 })).toMatchObject({
    step: 'search',
    line: 3,
  });
  expect(readingRow(rows, { step: 'missing', line: 2 })).toMatchObject({
    line: 3,
  });
  expect(readingRow(rows, { step: 'missing', line: 20 })).toBe(rows.at(-1));
  expect(readingRow([], { step: 'missing', line: 2 })).toBeUndefined();
});
it('Given folded context, When toggling imports and comments, Then the fold, highlighting and actual Python source stay independent', () => {
  const full = [
    {
      step: 'imports',
      lines: ['from collections import deque'],
      highlighted: [],
    },
    { ...sample, step: 'prep' },
    sample,
  ];
  const rows = rowsFor(full, { ...defaults, length: 'Full' }, ['search']);
  expect(rows.map((r) => r.fold).filter(Boolean)).toEqual(['imports', 'context']);
  expect(rows.some((r) => r.text.includes(sample.note))).toBe(true);
  const hidden = rowsFor(full, { ...defaults, density: 'Hidden', imports: 'Shown' }, ['search']);
  expect(hidden[0].text).toContain('deque');
  expect(hidden.some((r) => r.text.includes('#'))).toBe(false);
  expect(hidden.at(-1)?.emphasis).toBe(true);
  expect(sample.lines[1]).toBe('  # A single route.');
});
it('Given two overlapping captures, When the newer constraint finishes first, Then the older answer cannot replace it or duplicate a source', () => {
  const shot = { id: '1', at: 10, kind: 'image' as const, text: 'first' };
  const correction = { ...shot, id: '2', at: 20, text: 'second' };
  const sources = orderedSources([correction], [shot, correction]);
  const updated = amend(start(empty, base), {
    ...base,
    sources,
    order: 3,
    question: 'New limit',
  });
  expect(amend(updated, { ...base, order: 2, question: 'Old limit' })).toBe(updated);
  expect(updated.turns.a.sources).toEqual([shot, correction]);
  expect(updated.paths[0].local).toEqual(['a']);
});
it('Given a repeated helper, When the model highlights both copies, Then one implementation keeps all referenced lines and focus', () => {
  const out = parseAnswer(
    JSON.stringify({
      title: 'Simple',
      code: [sample, { ...sample, step: 'again', highlighted: [1] }],
      focusSteps: ['again'],
      explanation: {
        answer: 'One',
        examples: ['1'],
        takeaway: 'Immediate',
        walkthrough: ['Return'],
        cost: 'O(1)',
      },
    })
  );
  expect(out.code).toHaveLength(1);
  expect(out.focusSteps).toEqual(['search']);
  expect(out.code[0].highlighted).toEqual([2, 1]);
});
it('Given a chat edit, When the final reply lands, Then keep the very same code, example and cost in the reader', () => {
  const markdown =
    '## Answer\nAdd the values\n## Example\n2+3=5\n## Takeaway\nNo loop\n## Walkthrough\nAdd once\n## Cost\nO(1)\n~~~python\nreturn a+b\n~~~\n~~~pseudocode\nRETURN a+b\n~~~';
  expect(discussionAnswer(base, 'Add?', markdown)).toBeUndefined();
  const answer = discussionAnswer(base, 'Add?', markdown + '\n<!-- reader-end -->');
  expect(answer?.code?.[0].lines).toEqual(['return a+b']);
  expect(answer?.explanation.cost).toBe('O(1)');
  expect(answer?.explanation.examples).toEqual(['2+3=5']);
});

it('Given an explanation with a Python snippet, When the final reply lands, Then keep the original implementation and the example', () => {
  const reply = [
    '## Answer',
    'Keep both parents.',
    '## Example',
    '~~~python',
    'parents[word].append(previous)',
    '~~~',
    '## Takeaway',
    'Finish the layer.',
    '## Walkthrough',
    'Visit both predecessors.',
    '## Cost',
    'O(n)',
    '<!-- reader-end -->',
  ].join('\n');
  const answer = discussionAnswer(base, 'Why keep both parents?', reply);
  expect(answer?.code).toEqual(base.code);
  expect(answer?.explanation.examples).toEqual(['parents[word].append(previous)']);
});

it('Given two complete helpers filling one column, When two columns fit, Then separate the helpers and offer no empty third column', () => {
  const rows = rowsFor(
    ['scan', 'join'].map((step) => ({
      ...sample,
      step,
      lines: Array<string>(12).fill('pass'),
    })),
    defaults
  );
  const plan = layout(rows, defaults, 852, 393, 11, 59);
  expect(plan.available).toEqual(['1', '2']);
  expect(plan.pages.map((page) => page[0].step)).toEqual(['scan', 'join']);
  expect(plan.pages.flat()).toEqual(rows);
});

it('Given two shortest paths, When drawing the example, Then shared steps appear once and each branch keeps its order', () => {
  expect(branchingExample(['hit → hot → dot → dog → cog', 'hit → hot → lot → log → cog'])).toEqual([
    ['hit'],
    ['hot'],
    ['dot', 'lot'],
    ['dog', 'log'],
    ['cog'],
  ]);
});
it('Given unrelated, uneven or long examples, When explaining the solution, Then the reader keeps the original text', () => {
  for (const lines of [
    ['a → b → c', 'a → d → e'],
    ['a → b → c', 'a → c'],
    ['a → broad → c', 'a → d → c'],
    ['a → b → c', 'a → b → c'],
    ['a → b → c'],
    ['1 + 2 → 3', '1 + 3 → 4'],
  ])
    expect(branchingExample(lines)).toBeUndefined();
});

it('Given a short excerpt, When tapping either end of the map, Then every line stays visible', () => {
  const view = mapViewport(8, 24, 15, 70, 50);
  expect([view.percent, view.viewport, view.seek(0), view.seek(1)]).toEqual([0, 100, 0, 0]);
});
it('Given a long answer, When scrubbing to the last line, Then the lens ends at the edge including clearance', () => {
  const at = (y: number) => mapViewport(120, 25.4, 15, 70, y);
  expect(at(0).seek(0)).toBe(0);
  expect(at(at(0).seek(0.5)).at).toBeCloseTo(47.3);
  const last = at(at(0).seek(1));
  expect(last.percent + last.viewport).toBeCloseTo(100);
  expect(last.range).toBe(1489);
  expect(last.scrollTo(120)).toBe(last.range);
});
it('Given three visible columns, When dragging across a long spread, Then movement is continuous and stops at the last page', () => {
  const view = mapViewport(8, 3, 260, 100, 520);
  expect([view.percent, view.viewport]).toEqual([25, 37.5]);
  expect(view.seek(0.5)).toBe(650);
  expect(view.seek(1)).toBe(1400);
  expect(view.scrollTo(5)).toBe(1400);
});

it('Given full columns, When reaching the end of a long spread, Then the answer clears the controls without losing lines', () => {
  const options = { ...defaults, columns: '3', split: 'Flow', density: 'Hidden' };
  const rows = rowsFor([{ ...sample, lines: Array(90).fill('pass') }], options);
  const plan = layout(rows, options, 852, 393, 18, 59);
  expect(plan.n).toBe(3);
  expect(plan.pages.flat()).toEqual(rows);
  expect(plan.pages.at(-1)!.length * plan.lineHeight).toBeLessThan(393 - 76);
});
