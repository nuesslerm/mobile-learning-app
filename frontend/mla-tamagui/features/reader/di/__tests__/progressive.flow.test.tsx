/// <reference types="vite/client" />
import { act, createFlowApp, screen } from '@lib/flow-test-harness';
import type { ComponentType } from 'react';
import { expect, it } from 'vitest';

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
    const session = await isolated.render('/reader', { overrides: { reader: { source: capture.source } } });
    await session.tap('ReaderStart');
    const code = { code: [{ step: 'sum', lines: ['return a + b'], highlighted: [0] }] };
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
    act(() => {
      capture.deliver(first === 'code' ? code : explanation);
    });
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
  const pair = { url: 'https://fixture.invalid', token: 'fixture', scope: 'test' };
  const input = { id: 'a', at: 10, kind: 'image', text: 'Task photo' };
  let count = 0;
  const source = {
    restore: async () => pair,
    saved: async () => undefined,
    save: () => undefined,
    photos: async () => [{ ...input, id: 'source-' + count, at: count }],
    infer: async () => ({
      kind: 'followup',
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
  const app = await isolated.render('/reader', { overrides: { reader: source } });
  await screen.findByText(/Tap \+ to start a problem/);
  await app.tap('ReaderStart');
  await app.tap('ReaderPick');
  await screen.findByTestId('ReaderCode-sum');
  await app.tap('ReaderAdd');
  await app.tap('ReaderMode-fork');
  await app.tap('ReaderPick');
  await screen.findByText(/Could not finish/);
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Compute the sum');
  await app.tap('ReaderAdd');
  await app.tap('ReaderRetry');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
  await app.tap('ReaderHistory');
  expect((await screen.findAllByText('Show a faster solution')).length).toBe(1);
});
