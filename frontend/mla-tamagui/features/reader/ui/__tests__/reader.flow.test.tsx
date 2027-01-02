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

it.each([
  ['MLA', full],
  ['reader only', isolated],
] as const)('Given %s, When opening /reader, Then the learner starts a blank problem', async (_, app) => {
  const session = await app.render('/reader');
  await screen.findByTestId('LandscapeReader');
  function expectToolbar() {
    for (const id of ['OpenPair', 'OptionsSettings', 'OptionsCode', 'OptionsColumns']) {
      expect(screen.getByTestId('Reader' + id)).toBeTruthy();
    }
  }
  expectToolbar();
  expect(screen.queryByTestId('ReaderToggle')).toBeNull();
  await session.tap('ReaderOptionsSettings');
  await session.tap('ReaderCloseHistory');
  await session.tap('ReaderOpenPair');
  expect(screen.getByTestId('ReaderAddress')).toBeTruthy();
  await session.tap('ReaderCaptureBack');
  expect(screen.queryByTestId('ReaderExplanation')).toBeNull();
  await session.tap('ReaderStart');
  expect(screen.getByTestId('ReaderPair')).toBeTruthy();
  expect(screen.queryByTestId('ReaderCode')).toBeNull();
  await session.tap('ReaderDemo');
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Given a start word, an end word');
  expect((await screen.findByTestId('ReaderCode-find')).textContent).toContain('return hits');
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Two paths reach cog');
  for (const id of ['OpenPair', 'OptionsSettings', 'OptionsColumns']) {
    expect(screen.queryByTestId('Reader' + id)).toBeNull();
  }
  expect(screen.getByTestId('ReaderOptionsCode')).toBeTruthy();
  await session.tap('ReaderExpandExplanation');
  expect(screen.getByTestId('ReaderFullExplanation').textContent).toContain('Two paths reach cog');
  await session.tap('ReaderCloseExplanation');
  expect(screen.queryByTestId('ReaderFullExplanation')).toBeNull();
  expect(screen.getByTestId('ReaderCode-find').textContent).toContain('return hits');
  await session.tap('ReaderToggle');
  expect(screen.getByTestId('ReaderToggle').getAttribute('aria-label')).toBe('Open explanation');
  expectToolbar();
  expect(screen.getByTestId('ReaderCode-find').textContent).toContain('return hits');
  await session.tap('ReaderOpenPair');
  expect(screen.getByTestId('ReaderAddress')).toBeTruthy();
  await session.tap('ReaderCaptureBack');
  await session.tap('ReaderToggle');
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Two paths reach cog');
});

it('Given two improvements, When switching between them, Then the answer stays at 1/1 and Focus survives the original', async () => {
  const session = await full.render('/reader');
  await session.tap('ReaderStart');
  await session.tap('ReaderDemo');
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

it('Given two follow-ups, When reading out of order, Then alternatives share read status and the original sequence stays intact', async () => {
  const app = await isolated.render('/reader');
  await app.tap('ReaderStart');
  await app.tap('ReaderDemo');
  await screen.findByTestId('ReaderCode-find');
  async function send(id: string) {
    if (id === 'ReaderBranch') {
      await app.tap('ReaderToggle');
      await app.tap('ReaderAdd');
      await app.tap('ReaderMode-fork');
      await app.tap(id);
      expect(screen.getByTestId('ReaderToggle').getAttribute('aria-label')).toBe('Open new answer, 1 unread');
      await app.tap('ReaderToggle');
    } else {
      await app.tap('ReaderSources');
      await app.tap('ReaderContinue');
      await app.tap(id);
    }
  }
  await send('ReaderCount');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 2');
  expect(screen.getByTestId('ReaderHistory').textContent).toContain('1');
  await send('ReaderOne');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 3');
  expect(screen.getByTestId('ReaderHistory').textContent).toContain('2');
  await app.tap('ReaderHistory');
  const row = screen.getByText(/Can you show just one/).closest('[data-testid]');
  await app.tap(row!.getAttribute('data-testid')!);
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('3 / 3');
  expect(screen.getByTestId('ReaderHistory').textContent).toContain('1');
  await app.tap('ReaderHistory');
  await app.tap('ReaderApproach-parents');
  expect(screen.getByTestId('ReaderHistory').textContent).toContain('1');
  await app.tap('ReaderPrevious');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('2 / 3');
  expect(screen.getByTestId('ReaderHistory').textContent).toBe('');
  await send('ReaderBranch');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('3 / 3');
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('How many shortest chains');
  await app.tap('ReaderHistory');
  const original = screen.getByText(/Can you show just one/).closest('[data-testid]');
  await app.tap(original!.getAttribute('data-testid')!);
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Can you show just one');
});

it('Given a complete solution, When adjusting the rendering, Then language, minimap and defaults have independent effects', async () => {
  const app = await isolated.render('/reader');
  await app.tap('ReaderStart');
  await app.tap('ReaderDemo');
  await screen.findByTestId('ReaderCode-find');
  await app.tap('ReaderComments');
  expect(screen.queryByTestId('Option-language')).toBeNull();
  await app.tap('Option-density');
  expect(screen.queryByTestId('Option-length')).toBeNull();
  await app.tap('Value-density-Dense');
  expect(screen.getByTestId('Option-density').textContent).toContain('Dense');
  await app.tap('ReaderCloseHistory');
  await app.tap('ReaderToggle');
  await app.tap('ReaderAdd');
  expect(screen.queryByTestId('ReaderDemo')).toBeNull();
  expect(screen.getByTestId('ReaderMode-new').textContent).toContain('New problem');
  await app.tap('ReaderCloseHistory');
  await app.tap('ReaderOptionsCode');
  await app.tap('Option-language');
  await app.tap('Value-language-Pseudocode');
  expect(screen.getByTestId('ReaderCode-find').textContent).toContain('END ALGORITHM');
  await app.tap('ReaderCloseHistory');
  await app.tap('ReaderOptionsColumns');
  await app.tap('Option-map');
  await app.tap('Value-map-Off');
  await app.tap('ReaderCloseHistory');
  expect(screen.queryByTestId('ReaderMap')).toBeNull();
  await app.tap('ReaderOptionsSettings');
  expect(screen.getByTestId('Option-size').textContent).toContain('12 pt');
  await app.tap('Option-size');
  await app.tap('Value-size-18');
  expect(screen.getByTestId('Option-size').textContent).toContain('18 pt');
  await app.tap('ReaderReset');
  expect(screen.getByText('Reset this tab?')).toBeTruthy();
  await app.tap('ReaderReset');
  expect(screen.getByTestId('Option-size').textContent).toContain('12 pt');
  await app.tap('ReaderCloseHistory');
  expect(screen.getByTestId('ReaderCode-find').textContent).toContain('END ALGORITHM');
});

it('Given the demo, When cancelling a new problem, Then nothing is added and the selected answer stays available', async () => {
  const app = await isolated.render('/reader');
  await app.tap('ReaderStart');
  expect(screen.queryByTestId('ReaderExplanation')).toBeNull();
  expect(screen.getByTestId('ReaderPair')).toBeTruthy();
  await app.tap('ReaderDemo');
  await screen.findByTestId('ReaderCode-find');
  await app.tap('ReaderToggle');
  await app.tap('ReaderAdd');
  await app.tap('ReaderMode-new');
  expect(screen.getByTestId('ReaderCapture').textContent).toContain('Start fresh');
  expect(screen.getByTestId('ReaderDemo').textContent).toContain('Two Sum');
  expect(screen.queryByTestId('ReaderBranch')).toBeNull();
  await app.tap('ReaderCaptureBack');
  await app.tap('ReaderToggle');
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Given a start word, an end word');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
});

it('Given Word Ladder, When starting Two Sum and branching, Then each problem keeps its own code, sources and questions', async () => {
  const app = await isolated.render('/reader');
  await app.tap('ReaderStart');
  await app.tap('ReaderDemo');
  await screen.findByTestId('ReaderCode-find');
  await app.tap('ReaderToggle');
  await app.tap('ReaderAdd');
  await app.tap('ReaderMode-new');
  await app.tap('ReaderDemo');
  expect(screen.getByTestId('ReaderCode-pairs').textContent).toContain('def two_sum');
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('Return the indices');
  expect(screen.queryByText(/Pick a number/)).toBeNull();
  expect(await screen.findByText(/Pick a number/)).toBeTruthy();
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
  await app.tap('ReaderSources');
  expect(screen.queryByText(/Word Ladder/)).toBeNull();
  expect(screen.getByText(/Two Sum/)).toBeTruthy();
  await app.tap('ReaderCloseHistory');
  await app.tap('ReaderToggle');
  await app.tap('ReaderAdd');
  await app.tap('ReaderMode-fork');
  expect(screen.getByTestId('ReaderBranch').textContent).toContain('same number');
  await app.tap('ReaderBranch');
  await app.tap('ReaderToggle');
  expect(screen.getByTestId('ReaderExplanation').textContent).toContain('two different indices');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('2 / 2');
  await app.tap('ReaderHistory');
  const history = () => screen.getByTestId('ReaderHistoryPane').textContent!;
  expect(history()).toContain('Two Sum');
  expect(history()).toContain('Word Ladder II');
  expect(history().indexOf('Two Sum')).toBeLessThan(history().indexOf('Word Ladder II'));
  expect(history()).not.toContain('Given a start word, an end word');
  expect(history()).not.toContain('Copy each path');
  async function choose(label: string) {
    const target = screen.getByText(label).closest('[data-testid]')!;
    await app.tap(target.getAttribute('data-testid')!);
  }
  await choose('Word Ladder II');
  expect(history()).toContain('Copy each path');
  expect(screen.getByTestId('ReaderCode-pairs').textContent).toContain('def two_sum');
  await choose('Store parents instead of copying paths');
  expect(screen.getByTestId('ReaderCode-reconstruct').textContent).toContain('rebuild');
  expect(screen.getByTestId('LandscapeReader').textContent).toContain('1 / 1');
});

it('Given custom reading defaults, When resetting one tab, Then the other tabs and the current solution keep their choices', async () => {
  const app = await isolated.render('/reader');
  await app.tap('ReaderStart');
  await app.tap('ReaderDemo');
  await screen.findByTestId('ReaderCode-find');
  await app.tap('ReaderToggle');
  await app.tap('ReaderOptionsSettings');
  async function pick(key: string, value: string) {
    await app.tap('Option-' + key);
    await app.tap('Value-' + key + '-' + value);
  }
  await pick('language', 'Pseudocode');
  await app.tap('ReaderTab-1');
  await pick('side', 'Left');
  await app.tap('ReaderTab-2');
  await pick('guides', 'Off');
  await app.tap('ReaderTab-3');
  await pick('numbers', 'On');
  await app.tap('ReaderTab-4');
  const toolbar = () => screen.getByTestId('ReaderToolbarOrder').textContent!;
  await app.tap('ReaderMove-Settings-down');
  expect(toolbar()).toBe('CodeSettingsColumns');
  await app.tap('ReaderReset');
  expect(toolbar()).toBe('CodeSettingsColumns');
  await app.tap('ReaderReset');
  expect(toolbar()).toBe('SettingsCodeColumns');
  await app.tap('ReaderTab-3');
  expect(screen.getByTestId('Option-numbers').textContent).toContain('On');
  await app.tap('ReaderTab-2');
  expect(screen.getByTestId('Option-guides').textContent).toContain('Off');
  await app.tap('ReaderReset');
  await app.tap('ReaderReset');
  expect(screen.getByTestId('Option-guides').textContent).toContain('On');
  await app.tap('ReaderTab-1');
  expect(screen.getByTestId('Option-side').textContent).toContain('Left');
  await app.tap('ReaderCloseHistory');
  expect(screen.getByTestId('ReaderCode-find').textContent).toContain('def find_ladders');
  await app.tap('ReaderAdd');
  await app.tap('ReaderMode-new');
  await app.tap('ReaderDemo');
  expect(screen.getByTestId('ReaderCode-pairs').textContent).toContain('ALGORITHM TwoSum');
});

it('Given two related questions, When inspecting Sources, Then only the current answer and its inputs appear, newest first', async () => {
  const app = await isolated.render('/reader');
  await app.tap('ReaderStart');
  await app.tap('ReaderDemo');
  await screen.findByTestId('ReaderCode-find');
  for (const prompt of ['ReaderCount', 'ReaderOne']) {
    await app.tap('ReaderSources');
    await app.tap('ReaderContinue');
    await app.tap(prompt);
    await app.tap('ReaderNext');
  }
  await app.tap('ReaderSources');
  const list = () => screen.getByTestId('ReaderSourceList').textContent ?? '';
  expect(list()).toMatch(/Can you show just one.*How many shortest chains.*Change hit into cog/);
  await app.tap('ReaderCloseHistory');
  await app.tap('ReaderPrevious');
  await app.tap('ReaderSources');
  expect(list()).toContain('How many shortest chains');
  expect(list()).not.toContain('Can you show just one');
});

it('Given an explanation, when raising its font by two points, then sections grow together and code size stays fixed', async () => {
  const session = await full.render('/reader');
  await session.tap('ReaderStart');
  await session.tap('ReaderDemo');
  await screen.findByTestId('ReaderCode-find');
  function sizes() {
    return ['ReaderQuestion', 'ReaderWalkthrough', 'ReaderCode-find'].map((id) => {
      const first = screen.getByTestId(id).querySelector('[dir="auto"]') ?? screen.getByTestId(id).firstElementChild!;
      return Number.parseFloat(getComputedStyle(first).fontSize);
    });
  }
  const [title, body, code] = sizes();
  expect([title, body, code]).toEqual([14, 14, 12]);
  await session.tap('ReaderComments');
  await session.tap('Option-explanationSize');
  await session.tap('Value-explanationSize-2');
  await session.tap('ReaderCloseHistory');
  expect(sizes()).toEqual([title + 2, body + 2, code]);
  await session.tap('ReaderHistory');
  await session.tap('ReaderApproach-parents');
  expect(sizes()).toEqual([title + 2, body + 2, code]);
});

it('Given the Explanation settings tab, when selecting a font preset, then the divider is only available in split view and existing answers keep their size', async () => {
  const app = await isolated.render('/reader');
  await app.tap('ReaderStart');
  await app.tap('ReaderDemo');
  await screen.findByTestId('ReaderCode-find');
  expect(screen.getByTestId('ReaderDivider').getAttribute('aria-valuenow')).toBe('50');
  await app.tap('ReaderToggle');
  expect(screen.queryByTestId('ReaderDivider')).toBeNull();
  await app.tap('ReaderOptionsSettings');
  await app.tap('ReaderTab-5');
  await app.tap('Option-explanationSize');
  await app.tap('Value-explanationSize-4');
  expect(screen.getByTestId('Option-explanationSize').textContent).toContain('+4 pt');
  expect(screen.getByTestId('ReaderResetSplit').textContent).toContain('50/50');
  await app.tap('ReaderCloseHistory');
  await app.tap('ReaderToggle');
  await app.tap('ReaderComments');
  expect(screen.getByTestId('Option-explanationSize').textContent).toContain('Default');
});
