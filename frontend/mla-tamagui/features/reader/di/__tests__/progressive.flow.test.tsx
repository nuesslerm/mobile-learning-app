/// <reference types="vite/client" />
import { act, createFlowApp, screen, waitFor } from '@lib/flow-test-harness';
import type { ComponentType } from 'react';
import { expect, it } from 'vitest';

import { parseStream } from '../../domain/problems';
import { ladders } from '../../data/examples';
import { controlledCapture } from '../../testing/capture';

const isolated = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../reader-app/**/*.tsx'),
  routesRoot: '../../../../reader-app/',
  includeRootLayout: true,
});

it.each(['code', 'explanation'])(
  'Given a capture, When %s arrives first, Then each part appears independently and the current view stays selected',
  async (first) => {
    const capture = controlledCapture();
    const session = await isolated.render('/reader', {
      overrides: { reader: { demos: [{ ...ladders, source: capture.source }] } },
    });
    await session.tap('ReaderStart');
    await session.tap('ReaderDemo');
    const code = {
      code: [{ step: 'sum', lines: ['return a + b'], highlighted: [0] }],
    };
    const explanation = {
      explanation: {
        answer: 'Add both inputs.',
        examples: ['1 + 2 = 3'],
        takeaway: 'One addition.',
        walkthrough: ['Return their sum.'],
        cost: 'Constant time for fixed-width inputs.',
      },
    };
    act(() => {
      capture.deliver({ question: 'Sum two integers.' });
    });
    expect(screen.getByTestId('ReaderExplanation').textContent).toBe('Sum two integers.');
    await session.tap('ReaderToggle');
    expect(screen.queryByTestId('ReaderToggle')).toBeNull();
    expect(screen.getByTestId('ReaderAdd')).toBeTruthy();
    expect(screen.getByTestId('ReaderOpenPair')).toBeTruthy();
    act(() => {
      capture.deliver(first === 'code' ? code : explanation);
    });
    expect(screen.getByTestId('ReaderToggle').getAttribute('aria-label')).toBe('Open explanation');
    await session.tap('ReaderToggle');
    expect(screen.getByTestId('ReaderCode').textContent?.includes('return a + b')).toBe(first === 'code');
    expect(screen.getByTestId('ReaderExplanation').textContent?.includes('Add both')).toBe(
      first === 'explanation'
    );
    await session.tap('ReaderToggle');
    act(() => {
      capture.deliver(first === 'code' ? explanation : code);
    });
    expect(screen.getByTestId('ReaderToggle').getAttribute('aria-label')).toBe('Open explanation');
    await session.tap('ReaderToggle');
    expect(screen.getByTestId('ReaderCode').textContent).toContain('return a + b');
    expect(screen.getByTestId('ReaderExplanation').textContent).toContain(
      'Sum two integers.Add both inputs.'
    );
    expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
  }
);

it('Given paired captures, When an upload fails and is retried, Then the previous solution remains available and a branch appears only once', async () => {
  const pair = {
    url: 'https://fixture.invalid',
    token: 'fixture',
    scope: 'test',
  };
  const input = { id: 'a', at: 10, kind: 'image', text: 'Task photo' };
  let count = 0;
  const source = {
    restore: async () => pair,
    saved: async () => undefined,
    save: () => undefined,
    photos: async () => [{ ...input, id: 'source-' + count, at: count }],
    infer: async () => ({
      kind: 'followup',
      problemTitle: 'Sum two integers',
      question: count ? 'Show a faster solution' : 'Compute the sum',
      assumptions: [],
      strategies: ['addition'],
    }),
    generate: async () => {
      count++;
      if (count === 2) throw new Error('offline');
      return {
        title: 'addition',
        code: [{ step: 'sum', lines: ['return a + b'], highlighted: [0] }],
        focusSteps: ['sum'],
        explanation: {
          answer: 'Add them.',
          examples: ['1 + 2 = 3'],
          takeaway: 'Constant work.',
          walkthrough: ['One operation.'],
          cost: 'O(1)',
        },
      };
    },
  };
  const app = await isolated.render('/reader', {
    overrides: { reader: source },
  });
  await screen.findByText(/Tap \+ to start a new problem/);
  await app.tap('ReaderStart');
  await app.tap('ReaderPick');
  await screen.findByTestId('ReaderCode-sum');
  await app.tap('ReaderToggle');
  await app.tap('ReaderAdd');
  await app.tap('ReaderMode-fork');
  await app.tap('ReaderPick');
  await screen.findByText(/Could not finish/);
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Compute the sum');
  expect(screen.getByTestId('ReaderRetry')).toBeTruthy();
  await app.tap('ReaderKeep');
  expect(screen.getByTestId('ReaderCode-sum').textContent).toContain('return a + b');
  await app.tap('ReaderToggle');
  await app.tap('ReaderStatus');
  await app.tap('ReaderRetry');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
  await app.tap('ReaderHistory');
  expect((await screen.findAllByText('Show a faster solution')).length).toBe(1);
  const history = screen.getByTestId('ReaderHistoryPane').textContent;
  expect(history).toContain('Sum two integers');
  expect(history).toContain('addition');
  expect(history).not.toContain('Compute the sum');
});

it('Given overlapping screenshots, When a correction completes first, Then the answer keeps the correction and each source once', async () => {
  const shot = (at: number, text: string) => ({
    id: String(at),
    at,
    text,
    kind: 'image',
  });
  const task = shot(1, 'Original statement');
  const limit = shot(2, 'Initial constraint');
  const correction = shot(3, 'Corrected constraint');
  const batches = [[task], [task, limit], [correction, limit], [correction]];
  let release!: () => void;
  const waiting = new Promise<void>((resolve) => {
    release = resolve;
  });
  const source = {
    restore: async () => ({
      url: 'https://fixture.invalid',
      token: 'fixture',
      scope: 'test',
    }),
    saved: async () => undefined,
    save: () => undefined,
    photos: async () => batches.shift(),
    infer: async (_pair: unknown, _prior: unknown, shots: { text: string }[]) => ({
      kind: 'context',
      question: shots.map((s) => s.text).join(' → '),
      assumptions: [],
      strategies: ['scan'],
    }),
    generate: async (_pair: unknown, _prior: unknown, question: string) => {
      if (question.endsWith(limit.text)) await waiting;
      return {
        title: 'scan',
        code: [
          {
            step: 'limit',
            lines: [question.endsWith(correction.text) ? 'return 10' : 'return 5'],
            highlighted: [0],
          },
        ],
        explanation: {
          answer: 'Use the limit.',
          examples: ['x'],
          takeaway: 'Check the limit.',
          walkthrough: ['Return it.'],
          cost: 'O(1)',
        },
      };
    },
  };
  const app = await isolated.render('/reader', {
    overrides: { reader: source },
  });
  await screen.findByText(/Tap \+ to start a new problem/);
  await app.tap('ReaderStart');
  await app.tap('ReaderPick');
  await screen.findByTestId('ReaderCode-limit');
  const add = async () => {
    await app.tap('ReaderSources');
    await app.tap('ReaderContinue');
    await app.tap('ReaderPick');
  };
  await add();
  await screen.findByText('Working…');
  await add();
  const question = [task.text, limit.text, correction.text].join(' → ');
  await screen.findByText(question);
  await act(async () => release());
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain(question);
  expect(screen.getByTestId('ReaderCode-limit').textContent).toContain('return 10');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
  await app.tap('ReaderSources');
  for (const photo of [task, limit, correction]) expect(screen.getAllByText(photo.text)).toHaveLength(1);
  await app.tap('ReaderCloseHistory');
  await add();
  await screen.findByText('These sources are already included.');
  await app.tap('ReaderCloseHistory');
  await app.tap('ReaderSources');
  await app.tap('ReaderContinue');
  expect(screen.queryByText('These sources are already included.')).toBeNull();
  await app.tap('ReaderCloseHistory');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
});

it('Given a new capture, When cancelled before its first answer, Then a late response cannot leave an empty problem or replace the previous solution', async () => {
  let release!: () => void;
  const waiting = new Promise<void>((resolve) => {
    release = resolve;
  });
  const reader = {
    restore: async () => ({
      url: 'https://fixture.invalid',
      token: 'fixture',
      scope: 'test',
    }),
    saved: async () => undefined,
    save: () => undefined,
    photos: async () => [{ id: 'later', kind: 'image', at: 1, text: 'New task' }],
    infer: async () => {
      await waiting;
      return {
        kind: 'problem',
        question: 'New task',
        assumptions: [],
        strategies: ['scan'],
      };
    },
  };
  const app = await isolated.render('/reader', { overrides: { reader } });
  await screen.findByText(/Tap \+ to start a new problem/);
  const cancel = async () => {
    await app.tap('ReaderPick');
    await app.tap('ReaderStatus');
    const button = await screen.findByTestId(/^ReaderCancel-/);
    await app.tap(button.getAttribute('data-testid')!);
  };
  await app.tap('ReaderStart');
  await cancel();
  await screen.findByText(/Tap \+ to start a new problem/);
  await app.tap('ReaderStart');
  await app.tap('ReaderDemo');
  await screen.findByTestId('ReaderCode-find');
  await app.tap('ReaderToggle');
  await app.tap('ReaderAdd');
  await app.tap('ReaderMode-new');
  await cancel();
  await act(async () => release());
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Given a start word, an end word');
  await app.tap('ReaderHistory');
  expect(screen.queryByText('New task')).toBeNull();
});

it('Given an unpaired reader, When connecting and preparing a question, Then pasting stays keyboard-free and never sends clipboard text on its own', async () => {
  const values = ['https://fixture.invalid', 'one-use-invite', 'Can you explain the count?'];
  const reader = {
    restore: async () => undefined,
    clipboard: async () => values.shift(),
    connect: async (url: string, invite: string) => {
      if (url !== 'https://fixture.invalid' || invite !== 'one-use-invite')
        throw new Error('Invalid pairing');
      return { url, token: 'fixture', scope: 'test' };
    },
    save: () => undefined,
  };
  const app = await isolated.render('/reader', { overrides: { reader } });
  await app.tap('ReaderStart');
  await app.tap('ReaderPair');
  const capture = () => screen.getByTestId('ReaderCapture');
  const checkReadOnly = () =>
    expect(capture().querySelector('input,textarea,[contenteditable="true"]')).toBeNull();
  checkReadOnly();
  expect(values).toHaveLength(3);
  await app.tap('ReaderAddress');
  await screen.findByText('https://fixture.invalid');
  await app.tap('ReaderInvite');
  await screen.findByTestId('ReaderConnect');
  expect(capture().textContent).not.toContain('one-use-invite');
  await app.tap('ReaderConnect');
  await screen.findByTestId('ReaderPick');
  checkReadOnly();
  expect(values).toHaveLength(1);
  expect(screen.queryByTestId('ReaderSend')).toBeNull();
  await app.tap('ReaderPaste');
  await waitFor(() => expect(values).toHaveLength(0));
  expect(screen.queryByTestId('ReaderCapture')).toBeNull();
  expect(screen.queryByTestId('ReaderSend')).toBeNull();
});

it.each(['Dark', 'OLED', 'Light'])(
  'Given a long %s solution, When adjusting the reader, Then each picker applies the selected value without closing the solution',
  async (theme) => {
    const capture = controlledCapture();
    const app = await isolated.render('/reader', {
      overrides: {
        reader: {
          demos: [ladders, { ...ladders, title: 'Queue', evidence: 'Queue', source: capture.source }],
        },
      },
    });
    await app.tap('ReaderStart');
    await app.tap('ReaderDemo');
    await screen.findByTestId('ReaderCode-find');
    await app.tap('ReaderToggle');
    await app.tap('ReaderOptionsSettings');
    await app.tap('ReaderTab-1');
    await app.tap('Option-theme');
    await app.tap('Value-theme-' + theme);
    await app.tap('ReaderCloseHistory');
    await app.tap('ReaderAdd');
    await app.tap('ReaderMode-new');
    await app.tap('ReaderDemo');
    act(() =>
      capture.deliver({
        question: 'How does the queue change after each step?',
        code: [
          { step: 'imports', lines: ['from collections import deque'], highlighted: [] },
          ...Array.from({ length: 12 }, (_, i) => ({
            step: 'step-' + i,
            lines: [
              'def advance_' + i + '(q):',
              '  # Move one item. Keep its order.',
              '  if q:',
              '    q.append(q.popleft())',
              '  return q',
            ],
            pseudo: ['FUNCTION Advance(q)', '  IF q THEN', '    ROTATE q', '  END IF', 'END FUNCTION'],
            highlighted: [3],
            note: 'Rotate the queue once.',
          })),
        ],
      })
    );
    await app.tap('ReaderToggle');
    const text = () => screen.getByTestId('ReaderCode').textContent!;
    expect(text()).toContain('…  imports');
    await app.tap('ReaderOptionsCode');
    async function select(key: string, value: string) {
      await app.tap('Option-' + key);
      await app.tap('Value-' + key + '-' + value);
      expect(screen.queryByTestId('Value-' + key + '-' + value)).toBeNull();
      expect(screen.getByTestId('Option-' + key)).toBeTruthy();
    }
    await select('size', '18');
    expect(screen.getByTestId('Option-size').textContent).toContain('18 pt');
    await select('imports', 'Shown');
    expect(text()).toContain('from collections import deque');
    await select('indent', '4');
    expect(text().replaceAll('\u00a0', ' ')).toContain('    if q:');
    await select('length', 'Full');
    expect(text()).toContain('Keep its order.');
    await select('density', 'Hidden');
    expect(text()).not.toContain('Move one item');
    await select('density', 'Dense');
    expect(text()).toContain('Keep its order.');
    await select('language', 'Pseudocode');
    expect(text()).toContain('END FUNCTION');
    await app.tap('ReaderCloseHistory');
    await app.tap('ReaderOptionsColumns');
    await select('columns', '2');
    await select('split', 'Loops');
    expect(screen.getByTestId('Option-split').textContent).toContain('Keep loops together');
    await select('map', 'Left');
    expect(screen.getByTestId('ReaderMap')).toBeTruthy();
    await select('map', 'Off');
    expect(screen.queryByTestId('ReaderMap')).toBeNull();
    await app.tap('ReaderCloseHistory');
    expect(text()).toContain('ROTATE q');
  }
);

it('Given a scrolled solution, when only the diagram or code changes, then the open pane and reading position survive', async () => {
  const capture = controlledCapture();
  const session = await isolated.render('/reader', {
    overrides: { reader: { demos: [{ ...ladders, source: capture.source }] } },
  });
  await session.tap('ReaderStart');
  await session.tap('ReaderDemo');
  const program = (last: string) => ({
    code: [
      {
        step: 'sum',
        lines: ['total = 0', ...Array.from({ length: 60 }, (_, i) => 'total += ' + i), last],
        highlighted: [],
      },
    ],
  });
  const diagram = (result: string) => ({
    explanation: {
      answer: 'Add the integers from zero through 59.',
      examples: ['0 through 59 → ' + result],
      takeaway: 'Keep a running total.',
      walkthrough: ['Add each number once.'],
      cost: 'One pass.',
    },
  });
  act(() =>
    capture.deliver({ question: 'Sum a range', ...program('print(total + 1)'), ...diagram('1771') })
  );
  const code = () => session.getByTestId('ReaderCode');
  const explanation = () => session.getByTestId('ReaderExplanation').textContent;
  expect(explanation()).toContain('1771');
  act(() => code().scroll({ top: 210 }));
  expect(code().scrollTop).toBe(210);
  const original = code().textContent;
  act(() => capture.deliver(diagram('1770')));
  expect(explanation()).toContain('1770');
  expect(code().textContent).toBe(original);
  expect(code().scrollTop).toBe(210);
  const fixed = explanation();
  act(() => capture.deliver(program('print(total)')));
  expect(code().textContent).toContain('print(total)');
  expect(explanation()).toBe(fixed);
  expect(code().scrollTop).toBe(210);
  expect(session.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
});

it('Given an indexed example, when a scan stops early, then only the returned index is highlighted', async () => {
  const capture = controlledCapture();
  const app = await isolated.render('/reader', {
    overrides: { reader: { demos: [{ ...ladders, source: capture.source }] } },
  });
  await app.tap('ReaderStart');
  await app.tap('ReaderDemo');
  const message = [
    '## Answer',
    'Scan left to right and return the first even value’s index, or -1.',
    '## Example',
    '`0:7 → 1:9 → 2:4 → 3:8`',
    '## Takeaway',
    'Check parity while scanning left to right.',
    '## Walkthrough',
    'Check `7`, then `9`, then `4`.',
    'Return index `2` because `4` is even.',
  ].join('\n');
  act(() => capture.deliver(parseStream(message)));
  const fill = (node: string) => getComputedStyle(screen.getByText(node)).backgroundColor;
  expect(fill('3:8')).toBe(fill('0:7'));
  expect(fill('2:4')).not.toBe(fill('0:7'));
  expect(screen.getByTestId('ReaderDiagram').textContent).not.toContain('→');
  await app.tap('ReaderOpenDiagram');
  expect(screen.getByTestId('ReaderFullExplanation').textContent).toContain('Return index 2');
  expect(screen.getAllByLabelText('Returned 2:4').length).toBeGreaterThan(0);
});

it('Given a formula and a worked example, when tapping each visual, then its details open without a separate help target', async () => {
  const capture = controlledCapture();
  const app = await isolated.render('/reader', {
    overrides: { reader: { demos: [{ ...ladders, source: capture.source }] } },
  });
  await app.tap('ReaderStart');
  await app.tap('ReaderDemo');
  act(() => capture.deliver({
    explanation: {
      answer: 'Scan from the right.',
      formula: { expression: 'x \\bmod 2 = 0', cue: 'Check the remainder.' },
      exampleFormula: { expression: '8 \\Rightarrow 3', cue: '' },
      reading: 'An even number leaves no remainder.',
      examples: [],
      takeaway: 'The first match wins.',
      walkthrough: ['Return index 3.'],
      cost: 'One pass.',
    },
  }));
  expect(screen.getByTestId('ReaderEquation').textContent).not.toContain('?');
  await app.tap('ReaderEquation');
  expect(screen.getByTestId('ReaderFormulaDetail').textContent).toContain('An even number');
  await app.tap('ReaderCloseFormula');
  await app.tap('ReaderOpenDiagram');
  expect(screen.getByTestId('ReaderFullExplanation').textContent).toContain('Return index 3.');
  await app.tap('ReaderCloseExplanation');
  expect(screen.getByTestId('ReaderEquation')).toBeTruthy();
});

it.each([
  ['password', 'ReaderEnterPassword', 'ReaderPasswordInput'],
  ['code', 'ReaderEnterCode', 'ReaderCodeInput'],
] as const)('Given a new Reader, when typing a %s, then a failed attempt clears the credential and reconnect reuses the saved device', async (method, enter, input) => {
  const attempts: string[][] = [];
  const reader = {
    restore: async () => undefined,
    connect: async (url: string, credential: string, kind: string) => {
      attempts.push([url, credential, kind]);
      if (attempts.length === 1) throw new Error('Expired');
      return { url, token: 'fixture', scope: 'device' };
    },
    save: () => undefined,
  };
  const app = await isolated.render('/reader', { overrides: { reader } });
  await app.tap('ReaderOpenPair');
  await app.tap(enter);
  await app.type('ReaderHostInput', 'https://reader.invalid');
  await app.type(input, 'expired');
  expect(screen.getByTestId(input).getAttribute('type')).toBe('password');
  await app.tap('ReaderConnect');
  await screen.findByText(/Could not pair/);
  expect((screen.getByTestId(input) as HTMLInputElement).value).toBe('');
  await app.type(input, 'fresh');
  await app.tap('ReaderConnect');
  await screen.findByTestId('ReaderPick');
  await app.tap('ReaderCaptureBack');
  await app.tap('ReaderOpenPair');
  await app.tap('ReaderDisconnect');
  await app.tap(enter);
  expect((screen.getByTestId('ReaderHostInput') as HTMLInputElement).value).toBe('https://reader.invalid');
  await app.tap('ReaderCancelEntry');
  await app.tap('ReaderReconnect');
  expect(screen.getByTestId('ReaderDisconnect')).toBeTruthy();
  expect(attempts).toEqual([['https://reader.invalid', 'expired', method], ['https://reader.invalid', 'fresh', method]]);
});
