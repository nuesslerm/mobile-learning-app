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
    const explanation = { explanation: {
      answer: 'Add both inputs.', examples: ['1 + 2 = 3'], takeaway: 'One addition.',
      walkthrough: ['Return their sum.'], cost: 'Constant time for fixed-width inputs.',
    } };
    act(() => { capture.deliver({ question: 'Sum two integers.' }); });
    expect(screen.getByTestId('ReaderExplanation').textContent).toBe('Sum two integers.');
    act(() => { capture.deliver(first === 'code' ? code : explanation); });
    expect(screen.getByTestId('ReaderCode').textContent?.includes('return a + b')).toBe(first === 'code');
    expect(screen.getByTestId('ReaderExplanation').textContent?.includes('Add both')).toBe(first === 'explanation');
    await session.tap('ReaderToggle');
    act(() => { capture.deliver(first === 'code' ? explanation : code); });
    expect(screen.getByTestId('ReaderToggle').getAttribute('aria-label')).toBe('Open explanation');
    await session.tap('ReaderToggle');
    expect(screen.getByTestId('ReaderCode').textContent).toContain('return a + b');
    expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Sum two integers.Add both inputs.');
    expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
  }
);
