/// <reference types="vite/client" />
import { act, createRenderProfile, defineRouteBudgets, flowSkin, screen, userEvent } from '@lib/flow-test-harness';
import { describe, expect, it } from 'vitest';

import { app } from './flowApp';
import { ROUTE_BUDGETS } from './renderBudgets.data';

defineRouteBudgets({
  owner: 'settings',
  app,
  routeFiles: Object.keys(import.meta.glob('../routes/**/*.tsx')),
  routesRoot: '../routes/',
  budgets: ROUTE_BUDGETS,
  mountsRoot: false,
});

describe('settings: pressing a row re-renders a bounded amount', () => {
  it('given the settings index, when a row is pressed, then at most five commits follow', async () => {
    const profile = createRenderProfile();
    await app.render('/settings');
    profile.reset();

    await userEvent.click(screen.getByText('Appearance').closest('[data-testid]') as HTMLElement);
    await act(() => new Promise<void>((resolve) => setTimeout(resolve, 300)));

    expect(profile.commits('settings/index')).toBeLessThanOrEqual(5);
    profile.stop();
  });

  it.runIf(flowSkin === 'tamagui')('given Appearance, when a preset tile is pressed, then at most seven commits follow', async () => {
    const profile = createRenderProfile();
    await app.render('/settings/appearance');
    profile.reset();

    await userEvent.click(screen.getByTestId('AppearanceSettingsScreen-ThemeTilePress-forest-fresh'));
    await act(() => new Promise<void>((resolve) => setTimeout(resolve, 300)));

    expect(profile.commits('settings/appearance')).toBeLessThanOrEqual(7);
    profile.stop();
  });
});
