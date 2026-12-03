import { createFixturePorts as createCodingAgentPorts } from '@feature/coding-agent/testing';
import { act, createRenderProfile, flowSkin, renderScreen, screen, startLeakProbe, userEvent, waitFor } from '@lib/flow-test-harness';
import { useState } from 'react';
import { describe, expect, it } from 'vitest';

import { app } from './app';
import { ROUTE_BUDGETS, type RouteBudget } from './renderBudgets.data';

// Commit counts are deterministic where wall-clock is not, so a budget counts React commits.
const routePattern = (file: string): string =>
  '/' +
  file
    .replace('../../app/', '')
    .replace(/\.tsx$/, '')
    .split('/')
    .filter((segment) => !/^\(.*\)$/.test(segment))
    .join('/')
    .replace(/\/index$/, '')
    .replace(/^index$/, '');

const routeFiles = Object.keys(import.meta.glob('../../app/**/*.tsx')).filter((file) => !/\/(_layout|\+[^/]+)\.tsx$/.test(file));
const idle = (ms = 300) => act(() => new Promise<void>((resolve) => setTimeout(resolve, ms)));
const budgeted = Object.entries(ROUTE_BUDGETS).filter((entry): entry is [string, Extract<RouteBudget, { path: string }>] => 'path' in entry[1]);

async function mount(path: string) {
  const profile = createRenderProfile();
  const session = await app.render(path, { profile, overrides: { 'coding-agent': createCodingAgentPorts() } });
  await waitFor(() => expect(document.body.textContent?.length ?? 0).toBeGreaterThan(0));
  await idle();
  return { profile, session };
}

describe('every screen has a render budget', () => {
  it('given the route files of app/, when the budget table is read, then it lists exactly those routes and every exemption says why', () => {
    expect(Object.keys(ROUTE_BUDGETS).sort()).toEqual(routeFiles.map(routePattern).sort());
    for (const [route, budget] of Object.entries(ROUTE_BUDGETS)) {
      if ('exempt' in budget) expect(budget.exempt.length, `${route} is exempt without a reason`).toBeGreaterThan(10);
    }
  });
});

describe('render budgets: a route mounts in a bounded number of commits, goes quiet, and unmounts clean', () => {
  it.each(budgeted)('given %s, when it mounts, settles, idles and unmounts, then it stayed in budget and left no listener or interval behind', async (_route, budget) => {
    const leak = startLeakProbe();
    try {
      // the first mount may start process-wide singletons (a theme registry, a query client); only later mounts are held to leave nothing
      (await mount(budget.path)).session.unmount();
      await idle(50);

      const before = leak.outstanding();
      const { profile, session } = await mount(budget.path);
      const settled = profile.commits();
      profile.reset();
      await idle();
      const stillCommitting = profile.commits();
      session.unmount();
      await idle(50);
      const after = leak.outstanding();

      expect(settled).toBeLessThanOrEqual(budget.maxCommits);
      expect(stillCommitting).toBe(0);
      if (!budget.knownLeak) {
        expect(after.listeners).toBeLessThanOrEqual(before.listeners);
        expect(after.intervals).toBeLessThanOrEqual(before.intervals);
      }
    } finally {
      leak.stop();
    }
  });
});

describe('render budgets: an interaction re-renders a bounded amount', () => {
  it('given the settings index, when a row is pressed, then at most five commits follow', async () => {
    const { profile } = await mount('/settings');
    profile.reset();

    await userEvent.click(screen.getByText('Appearance').closest('[data-testid]') as HTMLElement);
    await idle();

    expect(profile.commits()).toBeLessThanOrEqual(5);
  });

  it.runIf(flowSkin === 'tamagui')('given Appearance, when a preset tile is pressed, then at most seven commits follow', async () => {
    const { profile } = await mount('/settings/appearance');
    profile.reset();

    await userEvent.click(screen.getByTestId('AppearanceSettingsScreen-ThemeTilePress-forest-fresh'));
    await idle();

    expect(profile.commits()).toBeLessThanOrEqual(7);
  });
});

describe('the leak probe', () => {
  it('given a screen that starts an interval and a window listener and never stops them, when it unmounts, then the probe still counts both', () => {
    const Leaky = () => {
      useState(() => {
        setInterval(() => undefined, 1000);
        window.addEventListener('resize', () => undefined);
      });
      return null;
    };
    const leak = startLeakProbe();
    try {
      renderScreen(<Leaky />).unmount();

      const left = leak.outstanding();
      expect(left.intervals).toBe(1);
      expect(left.listeners).toBeGreaterThanOrEqual(1);
    } finally {
      leak.stop();
    }
  });
});
