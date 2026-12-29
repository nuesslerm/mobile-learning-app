/// <reference types="vite/client" />
import { createFlowApp, screen } from '@lib/flow-test-harness';
import type { ComponentType } from 'react';
import { expect, it } from 'vitest';

const full = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../app/**/*.tsx'),
  routesRoot: '../../../../app/',
  includeRootLayout: true,
});
const isolated = createFlowApp({
  routes: import.meta.glob<{ default: ComponentType }>('../../../../reader-app/**/*.tsx'),
  routesRoot: '../../../../reader-app/',
  includeRootLayout: true,
});

it.each([['MLA', full], ['reader only', isolated]] as const)(
  'Given %s, When opening /reader, Then the learner starts a blank problem',
  async (_, app) => {
    const session = await app.render('/reader');
    expect((await screen.findByTestId('LandscapeReader')).textContent).toContain('Tap +');
    await session.tap('ReaderStart');
    expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Given hit, cog');
    expect((await screen.findByTestId('ReaderCode-find')).textContent).toContain('return hits');
    expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Two shortest paths');
    await session.tap('ReaderToggle');
    expect(screen.getByTestId('ReaderToggle').getAttribute('aria-label')).toBe('Open explanation');
    expect(screen.getByTestId('ReaderCode-find').textContent).toContain('return hits');
    await session.tap('ReaderToggle');
    expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Two shortest paths');
  }
);

it('Given two improvements, When switching between them, Then the answer stays at 1/1 and Focus survives the original', async () => {
  const session = await full.render('/reader');
  await session.tap('ReaderStart');
  await session.tap('ReaderHistory');
  await screen.findByTestId('ReaderApproach-parents');
  await session.tap('ReaderApproach-parents');
  expect(screen.getByTestId('ReaderCode-find').textContent).toContain('parents.setdefault');
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Keep both parents');
  await session.tap('ReaderFocus');
  expect(screen.queryByTestId('ReaderCode-neighbors')).toBeNull();
  await session.tap('ReaderHistory');
  await session.tap('ReaderApproach-base');
  expect(screen.getByTestId('ReaderCode-neighbors').textContent).toContain('pairs = zip');
  expect(screen.queryByTestId('ReaderFocus')).toBeNull();
  await session.tap('ReaderHistory');
  await session.tap('ReaderApproach-edits');
  expect(screen.getByTestId('ReaderCode-neighbors').textContent).toContain('if edit in unused');
  expect(screen.queryByTestId('ReaderCode-reconstruct')).toBeNull();
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
  await session.tap('ReaderToggle');
  expect(screen.queryByTestId('ReaderCode-reconstruct')).toBeNull();
  await session.tap('ReaderToggle');
  await session.tap('ReaderFocus');
  expect(screen.getByTestId('ReaderCode-reconstruct').textContent).toContain('def rebuild');
});
